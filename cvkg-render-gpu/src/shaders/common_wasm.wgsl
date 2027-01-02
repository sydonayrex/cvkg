// P1-12 WASM variant — regenerated 2026-11-21 (P0-3).
// Derived from common.wgsl; kept in sync so composed WGSL validation
// covers the wasm target. t_diffuse is a single texture (WebGL2 has no binding arrays).
// Do not hand-edit: regenerate with scripts/validate_shaders.py --sync-wasm.

enable wgpu_binding_array;

// =============================================================================
// CYBERPUNK VIKING BERZERKER SHADER
// Obsidian Glassmorphism · Neon Cyan Illumination · Magenta Shatter Physics
// =============================================================================

struct ColorTheme {
    primary_neon:    vec4<f32>,
    shatter_neon:    vec4<f32>,
    glass_base:      vec4<f32>,
    glass_edge:      vec4<f32>,
    rune_glow:       vec4<f32>,
    ember_core:      vec4<f32>,
    background_deep: vec4<f32>,
    mani_glow:       vec4<f32>,
    glass_blur_strength:  f32,
    shatter_edge_width:   f32,
    neon_bloom_radius:    f32,
    rune_opacity:         f32,
    glass_tint_adapt:     f32,
    glass_ior:            f32,
    color_space:          u32,
    _pad0: f32, _pad1: f32,
};

struct SceneUniforms {
    view:            mat4x4<f32>,
    proj:            mat4x4<f32>,
    time:            f32,
    delta_time:      f32,
    resolution:      vec2<f32>,
    mouse:           vec2<f32>,
    mouse_velocity:  vec2<f32>,
    shatter_origin:  vec2<f32>,
    shatter_time:    f32,
    shatter_force:   f32,
    berzerker_rage:  f32,
    berzerker_mode:  u32,
    scroll_offset:   f32,
    scale_factor:    f32,
    scene_type:      u32,
    _pad_vec2_align: u32,
    fireball_pos:    vec2<f32>,
    camera_pos:      vec3<f32>,
    _pad2:           f32,
    light_direction: vec3<f32>,
    _pad3:           f32,
    light_color:     vec3<f32>,
    ibl_enabled:     u32,
    // Shadow map parameters
    shadow_map_size: f32,
    shadow_bias:     f32,
    _pad_shadow:     u32,
    _pad_shadow2:    u32,
    light_vp:        mat4x4<f32>,
    ambient_color:   vec4<f32>,
};

// --- Group 2: Berserker Uniforms ---
@group(2) @binding(0) var<uniform> theme: ColorTheme;
@group(2) @binding(1) var<uniform> scene: SceneUniforms;

struct CsmUniforms {
    cascade_vps: array<mat4x4<f32>, 4>,
    cascade_splits: vec4<f32>,
};
@group(2) @binding(2) var<uniform> csm: CsmUniforms;

// Post-process color blindness transform, uploaded every frame from
// `cvkg_render_gpu::color_blindness::ColorBlindUniforms`.
// Layout MUST match the Rust #[repr(C)] struct (80 bytes, 16-byte aligned).
struct ColorBlindUniforms {
    matrix_0: vec3<f32>,
    _pad_m0: f32,
    matrix_1: vec3<f32>,
    _pad_m1: f32,
    matrix_2: vec3<f32>,
    _pad_m2: f32,
    mode: u32,
    intensity: f32,
    color_space: u32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
    _pad3: f32,
    _pad4: f32,
};
@group(2) @binding(3) var<uniform> color_blind: ColorBlindUniforms;

fn apply_color_blind(rgb: vec3<f32>) -> vec3<f32> {
    let mat = mat3x3<f32>(color_blind.matrix_0, color_blind.matrix_1, color_blind.matrix_2);
    return mix(rgb, mat * rgb, clamp(color_blind.intensity, 0.0, 1.0));
}

// --- Group 3: Global Illumination (folded into gradient/pbr group for WebGPU 4-group limit) ---
// Header is a small uniform buffer (volume parameters). Probe coefficients
// live in a separate storage buffer (read-only):
//   4096 probes * 12 floats = 196,608 bytes (48 bytes per probe), which
// exceeds the 64 KB WebGPU default limit on uniform buffer sizes.
// Each probe is 12 floats laid out as 3 vec4<f32> (L0 RGB in the first vec4),
// matching Rust `cvkg_core::GiUniforms::probe_coefficients: [[f32; 12]; 4096]`.
struct GiHeader {
    volume_origin: vec3<f32>,
    _pad0: f32,
    volume_spacing: vec3<f32>,
    _pad1: f32,
    probe_dimensions: vec3<u32>,
    _pad2: u32,
};
@group(3) @binding(2) var<uniform> gi: GiHeader;
@group(3) @binding(3) var<storage, read> gi_probes: array<vec4<f32>>;

// --- Group 0: Main Texture Array ---
@group(0) @binding(0) var t_diffuse: texture_2d<f32>;
@group(0) @binding(1) var s_diffuse: sampler;

// --- Group 1: Environment / Blur ---
@group(1) @binding(0) var t_env: texture_2d<f32>;
@group(1) @binding(1) var s_env: sampler;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal:   vec3<f32>,
    @location(2) uv:       vec2<f32>,
    @location(3) color:    vec4<f32>,
    @location(4) material_id: u32,
    @location(5) radius:   f32,
    @location(6) slice:    vec4<f32>,
    @location(7) logical:  vec2<f32>,
    @location(8) size:     vec2<f32>,
    @location(9) clip:     vec4<f32>,
    @location(10) tex_index:   u32,

    // --- Instance Data ---
    @location(11) translation: vec2<f32>,
    @location(12) scale:       vec2<f32>,
    @location(13) rotation:    f32,
    @location(14) blur_radius: f32,
    @location(15) glass_params: vec2<f32>, // x = ior_override, y = glass_intensity
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv:          vec2<f32>,
    @location(1) color:       vec4<f32>,
    @location(2) @interpolate(flat) material_id: u32,
    @location(3) radius:      f32,
    @location(4) slice:       vec4<f32>,
    @location(5) logical:     vec2<f32>,
    @location(6) size:        vec2<f32>,
    @location(7) normal:      vec3<f32>,
    @location(8) clip:        vec4<f32>,
    @location(9) @interpolate(flat) tex_index: u32,
    @location(10) world_pos:  vec2<f32>,
    @location(11) @interpolate(flat) blur_radius: f32,
    @location(12) @interpolate(flat) ior_override: f32,
    @location(13) @interpolate(flat) glass_intensity: f32,
    @location(14) world_pos_3d: vec3<f32>,
    @location(15) world_normal: vec3<f32>,
};

struct VertexInput3D {
    // Per-vertex (buffer 0, VertexStepMode::Vertex)
    @location(0) position: vec3<f32>,
    @location(1) normal:   vec3<f32>,
    @location(2) uv:       vec2<f32>,
    @location(3) color:    vec4<f32>,
    @location(4) tangent:  vec4<f32>,
    // Instance attributes (buffer 1, VertexStepMode::Instance)
    @location(5) model_row0: vec4<f32>,
    @location(6) model_row1: vec4<f32>,
    @location(7) model_row2: vec4<f32>,
    @location(8) material_overrides: vec4<f32>,
    @location(9) uv_scale:  vec2<f32>,
    @location(10) uv_offset: vec2<f32>,
};

// ── Numeric guards (P1-2) ─────────────────────────────────────────────────
// Mirrors the CPU-side policy in cvkg_core::numeric. The composed programs
// include this preamble, so every material/stage shader can use these helpers.
const NUMERIC_EPS: f32 = 1.0e-6;

/// Explicit finite check. Naga 29 / WebGPU WGSL does not expose an `isFinite`
/// builtin, so NaN is detected via `v != v` and infinities via a magnitude
/// bound. Callers must negate this to test for non-finite values.
fn is_finite_f32(v: f32) -> bool {
    // Use a value comfortably inside f32::MAX: the literal 3.4028235e38
    // rounds past f32::MAX and is rejected by Dawn's WGSL parser (naga accepts
    // it), so it would break WebGPU at runtime on every wasm backend.
    return (v == v) && (v < 3.4e38) && (v > -3.4e38);
}

/// Division that returns `fallback` for zero/near-zero, non-finite or
/// overflowing denominators. Prevents a single bad uniform from producing
/// NaN that then poisons an entire framebuffer.
fn safe_div_f32(numerator: f32, denominator: f32, fallback: f32) -> f32 {
    if (!is_finite_f32(denominator) || abs(denominator) <= NUMERIC_EPS) {
        return fallback;
    }
    let result = numerator / denominator;
    if (!is_finite_f32(result)) {
        return fallback;
    }
    return result;
}

/// Normalization with an explicit fallback for zero-length / non-finite input.
/// `normalize(vec3(0.0))` is undefined in WGSL and produce NaN lighting.
fn safe_normalize_vec3(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let len_sq = dot(v, v);
    if (!is_finite_f32(len_sq) || len_sq < NUMERIC_EPS * NUMERIC_EPS) {
        return fallback;
    }
    return v * inverseSqrt(len_sq);
}

/// `vec2<f32>` counterpart of [`safe_normalize_vec3`] for screen-space optics.
fn safe_normalize_vec2(v: vec2<f32>, fallback: vec2<f32>) -> vec2<f32> {
    let len_sq = dot(v, v);
    if (!is_finite_f32(len_sq) || len_sq < NUMERIC_EPS * NUMERIC_EPS) {
        return fallback;
    }
    return v * inverseSqrt(len_sq);
}

@vertex
fn vs_fullscreen(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    var out: VertexOutput;
    let x = f32(i32(vertex_index) / 2) * 4.0 - 1.0;
    let y = f32(i32(vertex_index) % 2) * 4.0 - 1.0;
    out.clip_position = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    out.color  = vec4<f32>(1.0, 1.0, 1.0, 1.0);
    out.material_id = 0u;
    out.radius = 0.0;
    out.slice  = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    out.logical = vec2<f32>(0.0, 0.0);
    out.tex_index = 0u;
    out.clip   = vec4<f32>(-10000.0, -10000.0, 20000.0, 20000.0);
    out.size   = vec2<f32>(scene.resolution.x, scene.resolution.y);
    out.normal = vec3<f32>(0.0, 0.0, 1.0);
    out.world_pos = vec2<f32>(0.0, 0.0);
    out.blur_radius = 0.0;
    out.ior_override = 0.0;
    out.glass_intensity = 0.0;
    return out;
}

/// Full MVP vertex shader for 3D meshes.
/// Reads the per-instance 3x4 model matrix from locations 16-18 and
/// constructs a full mat4x4 (4th row implied [0, 0, 0, 1]).
@vertex
fn vs_main_3d(in: VertexInput3D) -> VertexOutput {
    var out: VertexOutput;

    // Rust uploads model_matrix rows 0..2; WGSL mat4x4 constructor takes columns,
    // so transpose to restore the column-major model matrix.
    let model = transpose(mat4x4<f32>(
        in.model_row0,
        in.model_row1,
        in.model_row2,
        vec4<f32>(0.0, 0.0, 0.0, 1.0)
    ));

    let world_pos = model * vec4<f32>(in.position, 1.0);
    let view_proj = scene.proj * scene.view;

    out.clip_position = view_proj * world_pos;
    out.world_pos = world_pos.xy; // 2D for UI compositing compatibility
    out.world_pos_3d = world_pos.xyz; // Full 3D for PBR lighting
    out.world_normal = safe_normalize_vec3(
        (model * vec4<f32>(in.normal, 0.0)).xyz,
        vec3<f32>(0.0, 0.0, 1.0)
    );

    // Pass material overrides through to the fragment shader via slice.
    let mo = in.material_overrides;

    out.uv = in.uv;
    out.color = in.color;
    out.material_id = 13u; // OPAQUE_3D
    out.radius = 0.0;
    out.slice = vec4<f32>(mo.x, mo.y, mo.z, mo.w);
    out.normal = in.normal;

    return out;
}

/// Main vertex shader — transforms 2D quads with rotation/scale/translation.
/// Used by all pipelines (main + specialized).
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    var pos = in.position.xy;

    // ── Material 13 (3D Surface): Skip 2D transforms, use full MVP ──────────
    if (in.material_id == 13u) {
        out.clip_position = scene.proj * scene.view * vec4<f32>(in.position, 1.0);
        out.world_pos = in.position.xy;
    } else {
        // Apply 2D Transform: Rotate -> Scale -> Translate
        let s2 = sin(in.rotation);
        let c2 = cos(in.rotation);
        let rot_matrix = mat2x2<f32>(c2, s2, -s2, c2);
        pos = rot_matrix * pos;
        pos = pos * in.scale;
        pos = pos + in.translation;

        // ── Hardware Shatter Effect (Berzerker Physics) ─────────────────────
        let shatter_dt = scene.time - scene.shatter_time;
        if (shatter_dt > 0.0 && shatter_dt < 2.0) {
            let dist = distance(pos, scene.shatter_origin);
            let dir = normalize(pos - scene.shatter_origin + vec2<f32>(1e-5, 1e-5));
            let explosion = (1.0 / (dist * 0.01 + 0.1)) * scene.shatter_force;
            let expansion = explosion * shatter_dt * 100.0;
            pos += dir * expansion;
        }

        out.clip_position = scene.proj * scene.view * vec4<f32>(pos, in.position.z, 1.0);
        out.world_pos = pos;
    }
    out.uv = in.uv;
    out.color = in.color;
    out.material_id = in.material_id;
    out.radius = in.radius;
    out.slice = in.slice;
    out.logical = in.logical;
    out.size = in.size;
    out.normal = in.normal;
    out.clip = in.clip;
    out.tex_index = in.tex_index;
    out.blur_radius = in.blur_radius;
    out.ior_override = in.glass_params.x;
    out.glass_intensity = in.glass_params.y;

    return out;
}

// --- SDF MATH ---
fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

fn sd_round_rect(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - b;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

fn sd_squircle(p: vec2<f32>, b: vec2<f32>, n: f32) -> f32 {
    // P1-2: guard the box half-extents and the exponent denominator.
    let ap = abs(p);
    let d = vec2<f32>(safe_div_f32(ap.x, b.x, 0.0), safe_div_f32(ap.y, b.y, 0.0));
    let q = pow(d.x, n) + pow(d.y, n);
    let inv_n = safe_div_f32(1.0, n, 1.0);
    return (pow(q, inv_n) - 1.0) * min(b.x, b.y);
}

fn sd_triangle(p: vec2<f32>, r: f32) -> f32 {
    let k = sqrt(3.0);
    var pp = p;
    pp.x = abs(pp.x) - r;
    pp.y = pp.y + r / k;
    if (pp.x + k * pp.y > 0.0) {
        pp = vec2<f32>(pp.x - k * pp.y, -k * pp.x - pp.y) / 2.0;
    }
    pp.x -= clamp(pp.x, -2.0 * r, 0.0);
    return -length(pp) * sign(pp.y);
}

fn sd_segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    // P1-2: a zero-length segment used to produce 0/0 -> NaN.
    let h = clamp(safe_div_f32(dot(pa, ba), dot(ba, ba), 0.0), 0.0, 1.0);
    return length(pa - ba * h);
}

// ─── ANALYTIC ANTI-ALIASING ─────────────────────────────────────────────────
// WGSL derivative builtins (fwidth/dpdx/dpdy) require uniform control flow.
// Call `aa_field_width` at the top of fs_main (before any material branch) and
// pass the resulting width into helpers below. The coverage functions take an
// explicit width so they never introduce implicit derivatives in a branch.

/// Screen-space derivative width of an analytic field, floored to half a
/// logical pixel so flat/axis-aligned edges still get a smooth transition.
fn aa_field_width(field: f32) -> f32 {
    return max(fwidth(field), 0.5);
}

/// Energy-preserving analytic coverage for `field < 0`, centered on zero.
/// Replaces hard `step()`/`if (sdf > 0.0) { discard; }` edges.
fn aa_sdf_coverage(field: f32, w: f32) -> f32 {
    let aa = max(w, 0.5);
    // Signed distance is negative inside the shape; invert the smoothstep so
    // interiors receive full coverage and only the boundary transitions.
    return 1.0 - smoothstep(-aa, aa, field);
}

/// Analytic coverage of a finite-width stroke / lead-came line / chamfer ridge
/// centered at `d = 0`, with `half_width` measured in the same units as `d`.
fn aa_band_coverage(d: f32, half_width: f32, w: f32) -> f32 {
    let aa = max(w, 0.5);
    return 1.0 - smoothstep(half_width - aa, half_width + aa, abs(d));
}

/// Analytic coverage of a procedural grain / hatch threshold transition.
/// `w` is the caller's derivative width in `field` units (no pixel floor,
/// since procedural noise fields are typically normalized to [0, 1]).
fn aa_threshold_coverage(field: f32, threshold: f32, w: f32) -> f32 {
    let aa = max(w, 0.001);
    return smoothstep(threshold - aa, threshold + aa, field);
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn rot2(angle: f32) -> mat2x2<f32> {
    let s = sin(angle); let c = cos(angle);
    return mat2x2<f32>(c, s, -s, c);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p); let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash21(i), hash21(i + vec2(1.0, 0.0)), u.x), mix(hash21(i + vec2(0.0, 1.0)), hash21(i + vec2(1.0, 1.0)), u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var val = 0.0; var amp = 0.5; var freq = 1.0; var pp = p;
    for (var i = 0; i < 5; i++) {
        val += amp * vnoise(pp * freq);
        freq *= 2.1; amp *= 0.5; pp = pp * rot2(0.37);
    }
    return val;
}

fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * safe_div_f32(b - a, k, 0.0), 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

fn neon_glow(dist: f32, width: f32, bloom: f32) -> f32 {
    let core  = smoothstep(width, 0.0, dist);
    // P1-2: keep the bloom=0 case dark instead of producing NaN.
    let glow = exp(-dist * dist * safe_div_f32(1.0, bloom * bloom, 1.0e6));
    return core + glow * 0.6;
}

// ─── OKLCH COLOR SPACE CONVERSIONS ──────────────────────────────────────────
// WHY: To achieve Tahoe-parity blending gradients and glows, colors must be
// blended in a perceptually uniform color space rather than raw non-linear sRGB.
// CONTRACT: Inputs are vec3 float values representing either [R,G,B] in [0,1] or
// [L,C,H] where L in [0,1], C in [0,0.4], and H in [0,360].

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        return c / 12.92;
    }
    return pow((c + 0.055) / 1.055, 2.4);
}

fn linear_to_srgb(c: f32) -> f32 {
    let cl = clamp(c, 0.0, 1.0);
    if cl <= 0.0031308 {
        return 12.92 * cl;
    }
    return 1.055 * pow(cl, 1.0 / 2.4) - 0.055;
}

fn srgb_to_oklch(rgb: vec3<f32>) -> vec3<f32> {
    let r = srgb_to_linear(rgb.r);
    let g = srgb_to_linear(rgb.g);
    let b = srgb_to_linear(rgb.b);

    let l_raw = 0.41222146 * r + 0.53633255 * g + 0.051445995 * b;
    let m_raw = 0.2119035 * r + 0.6806995 * g + 0.10739696 * b;
    let s_raw = 0.08830246 * r + 0.28171885 * g + 0.6299787 * b;

    let l_cbrt = sign(l_raw) * pow(abs(l_raw), 1.0 / 3.0);
    let m_cbrt = sign(m_raw) * pow(abs(m_raw), 1.0 / 3.0);
    let s_cbrt = sign(s_raw) * pow(abs(s_raw), 1.0 / 3.0);

    let l = 0.21045426 * l_cbrt + 0.7936178 * m_cbrt - 0.004072047 * s_cbrt;
    let a = 1.9779985 * l_cbrt - 2.4285922 * m_cbrt + 0.4505937 * s_cbrt;
    let b_coord = 0.025904037 * l_cbrt + 0.78277177 * m_cbrt - 0.80867577 * s_cbrt;

    let c = sqrt(a * a + b_coord * b_coord);
    var h = atan2(b_coord, a) * 57.295779513;
    if h < 0.0 {
        h = h + 360.0;
    }
    return vec3<f32>(clamp(l, 0.0, 1.0), clamp(c, 0.0, 0.4), h);
}

fn oklch_to_srgb(lch: vec3<f32>) -> vec3<f32> {
    let h_rad = lch.z * 0.01745329251;
    let a = lch.y * cos(h_rad);
    let b = lch.y * sin(h_rad);

    let l = lch.x + 0.39633778 * a + 0.21580376 * b;
    let m = lch.x - 0.105561346 * a - 0.06385417 * b;
    let s = lch.x - 0.08948418 * a - 1.2914855 * b;

    let l_cubed = l * l * l;
    let m_cubed = m * m * m;
    let s_cubed = s * s * s;

    let r_lin = 4.0767417 * l_cubed - 3.3077116 * m_cubed + 0.23096994 * s_cubed;
    let g_lin = -1.268438 * l_cubed + 2.6097574 * m_cubed - 0.34131938 * s_cubed;
    let b_lin = -0.0041960863 * l_cubed - 0.7034186 * m_cubed + 1.7076147 * s_cubed;

    return vec3<f32>(linear_to_srgb_vec3(vec3<f32>(r_lin, g_lin, b_lin)));
}

fn heatmap_palette(t: f32) -> vec3<f32> {
    let low = vec3<f32>(0.0, 0.05, 0.2);
    let mid = theme.primary_neon.rgb;
    let high = theme.shatter_neon.rgb;
    return mix(mix(low, mid, smoothstep(0.0, 0.5, t)), high, smoothstep(0.5, 1.0, t));
}

fn rotX(a: f32) -> mat3x3<f32> {
    let s = sin(a); let c = cos(a);
    return mat3x3<f32>(vec3(1.0, 0.0, 0.0), vec3(0.0, c, s), vec3(0.0, -s, c));
}
fn rotY(a: f32) -> mat3x3<f32> {
    let s = sin(a); let c = cos(a);
    return mat3x3<f32>(vec3(c, 0.0, -s), vec3(0.0, 1.0, 0.0), vec3(s, 0.0, c));
}
fn rotZ(a: f32) -> mat3x3<f32> {
    let s = sin(a); let c = cos(a);
    return mat3x3<f32>(vec3(c, s, 0.0), vec3(-s, c, 0.0), vec3(0.0, 0.0, 1.0));
}

fn sd_sphere(p: vec3<f32>, s: f32) -> f32 { return length(p) - s; }
fn sd_box_3d(p: vec3<f32>, b: vec3<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
}
fn scene_sdf(p: vec3<f32>) -> f32 {
    let s1 = sd_sphere(p - vec3<f32>(0.0, 0.2 * sin(scene.time), 0.0), 0.4);
    let b1 = sd_box_3d(p - vec3<f32>(0.6, 0.0, 0.0), vec3<f32>(0.2, 0.2, 0.2));
    return smin(s1, b1, 0.1);
}
fn ray_march(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    var t = 0.0;
    for (var i = 0; i < 16; i++) {
        let d = scene_sdf(ro + rd * t);
        if (!is_finite_f32(d)) { break; }
        if d < 0.001 { return t; }
        if t > 20.0  { break; }
        // P1-2: a negative/zero SDF step must not stall the loop.
        t += max(d, 0.001);
    }
    return -1.0;
}
fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = vec2<f32>(0.001, 0.0);
    // P1-2: a zero gradient (e.g. a flat SDF region) must not yield NaN.
    return safe_normalize_vec3(vec3<f32>(
        scene_sdf(p + e.xyy) - scene_sdf(p - e.xyy),
        scene_sdf(p + e.yxy) - scene_sdf(p - e.yxy),
        scene_sdf(p + e.yyx) - scene_sdf(p - e.yyx)
    ), vec3<f32>(0.0, 0.0, 1.0));
}

// ─── Color Space Conversion ─────────────────────────────────────────────────

fn linear_to_srgb_vec3(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(linear_to_srgb(c.r), linear_to_srgb(c.g), linear_to_srgb(c.b));
}

fn srgb_to_linear_vec3(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

/// Apply output color space conversion. 0=sRGB(no-op), 1=Display P3, 2=AdobeRGB
fn apply_output_color_space(c: vec3<f32>, color_space: u32) -> vec3<f32> {
    if (color_space == 0u) { return c; }
    // For now, pass through. The actual conversion depends on the display's
    // native color space and should be handled by the swapchain or OS.
    // This hook allows future ICC profile-based transforms.
    return c;
}
