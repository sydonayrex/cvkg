//! CPU reference implementations for analytic assertions.

use std::f64::consts::PI;

/// Cook-Torrance GGX BRDF integrand for one incident direction, uniform white
/// environment. Matches the WGSL furnace shader term-for-term.
pub fn ggx_integrand(
    n_dot_l: f64,
    n_dot_v: f64,
    v_dot_h: f64,
    n_dot_h: f64,
    roughness: f64,
    metallic: f64,
    albedo: [f64; 3],
) -> [f64; 3] {
    if n_dot_l <= 0.0 {
        return [0.0; 3];
    }
    let a = (roughness * roughness).max(1e-4);
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom * denom);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let g1v = n_dot_v / (n_dot_v * (1.0 - k) + k);
    let g1l = n_dot_l / (n_dot_l * (1.0 - k) + k);
    let f0 = [
        0.04 + (albedo[0] - 0.04) * metallic,
        0.04 + (albedo[1] - 0.04) * metallic,
        0.04 + (albedo[2] - 0.04) * metallic,
    ];
    let mut out = [0.0; 3];
    for c in 0..3 {
        let f = f0[c] + (1.0 - f0[c]) * (1.0 - v_dot_h).powi(5);
        let spec = d * g1v * g1l * f / (4.0 * n_dot_v * n_dot_l + 1e-6);
        let diff = (1.0 - metallic) * albedo[c] / PI * (1.0 - f);
        out[c] = (diff + spec) * n_dot_l;
    }
    out
}

/// White-furnace directional-hemispherical reflectance of the same GGX BRDF,
/// using GGX NDF importance sampling: with `v = n`, the estimator weight
/// reduces to `F(l,v) * G1v * G1l` (the pdf and geometry terms cancel).
pub fn furnace_reference(
    roughness: f64,
    metallic: f64,
    albedo: [f64; 3],
    samples: u32,
) -> [f64; 3] {
    let mut acc = [0.0; 3];
    let n = samples as f64;
    let a = (roughness * roughness).max(1e-4);
    let a2 = a * a;
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let g1v = 1.0 / (1.0 * (1.0 - k) + k);
    let f0 = [
        0.04 + (albedo[0] - 0.04) * metallic,
        0.04 + (albedo[1] - 0.04) * metallic,
        0.04 + (albedo[2] - 0.04) * metallic,
    ];
    for i in 0..samples {
        let u1 = (i as f64 + 0.5) / n;
        let u2 = ((i as f64 * 0.618_033_988_75 + 0.5).fract()).abs();
        let cos_t = ((1.0 - u1) / (1.0 + (a2 - 1.0) * u1)).sqrt();
        let sin_t = (1.0 - cos_t * cos_t).sqrt();
        let phi = 2.0 * PI * u2;
        let h = [sin_t * phi.cos(), sin_t * phi.sin(), cos_t];
        // l = 2(v·h)h - v with v = n
        let c = h[2];
        let l = [2.0 * c * h[0], 2.0 * c * h[1], 2.0 * c * c - 1.0];
        let n_dot_l = l[2];
        if n_dot_l <= 0.0 {
            continue;
        }
        let g1l = n_dot_l / (n_dot_l * (1.0 - k) + k);
        let f = f0.map(|f0c| f0c + (1.0 - f0c) * (1.0 - c).powi(5));
        for ch in 0..3 {
            acc[ch] += f[ch] * g1v * g1l / n;
        }
    }
    acc
}

pub fn normalize(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Analytic sphere-ray intersection. Returns (t, normal) if hit.
pub fn ray_sphere(
    origin: [f64; 3],
    dir: [f64; 3],
    center: [f64; 3],
    radius: f64,
) -> Option<(f64, [f64; 3])> {
    let oc = [
        origin[0] - center[0],
        origin[1] - center[1],
        origin[2] - center[2],
    ];
    let b = dot(oc, dir);
    let c = dot(oc, oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    if t <= 0.0 {
        return None;
    }
    let p = [
        origin[0] + dir[0] * t,
        origin[1] + dir[1] * t,
        origin[2] + dir[2] * t,
    ];
    let n = normalize([p[0] - center[0], p[1] - center[1], p[2] - center[2]]);
    Some((t, n))
}

/// Analytic height-field normal for `y = A sin(2πx) sin(2πz)`.
pub fn height_normal(x: f64, z: f64, amplitude: f64) -> [f64; 3] {
    let two_pi = 2.0 * PI;
    let dx = amplitude * two_pi * (two_pi * x).cos() * (two_pi * z).sin();
    let dz = amplitude * two_pi * (two_pi * x).sin() * (two_pi * z).cos();
    normalize([-dx, 1.0, -dz])
}

pub fn height(x: f64, z: f64, amplitude: f64) -> f64 {
    amplitude * (2.0 * PI * x).sin() * (2.0 * PI * z).sin()
}
