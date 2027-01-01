//! Physical lighting model and headless fallback projection for the canonical
//! 3D GPU material graphs in [`super::material_graph`].
//!
//! Materials are canonically composable [`cvkg_render_gpu::MaterialGraph`]
//! pipelines compiled to WGSL over CVKG's 3D PBR/glass renderer. This module
//! defines the shared physical constants ([`LightRig`], [`SurfaceSample`], the
//! ten ordered [`Stage`]s) and provides a faithful `SoftwareRenderer` fallback
//! projection of those same physical parameters for headless inspection when no
//! GPU is available. It is not the primary rendering architecture.
//!
//! # Contract
//! - Every stage is a pure function `(SurfaceSample, &LightRig, &MaterialSpec,
//!   &SemanticColors) -> [f32; 4]`; no stage mutates state or reads a clock.
//!   Animated materials (caustics / swirl drift) take their time from the
//!   caller-supplied [`SurfaceSample::time`], so stage output is a pure
//!   function of its inputs and `time == 0.0` reproduces the legacy frame.
//! - All radiance originates from a theme palette; there are no hardcoded RGBA
//!   literals in rendering code. Final colors always pass through
//!   [`crate::theme::with_alpha`].
//! - Height fields and procedural noise are deterministic (integer hash), so
//!   frames are reproducible and reduced-motion / `NO_ANIMATIONS` is honored.

use cvkg_core::{Rect, Renderer, SemanticColors};
use cvkg_materials::{LiquidRippleState, MaterialKind, MaterialSpec};

/// Normalized 3D vector helpers shared by the lighting and height-field code.
#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn norm3(v: [f32; 3]) -> [f32; 3] {
    let len = (dot3(v, v)).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

/// Normalize a channel triple to `[0, 1]` with an exposed filmic shoulder.
#[inline]
fn tone_map(x: f32) -> f32 {
    let x = (x * 1.65).max(0.0);
    (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)
}

#[inline]
fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn color3(c: &cvkg_core::Color) -> [f32; 3] {
    [c.r, c.g, c.b]
}

/// Convert a color temperature in Kelvin to a white-balanced RGB multiplier.
///
/// Uses the Planckian approximation normalized near 6500 K so applying it to a
/// theme-derived albedo shifts warmth/coolness without changing overall
/// luminance or injecting a hardcoded paint color.
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
    let t = kelvin.clamp(1500.0, 12000.0) / 100.0;
    let r = if t <= 66.0 {
        1.0
    } else {
        0.3900816 * (t - 60.0).ln() - 0.6318415
    };
    let g = if t <= 66.0 {
        0.3900816 * t.ln() - 0.6318415
    } else {
        0.5432068 * (t - 10.0).ln() - 1.196254
    };
    let b = if t >= 66.0 {
        1.0
    } else if t <= 19.0 {
        0.0
    } else {
        0.5432068 * (t - 10.0).ln() - 1.196254
    };
    // Normalize against the 6500 K reference so D65 light is neutral.
    let ref_t = 65.0_f32;
    let ref_g = 0.3900816 * ref_t.ln() - 0.6318415;
    let ref_b = 0.5432068 * (ref_t - 10.0).ln() - 1.196254;
    [
        r.clamp(0.5, 1.35),
        (g / ref_g).clamp(0.65, 1.30),
        (b / ref_b).clamp(0.45, 1.40),
    ]
}

/// One directional light source in the shared lighting model.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSource {
    /// Direction *toward* the light, normalized.
    pub direction: [f32; 3],
    /// Radiant intensity multiplier.
    pub intensity: f32,
    /// Color temperature in Kelvin.
    pub temperature_k: f32,
}

impl LightSource {
    /// Construct a normalized light source.
    pub fn new(direction: [f32; 3], intensity: f32, temperature_k: f32) -> Self {
        Self {
            direction: norm3(direction),
            intensity,
            temperature_k,
        }
    }

    /// Spectral RGB multiplier for this light's temperature.
    pub fn tint(&self) -> [f32; 3] {
        kelvin_to_rgb(self.temperature_k)
    }
}

/// Shared three-point physical lighting rig for all materials.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightRig {
    /// Dominant upper-left key light that defines surface relief.
    pub key: LightSource,
    /// Cool opposite-side fill that keeps shadow faces legible.
    pub fill: LightSource,
    /// Grazing lower-right rim light that reveals bevels and Fresnel edges.
    pub rim: LightSource,
    /// Hemisphere ambient fill.
    pub ambient: f32,
    /// Studio environment reflection strength (IBL analogue).
    pub environment_intensity: f32,
    /// Warmth of the studio horizon band in Kelvin.
    pub horizon_temperature_k: f32,
}

impl Default for LightRig {
    fn default() -> Self {
        Self {
            key: LightSource::new([-0.58, -0.66, 0.48], 1.65, 5400.0),
            fill: LightSource::new([0.78, 0.22, 0.58], 0.20, 8400.0),
            rim: LightSource::new([0.28, 0.84, 0.46], 0.42, 4200.0),
            ambient: 0.14,
            environment_intensity: 0.55,
            horizon_temperature_k: 6200.0,
        }
    }
}

impl LightRig {
    /// Derive a rig from a theme's semantic palette (brighter themes get a
    /// slightly softer key and stronger ambient so relief stays balanced).
    pub fn for_palette(colors: &SemanticColors) -> Self {
        let lum = (colors.surface.r + colors.surface.g + colors.surface.b) / 3.0;
        let mut rig = Self::default();
        rig.key.intensity = 1.60 + (0.5 - lum).clamp(-0.2, 0.2) * 0.30;
        rig.ambient = 0.14 + (lum - 0.2).clamp(0.0, 0.5) * 0.10;
        rig
    }

    /// Sum of key, fill, and rim spectral irradiances along `normal`.
    pub fn irradiance(&self, normal: [f32; 3]) -> [f32; 3] {
        let mut out = [self.ambient; 3];
        for light in [self.key, self.fill, self.rim] {
            let ndl = clamp01(dot3(normal, light.direction));
            let tint = light.tint();
            for ch in 0..3 {
                out[ch] += light.intensity * ndl * tint[ch];
            }
        }
        out
    }

    /// Half-vector GGX specular response for a given roughness.
    pub fn specular(&self, normal: [f32; 3], view: [f32; 3], roughness: f32) -> f32 {
        let mut sum = 0.0;
        for light in [self.key, self.fill, self.rim] {
            let half = norm3([
                light.direction[0] + view[0],
                light.direction[1] + view[1],
                light.direction[2] + view[2],
            ]);
            let ndh = clamp01(dot3(normal, half));
            let ndl = clamp01(dot3(normal, light.direction));
            sum += ggx(ndh, roughness) * ndl * light.intensity;
        }
        sum
    }
}

/// Schlick Fresnel approximation.
pub fn schlick_fresnel(cos_theta: f32, f0: f32) -> f32 {
    let c = clamp01(cos_theta);
    let f0 = clamp01(f0);
    f0 + (1.0 - f0) * (1.0 - c).powi(5)
}

/// Normal-incidence reflectance derived from index of refraction.
pub fn f0_from_ior(ior: f32) -> f32 {
    if ior <= 1.0 {
        return 0.04;
    }
    let r = (ior - 1.0) / (ior + 1.0);
    clamp01(r * r)
}

/// Trowbridge-Reitz (GGX) normalized microfacet distribution.
pub fn ggx(n_dot_h: f32, roughness: f32) -> f32 {
    let alpha = (roughness.clamp(0.02, 1.0)).powi(2);
    let a2 = alpha * alpha;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * d * d).max(1e-5)
}

/// Beer-Lambert spectral transmittance through `depth` of medium with `sigma`.
pub fn beer_lambert(sigma: [f32; 3], depth: f32) -> [f32; 3] {
    let d = depth.max(0.0);
    [
        (-sigma[0] * d).exp(),
        (-sigma[1] * d).exp(),
        (-sigma[2] * d).exp(),
    ]
}

/// Oren-Nayar diffuse reflectance for rough surfaces (reduces to Lambert at 0).
pub fn oren_nayar(n_dot_l: f32, n_dot_v: f32, roughness: f32) -> f32 {
    let ndl = clamp01(n_dot_l);
    let ndv = clamp01(n_dot_v);
    let r2 = roughness.clamp(0.0, 1.0).powi(2);
    let a = 1.0 - 0.5 * r2 / (r2 + 0.33);
    let b = 0.45 * r2 / (r2 + 0.09);
    let sin_t = (1.0 - ndl * ndl).max(0.0).sqrt() * (1.0 - ndv * ndv).max(0.0).sqrt();
    ndl * (a + b * sin_t)
}

/// Deterministic 2D integer hash returning `[0, 1)`; no PRNG or global state.
pub fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    h = h.wrapping_add(0x27d4_eb2d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    (h as f32) / (u32::MAX as f32)
}

/// Smooth bilinear value noise in `[0, 1]`.
pub fn value_noise(x: f32, y: f32) -> f32 {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let xf = x - xi as f32;
    let yf = y - yi as f32;
    let sx = xf * xf * (3.0 - 2.0 * xf);
    let sy = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi);
    let b = hash2(xi + 1, yi);
    let c = hash2(xi, yi + 1);
    let d = hash2(xi + 1, yi + 1);
    (a + (b - a) * sx) * (1.0 - sy) + (c + (d - c) * sx) * sy
}

/// Deterministic cellular (Voronoi) lookup: distance to nearest feature point
/// and the stable cell identifier. Used for hammered glass, pebble grain, and
/// lead-came panes.
pub fn voronoi(x: f32, y: f32) -> (f32, u32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut best = f32::INFINITY;
    let mut id = 0u32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cy = yi + dy;
            let px = cx as f32 + 0.15 + 0.7 * hash2(cx, cy);
            let py = cy as f32 + 0.15 + 0.7 * hash2(cx + 17, cy - 31);
            let d = (x - px) * (x - px) + (y - py) * (y - py);
            if d < best {
                best = d;
                id = ((cx as u32).wrapping_mul(73856093)) ^ ((cy as u32).wrapping_mul(19349663));
            }
        }
    }
    (best.sqrt(), id)
}

/// Per-surface geometric sample supplied to every pipeline stage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceSample {
    /// Local horizontal coordinate in `[0, 1]`.
    pub u: f32,
    /// Local vertical coordinate in `[0, 1]`.
    pub v: f32,
    /// Height field value (normalized relief amplitude).
    pub height: f32,
    /// Surface normal derived from analytic height-field gradients.
    pub normal: [f32; 3],
    /// Optical path depth through the medium in `[0, 1]`.
    pub depth: f32,
    /// Stable cell/facet identifier for micro-structure and spectral variation.
    pub material_id: u32,
    /// Signed ripple height displacement from pointer interaction.
    pub ripple: f32,
    /// Bevel plateau factor: `0` at the outer contour, `1` on the flat face.
    pub bevel: f32,
    /// Direction toward the viewer, normalized.
    pub view: [f32; 3],
    /// Caller-supplied animation clock in seconds (default `0.0`). Stages
    /// never read a wall clock; callers thread their render time through
    /// this field, so identical `(sample, time)` pairs always produce
    /// identical radiance and `time == 0.0` reproduces the legacy frame.
    pub time: f32,
}

impl SurfaceSample {
    /// Build a sample whose normal is the analytic central-difference gradient
    /// of `height_fn(u, v) -> f32`, scaled by `normal_strength`.
    pub fn from_height_fn<F: Fn(f32, f32) -> (f32, f32, u32, f32)>(
        u: f32,
        v: f32,
        normal_strength: f32,
        height_fn: F,
    ) -> Self {
        let e = 0.0035;
        let (h, depth, id, ripple) = height_fn(u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        let (hl, _, _, _) = height_fn((u - e).clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        let (hr, _, _, _) = height_fn((u + e).clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        let (hu, _, _, _) = height_fn(u.clamp(0.0, 1.0), (v - e).clamp(0.0, 1.0));
        let (hd, _, _, _) = height_fn(u.clamp(0.0, 1.0), (v + e).clamp(0.0, 1.0));
        let dx = (hr - hl) / (2.0 * e) * normal_strength;
        let dy = (hd - hu) / (2.0 * e) * normal_strength;
        Self {
            u: u.clamp(0.0, 1.0),
            v: v.clamp(0.0, 1.0),
            height: h,
            normal: norm3([-dx, -dy, 1.0]),
            depth,
            material_id: id,
            ripple,
            bevel: clamp01(h / 0.25),
            view: [0.0, 0.0, 1.0],
            time: 0.0,
        }
    }

    /// Set the caller-supplied animation clock (seconds). Stages stay pure:
    /// the same sample with the same `time` always yields the same radiance.
    #[must_use]
    pub fn with_time(mut self, time: f32) -> Self {
        self.time = if time.is_finite() { time.max(0.0) } else { 0.0 };
        self
    }
}

/// The ten ordered composable shading stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    BaseAlbedo,
    HeightField,
    Diffuse,
    Specular,
    FresnelRim,
    Absorption,
    Subsurface,
    MicroTexture,
    Dispersion,
    Emissive,
}

/// All ten stages in canonical order.
pub const ALL_STAGES: [Stage; 10] = [
    Stage::BaseAlbedo,
    Stage::HeightField,
    Stage::Diffuse,
    Stage::Specular,
    Stage::FresnelRim,
    Stage::Absorption,
    Stage::Subsurface,
    Stage::MicroTexture,
    Stage::Dispersion,
    Stage::Emissive,
];

impl Stage {
    /// Pure evaluation of this stage's `[f32; 4]` radiance contribution.
    ///
    /// The compositor interprets `BaseAlbedo` as the substrate, `HeightField`,
    /// `Diffuse`, `Absorption`, and `MicroTexture` as multiplicative modulators,
    /// and the remaining stages as additive radiance. Every returned color is
    /// derived from `colors` (semantic palette) and finalized with
    /// [`crate::theme::with_alpha`].
    pub fn evaluate(
        &self,
        s: &SurfaceSample,
        rig: &LightRig,
        spec: &MaterialSpec,
        colors: &SemanticColors,
    ) -> [f32; 4] {
        let n = s.normal;
        let v = s.view;
        let ndv = clamp01(dot3(n, v));
        let f0 = f0_from_ior(spec.refraction.max(1.0));
        let roughness = effective_roughness(spec);
        let base = stage_albedo(spec, colors, s);
        let alpha = base[3];

        match self {
            Stage::BaseAlbedo => crate::theme::with_alpha(base, alpha),
            Stage::HeightField => {
                // Analytic bevel + height gives contact occlusion and relief.
                let ao = 0.30 + 0.70 * s.bevel.clamp(0.0, 1.0);
                let relief = (0.62 + 0.72 * s.height).clamp(0.35, 1.35);
                // Crevice AO: lower height relative to the plateau darkens pits.
                let crevice = (0.72 + 0.48 * s.height.clamp(0.0, 1.0)).clamp(0.55, 1.20);
                let v = (ao * relief * crevice).clamp(0.22, 1.30);
                crate::theme::with_alpha([v, v, v, 1.0], 1.0)
            }
            Stage::Diffuse => {
                let mut irr = [0.0; 3];
                let lights = [rig.key, rig.fill, rig.rim];
                for light in lights {
                    let ndl = clamp01(dot3(n, light.direction));
                    let d = oren_nayar(ndl, ndv, roughness);
                    let tint = light.tint();
                    for ch in 0..3 {
                        irr[ch] += light.intensity * d * tint[ch];
                    }
                }
                let amb = rig.ambient * (0.6 + 0.4 * s.bevel);
                // Key-dominant directional falloff gives visible relief.
                let key_ndl = clamp01(dot3(n, rig.key.direction));
                let dir_gain = 0.42 + 0.78 * key_ndl.powf(1.35);
                let diffuse = [
                    clamp01(irr[0] * 0.58 * dir_gain + amb),
                    clamp01(irr[1] * 0.58 * dir_gain + amb),
                    clamp01(irr[2] * 0.58 * dir_gain + amb),
                ];
                crate::theme::with_alpha([diffuse[0], diffuse[1], diffuse[2], 1.0], 1.0)
            }
            Stage::Specular => {
                let spec_mask = (0.12 + 0.88 * spec.specular.clamp(0.0, 1.0))
                    * (1.0 - spec.matte_finish.clamp(0.0, 1.0) * 0.85);
                let ggx_term = rig.specular(n, v, roughness);
                let fres = schlick_fresnel(ndv, f0.max(0.04));
                let energy = (ggx_term * (0.25 + 0.95 * fres) * spec_mask * 0.55).min(2.6);
                // Specular highlight is tinted by the theme's text color, warm
                // key temperature, and the surface's own albedo for metals.
                let metal = metalness(spec);
                let tint = lerp3(
                    color3(&colors.text),
                    [base[0], base[1], base[2]],
                    metal * 0.6,
                );
                let kt = rig.key.tint();
                crate::theme::with_alpha(
                    [
                        tint[0] * kt[0] * energy,
                        tint[1] * kt[1] * energy,
                        tint[2] * kt[2] * energy,
                        1.0,
                    ],
                    1.0,
                )
            }
            Stage::FresnelRim => {
                let grazing = (1.0 - ndv).clamp(0.0, 1.0);
                let rim = schlick_fresnel(ndv, f0.max(0.05)) * grazing.powf(0.35);
                let edge = (1.0 - s.bevel).clamp(0.0, 1.0);
                let strength = rim
                    * (0.35 + 1.15 * edge)
                    * (0.25 + 0.75 * spec.specular.clamp(0.0, 1.0))
                    * 0.85;
                let rim_color = lerp3(
                    lerp3([base[0], base[1], base[2]], color3(&colors.accent), 0.22),
                    color3(&colors.text),
                    0.55,
                );
                let rt = rig.rim.tint();
                crate::theme::with_alpha(
                    [
                        rim_color[0] * rt[0] * strength * 1.25,
                        rim_color[1] * rt[1] * strength * 1.25,
                        rim_color[2] * rt[2] * strength * 1.25,
                        1.0,
                    ],
                    1.0,
                )
            }
            Stage::Absorption => {
                // Beer-Lambert transmittance along the optical path; chroma of
                // the absorption coefficient comes from the theme's primary.
                // The optical path is the local depth scaled by the spec's
                // optical-depth scale (`thickness / 2.2`, so the SolidResin
                // preset of 2.2 reproduces the legacy depth exactly).
                let sigma = absorption_sigma(spec, colors);
                let depth = absorption_optical_depth(s.depth, spec);
                let trans = beer_lambert(sigma, depth);
                let mut out = [trans[0], trans[1], trans[2], 1.0];
                if spec.caustics || spec.caustic_depth > 0.0 {
                    // Focusing of refracted light where the height-field
                    // curvature is concave; adds caustic radiance, not a stripe.
                    let caustic = caustic_focus(s, spec) * spec.caustic_depth.max(0.12);
                    let accent = color3(&colors.accent);
                    let text = color3(&colors.text);
                    let caustic_color = lerp3(accent, text, 0.6);
                    for ch in 0..3 {
                        out[ch] = (out[ch] + caustic_color[ch] * caustic * 0.75).min(1.6);
                    }
                }
                crate::theme::with_alpha([out[0], out[1], out[2], 1.0], 1.0)
            }
            Stage::Subsurface => {
                let amount = subsurface_amount(spec);
                if amount <= 0.001 {
                    return crate::theme::with_alpha([0.0, 0.0, 0.0, 1.0], 1.0);
                }
                let wrap = 0.55;
                let wrap_key = clamp01((dot3(n, rig.key.direction) + wrap) / (1.0 + wrap));
                let back = clamp01(-dot3(n, rig.key.direction) * 0.5 + 0.5);
                let mut scatter = amount * (0.35 * wrap_key + 0.65 * back) * (0.35 + 0.65 * s.depth);
                // Trapped inclusions scatter extra warm light in cast resin:
                // gated cells (same mask as height field / micro-texture)
                // glow slightly brighter, and the boost scales with the
                // spec's inclusion density. Density 0.0 never gates.
                if matches!(spec.kind, MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidResin))
                    && inclusion_mask(s.u, s.v, spec.inclusion_density)
                {
                    scatter *= 1.0 + 0.25 * spec.inclusion_density.clamp(0.0, 1.0);
                }
                let warm = color3(&colors.warning);
                let sss_color = lerp3([base[0], base[1], base[2]], warm, 0.22);
                crate::theme::with_alpha(
                    [
                        sss_color[0] * scatter,
                        sss_color[1] * scatter,
                        sss_color[2] * scatter,
                        1.0,
                    ],
                    1.0,
                )
            }
            Stage::MicroTexture => {
                let t = micro_texture_factor(s, spec);
                crate::theme::with_alpha([t[0], t[1], t[2], 1.0], 1.0)
            }
            Stage::Dispersion => {
                let amount = dispersion_amount(spec);
                if amount <= 0.001 {
                    return crate::theme::with_alpha([0.0, 0.0, 0.0, 1.0], 1.0);
                }
                // Split the specular half-vector calculation into three slightly
                // refracted rays so red/green/blue peak on different facets.
                let mut out = [0.0; 3];
                let half = norm3([
                    rig.key.direction[0] + v[0],
                    rig.key.direction[1] + v[1],
                    rig.key.direction[2] + v[2],
                ]);
                let shifts = [-amount, 0.0, amount];
                for ch in 0..3 {
                    let shift = shifts[ch];
                    let shifted_n = norm3([
                        n[0] + shift * (0.6 + 0.4 * (s.material_id as f32 % 3.0)),
                        n[1] - shift * 0.7,
                        n[2],
                    ]);
                    let ndh = clamp01(dot3(shifted_n, half));
                    let ndl = clamp01(dot3(shifted_n, rig.key.direction));
                    let lobe = ggx(ndh, (roughness + 0.06).clamp(0.05, 0.8)) * ndl;
                    // Per-channel spectral tint comes from the semantic roles.
                    let spectral = match ch {
                        0 => color3(&colors.error),
                        1 => color3(&colors.success),
                        _ => color3(&colors.accent),
                    };
                    out[ch] = spectral[ch] * lobe * amount * 1.4;
                }
                crate::theme::with_alpha([out[0], out[1], out[2], 1.0], 1.0)
            }
            Stage::Emissive => {
                let mut glow = 0.0;
                if spec.caustics {
                    glow += caustic_focus(s, spec) * 0.22;
                }
                if spec.self_healing {
                    let cell = voronoi(s.u * 11.0, s.v * 8.0);
                    let sparkle = (1.0 - clamp01(cell.0 * 3.6)).powi(3)
                        * hash2(s.material_id as i32, (cell.1 & 0xff) as i32);
                    glow += sparkle * 0.42;
                }
                if spec.iridescence > 0.0 {
                    glow += (1.0 - ndv).powi(3) * spec.iridescence * 0.12;
                }
                if glow <= 0.0 {
                    return crate::theme::with_alpha([0.0, 0.0, 0.0, 1.0], 1.0);
                }
                let accent = color3(&colors.accent);
                let text = color3(&colors.text);
                let e = lerp3(lerp3([base[0], base[1], base[2]], accent, 0.25), text, 0.55);
                crate::theme::with_alpha([e[0] * glow, e[1] * glow, e[2] * glow, 1.0], 1.0)
            }
        }
    }
}

/// Effective roughness from the spec's physical fields.
pub fn effective_roughness(spec: &MaterialSpec) -> f32 {
    if spec.matte_finish > 0.0 {
        (spec.matte_finish * 0.88).clamp(0.05, 0.98)
    } else if spec.is_liquid() {
        // Viscosity damps micro-roughness; mercury and glass are mirror-like.
        let visc = spec.viscosity_mpas.unwrap_or(1000.0);
        (0.28 - (visc / 10_000.0).clamp(0.0, 0.24)).clamp(0.04, 0.28)
    } else {
        spec.roughness.clamp(0.04, 0.98)
    }
}

/// Metallic factor (`0` dielectric, `1` conductor) for the PBR core.
pub fn metalness(spec: &MaterialSpec) -> f32 {
    match spec.kind {
        MaterialKind::Liquid(cvkg_materials::LiquidMaterial::LiquidMetal) => 1.0,
        MaterialKind::Solid(cvkg_materials::SolidMaterial::MachinedMetal)
        | MaterialKind::Solid(cvkg_materials::SolidMaterial::PrismaticMetal) => 0.9,
        _ => 0.0,
    }
}

fn subsurface_amount(spec: &MaterialSpec) -> f32 {
    let base = spec.sss.max(spec.translucency * 0.55);
    if base > 0.0 {
        base
    } else if matches!(
        spec.kind,
        MaterialKind::Liquid(cvkg_materials::LiquidMaterial::LiquidCeramic)
            | MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidPorcelain)
    ) {
        0.22
    } else {
        0.0
    }
}

fn dispersion_amount(spec: &MaterialSpec) -> f32 {
    let facet = (spec.facet_depth_mm * 0.03).max(0.0);
    let irid = spec.iridescence * 0.14;
    let stained = if matches!(
        spec.kind,
        MaterialKind::Solid(cvkg_materials::SolidMaterial::StainedGlass)
    ) {
        0.08
    } else {
        0.0
    };
    (facet + irid + stained).clamp(0.0, 0.22)
}

fn absorption_optical_depth(local_depth: f32, spec: &MaterialSpec) -> f32 {
    // Beer-Lambert path length: local `thickness_sample` in `[0, 1]`
    // scaled by the spec's optical-depth scale relative to the 2.2 preset
    // baseline. Specs without a thickness scale keep the legacy `* 1.6`.
    let scale = if spec.thickness > 0.0 {
        (spec.thickness / 2.2).clamp(0.05, 3.5)
    } else {
        1.0
    };
    local_depth.max(0.02) * 1.6 * scale
}

/// Absorption coefficients derived from the material's own substrate hue.
///
/// Colored glass and resin transmit wavelengths close to their own albedo and
/// attenuate complementary wavelengths, so sigma is proportional to
/// `(1 - albedo)` plus a small theme-derived term for palette coherence.
fn absorption_sigma(spec: &MaterialSpec, colors: &SemanticColors) -> [f32; 3] {
    let optical = spec.refraction > 1.0
        || spec.translucency > 0.0
        || matches!(spec.kind, MaterialKind::Liquid(_));
    if !optical {
        return [0.0, 0.0, 0.0];
    }
    let base = base_albedo(spec, colors);
    let primary = color3(&colors.primary);
    let density = if spec.is_liquid() { 0.72 } else { 0.95 };
    let mut sigma = [0.0; 3];
    for ch in 0..3 {
        let own_absorption = 1.0 - base[ch];
        let theme_bias = 1.0 - primary[ch];
        sigma[ch] = (0.06 + own_absorption * 0.34 + theme_bias * 0.10) * density;
    }
    sigma
}

/// Focusing term for refracted caustic bands, computed from local curvature.
///
/// The band phase drifts slowly with the caller-supplied [`SurfaceSample::time`]
/// (1.2 rad/s), reproducing the reference's subtle caustics/swirl drift
/// without any wall-clock read: `time == 0.0` is the legacy frame.
fn caustic_focus(s: &SurfaceSample, spec: &MaterialSpec) -> f32 {
    let drift = s.time * 1.2;
    let wave = (s.u * 9.0 + s.v * 4.5 + s.height * 16.0 + drift)
        .sin()
        * (s.v * 7.0 - s.u * 3.0 + s.ripple * 12.0 + drift * 0.7).cos();
    let band = wave.max(0.0).powi(3);
    let depth_weight = 0.35 + 0.65 * s.depth;
    let strength = if spec.caustic_depth > 0.0 {
        spec.caustic_depth * 2.2
    } else {
        0.55
    };
    band * depth_weight * strength.clamp(0.2, 1.0)
}

/// Hue in degrees for a given material, falling back to the semantic accent
/// for multi-spectrum materials.
pub fn material_hue(spec: &MaterialSpec, colors: &SemanticColors) -> f32 {
    if let Some(h) = spec.base_hue {
        return h + spec.hue_offset;
    }
    let a = color3(&colors.accent);
    let max = a[0].max(a[1]).max(a[2]);
    let min = a[0].min(a[1]).min(a[2]);
    let delta = max - min;
    if delta < 1e-4 {
        return 200.0 + spec.hue_offset;
    }
    let h = if max == a[0] {
        60.0 * (((a[1] - a[2]) / delta) % 6.0)
    } else if max == a[1] {
        60.0 * ((a[2] - a[0]) / delta + 2.0)
    } else {
        60.0 * ((a[0] - a[1]) / delta + 4.0)
    };
    (h + 360.0) % 360.0 + spec.hue_offset
}

/// Convert hue/saturation/value to RGB (alpha = 1); used only to rotate
/// theme-derived luminance into the material's physical hue.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 4] {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [(r + m).min(1.0), (g + m).min(1.0), (b + m).min(1.0), 1.0]
}

/// Theme-derived substrate albedo with the spec's brightness/contrast/tint.
pub fn base_albedo(spec: &MaterialSpec, colors: &SemanticColors) -> [f32; 4] {
    let text_lum = (colors.text.r + colors.text.g + colors.text.b) / 3.0;
    // Text luminance anchors energy so dark IDE themes still yield luminous
    // physical materials; surface luminance supplies a subtle palette tint.
    let base_lum = text_lum.max(0.55);
    let sat = if matches!(
        spec.kind,
        MaterialKind::Liquid(cvkg_materials::LiquidMaterial::LiquidMetal)
    ) || metalness(spec) > 0.5
    {
        0.10
    } else if spec.matte_finish > 0.5 {
        0.52
    } else if matches!(
        spec.kind,
        MaterialKind::Solid(cvkg_materials::SolidMaterial::StainedGlass)
            | MaterialKind::Solid(cvkg_materials::SolidMaterial::PrismaticMetal)
    ) {
        0.62
    } else {
        0.42
    };
    let hue = material_hue(spec, colors);
    let mut rgb = hsv_to_rgb(
        hue,
        sat,
        (base_lum * 0.92 * spec.brightness).clamp(0.12, 0.98),
    );
    let contrast = spec.contrast.clamp(0.2, 1.0) / 0.85;
    let mean = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    for ch in &mut rgb[..3] {
        *ch = (((*ch - mean) * contrast) + mean).clamp(0.02, 0.98);
    }
    if let Some(t) = spec.tint {
        for ch in 0..3 {
            rgb[ch] = rgb[ch] * 0.55 + t[ch].clamp(0.0, 1.0) * 0.45;
        }
    }
    // A light semantic-surface contribution keeps palettes coherent without
    // crushing dark-theme materials into the background.
    let surface = color3(&colors.surface);
    for ch in 0..3 {
        rgb[ch] = rgb[ch] * 0.94 + surface[ch] * 0.06;
    }
    rgb
}

/// Substrate albedo for one `SurfaceSample`, rotating hue per cell/facet on
/// multi-spectrum materials (stained glass panes, dichroic prismatic facets).
/// The spectral anchors come from the semantic palette, never hardcoded RGB.
fn stage_albedo(spec: &MaterialSpec, colors: &SemanticColors, s: &SurfaceSample) -> [f32; 4] {
    use cvkg_materials::SolidMaterial as S;
    let mut albedo = base_albedo(spec, colors);
    let multi = matches!(
        spec.kind,
        MaterialKind::Solid(S::StainedGlass) | MaterialKind::Solid(S::PrismaticMetal)
    );
    if !multi {
        return albedo;
    }
    // Six spectral anchors derived from semantic hue angles plus a subtle
    // spatial sweep so adjacent facets/panes differ in hue and value.
    let roles = [
        color3(&colors.accent),
        color3(&colors.primary),
        color3(&colors.success),
        color3(&colors.secondary),
        color3(&colors.warning),
        color3(&colors.text),
    ];
    let idx = (s.material_id as usize) % roles.len();
    let role = roles[idx];
    let spectral_hue = rgb_to_hue(role);
    let base_lum = (colors.text.r + colors.text.g + colors.text.b) / 3.0;
    let sat = if matches!(spec.kind, MaterialKind::Solid(S::StainedGlass)) {
        0.72
    } else {
        0.56
    };
    let pane_var = hash2(s.material_id as i32, 7);
    let val = (base_lum.max(0.55) * (0.42 + 0.56 * pane_var) * spec.brightness).clamp(0.12, 0.98);
    let pane = hsv_to_rgb(spectral_hue + spec.hue_offset, sat, val);
    // Blend semantic-palette spectral hue with the base tint so themes stay
    // authoritative while panes/facets read as distinct jeweled regions.
    for ch in 0..3 {
        albedo[ch] = pane[ch] * 0.72 + albedo[ch] * 0.28;
    }
    if matches!(spec.kind, MaterialKind::Solid(S::PrismaticMetal)) {
        // Dichroic thin-film interference: facet normal and grazing angle rotate
        // the reflected spectral peak across bevels, matching pbr3d's 3D film.
        let ndv = clamp01(dot3(s.normal, s.view));
        let phase = (1.0 - ndv) * 5.4
            + (s.normal[0] * 2.3 + s.normal[1] * 1.6) * 2.6
            + s.u * 0.5
            + s.v * 0.35;
        let film = [
            0.50 + 0.50 * phase.cos(),
            0.50 + 0.50 * (phase + 2.094).cos(),
            0.50 + 0.50 * (phase + 4.188).cos(),
        ];
        let lum = (albedo[0] + albedo[1] + albedo[2]) / 3.0;
        let mean_film = (film[0] + film[1] + film[2]) / 3.0;
        for ch in 0..3 {
            let spectral = clamp01(lum * (film[ch] / mean_film.max(0.2)) * 1.25);
            albedo[ch] = albedo[ch] * 0.40 + spectral * 0.60;
        }
    }
    albedo
}

/// Extract hue in degrees from an RGB triple.
fn rgb_to_hue(rgb: [f32; 3]) -> f32 {
    let max = rgb[0].max(rgb[1]).max(rgb[2]);
    let min = rgb[0].min(rgb[1]).min(rgb[2]);
    let delta = max - min;
    if delta < 1e-4 {
        return 210.0;
    }
    let h = if max == rgb[0] {
        60.0 * (((rgb[1] - rgb[2]) / delta) % 6.0)
    } else if max == rgb[1] {
        60.0 * ((rgb[2] - rgb[0]) / delta + 2.0)
    } else {
        60.0 * ((rgb[0] - rgb[1]) / delta + 4.0)
    };
    (h + 360.0) % 360.0
}

/// Shared hash gate for trapped micro-inclusions (air specks / dust).
///
/// Returns `true` when the sample's 140-cell hash exceeds the density-
/// dependent threshold; with `inclusion_density == 0.0` the threshold is
/// 1.0, so no cell ever passes and the surface stays perfectly clean.
/// All resin consumers (height field, micro-texture, subsurface) gate on
/// this one helper so they agree on which cells hold inclusions.
fn inclusion_mask(u: f32, v: f32, density: f32) -> bool {
    let threshold = (1.0 - density.clamp(0.0, 1.0) * 0.08).max(0.9);
    hash2((u * 140.0) as i32, (v * 140.0) as i32) > threshold
}

/// Per-material deterministic micro-texture multiplier.
fn micro_texture_factor(s: &SurfaceSample, spec: &MaterialSpec) -> [f32; 3] {
    match spec.kind {
        MaterialKind::Solid(cvkg_materials::SolidMaterial::Leather) => {
            let (d, _) = voronoi(s.u * 26.0, s.v * 18.0);
            let pebble = 0.72 + 0.46 * (1.0 - clamp01(d * 2.4));
            let seam = leather_stitch_channel(s.u, s.v);
            let v = (pebble * seam).clamp(0.45, 1.25);
            [v, v * 0.98, v * 0.95]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::MachinedMetal) => {
            let brush =
                (s.v * 150.0).sin() * 0.055 + (value_noise(s.u * 4.0, s.v * 120.0) - 0.5) * 0.12;
            let turning = ((s.u - 0.5).hypot(s.v - 0.5) * 90.0).sin() * 0.035;
            let v = (1.0 + brush + turning).clamp(0.72, 1.25);
            [v, v, v * 1.02]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::Clay)
        | MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidCeramic) => {
            let (d, _) = voronoi(s.u * 28.0, s.v * 22.0);
            let pore = clamp01((d - 0.28) * 3.0);
            let grain = value_noise(s.u * 64.0, s.v * 56.0) - 0.5;
            let v = (0.78 + 0.28 * pore + grain * 0.18 * spec.porosity.max(0.4)).clamp(0.55, 1.2);
            [v, v, v]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::StainedGlass) => {
            let gx = (s.u * 5.0).fract();
            let gy = (s.v * 3.0).fract();
            let edge_dist = gx.min(1.0 - gx).min(gy.min(1.0 - gy));
            let came = 0.32 + 0.68 * smoothstep(0.012, 0.055, edge_dist);
            let hammered = 0.90 + 0.18 * value_noise(s.u * 46.0, s.v * 34.0);
            let v = hammered * came;
            [v, v, v]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::PrismaticMetal) => {
            let v = 0.92 + 0.16 * value_noise(s.u * 30.0, s.v * 24.0);
            [v, v, v]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidPorcelain) => {
            let v = 0.96 + 0.08 * value_noise(s.u * 52.0, s.v * 40.0);
            [v, v, v]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidResin) => {
            // Cast resin micro-texture: a faint warm speckle from trapped
            // air specks/dust, gated by the shared inclusion mask. With
            // density 0.0 the mask never passes, so the factor is a
            // constant 0.97 and the surface stays clean.
            let speck = if inclusion_mask(s.u, s.v, spec.inclusion_density) {
                0.06 + 0.06 * hash2((s.u * 140.0) as i32, (s.v * 140.0) as i32)
            } else {
                0.0
            };
            let v = 0.97 + speck;
            [v, v * 0.99, v * 0.97]
        }
        MaterialKind::Solid(cvkg_materials::SolidMaterial::SolidGlass) => {
            let v = 0.95 + 0.07 * (s.u * 24.0 + s.v * 18.0).sin();
            [v, v, v * 1.02]
        }
        MaterialKind::Liquid(_) => {
            let grain = (value_noise(s.u * 36.0, s.v * 30.0) - 0.5) * 0.06;
            [1.0 + grain, 1.0 + grain, 1.0 + grain]
        }
    }
}

/// Recessed stitch channel inset from the leather border.
fn leather_stitch_channel(u: f32, v: f32) -> f32 {
    let inset = 0.055;
    let edge = (u - inset)
        .abs()
        .min((1.0 - inset - u).abs())
        .min((v - inset).abs())
        .min((1.0 - inset - v).abs());
    let groove = clamp01(edge / 0.016);
    let dash = ((u * 22.0).sin() * (v * 22.0).sin()).abs();
    if edge < 0.016 && dash > 0.35 {
        1.14
    } else {
        0.74 + 0.26 * groove
    }
}

/// An ordered, reusable composition of shading stages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialPipeline {
    stages: Vec<Stage>,
}

impl MaterialPipeline {
    /// Compose an explicit ordered list of stages (must be non-empty).
    pub fn compose(stages: Vec<Stage>) -> Self {
        assert!(
            !stages.is_empty(),
            "material pipeline needs at least one stage"
        );
        Self { stages }
    }

    /// The canonical ordered stage composition for `kind`.
    pub fn for_kind(kind: MaterialKind) -> Self {
        use cvkg_materials::{LiquidMaterial as L, SolidMaterial as S};
        let mut stages = vec![
            Stage::BaseAlbedo,
            Stage::HeightField,
            Stage::Diffuse,
            Stage::Specular,
        ];
        let optical = matches!(
            kind,
            MaterialKind::Liquid(_)
                | MaterialKind::Solid(S::SolidGlass)
                | MaterialKind::Solid(S::SolidPorcelain)
                | MaterialKind::Solid(S::StainedGlass)
                | MaterialKind::Solid(S::SolidResin)
        );
        let subsurface = matches!(
            kind,
            MaterialKind::Liquid(L::LiquidCeramic)
                | MaterialKind::Liquid(L::LiquidPorcelain)
                | MaterialKind::Liquid(L::LiquidResin)
                | MaterialKind::Solid(S::SolidPorcelain)
                | MaterialKind::Solid(S::StainedGlass)
                | MaterialKind::Solid(S::SolidResin)
        );
        if optical {
            stages.push(Stage::FresnelRim);
            stages.push(Stage::Absorption);
        }
        if subsurface {
            stages.push(Stage::Subsurface);
        }
        if !matches!(kind, MaterialKind::Liquid(_)) {
            stages.push(Stage::MicroTexture);
        }
        if matches!(
            kind,
            MaterialKind::Solid(S::StainedGlass) | MaterialKind::Solid(S::PrismaticMetal)
        ) {
            stages.push(Stage::Dispersion);
        }
        if matches!(kind, MaterialKind::Liquid(_)) {
            stages.push(Stage::Emissive);
        }
        Self { stages }
    }

    /// Ordered stages of this pipeline.
    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }

    /// Build the canonical 3D GPU [`cvkg_render_gpu::MaterialGraph`] for this
    /// composition, parameterized by `spec` and `colors`.
    ///
    /// This is the primary architecture: WGSL shaders generated from this graph
    /// run on CVKG's GPU 3D PBR/glass renderer.
    pub fn graph(
        &self,
        spec: &MaterialSpec,
        colors: &SemanticColors,
    ) -> cvkg_render_gpu::MaterialGraph {
        super::material_graph::build_graph(&self.stages, spec, colors)
    }

    /// Compile this material's GPU graph into a WGSL [`cvkg_render_gpu::CompiledMaterial`].
    pub fn compile(
        &self,
        spec: &MaterialSpec,
        colors: &SemanticColors,
    ) -> Result<cvkg_render_gpu::CompiledMaterial, cvkg_render_gpu::MaterialError> {
        super::material_graph::compile_graph(&self.stages, spec, colors)
    }

    /// Replace this pipeline's stage list, returning the modified composition.
    pub fn with_stages(mut self, stages: Vec<Stage>) -> Self {
        assert!(
            !stages.is_empty(),
            "material pipeline needs at least one stage"
        );
        self.stages = stages;
        self
    }

    /// Evaluate the complete ordered composition at one `SurfaceSample`.
    ///
    /// Multiplicative stages modulate accumulated radiance; additive stages
    /// contribute light. The final color is tone-mapped and passed through
    /// [`crate::theme::with_alpha`].
    pub fn evaluate(
        &self,
        s: &SurfaceSample,
        rig: &LightRig,
        spec: &MaterialSpec,
        colors: &SemanticColors,
    ) -> [f32; 4] {
        let mut acc = [0.0, 0.0, 0.0, 1.0];
        let mut initialized = false;
        for stage in &self.stages {
            let c = stage.evaluate(s, rig, spec, colors);
            match stage {
                Stage::BaseAlbedo => {
                    acc[0] = c[0];
                    acc[1] = c[1];
                    acc[2] = c[2];
                    acc[3] = c[3];
                    initialized = true;
                }
                Stage::HeightField | Stage::Diffuse | Stage::Absorption | Stage::MicroTexture => {
                    for ch in 0..3 {
                        acc[ch] *= c[ch];
                    }
                }
                Stage::Specular
                | Stage::FresnelRim
                | Stage::Subsurface
                | Stage::Dispersion
                | Stage::Emissive => {
                    for ch in 0..3 {
                        acc[ch] += c[ch];
                    }
                }
            }
        }
        if !initialized {
            let base = base_albedo(spec, colors);
            acc[0] = base[0];
            acc[1] = base[1];
            acc[2] = base[2];
            acc[3] = base[3];
        }
        let alpha = acc[3];
        crate::theme::with_alpha(
            [tone_map(acc[0]), tone_map(acc[1]), tone_map(acc[2]), alpha],
            alpha,
        )
    }
}

// ── Height fields ───────────────────────────────────────────────────────────

/// Signed distance to the rounded rectangle in normalized UV space; negative
/// inside. `r` is the corner radius as a fraction of the smaller dimension.
fn rounded_box_sdf(u: f32, v: f32, aspect: f32, r: f32) -> f32 {
    let hw = 0.5 * aspect;
    let hh = 0.5;
    let qx = (u - hw).abs() - (hw - r);
    let qy = (v - hh).abs() - (hh - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Concentric damped ripple displacement from pointer impulses.
fn ripple_height(u: f32, v: f32, state: Option<&LiquidRippleState>) -> f32 {
    let Some(state) = state else { return 0.0 };
    let mut h = 0.0;
    for r in &state.ripples {
        let t = (r.age / state.lifetime.max(0.01)).clamp(0.0, 1.0);
        let fade = (1.0 - t) * r.strength;
        let dist = ((u - r.x) * 1.4).hypot(v - r.y);
        let front = t * 0.45;
        // Concentric damped capillary waves with a visible leading crest.
        let wave = ((dist - front) * 46.0).sin() * (-((dist - front).abs() * 10.0)).exp();
        h += wave * fade * 0.34;
    }
    h
}

/// Deterministic height field for each material family.
///
/// Returns `(height, normalized_depth, material_id, ripple_displacement)`.
fn height_field(
    u: f32,
    v: f32,
    spec: &MaterialSpec,
    aspect: f32,
    corner_r: f32,
    bevel_w: f32,
    ripples: Option<&LiquidRippleState>,
) -> (f32, f32, u32, f32) {
    use cvkg_materials::{LiquidMaterial as L, SolidMaterial as S};
    let sdf = rounded_box_sdf(u, v, aspect, corner_r);
    let edge = (-sdf).max(0.0);
    // Smooth bevel ramp: 0 at outer contour, 1 on the interior plateau.
    let bevel = smoothstep(0.0, bevel_w, edge);
    // Dome curvature gives the body genuine convex 3D volume.
    let cx = (u - 0.5 * aspect) / (0.5 * aspect);
    let cy = (v - 0.5) / 0.5;
    let r2 = (cx * cx + cy * cy).clamp(0.0, 2.0);
    let dome = (1.0 - r2 * 0.42).max(0.0);
    let depth = (0.28 + 0.72 * dome) * (0.35 + 0.65 * bevel);
    let ripple = if spec.is_liquid() && spec.viscosity_enabled {
        ripple_height(u, v, ripples)
    } else {
        0.0
    };
    let mut h = 0.34 * bevel + 0.30 * dome;

    match spec.kind {
        MaterialKind::Liquid(L::LiquidGlass) => {
            h += 0.14 * (u * 8.5 + v * 3.0).sin() + 0.10 * (v * 10.5 - u * 4.0).cos() + ripple;
        }
        MaterialKind::Liquid(L::LiquidMetal) => {
            h += 0.16 * (v * 20.0 + (u * 5.0).sin()).sin()
                + 0.05 * value_noise(u * 14.0, v * 18.0)
                + ripple * 1.1;
        }
        MaterialKind::Liquid(L::LiquidCeramic) => {
            let shear = spec.shear_thinning.max(0.3);
            // Broad shear-thinning viscous undulation + strong pointer ripples.
            h += 0.20 * shear * (u * 5.5 + (v * 4.0).cos()).sin()
                + 0.10 * (v * 7.5 - u * 2.5).cos()
                + 0.055 * value_noise(u * 8.0, v * 6.0)
                + ripple * 1.0;
        }
        MaterialKind::Liquid(L::LiquidPorcelain) => {
            h += 0.13 * (u * 6.0 + v * 2.5).sin() + 0.09 * (v * 8.0 - u * 2.0).cos() + ripple * 0.9;
        }
        MaterialKind::Liquid(L::LiquidResin) => {
            let swirl = (u * 7.0 + (v * 5.0).sin() * 1.3).sin() * 0.16;
            h += swirl + 0.08 * value_noise(u * 12.0, v * 10.0) + ripple * 1.05;
        }
        MaterialKind::Solid(S::SolidResin) => {
            // Polished cast amber resin: a smooth convex dome with a soft
            // cast skin. Trapped micro-inclusions appear as faint bright
            // specks via the shared hash gate; their density comes from
            // the spec so a pure cast (0.0) stays perfectly clean.
            h += 0.12 * bevel + 0.06 * dome;
            if inclusion_mask(u, v, spec.inclusion_density) {
                h += 0.012;
            }
            h += 0.015 * (u * 9.0 + v * 5.0).sin() * bevel;
        }
        MaterialKind::Solid(S::SolidGlass) => {
            // 1.4 mm hard chamfer plus two internal refracting ridges.
            h += 0.18 * bevel;
            h += 0.035 * (u * 14.0 - v * 9.0).sin() * bevel;
            h += 0.03 * (u * 6.0 + v * 11.0).cos() * bevel;
        }
        MaterialKind::Solid(S::SolidCeramic) => {
            let (d, id) = voronoi(u * 20.0, v * 15.0);
            h += 0.055 * (1.0 - clamp01(d * 2.2)) + 0.025 * value_noise(u * 40.0, v * 32.0);
            return (h * bevel, depth, id, 0.0);
        }
        MaterialKind::Solid(S::SolidPorcelain) => {
            h += 0.10 * bevel + 0.05 * dome;
            h += 0.018 * (u * 8.0 + v * 4.0).sin() * bevel;
        }
        MaterialKind::Solid(S::StainedGlass) => {
            // Clean leaded pane lattice (5 x 3) with a crisp 1.4 mm came bevel.
            let cols = 5.0_f32;
            let rows = 3.0_f32;
            let gx = (u * cols).clamp(0.0, cols - 0.0001);
            let gy = (v * rows).clamp(0.0, rows - 0.0001);
            let col = gx.floor() as u32;
            let row = gy.floor() as u32;
            let fx = gx - col as f32;
            let fy = gy - row as f32;
            let edge_dist = fx.min(1.0 - fx).min(fy.min(1.0 - fy));
            let came = smoothstep(0.012, 0.065, edge_dist);
            // Fine hammered glass relief only inside the jewel panes.
            let hammer = (value_noise(u * 46.0, v * 34.0) - 0.5) * 0.055
                + (value_noise(u * 92.0, v * 68.0) - 0.5) * 0.022;
            let pane_bulge = (fx * (1.0 - fx) * fy * (1.0 - fy)).sqrt() * 0.14;
            h = 0.28 * bevel * (0.18 + 0.82 * came) + (pane_bulge + hammer) * came + 0.05 * dome;
            let id = row * cols as u32 + col;
            return (h, depth * (0.35 + 0.65 * came), id, 0.0);
        }
        MaterialKind::Solid(S::Leather) => {
            let (d, id) = voronoi(u * 26.0, v * 18.0);
            let pebble = 1.0 - clamp01(d * 2.2);
            let seam = leather_stitch_channel(u, v);
            h = 0.20 * bevel + 0.08 * pebble + 0.03 * seam + 0.04 * dome;
            return (h, depth, id, 0.0);
        }
        MaterialKind::Solid(S::MachinedMetal) => {
            let chamfer = spec.chamfer_depth_mm.max(0.5) * 0.06;
            h += chamfer * bevel;
            h += 0.024 * (v * 150.0).sin() * bevel;
            let rr = ((u - 0.5 * aspect).hypot(v - 0.5) * 90.0).sin();
            h += 0.018 * rr * bevel;
        }
        MaterialKind::Solid(S::Clay) => {
            let (d, id) = voronoi(u * 22.0, v * 17.0);
            let pit = 1.0 - clamp01((d - 0.16) * 3.5);
            let deboss = 0.05 * (u * 7.0 + v * 5.0).sin() * (v * 6.0).cos();
            h = 0.24 * bevel + 0.06 * dome - pit * 0.075 * spec.porosity + deboss;
            return (h, depth, id, 0.0);
        }
        MaterialKind::Solid(S::PrismaticMetal) => {
            // Triangular forged facet field: each triangle has a distinct plane
            // tilt so key/fill/rim produce real faceted 3D shading.
            let cols = 7.0;
            let rows = 5.0;
            let gx = u * cols;
            let gy = v * rows;
            let ix = gx.floor();
            let iy = gy.floor();
            let fx = gx - ix;
            let fy = gy - iy;
            let upper = fx + fy < 1.0;
            let cell_id = ((ix as u32).wrapping_mul(73856093))
                ^ ((iy as u32).wrapping_mul(19349663))
                ^ (upper as u32);
            let tilt = (hash2(ix as i32 + upper as i32, iy as i32) - 0.5) * 0.95;
            let tilt2 = (hash2(ix as i32 - 7, iy as i32 + upper as i32 * 3) - 0.5) * 0.95;
            let facet = if upper {
                tilt * fx + tilt2 * fy
            } else {
                tilt * (1.0 - fx) + tilt2 * (1.0 - fy)
            };
            let depth_scale = spec.facet_depth_mm.max(1.0) / 3.0;
            h = 0.36 * bevel + 0.08 * dome + facet * depth_scale * bevel;
            return (h, depth, cell_id, 0.0);
        }
    }
    (h * (0.25 + 0.75 * bevel), depth, 0, ripple)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp01((x - edge0) / (edge1 - edge0).max(1e-5));
    t * t * (3.0 - 2.0 * t)
}

/// Compute one `SurfaceSample` at local `(u, v)` using the analytic height field.
pub fn sample_at(
    u: f32,
    v: f32,
    spec: &MaterialSpec,
    rect: Rect,
    ripples: Option<&LiquidRippleState>,
    reduced_motion: bool,
) -> SurfaceSample {
    sample_at_timed(u, v, spec, rect, ripples, reduced_motion, 0.0)
}

/// Like [`sample_at`], but stamps the caller-supplied animation clock onto
/// the sample so time-drifting stages (caustics, swirl) evaluate at `time`
/// seconds while remaining pure functions of their inputs.
pub fn sample_at_timed(
    u: f32,
    v: f32,
    spec: &MaterialSpec,
    rect: Rect,
    ripples: Option<&LiquidRippleState>,
    reduced_motion: bool,
    time: f32,
) -> SurfaceSample {
    let aspect = (rect.width / rect.height.max(1.0)).clamp(0.3, 6.0);
    let compact = rect.height < 90.0;
    let corner_r = ((rect.width.min(rect.height) * (if compact { 0.16 } else { 0.14 }))
        / rect.height.max(1.0))
    .clamp(0.05, 0.28);
    let bevel_px = if compact { 7.0 } else { 16.0 };
    let bevel_w = (bevel_px / rect.height.max(1.0)).clamp(0.03, 0.22);
    let ripples = if reduced_motion { None } else { ripples };
    let strength = if spec.is_liquid() { 0.16 } else { 0.135 };
    SurfaceSample::from_height_fn(u, v, strength, |uu, vv| {
        height_field(uu, vv, spec, aspect, corner_r, bevel_w, ripples)
    })
    .with_time(time)
}

// ── Rasterizer ──────────────────────────────────────────────────────────────

/// Rasterize one material surface by evaluating the pipeline over a fine tile
/// grid clipped to the rounded-rect silhouette, then adding crisp specular,
/// caustic, came, and stitch detail passes whose colors come from the same
/// pipeline evaluation.
///
/// # Contract
/// - Draw calls are clamped to `rect` in screen coordinates.
/// - Every final color passes through [`crate::theme::with_alpha`].
/// - `reduced_motion` suppresses all ripple contribution.
pub fn rasterize(
    renderer: &mut dyn Renderer,
    rect: Rect,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
    ripples: Option<&LiquidRippleState>,
    reduced_motion: bool,
) {
    rasterize_timed(
        renderer,
        rect,
        spec,
        colors,
        rig,
        pipeline,
        ripples,
        reduced_motion,
        0.0,
    );
}

/// Like [`rasterize`], but threads the caller-supplied animation clock
/// through every sample so time-drifting stages evaluate at `time` seconds.
/// `reduced_motion` forces `time` to 0.0, freezing caustics and swirl drift.
pub fn rasterize_timed(
    renderer: &mut dyn Renderer,
    rect: Rect,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
    ripples: Option<&LiquidRippleState>,
    reduced_motion: bool,
    time: f32,
) {
    // Reduced motion freezes the animation clock at the legacy frame,
    // matching the ripple suppression below.
    let time = if reduced_motion { 0.0 } else { time };
    if rect.width <= 2.0 || rect.height <= 2.0 {
        return;
    }
    let compact = rect.height < 90.0;
    let radius = (rect.width.min(rect.height) * (if compact { 0.16 } else { 0.14 })).max(2.0);
    let aspect = (rect.width / rect.height.max(1.0)).clamp(0.3, 6.0);
    let corner_r = (radius / rect.height.max(1.0)).clamp(0.05, 0.28);
    let bevel_w = ((if compact { 7.0 } else { 16.0 }) / rect.height.max(1.0)).clamp(0.03, 0.22);
    let tile_px = if compact { 2.5 } else { 3.5 };
    let shadow = base_albedo(spec, colors);
    let dark_floor = crate::theme::with_alpha(
        [
            shadow[0] * 0.24 + colors.background.r * 0.76,
            shadow[1] * 0.24 + colors.background.g * 0.76,
            shadow[2] * 0.24 + colors.background.b * 0.76,
            1.0,
        ],
        1.0,
    );

    // Backing silhouette prevents any seam bleed along the rounded contour.
    renderer.fill_rounded_rect(rect, radius, dark_floor);

    // Smooth directional base ramp for GPU backends implementing gradient_multi.
    let s_tl = sample_at_timed(0.22, 0.20, spec, rect, ripples, reduced_motion, time);
    let s_br = sample_at_timed(0.78, 0.80, spec, rect, ripples, reduced_motion, time);
    let c_tl = pipeline.evaluate(&s_tl, rig, spec, colors);
    let c_br = pipeline.evaluate(&s_br, rig, spec, colors);
    let stops = [
        [c_tl[0], c_tl[1], c_tl[2], 0.0],
        [c_br[0], c_br[1], c_br[2], 1.0],
    ];
    renderer.draw_linear_gradient_multi(rect, &stops, 0.62);

    let cols = (rect.width / tile_px).ceil() as usize;
    let rows = (rect.height / tile_px).ceil() as usize;
    let tile_w = rect.width / cols as f32;
    let tile_h = rect.height / rows as f32;
    let ripple_state = if reduced_motion || !spec.is_liquid() || !spec.viscosity_enabled {
        None
    } else {
        ripples
    };
    let strength = if spec.is_liquid() { 0.16 } else { 0.135 };

    for row in 0..rows {
        let py = rect.y + (row as f32 + 0.5) * tile_h;
        let v = (py - rect.y) / rect.height;
        for col in 0..cols {
            let px = rect.x + (col as f32 + 0.5) * tile_w;
            let u = (px - rect.x) / rect.width;
            let sdf = rounded_box_sdf(u, v, aspect, corner_r);
            let edge = -sdf;
            if edge <= 0.0 {
                continue;
            }
            let (h, depth, id, ripple) =
                height_field(u, v, spec, aspect, corner_r, bevel_w, ripple_state);
            let e = 0.0035;
            let (hl, _, _, _) = height_field(
                (u - e).clamp(0.0, 1.0),
                v,
                spec,
                aspect,
                corner_r,
                bevel_w,
                ripple_state,
            );
            let (hr, _, _, _) = height_field(
                (u + e).clamp(0.0, 1.0),
                v,
                spec,
                aspect,
                corner_r,
                bevel_w,
                ripple_state,
            );
            let (hu, _, _, _) = height_field(
                u,
                (v - e).clamp(0.0, 1.0),
                spec,
                aspect,
                corner_r,
                bevel_w,
                ripple_state,
            );
            let (hd, _, _, _) = height_field(
                u,
                (v + e).clamp(0.0, 1.0),
                spec,
                aspect,
                corner_r,
                bevel_w,
                ripple_state,
            );
            let dx = (hr - hl) / (2.0 * e) * strength;
            let dy = (hd - hu) / (2.0 * e) * strength;
            let sample = SurfaceSample {
                u,
                v,
                height: h,
                normal: norm3([-dx, -dy, 1.0]),
                depth,
                material_id: id,
                ripple,
                bevel: smoothstep(0.0, bevel_w, edge),
                view: [0.0, 0.0, 1.0],
                time,
            };
            let c = pipeline.evaluate(&sample, rig, spec, colors);
            // Coverage-aware edge AA: smooth SDF ramp over ~1.6 px gives
            // intermediate coverage pixels along diagonal chamfers/corners.
            let cov = smoothstep(0.0, 1.6 / rect.height.max(1.0), edge);
            let final_c = crate::theme::with_alpha(c, c[3] * cov);
            let x0 = rect.x + col as f32 * tile_w;
            let y0 = rect.y + row as f32 * tile_h;
            renderer.fill_rect(Rect::new(x0, y0, tile_w + 0.35, tile_h + 0.35), final_c);
        }
    }

    // Graded bevel bands soften diagonal chamfer transitions between the
    // outer contour and the plateau using progressively lighter halos.
    let chamfer_edge = clamp01(16.0 / rect.height.max(1.0));
    let band_color = detail_color_timed(0.18, 0.16, 1.15, spec, colors, rig, pipeline, time);
    let inset_px = (radius * 0.55).max(2.0);
    for (offset, scale) in [(0.0, 0.28), (2.2, 0.20), (4.4, 0.12)] {
        let r = Rect::new(
            rect.x + inset_px + offset,
            rect.y + inset_px + offset,
            (rect.width - 2.0 * (inset_px + offset)).max(1.0),
            (rect.height - 2.0 * (inset_px + offset)).max(1.0),
        );
        let rad = (radius - inset_px - offset).max(1.0);
        let col =
            crate::theme::with_alpha(band_color, band_color[3] * scale * chamfer_edge.max(0.35));
        renderer.stroke_rounded_rect(r, rad, col, 1.6);
    }

    // Crisp detail pass: physical groove/bevel edges and micro-structure.
    // All colors are evaluated by the pipeline, never hardcoded.
    draw_detail_pass(renderer, rect, spec, colors, rig, pipeline, ripple_state, time);
}

/// Coverage approximation for diagonal strokes: a soft, wider lower-alpha
/// halo under a crisp core stroke produces intermediate coverage pixels
/// instead of a hard stair-stepped 1px line.
fn aa_line(
    renderer: &mut dyn Renderer,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    color: [f32; 4],
    core_width: f32,
    clip: Rect,
) {
    let cx1 = x1.clamp(clip.x, clip.x + clip.width);
    let cy1 = y1.clamp(clip.y, clip.y + clip.height);
    let cx2 = x2.clamp(clip.x, clip.x + clip.width);
    let cy2 = y2.clamp(clip.y, clip.y + clip.height);
    let halo = crate::theme::with_alpha(color, color[3] * 0.32);
    renderer.draw_line(cx1, cy1, cx2, cy2, halo, core_width + 1.8);
    renderer.draw_line(cx1, cy1, cx2, cy2, color, core_width);
}

fn detail_color(
    u: f32,
    v: f32,
    boost: f32,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
) -> [f32; 4] {
    detail_color_timed(u, v, boost, spec, colors, rig, pipeline, 0.0)
}

fn detail_color_timed(
    u: f32,
    v: f32,
    boost: f32,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
    time: f32,
) -> [f32; 4] {
    let s = sample_at_timed(u, v, spec, Rect::new(0.0, 0.0, 300.0, 220.0), None, true, time);
    let c = pipeline.evaluate(&s, rig, spec, colors);
    let alpha = (0.18 + 0.28 * boost.clamp(0.0, 1.0)).clamp(0.12, 0.52);
    crate::theme::with_alpha(
        [
            (c[0] * boost).min(1.0),
            (c[1] * boost).min(1.0),
            (c[2] * boost).min(1.0),
            1.0,
        ],
        alpha,
    )
}

fn draw_detail_pass(
    renderer: &mut dyn Renderer,
    rect: Rect,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
    ripples: Option<&LiquidRippleState>,
    time: f32,
) {
    use cvkg_materials::{LiquidMaterial as L, SolidMaterial as S};
    let clip = inset_rect(rect, 3.0);
    let compact = rect.height < 90.0;
    let bg = [
        colors.background.r,
        colors.background.g,
        colors.background.b,
        1.0,
    ];

    // Key-lit upper-left bevel edge and shadowed lower-right edge, AA-layered.
    let hi = detail_color_timed(0.14, 0.10, 1.45, spec, colors, rig, pipeline, time);
    let lo = crate::theme::with_alpha(bg, 0.52);
    aa_line(
        renderer,
        clip.x + 5.0,
        clip.y + 1.5,
        clip.x + clip.width - 6.0,
        clip.y + 1.5,
        hi,
        1.1,
        clip,
    );
    aa_line(
        renderer,
        clip.x + 5.0,
        clip.y + 1.5,
        clip.x + 1.5,
        clip.y + clip.height - 6.0,
        hi,
        0.9,
        clip,
    );
    aa_line(
        renderer,
        clip.x + 6.0,
        clip.y + clip.height - 1.5,
        clip.x + clip.width - 6.0,
        clip.y + clip.height - 1.5,
        lo,
        1.1,
        clip,
    );
    aa_line(
        renderer,
        clip.x + clip.width - 1.5,
        clip.y + 6.0,
        clip.x + clip.width - 1.5,
        clip.y + clip.height - 6.0,
        lo,
        1.1,
        clip,
    );

    match spec.kind {
        MaterialKind::Solid(S::StainedGlass) => {
            // Lead came grooves: bevelled dark channels with key-lit ridge edge.
            let came_dark = crate::theme::with_alpha(bg, 0.88);
            let came_hi = detail_color_timed(0.35, 0.30, 1.35, spec, colors, rig, pipeline, time);
            let cols = if compact { 4 } else { 5 };
            let rows = if compact { 2 } else { 3 };
            for i in 1..cols {
                let x = clip.x + clip.width * (i as f32 / cols as f32);
                aa_line(
                    renderer,
                    x,
                    clip.y,
                    x,
                    clip.y + clip.height,
                    came_dark,
                    1.6,
                    clip,
                );
                aa_line(
                    renderer,
                    x - 1.0,
                    clip.y,
                    x - 1.0,
                    clip.y + clip.height,
                    came_hi,
                    0.7,
                    clip,
                );
            }
            for j in 1..rows {
                let y = clip.y + clip.height * (j as f32 / rows as f32);
                aa_line(
                    renderer,
                    clip.x,
                    y,
                    clip.x + clip.width,
                    y,
                    came_dark,
                    1.6,
                    clip,
                );
                aa_line(
                    renderer,
                    clip.x,
                    y - 1.0,
                    clip.x + clip.width,
                    y - 1.0,
                    came_hi,
                    0.7,
                    clip,
                );
            }
        }
        MaterialKind::Solid(S::Leather) => {
            let r = inset_rect(clip, if compact { 4.0 } else { 9.0 });
            let stitch = detail_color_timed(0.3, 0.3, 1.45, spec, colors, rig, pipeline, time);
            let channel = crate::theme::with_alpha(bg, 0.35);
            renderer.stroke_rect(r, channel, 2.2);
            let step = if compact { 10.0 } else { 14.0 };
            let mut x = r.x;
            while x + 5.0 <= r.x + r.width {
                aa_line(renderer, x, r.y, x + 5.0, r.y, stitch, 1.0, clip);
                aa_line(
                    renderer,
                    x,
                    r.y + r.height,
                    x + 5.0,
                    r.y + r.height,
                    stitch,
                    1.0,
                    clip,
                );
                x += step;
            }
            let mut y = r.y + step * 0.5;
            while y + 5.0 <= r.y + r.height {
                aa_line(renderer, r.x, y, r.x, y + 5.0, stitch, 1.0, clip);
                aa_line(
                    renderer,
                    r.x + r.width,
                    y,
                    r.x + r.width,
                    y + 5.0,
                    stitch,
                    1.0,
                    clip,
                );
                y += step;
            }
        }
        MaterialKind::Liquid(L::LiquidMetal) | MaterialKind::Solid(S::MachinedMetal) => {
            let lines = if compact { 5 } else { 18 };
            for i in 1..lines {
                let t = i as f32 / lines as f32;
                let y = clip.y + clip.height * t;
                let col = detail_color_timed(
                    0.45,
                    t,
                    if i % 2 == 0 { 1.20 } else { 0.60 },
                    spec,
                    colors,
                    rig,
                    pipeline,
                    time,
                );
                aa_line(
                    renderer,
                    clip.x + 3.0,
                    y,
                    clip.x + clip.width - 3.0,
                    y,
                    col,
                    0.6,
                    clip,
                );
            }
        }
        _ => {}
    }

    // Pointer ripple crests: elliptical rings colored by the pipeline at the
    // impulse UV, clamped to the surface rect.
    if let Some(state) = ripples.filter(|_| spec.is_liquid() && spec.viscosity_enabled) {
        for r in &state.ripples {
            let t = (r.age / state.lifetime.max(0.01)).clamp(0.0, 1.0);
            let fade = (1.0 - t) * r.strength;
            let cx = clip.x + r.x * clip.width;
            let cy = clip.y + r.y * clip.height;
            for ring in 0..2 {
                let rad = (t * 0.36 + ring as f32 * 0.07 + 0.04) * clip.width.min(clip.height);
                let col = detail_color_timed(r.x, r.y, 1.65, spec, colors, rig, pipeline, time);
                let col = crate::theme::with_alpha(
                    col,
                    (col[3] * fade * (1.0 - ring as f32 * 0.25)).min(0.72),
                );
                if rad > 2.0 && col[3] > 0.02 {
                    let rr = Rect::new(cx - rad, cy - rad * 0.78, rad * 2.0, rad * 1.56);
                    // Soft wide halo under a crisp 1px crest smooths the
                    // stair-stepping of elliptical arcs.
                    renderer.stroke_ellipse(rr, crate::theme::with_alpha(col, col[3] * 0.30), 3.0);
                    renderer.stroke_ellipse(rr, col, 1.0);
                }
            }
        }
    }
}

fn inset_rect(r: Rect, d: f32) -> Rect {
    Rect::new(
        r.x + d,
        r.y + d,
        (r.width - 2.0 * d).max(1.0),
        (r.height - 2.0 * d).max(1.0),
    )
}

/// Physical control surface archetypes sharing the material pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialControlKind {
    /// Pressed/crowned push-button face.
    Button,
    /// Recessed slider trough.
    Slider,
    /// Raised toggle track.
    Toggle,
}

/// Render a tactile control surface using the same [`MaterialPipeline`],
/// [`LightRig`], and physical height field as the hero material surface.
///
/// The control archetype adds an inset height-field bevel: buttons crown upward
/// (convex), slider troughs recess inward (concave), and toggle tracks carry a
/// soft raised lip. This ensures controls read as tangible 3D objects carrying
/// the material rather than flat colored rectangles.
pub fn draw_material_control(
    renderer: &mut dyn Renderer,
    rect: Rect,
    spec: &MaterialSpec,
    colors: &SemanticColors,
    rig: &LightRig,
    pipeline: &MaterialPipeline,
    kind: MaterialControlKind,
    ripples: Option<&LiquidRippleState>,
    reduced_motion: bool,
) {
    let curve = match kind {
        MaterialControlKind::Button => 1.0,
        MaterialControlKind::Slider => -0.65,
        MaterialControlKind::Toggle => 0.45,
    };
    let r = (rect.height * 0.24).min(rect.width * 0.24);
    let radius = r.max(2.0);
    let aspect = (rect.width / rect.height.max(1.0)).clamp(0.3, 10.0);
    let corner_r = (radius / rect.height.max(1.0)).clamp(0.04, 0.45);
    let bevel_w = (6.0 / rect.height.max(1.0)).clamp(0.04, 0.30);
    let base = base_albedo(spec, colors);
    let floor = crate::theme::with_alpha(
        [
            base[0] * 0.18 + colors.background.r * 0.82,
            base[1] * 0.18 + colors.background.g * 0.82,
            base[2] * 0.18 + colors.background.b * 0.82,
            1.0,
        ],
        1.0,
    );
    renderer.fill_rounded_rect(rect, radius, floor);

    let tile = 2.5;
    let cols = (rect.width / tile).ceil() as usize;
    let rows = (rect.height / tile).ceil() as usize;
    let tw = rect.width / cols as f32;
    let th = rect.height / rows as f32;
    let strength = if spec.is_liquid() { 0.105 } else { 0.085 };
    let ripple_state = if reduced_motion || !spec.is_liquid() || !spec.viscosity_enabled {
        None
    } else {
        ripples
    };

    for row in 0..rows {
        let py = rect.y + (row as f32 + 0.5) * th;
        let v = (py - rect.y) / rect.height;
        for col in 0..cols {
            let px = rect.x + (col as f32 + 0.5) * tw;
            let u = (px - rect.x) / rect.width;
            let edge = -rounded_box_sdf(u, v, aspect, corner_r);
            if edge <= 0.0 {
                continue;
            }
            let bevel = smoothstep(0.0, bevel_w, edge);
            let cx = (u - 0.5) * 2.0;
            let cy = (v - 0.5) * 2.0;
            let bowl = (1.0 - (cx * cx + cy * cy).clamp(0.0, 2.0) * 0.5).max(0.0);
            let control_h = |uu: f32, vv: f32| -> f32 {
                let e = -rounded_box_sdf(uu, vv, aspect, corner_r);
                let b = smoothstep(0.0, bevel_w, e);
                let x = (uu - 0.5) * 2.0;
                let y = (vv - 0.5) * 2.0;
                let dome = (1.0 - (x * x + y * y).clamp(0.0, 2.0) * 0.5).max(0.0);
                let ripple =
                    ripple_height(uu, vv, ripple_state) * if spec.is_liquid() { 1.0 } else { 0.0 };
                0.30 * b + curve * 0.24 * dome + ripple * curve.max(0.0)
            };
            let e = 0.004;
            let dx = (control_h(u + e, v) - control_h(u - e, v)) / (2.0 * e) * strength;
            let dy = (control_h(u, v + e) - control_h(u, v - e)) / (2.0 * e) * strength;
            let (_, depth, id, ripple) =
                height_field(u, v, spec, aspect, corner_r, bevel_w, ripple_state);
            let sample = SurfaceSample {
                u,
                v,
                height: 0.30 * bevel + curve * 0.24 * bowl,
                normal: norm3([-dx, -dy, 1.0]),
                depth: depth * 0.75,
                material_id: id,
                ripple,
                bevel,
                view: [0.0, 0.0, 1.0],
                time: 0.0,
            };
            let c = pipeline.evaluate(&sample, rig, spec, colors);
            let cov = smoothstep(0.0, 1.6 / rect.height.max(1.0), edge);
            renderer.fill_rect(
                Rect::new(
                    rect.x + col as f32 * tw,
                    rect.y + row as f32 * th,
                    tw + 0.35,
                    th + 0.35,
                ),
                crate::theme::with_alpha(c, c[3] * cov),
            );
        }
    }

    // Key-lit upper lip and shadowed lower lip reinforce the inset bevel.
    let hi = detail_color(0.12, 0.10, 1.55, spec, colors, rig, pipeline);
    let lo = crate::theme::with_alpha(
        [
            colors.background.r,
            colors.background.g,
            colors.background.b,
            1.0,
        ],
        0.55,
    );
    aa_line(
        renderer,
        rect.x + 5.0,
        rect.y + 1.5,
        rect.x + rect.width - 5.0,
        rect.y + 1.5,
        hi,
        1.1,
        rect,
    );
    aa_line(
        renderer,
        rect.x + 5.0,
        rect.y + rect.height - 1.5,
        rect.x + rect.width - 5.0,
        rect.y + rect.height - 1.5,
        if curve < 0.0 { hi } else { lo },
        1.1,
        rect,
    );
}
