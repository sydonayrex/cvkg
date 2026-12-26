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
    let opd = (1.0 - cos_theta) * 5.4
        + (n.x * 2.3 + n.y * 1.6) * 2.6
        + (uv.x * 0.5 + uv.y * 0.35);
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
    let rim = (1.0 - n_dot_v).powi(3) * (0.06 + surface.iridescence * 0.22)
        * (Vec3::ONE - f0) * rim_tint;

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
