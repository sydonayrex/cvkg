//! Headless 3D software rasterizer with a Cook-Torrance metallic-roughness PBR core.
//!
//! Mirrors the shading model of `cvkg-render-gpu/src/shaders/material_pbr.wgsl`:
//! GGX microfacet distribution, Smith geometry, Schlick Fresnel with
//! `F0 = lerp(0.04, albedo, metallic)`, energy-conserving diffuse
//! `(1 - F) * (1 - metallic) * albedo / PI`, directional key + cool fill + rim
//! lights, and a studio environment/horizon IBL analogue. Final linear radiance
//! is tone-mapped with an ACES approximation before sRGB-ish encoding into RGBA8.
//!
//! All math is deterministic and NaN-safe: degenerate triangles, zero-area meshes,
//! and non-finite transforms are skipped rather than panicking.

use cvkg_core::{Camera3D, Material3D, Mesh};
use glam::{Mat4, Vec2, Vec3, Vec4};

const PI: f32 = std::f32::consts::PI;

/// Vertex after model/world transform and view-projection, ready for rasterization.
#[derive(Clone, Debug)]
pub(crate) struct Vertex3D {
    /// World-space position (for view vector and lighting).
    pub world_pos: Vec3,
    /// World-space shading normal.
    pub world_normal: Vec3,
    /// World-space tangent (x,y,z) + handedness (w), when available.
    pub tangent: Vec4,
    /// Interpolated UV (already scaled/offset by material).
    pub uv: Vec2,
    /// Clip-space position.
    pub clip: Vec4,
}

/// A triangle clipped against the near plane, with interpolated attributes.
pub(crate) struct Triangle {
    pub v: [Vertex3D; 3],
}

/// Interpolate two vertex records by `t` in [0, 1].
fn lerp_vertex(a: &Vertex3D, b: &Vertex3D, t: f32) -> Vertex3D {
    Vertex3D {
        world_pos: a.world_pos.lerp(b.world_pos, t),
        world_normal: a.world_normal.lerp(b.world_normal, t),
        tangent: a.tangent.lerp(b.tangent, t),
        uv: a.uv.lerp(b.uv, t),
        clip: a.clip.lerp(b.clip, t),
    }
}

fn is_finite_vec3(v: Vec3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

fn is_finite_vec4(v: Vec4) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite() && v.w.is_finite()
}

fn safe_normalize(v: Vec3, fallback: Vec3) -> Vec3 {
    if !is_finite_vec3(v) {
        return fallback;
    }
    let len_sq = v.length_squared();
    if len_sq > 1e-20 {
        v * (1.0 / len_sq.sqrt())
    } else {
        fallback
    }
}

/// Prepare all mesh vertices in world and clip space.
///
/// `model` is the composed model matrix (mesh transform * 3D transform stack).
/// Returns `None` if the transform or any used vertex contains non-finite values.
pub(crate) fn prepare_vertices(
    mesh: &Mesh,
    model: Mat4,
    view_proj: Mat4,
    material: &Material3D,
) -> Option<Vec<Vertex3D>> {
    if !model.to_cols_array().iter().all(|v| v.is_finite())
        || !view_proj.to_cols_array().iter().all(|v| v.is_finite())
    {
        return None;
    }
    let normal_matrix = model.inverse().transpose();
    let normal_finite = normal_matrix.to_cols_array().iter().all(|v| v.is_finite());
    let has_normals = mesh.normals.len() >= mesh.vertices.len();
    let has_uvs = mesh.tex_coords.len() >= mesh.vertices.len();
    let has_tangents = mesh.tangents.len() >= mesh.vertices.len();

    let mut out = Vec::with_capacity(mesh.vertices.len());
    for i in 0..mesh.vertices.len() {
        let local = Vec3::from(mesh.vertices[i]);
        if !is_finite_vec3(local) {
            return None;
        }
        let world = model.transform_point3(local);
        if !is_finite_vec3(world) {
            return None;
        }
        let clip = view_proj * world.extend(1.0);
        if !is_finite_vec4(clip) {
            return None;
        }
        let local_normal = if has_normals {
            Vec3::from(mesh.normals[i])
        } else {
            Vec3::Z
        };
        let world_normal = if normal_finite {
            safe_normalize(normal_matrix.transform_vector3(local_normal), Vec3::Y)
        } else {
            safe_normalize(local_normal, Vec3::Y)
        };
        let raw_uv = if has_uvs {
            Vec2::from(mesh.tex_coords[i])
        } else {
            Vec2::ZERO
        };
        let uv = Vec2::new(
            raw_uv.x * material.uv_scale[0] + material.uv_offset[0],
            raw_uv.y * material.uv_scale[1] + material.uv_offset[1],
        );
        let tangent = if has_tangents {
            let t = mesh.tangents[i];
            if is_finite_vec3(Vec3::from([t[0], t[1], t[2]])) {
                Vec4::new(t[0], t[1], t[2], t[3])
            } else {
                Vec4::new(1.0, 0.0, 0.0, 1.0)
            }
        } else {
            Vec4::new(1.0, 0.0, 0.0, 1.0)
        };
        out.push(Vertex3D {
            world_pos: world,
            world_normal,
            tangent,
            uv,
            clip,
        });
    }
    Some(out)
}

/// Clip a triangle in homogeneous clip space against `z >= -w` (DirectX-style
/// near plane for `glam::camera::lh::proj::directx`), preserving attributes.
/// Returns 0, 1, or 2 triangles.
pub(crate) fn clip_near(tri: &[Vertex3D; 3]) -> Vec<Triangle> {
    let dist = |v: &Vertex3D| v.clip.z + v.clip.w;
    let d = [dist(&tri[0]), dist(&tri[1]), dist(&tri[2])];
    let inside_count = d.iter().filter(|&&x| x >= 0.0).count();
    if inside_count == 3 {
        return vec![Triangle { v: tri.clone() }];
    }
    if inside_count == 0 {
        return Vec::new();
    }
    let mut polygon: Vec<Vertex3D> = Vec::with_capacity(4);
    for i in 0..3 {
        let a = &tri[i];
        let b = &tri[(i + 1) % 3];
        let da = d[i];
        let db = d[(i + 1) % 3];
        let a_in = da >= 0.0;
        let b_in = db >= 0.0;
        if a_in {
            polygon.push(a.clone());
        }
        if a_in != b_in {
            let denom = da - db;
            let t = if denom.abs() > 1e-12 {
                (da / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            polygon.push(lerp_vertex(a, b, t));
        }
    }
    if polygon.len() < 3 {
        return Vec::new();
    }
    let mut tris = Vec::with_capacity(2);
    for k in 1..polygon.len() - 1 {
        tris.push(Triangle {
            v: [
                polygon[0].clone(),
                polygon[k].clone(),
                polygon[k + 1].clone(),
            ],
        });
    }
    tris
}

/// Convert a clip-space vertex into pixel coordinates, NDC depth, and inverse-w.
pub(crate) struct ScreenVertex {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub inv_w: f32,
}

pub(crate) fn to_screen(v: &Vertex3D, width: u32, height: u32) -> Option<ScreenVertex> {
    let w = v.clip.w;
    if !w.is_finite() || w <= 1e-6 {
        return None;
    }
    let inv_w = 1.0 / w;
    let ndc_x = v.clip.x * inv_w;
    let ndc_y = v.clip.y * inv_w;
    let z = v.clip.z * inv_w;
    if !ndc_x.is_finite() || !ndc_y.is_finite() || !z.is_finite() {
        return None;
    }
    Some(ScreenVertex {
        x: (ndc_x * 0.5 + 0.5) * width as f32,
        y: (0.5 - ndc_y * 0.5) * height as f32,
        z,
        inv_w,
    })
}

/// Sign of 2D edge function. Returns 0 for degenerate edges.
pub(crate) fn edge(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

// ── Physically grounded PBR shading ──────────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub(crate) struct PbrSurface {
    pub albedo: Vec3,
    pub metallic: f32,
    pub roughness: f32,
    pub emissive: Vec3,
    pub opacity: f32,
    /// Thin-film interference strength for dichroic prismatic surfaces.
    pub iridescence: f32,
    /// Optional texture-name driven analytic normal strength / MR modulation.
    pub normal_map_strength: f32,
    pub mr_map_variation: f32,
    /// Procedural phase seeded from texture names; 0 = no map.
    pub map_phase: f32,
}

impl PbrSurface {
    pub(crate) fn from_material(material: &Material3D) -> Self {
        let a = material.base_color;
        let normal_map_strength = material
            .normal_map_texture
            .as_deref()
            .map(|name| 0.22 + 0.30 * hash_unit(name))
            .unwrap_or(0.0);
        let (mr_map_variation, mr_phase) = match material.metallic_roughness_texture.as_deref() {
            Some(name) => (0.18 + 0.22 * hash_unit(name), hash_unit(name) * PI * 2.0),
            None => (0.0, 0.0),
        };
        let map_phase = material
            .normal_map_texture
            .as_deref()
            .map(|name| hash_unit(name) * PI * 2.0)
            .unwrap_or(mr_phase);
        Self {
            albedo: Vec3::new(a[0], a[1], a[2]).clamp(Vec3::ZERO, Vec3::ONE),
            metallic: material.metallic.clamp(0.0, 1.0),
            roughness: material.roughness.clamp(0.045, 1.0),
            emissive: Vec3::from(material.emissive).max(Vec3::ZERO),
            opacity: material.opacity.clamp(0.0, 1.0),
            iridescence: material.iridescence.clamp(0.0, 1.0),
            normal_map_strength,
            mr_map_variation,
            map_phase,
        }
    }
}

/// Deterministic [0, 1) hash of a texture name (FNV-1a).
fn hash_unit(s: &str) -> f32 {
    let mut h: u32 = 2166136261;
    for b in s.as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(16777619);
    }
    (h as f32) / (u32::MAX as f32)
}

fn ggx_ndf(n_dot_h: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (PI * denom * denom + 1e-8)
}

fn geometry_schlick_ggx(n_dot_v: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    n_dot_v / (n_dot_v * (1.0 - k) + k + 1e-8)
}

fn geometry_smith(n_dot_v: f32, n_dot_l: f32, roughness: f32) -> f32 {
    geometry_schlick_ggx(n_dot_v, roughness) * geometry_schlick_ggx(n_dot_l, roughness)
}

fn fresnel_schlick(cos_theta: f32, f0: Vec3) -> Vec3 {
    let c = (1.0 - cos_theta.clamp(0.0, 1.0)).powi(5);
    f0 + (Vec3::ONE - f0) * c
}

/// Oren-Nayar diffuse term (reduces to Lambert when roughness -> 0).
fn oren_nayar(n_dot_l: f32, n_dot_v: f32, roughness: f32) -> f32 {
    let sigma2 = roughness * roughness;
    if sigma2 < 1e-4 {
        return n_dot_l;
    }
    let a = 1.0 - 0.5 * sigma2 / (sigma2 + 0.33);
    let b = 0.45 * sigma2 / (sigma2 + 0.09);
    let cos_phi = ((1.0 - n_dot_l * n_dot_l).max(0.0) * (1.0 - n_dot_v * n_dot_v).max(0.0)).sqrt();
    n_dot_l * (a + b * cos_phi)
}

/// ACES filmic tone-mapping approximation (Narkowicz 2015).
pub(crate) fn aces_filmic(x: Vec3) -> Vec3 {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    ((x * (a * x + b)) / (x * (c * x + d) + e)).clamp(Vec3::ZERO, Vec3::ONE)
}

/// Studio environment / horizon IBL analogue.
///
/// Analytic upper hemisphere (cool sky) and lower hemisphere (warm ground) with
/// two broad softbox lobes so metallic and glass-like surfaces show coherent
/// directional reflections without a GPU cubemap.
fn sample_studio_env(dir: Vec3, roughness: f32) -> Vec3 {
    let d = safe_normalize(dir, Vec3::Y);
    let up = (d.y * 0.5 + 0.5).clamp(0.0, 1.0);
    let horizon = smoothstep(0.0, 0.18, 1.0 - d.y.abs()) * (1.0 - d.y.abs()).powi(3);
    let sky = Vec3::new(0.14, 0.19, 0.30);
    let ground = Vec3::new(0.10, 0.085, 0.075);
    let mut env = ground.lerp(sky, up) + Vec3::new(0.12, 0.13, 0.16) * horizon;
    let sharpness = 1.0 - roughness * 0.75;
    let softbox_a = Vec3::new(0.55, 0.78, 0.95).normalize();
    let softbox_b = Vec3::new(-0.65, 0.35, -0.45).normalize();
    // Smooth grazing roll-off prevents a hard C0 seam where the softbox lobe
    // meets the horizon; combined with sub-sample MSAA this keeps analytic
    // studio/specular edges free of stair-stepping.
    let lobe = |target: Vec3, power: f32| {
        let cos = d.dot(target);
        let fade = smoothstep(0.0, 0.14, cos);
        fade * cos.max(0.0).powi((2.0 + power * 28.0).max(2.0) as i32)
    };
    env += Vec3::new(1.75, 1.80, 1.86) * lobe(softbox_a, sharpness);
    env += Vec3::new(0.40, 0.58, 0.92) * lobe(softbox_b, sharpness);
    env
}

/// Hermite smoothstep on `[edge0, edge1]`, clamped to `[0, 1]`.
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Analytic irradiance (hemisphere-averaged studio environment) for diffuse IBL.
fn diffuse_irradiance(n: Vec3) -> Vec3 {
    let up = (n.y * 0.5 + 0.5).clamp(0.0, 1.0);
    Vec3::new(0.10, 0.105, 0.12).lerp(Vec3::new(0.22, 0.26, 0.34), up)
}

/// Procedural tangent-space normal perturbation driven by `normal_map_texture` name.
fn perturb_normal(n: Vec3, tangent: Vec4, uv: Vec2, surface: &PbrSurface) -> Vec3 {
    if surface.normal_map_strength <= 0.0 {
        return n;
    }
    let p = surface.map_phase;
    // Smooth deterministic sinusoidal micro-relief reminiscent of a brushed / bumped map.
    let du = ((uv.x * 9.0 + p).sin() * 0.6 + (uv.y * 13.0 - p).cos() * 0.4)
        * surface.normal_map_strength;
    let dv = ((uv.y * 11.0 - p * 0.7).sin() * 0.6 + (uv.x * 7.0 + p).cos() * 0.4)
        * surface.normal_map_strength;
    let t = safe_normalize(tangent.truncate(), {
        let up = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        n.cross(up).normalize_or_zero()
    });
    let t = safe_normalize(t - n * n.dot(t), Vec3::X);
    let b = safe_normalize(n.cross(t) * tangent.w, n.cross(t));
    safe_normalize((n + t * du + b * dv).normalize_or_zero(), n)
}

/// Dichroic thin-film interference tint for prismatic/anodized surfaces.
///
/// The optical path difference through the film grows with grazing angle and
/// varies with facet normal orientation, rotating the reflected spectral peak
/// across bevel faces while leaving the flat front face dark and calm. Three
/// phase-shifted cosine lobes stand in for the RGB spectral bands.
fn thin_film_tint(n: Vec3, v: Vec3, uv: Vec2, strength: f32) -> Vec3 {
    let cos_theta = n.dot(v).clamp(0.0, 1.0);
    let opd = (1.0 - cos_theta) * 5.4 + (n.x * 2.3 + n.y * 1.6) * 2.6 + (uv.x * 0.5 + uv.y * 0.35);
    let spectral = Vec3::new(
        0.50 + 0.50 * opd.cos(),
        0.50 + 0.50 * (opd + 2.094).cos(),
        0.50 + 0.50 * (opd + 4.188).cos(),
    );
    Vec3::ONE.lerp(spectral * 1.65, strength)
}

/// Evaluate the full PBR BRDF at a shaded fragment.
///
/// Returns linear HDR radiance (before tone mapping).
pub(crate) fn shade_pbr(
    world_pos: Vec3,
    geometric_normal: Vec3,
    tangent: Vec4,
    uv: Vec2,
    view_pos: Vec3,
    surface: &PbrSurface,
) -> Vec3 {
    let mut n = safe_normalize(geometric_normal, Vec3::Y);
    // Two-sided shading: flip back-facing normals so double-sided thin meshes stay lit.
    let to_eye = view_pos - world_pos;
    let view_dist = to_eye.length();
    let v = safe_normalize(to_eye, Vec3::Z);
    if n.dot(v) < 0.0 {
        n = -n;
    }
    n = perturb_normal(n, tangent, uv, surface);

    let mut metallic = surface.metallic;
    let mut roughness = surface.roughness;
    if surface.mr_map_variation > 0.0 {
        let wave =
            (uv.x * 6.0 + surface.map_phase).sin() * (uv.y * 5.0 - surface.map_phase * 0.5).cos();
        roughness = (roughness + wave * surface.mr_map_variation).clamp(0.045, 1.0);
        metallic = (metallic + wave * surface.mr_map_variation * 0.5).clamp(0.0, 1.0);
    }

    let albedo = surface.albedo;
    let f0 = Vec3::splat(0.04).lerp(albedo, metallic);
    let n_dot_v = n.dot(v).max(0.0001);
    let film = thin_film_tint(n, v, uv, surface.iridescence);

    // Three-light studio rig: warm directional key, cool fill, soft rim.
    let key_dir = Vec3::new(0.45, 0.82, 0.52).normalize();
    let key_color = Vec3::new(3.40, 3.20, 2.96);
    let fill_dir = Vec3::new(-0.68, 0.28, 0.52).normalize();
    let fill_color = Vec3::new(0.62, 0.84, 1.24);
    let rim_dir = Vec3::new(-0.25, 0.45, -0.86).normalize();
    let rim_color = Vec3::new(0.95, 1.08, 1.35);

    let mut direct = Vec3::ZERO;
    for &(light_dir, light_color) in &[
        (key_dir, key_color),
        (fill_dir, fill_color),
        (rim_dir, rim_color),
    ] {
        let n_dot_l = n.dot(light_dir).max(0.0);
        if n_dot_l <= 0.0 {
            continue;
        }
        let h = safe_normalize(light_dir + v, Vec3::Y);
        let n_dot_h = n.dot(h).max(0.0001);
        let h_dot_v = h.dot(v).max(0.0);

        let f = fresnel_schlick(h_dot_v, f0);
        let d = ggx_ndf(n_dot_h, roughness);
        let g = geometry_smith(n_dot_v, n_dot_l, roughness);
        let spec = (d * g * f) / (4.0 * n_dot_v * n_dot_l + 1e-4);
        // Energy-conserving diffuse: F already removes the reflected portion,
        // (1 - metallic) removes the portion carried by conductor reflections.
        let k_d = (Vec3::ONE - f) * (1.0 - metallic);
        let diffuse = k_d * albedo * oren_nayar(n_dot_l, n_dot_v, roughness) / PI;
        direct += (diffuse + spec * film) * light_color * n_dot_l;
    }

    // Image-based lighting analogue (split-sum style): specular reflection of the
    // analytic studio environment modulated by Fresnel and roughness, plus
    // hemisphere diffuse irradiance for the dielectric component.
    let r = safe_normalize(2.0 * n.dot(v) * n - v, Vec3::Z);
    let env_spec = sample_studio_env(r, roughness);
    let f_ibl = fresnel_schlick(n_dot_v, f0);
    let spec_occlusion = 1.0 - roughness * 0.55;
    let ibl_spec = env_spec * f_ibl * spec_occlusion * film;
    let ibl_diffuse = diffuse_irradiance(n) * albedo * (1.0 - metallic) * (Vec3::ONE - f_ibl);

    // Subtle Fresnel rim to keep silhouette readable against dark backgrounds;
    // iridescent surfaces carry the film's spectral tint on grazing bevels.
    let rim_tint = Vec3::ONE.lerp(film, surface.iridescence * 0.85);
    let rim =
        (1.0 - n_dot_v).powi(3) * (0.06 + surface.iridescence * 0.22) * (Vec3::ONE - f0) * rim_tint;

    let mut color = direct + ibl_spec + ibl_diffuse + rim + surface.emissive;
    // Gentle distance fog matching the GPU shader's depth attenuation.
    let fog = (1.0 - view_dist * 0.0025).clamp(0.82, 1.0);
    color *= fog;
    color.max(Vec3::ZERO)
}

/// Shade and tone-map a fragment into packed RGBA8-ready float color [0, 1].
pub(crate) fn shade_fragment(
    world_pos: Vec3,
    normal: Vec3,
    tangent: Vec4,
    uv: Vec2,
    view_pos: Vec3,
    surface: &PbrSurface,
) -> [f32; 4] {
    let hdr = shade_pbr(world_pos, normal, tangent, uv, view_pos, surface);
    let mapped = aces_filmic(hdr * 1.25);
    [mapped.x, mapped.y, mapped.z, surface.opacity]
}

/// Default headless camera used when `set_camera_3d` has not been called.
///
/// Matches `Camera3D::default()` closely and frames meshes centered at origin
/// with a pleasant three-quarter view.
pub(crate) fn default_camera(aspect: f32) -> Camera3D {
    Camera3D {
        position: Vec3::new(2.6, 1.9, 3.4),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: 45.0f32.to_radians(),
        near: 0.1,
        far: 100.0,
        perspective: true,
        aspect: aspect.max(0.01),
    }
}

// ── Instanced SDF UI panel shader (headless ui_panel.wgsl equivalent) ───────

use cvkg_core::{CornerRadii, SdfMaterial, SdfPanel};

/// Signed distance to a rounded box with independent per-corner radii.
#[inline]
fn sd_rounded_box(p: [f32; 2], b: [f32; 2], r: CornerRadii) -> f32 {
    let rad = if p[0] > 0.0 {
        if p[1] > 0.0 { r.br } else { r.tr }
    } else {
        if p[1] > 0.0 { r.bl } else { r.tl }
    }
    .max(0.0);
    let qx = p[0].abs() - b[0] + rad;
    let qy = p[1].abs() - b[1] + rad;
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - rad
}

/// Rodrigues hue rotation around the luminance axis (matches `apply_grade`).
#[inline]
fn apply_grade(mut rgb: [f32; 3], panel: &SdfPanel) -> [f32; 3] {
    // Brightness/contrast in working space first (guarded against shadow
    // crushing), then constrained hue rotation around the luminance axis.
    let contrast = panel.contrast.clamp(0.5, 2.0);
    let brightness = panel.brightness.clamp(0.25, 2.0);
    for c in &mut rgb {
        *c = ((*c - 0.18) * contrast + 0.18).max(0.0) * brightness;
    }
    let angle = panel.hue_shift;
    if angle.abs() > 1e-5 {
        let k = [0.57735_f32; 3];
        let (sa, ca) = (angle.sin(), angle.cos());
        let cross = [
            k[1] * rgb[2] - k[2] * rgb[1],
            k[2] * rgb[0] - k[0] * rgb[2],
            k[0] * rgb[1] - k[1] * rgb[0],
        ];
        let dot = k[0] * rgb[0] + k[1] * rgb[1] + k[2] * rgb[2];
        for c in 0..3 {
            rgb[c] = (rgb[c] * ca + cross[c] * sa + k[c] * dot * (1.0 - ca)).max(0.0);
        }
    }
    rgb
}

/// Low-frequency horizontal viscous glaze height field mirroring `ui_panel.wgsl`.
#[inline]
fn ceramic_height(uv: [f32; 2], panel: &SdfPanel) -> f32 {
    let f = panel.wave_frequency;
    let a = panel.wave_amplitude;
    let phase = (1.0 - 0.94_f32) * 0.8;
    a * (0.65 * (uv[0] * f + uv[1] * f * 0.25 + phase).sin()
        + 0.35 * (uv[0] * f * 1.65 - uv[1] * f * 0.30 + phase * 0.5).cos())
}

/// Rasterize one instanced SDF UI panel with per-pixel material shading,
/// analytic AA coverage, soft shadow/glow, and emissive rim.
pub(crate) fn rasterize_sdf_panel(
    fb: &mut super::Framebuffer,
    panel: &SdfPanel,
    offset: [f32; 2],
    clip: Option<cvkg_core::Rect>,
) {
    let rect = cvkg_core::Rect::new(
        panel.rect.x + offset[0],
        panel.rect.y + offset[1],
        panel.rect.width,
        panel.rect.height,
    );
    let blur = panel.shadow_blur.max(0.0);
    let pad = blur + 4.0;
    let x0 = (rect.x - pad).max(0.0) as u32;
    let y0 = (rect.y - pad).max(0.0) as u32;
    let x1 = ((rect.x + rect.width + pad).min(fb.width() as f32)).max(0.0) as u32;
    let y1 = ((rect.y + rect.height + pad).min(fb.height() as f32)).max(0.0) as u32;
    let half = [rect.width * 0.5, rect.height * 0.5];
    let center = [rect.x + half[0], rect.y + half[1]];
    let bw = panel.border_width.max(0.25);
    let light = normalize3([-0.30, -0.60, 0.74]);
    let view = [0.0_f32, 0.0, 1.0];
    let half_vec = normalize3([light[0] + view[0], light[1] + view[1], light[2] + view[2]]);

    for py in y0..y1 {
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            if let Some(c) = clip
                && (fx < c.x || fx > c.x + c.width || fy < c.y || fy > c.y + c.height)
            {
                continue;
            }
            let p = [fx - center[0], fy - center[1]];
            let dist = sd_rounded_box(p, half, panel.radii);
            let aa = 1.0_f32;
            let fill_mask = 1.0 - smoothstep(-aa, aa, dist);
            let border_mask = smoothstep(-bw - aa, -bw + aa, dist) * fill_mask;
            let shadow_mask = (1.0 - smoothstep(0.0, blur.max(1.0), dist)) * (1.0 - fill_mask);

            // Soft drop shadow / outer glow under the panel.
            let shadow_alpha = shadow_mask * panel.border_color[3].min(0.55) * panel.opacity * 0.55;
            if shadow_alpha > 0.001 {
                fb.blend_pixel(
                    px,
                    py,
                    [
                        panel.border_color[0].clamp(0.0, 1.0) * 0.35 * shadow_alpha,
                        panel.border_color[1].clamp(0.0, 1.0) * 0.35 * shadow_alpha,
                        panel.border_color[2].clamp(0.0, 1.0) * 0.35 * shadow_alpha,
                        shadow_alpha,
                    ],
                );
            }
            if fill_mask <= 0.001 {
                continue;
            }

            let uv = [
                ((fx - rect.x) / rect.width.max(1.0)).clamp(0.0, 1.0),
                ((fy - rect.y) / rect.height.max(1.0)).clamp(0.0, 1.0),
            ];
            let mut surface = [
                panel.fill_color[0],
                panel.fill_color[1],
                panel.fill_color[2],
            ];

            match panel.material {
                SdfMaterial::Flat => {
                    // Subtle top-down matte gradation.
                    let sheen = (1.0 - uv[1]) * 0.018;
                    surface[0] += sheen * 0.4;
                    surface[1] += sheen * 0.8;
                    surface[2] += sheen;
                }
                SdfMaterial::SmokedGlass => {
                    // Thick obsidian-slate glass: directional top-left light
                    // transport, deep inner-edge Fresnel glow (strongest near
                    // the lit top/left bevel), and a soft volumetric wash.
                    let top_sheen = (1.0 - uv[1]).powi(2) * 0.075;
                    let side_wash = (1.0 - uv[0]).powi(2) * 0.030;
                    surface[0] += top_sheen * 0.22 + side_wash * 0.18;
                    surface[1] += top_sheen * 0.62 + side_wash * 0.52;
                    surface[2] += top_sheen * 0.78 + side_wash * 0.68;
                    // Inner bevel refraction band: bright where the ray grazes
                    // the glass thickness just inside the rim.
                    let depth = (-dist).max(0.0);
                    let inner_bevel = (1.0 - (depth / 14.0).clamp(0.0, 1.0)).powi(3);
                    let dir_bias = 0.55 + 0.45 * (1.0 - uv[1]).clamp(0.0, 1.0);
                    surface[0] += panel.border_color[0] * inner_bevel * dir_bias * 0.30;
                    surface[1] += panel.border_color[1] * inner_bevel * dir_bias * 0.30;
                    surface[2] += panel.border_color[2] * inner_bevel * dir_bias * 0.30;
                    // Broad internal volumetric light falloff from the top edge.
                    let volume = (1.0 - (uv[1] / 0.65).clamp(0.0, 1.0)).powi(3) * 0.035;
                    surface[0] += volume * 0.25;
                    surface[1] += volume * 0.75;
                    surface[2] += volume;
                }
                SdfMaterial::LiquidCeramic => {
                    // Soft heightfield normal (2x slope), clamped spec/Fresnel,
                    // and a wide continuous meniscus sheen matching ui_panel.wgsl.
                    let eps = 1.0_f32;
                    let h = ceramic_height([fx, fy], panel) * (1.0 - uv[1] * 0.35);
                    let hx = (ceramic_height([fx + eps, fy], panel)
                        - ceramic_height([fx - eps, fy], panel))
                        * 0.5;
                    let hy = (ceramic_height([fx, fy + eps], panel)
                        - ceramic_height([fx, fy - eps], panel))
                        * 0.5;
                    let n = normalize3([-hx * 1.0, -hy * 1.0, 1.0]);
                    let ndotl = n[0] * light[0] + n[1] * light[1] + n[2] * light[2];
                    let ndoth = n[0] * half_vec[0] + n[1] * half_vec[1] + n[2] * half_vec[2];
                    let spec = ndoth
                        .max(0.0)
                        .powf(panel.specular_power.max(8.0))
                        .clamp(0.0, 0.18);
                    let fresnel = (1.0 - n[2].max(0.0)).powi(3).clamp(0.0, 0.16);
                    let glaze = [0.04, 0.16, 0.20];
                    for ch in 0..3 {
                        surface[ch] = surface[ch] * 0.35 + glaze[ch] * 0.65;
                        surface[ch] +=
                            [0.55, 0.95, 1.0][ch] * (spec * 0.24 + fresnel * 0.12 + h * 0.006);
                        surface[ch] += panel.fill_color[ch] * ndotl.max(0.0) * 0.45;
                    }
                    let norm_amp = panel.wave_amplitude.clamp(0.0, 1.0);
                    let sheen =
                        (0.5 + 0.5 * (uv[0] * 3.2).sin()) * (1.0 - uv[1]).powi(2) * norm_amp;
                    // Broad continuous liquid-ceramic meniscus: one smooth
                    // sinusoidal light band with Gaussian falloff (no lines).
                    let wave_y = 0.62 + 0.12 * (uv[0] * 7.5 + 0.6).sin();
                    let dy = (uv[1] - wave_y) / 0.26;
                    let meniscus = (-dy * dy).exp() * norm_amp * 0.10;
                    surface[0] += 0.025 * sheen + 0.35 * meniscus;
                    surface[1] += 0.085 * sheen + 0.78 * meniscus;
                    surface[2] += 0.110 * sheen + 1.00 * meniscus;
                }
            }

            let graded = apply_grade(surface, panel);
            let rim = [
                panel.border_color[0].clamp(0.0, 1.0),
                panel.border_color[1].clamp(0.0, 1.0),
                panel.border_color[2].clamp(0.0, 1.0),
            ];
            let mut final_rgb = [
                graded[0] * (1.0 - border_mask) + rim[0] * border_mask,
                graded[1] * (1.0 - border_mask) + rim[1] * border_mask,
                graded[2] * (1.0 - border_mask) + rim[2] * border_mask,
            ];
            for c in &mut final_rgb {
                *c = (*c * 1.15).min(1.0);
            }
            fb.blend_pixel(
                px,
                py,
                [
                    final_rgb[0],
                    final_rgb[1],
                    final_rgb[2],
                    fill_mask * panel.opacity,
                ],
            );
        }
    }
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Raymarched volumetric energy core: integrates emission through a spherical
/// density field with dual-tone (cyan core / magenta rim) scattering and soft
/// radial light shafts, matching the reference live-shader viewport.
#[allow(clippy::too_many_arguments)] // Shader-like uniform inputs; grouping would churn call sites without behavior change.
pub(crate) fn rasterize_volumetric_core(
    fb: &mut super::Framebuffer,
    center: [f32; 2],
    radius: f32,
    core_color: [f32; 4],
    rim_color: [f32; 4],
    density: f32,
    offset: [f32; 2],
    scale: f32,
) {
    let cx = center[0] * scale + offset[0];
    let cy = center[1] * scale + offset[1];
    let r = radius * scale;
    let halo = r * 2.15;
    let x0 = (cx - halo).max(0.0) as u32;
    let y0 = (cy - halo).max(0.0) as u32;
    let x1 = ((cx + halo).min(fb.width() as f32)).max(0.0) as u32;
    let y1 = ((cy + halo).min(fb.height() as f32)).max(0.0) as u32;

    for py in y0..y1 {
        for px in x0..x1 {
            let dx = (px as f32 + 0.5 - cx) / r;
            let dy = (py as f32 + 0.5 - cy) / r;
            let d2 = dx * dx + dy * dy;
            if d2 > 2.15 * 2.15 {
                continue;
            }
            let dist = d2.sqrt();
            // March through the sphere when the ray hits it.
            let mut accum = [0.0_f32; 3];
            if dist < 1.0 {
                let z = (1.0 - d2).sqrt();
                let steps = 14;
                for s in 0..steps {
                    let t = (s as f32 + 0.5) / steps as f32;
                    let zz = -z + 2.0 * z * t;
                    let p = [dx, dy, zz];
                    let rr = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                    // Anisotropic turbulent density: layered sinusoidal shells
                    // + Fresnel-weighted rim shell for volumetric depth.
                    let turb = 0.72
                        + 0.28 * (p[0] * 6.2 + p[1] * 4.4 + p[2] * 5.1).sin()
                        + 0.16 * (p[0] * 11.0 - p[2] * 9.0).cos();
                    let shell = (1.0 - rr).clamp(0.0, 1.0).powi(2);
                    let rim = (1.0 - (1.0 - rr).abs()).powi(3);
                    let w = (shell * 0.85 + rim * 0.55) * turb.max(0.15) * density / steps as f32;
                    let mix = (rr * 0.75).clamp(0.0, 1.0);
                    for ch in 0..3 {
                        accum[ch] += (core_color[ch] * (1.0 - mix) + rim_color[ch] * mix) * w;
                    }
                }
            }
            // Soft exterior scattering halo + radial light shafts.
            let halo_falloff = (1.0 - (dist / 2.15).clamp(0.0, 1.0)).powi(3);
            let angle = dy.atan2(dx);
            let rays = (0.5 + 0.5 * (angle * 7.0).cos()).powi(4)
                * (1.0 - (dist / 2.05).clamp(0.0, 1.0)).powi(2);
            let shaft = rays * 0.10;
            let rim = ((1.0 - (dist - 0.92).abs() * 5.0).clamp(0.0, 1.0)).powi(2) * 0.35;
            for ch in 0..3 {
                accum[ch] += halo_falloff * core_color[ch] * 0.09
                    + shaft * (core_color[ch] * 0.65 + rim_color[ch] * 0.35)
                    + rim * rim_color[ch];
            }
            let alpha = (accum[0] * 0.3 + accum[1] * 0.6 + accum[2] * 0.1).clamp(0.0, 0.95);
            if alpha > 0.002 {
                fb.blend_pixel(
                    px,
                    py,
                    [
                        accum[0].min(1.0),
                        accum[1].min(1.0),
                        accum[2].min(1.0),
                        alpha,
                    ],
                );
            }
        }
    }
}

/// Smooth flowing liquid-ceramic caustic ribbon.
///
/// Renders one continuous viscous light band across `rect`: a broad soft
/// translucent body around a sinusoidal centreline, a moving bright crest
/// thread, and a faint inner refraction edge — all evaluated per pixel with
/// analytic gaussian falloff (no stroke segments; clipped to `rect`).
#[allow(clippy::too_many_arguments)] // Shader-like uniform inputs; grouping would churn call sites without behavior change.
pub(crate) fn rasterize_volumetric_ribbon(
    fb: &mut super::Framebuffer,
    rect: [f32; 4], // x, y, w, h in screen pixels
    amplitude: f32,
    frequency: f32,
    phase: f32,
    core_color: [f32; 3],
    glow_color: [f32; 3],
    intensity: f32,
    offset: [f32; 2],
    scale: f32,
) {
    let x0 = (rect[0] * scale + offset[0]).max(0.0) as u32;
    let y0 = (rect[1] * scale + offset[1]).max(0.0) as u32;
    let x1 = ((rect[0] + rect[2]) * scale + offset[0])
        .min(fb.width() as f32)
        .max(0.0) as u32;
    let y1 = ((rect[1] + rect[3]) * scale + offset[1])
        .min(fb.height() as f32)
        .max(0.0) as u32;
    let w = (rect[2] * scale).max(1.0);
    let h = (rect[3] * scale).max(1.0);
    let amp = amplitude * scale;
    let freq = frequency / scale;
    let ox = rect[0] * scale + offset[0];
    let oy = rect[1] * scale + offset[1];

    for py in y0..y1 {
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let fy = py as f32 + 0.5;
            let u = (fx - ox) / w;
            // Flowing centreline: primary wave + gentle harmonic.
            let cy = oy
                + h * 0.5
                + amp * (u * freq + phase).sin()
                + amp * 0.35 * (u * freq * 2.1 - phase * 0.7).sin();
            let du = (fy - cy) / h;
            // Liquid ribbon: a visible curved band (narrow enough that the
            // wave shape reads) with a luminous crest and soft outer halo.
            let body = (-(du / 0.17).powi(2)).exp();
            let halo = (-(du / 0.42).powi(2)).exp() * 0.30;
            // Flowing caustic modulation travelling along the wave.
            let swell = 0.5 + 0.5 * (u * freq * 1.9 + phase * 1.7 + u * 2.1).sin();
            let flow = 0.38 + 0.62 * swell;
            let crest = (-(du / 0.055).powi(2)).exp();
            let a = (body * flow * 0.90 + crest * flow * 0.38 + halo * flow) * intensity;
            let mix = (crest * 0.85 + body * 0.50 * flow).clamp(0.0, 1.0);
            let mut rgb = [0.0_f32; 3];
            for ch in 0..3 {
                rgb[ch] = (glow_color[ch] + (core_color[ch] - glow_color[ch]) * mix).min(1.0);
            }
            // Smooth horizontal feather at both ends so ribbons fade into
            // the glass instead of cutting off with a hard vertical seam.
            let fade_in = (u / 0.035).clamp(0.0, 1.0);
            let fade_out = ((1.0 - u) / 0.16).clamp(0.0, 1.0);
            let edge = fade_in
                * fade_in
                * (3.0 - 2.0 * fade_in)
                * fade_out
                * fade_out
                * (3.0 - 2.0 * fade_out);
            let alpha = (a * 0.85 * edge).clamp(0.0, 0.92);
            if alpha > 0.002 {
                fb.blend_pixel(px, py, [rgb[0], rgb[1], rgb[2], alpha]);
            }
        }
    }
}
