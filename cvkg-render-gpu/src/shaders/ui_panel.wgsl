// Instanced SDF UI panel shader: flat matte, smoked glass, and liquid-ceramic
// glaze (material IDs 0/1/2), with fwidth analytic AA, soft drop shadow,
// emissive rim, and low-frequency viscous glaze sheen.
//
// Mirrors `cvkg_render_software::pbr3d::rasterize_sdf_panel` and the
// `UiPanelInstance` / `Globals` layout from
// `plans/rust_wgpu_cyberpunk_ide_architecture_guide.md`.

struct Globals {
    screen_size: vec2<f32>,  // logical pixels (matches canvas coordinate space)
    pointer_pos: vec2<f32>,  // logical pixels
    pointer_vel: vec2<f32>,  // normalized velocity per frame
    exposure: f32,
    ceramic_viscosity: f32,
    color_grade: vec4<f32>,  // [hue_shift, brightness, contrast, _pad]
};

struct PanelInput {
    @location(0) rect: vec4<f32>,         // x, y, w, h in logical pixels
    @location(1) radii: vec4<f32>,        // tl, tr, br, bl
    @location(2) fill_color: vec4<f32>,
    @location(3) border_color: vec4<f32>, // alpha > 1.0 triggers bloom
    @location(4) params: vec4<f32>,       // [border_w, shadow_blur, material_id, opacity]
    @location(5) glaze: vec4<f32>,        // [wave_amp, wave_freq, spec_power, _pad]
};

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) radii: vec4<f32>,
    @location(3) fill_color: vec4<f32>,
    @location(4) border_color: vec4<f32>,
    @location(5) params: vec4<f32>,
    @location(6) glaze: vec4<f32>,
    @location(7) uv: vec2<f32>,
    @location(8) panel_origin: vec2<f32>,
    @location(9) panel_size: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;

@vertex
fn vs_main(
    @builtin(vertex_index) vid: u32,
    inst: PanelInput,
) -> VertexOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let pad = max(inst.params.y, 1.0) + 4.0;
    let c = corners[vid];
    let size = inst.rect.zw;
    let expanded = size + vec2<f32>(pad * 2.0);
    let pixel_pos = inst.rect.xy - vec2<f32>(pad) + c * expanded;
    let ndc = (pixel_pos / max(globals.screen_size, vec2<f32>(1.0))) * 2.0 - 1.0;

    var out: VertexOut;
    out.pos = vec4<f32>(ndc.x, -ndc.y, 0.0, 1.0);
    out.half_size = size * 0.5;
    out.local_pos = pixel_pos - (inst.rect.xy + out.half_size);
    out.radii = inst.radii;
    out.fill_color = inst.fill_color;
    out.border_color = inst.border_color;
    out.params = inst.params;
    out.glaze = inst.glaze;
    out.uv = (pixel_pos - inst.rect.xy) / max(size, vec2<f32>(1.0));
    out.panel_origin = inst.rect.xy;
    out.panel_size = max(size, vec2<f32>(1.0));
    return out;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: vec4<f32>) -> f32 {
    var rad = r.x;
    if (p.x > 0.0) {
        rad = select(r.y, r.z, p.y > 0.0);
    } else {
        rad = select(r.x, r.w, p.y > 0.0);
    }
    rad = max(rad, 0.0);
    let q = abs(p) - b + vec2<f32>(rad);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rad;
}

fn apply_grade(color: vec3<f32>, grade: vec4<f32>) -> vec3<f32> {
    // Brightness/contrast in working space first (guarded against shadow
    // crushing), then constrained hue rotation around the luminance axis.
    let contrast = clamp(grade.z, 0.5, 2.0);
    let brightness = clamp(grade.y, 0.25, 2.0);
    var c = max((color - 0.18) * contrast + 0.18, vec3<f32>(0.0)) * brightness;
    let angle = grade.x;
    if (abs(angle) > 0.0001) {
        let k = vec3<f32>(0.57735);
        let sin_a = sin(angle);
        let cos_a = cos(angle);
        c = c * cos_a + cross(k, c) * sin_a + k * dot(k, c) * (1.0 - cos_a);
    }
    return max(c, vec3<f32>(0.0));
}

fn aces_filmic(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

// Low-frequency horizontal viscous glaze height field. Higher viscosity
// slows the phase drift so the meniscus reads as thick glaze, not ripples.
fn glaze_height(x: f32, y: f32, amp: f32, freq: f32, viscosity: f32) -> f32 {
    let visc = clamp(viscosity, 0.15, 0.99);
    let phase = (1.0 - visc) * 0.8;
    return amp * (
        0.65 * sin(x * freq + y * freq * 0.25 + phase)
        + 0.35 * cos(x * freq * 1.65 - y * freq * 0.30 + phase * 0.5)
    );
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // Derivative widths computed in uniform control flow (WGSL derivative rule).
    let dist = sd_rounded_box(in.local_pos, in.half_size, in.radii);
    let aa = max(fwidth(dist), 1.0);
    let border_w = max(in.params.x, 0.25);
    let shadow_blur = max(in.params.y, 1.0);
    let material_id = i32(in.params.z + 0.5);
    let opacity = in.params.w;

    let fill_mask = 1.0 - smoothstep(-aa, aa, dist);
    let border_mask = smoothstep(-border_w - aa, -border_w + aa, dist) * fill_mask;
    let shadow_mask = (1.0 - smoothstep(0.0, shadow_blur, dist)) * (1.0 - fill_mask);

    var surface = in.fill_color.rgb;
    let light_dir = normalize(vec3<f32>(-0.30, -0.60, 0.74));
    let half_vec = normalize(light_dir + vec3<f32>(0.0, 0.0, 1.0));

    if (material_id == 0) {
        // Flat matte with a gentle top-down sheen.
        let sheen = (1.0 - in.uv.y) * 0.018;
        surface += vec3<f32>(sheen * 0.4, sheen * 0.8, sheen);
    } else if (material_id == 1) {
        // Thick obsidian-slate glass: directional top-left light transport,
        // deep inner-edge Fresnel glow, and a soft volumetric wash.
        let top_sheen = pow(1.0 - in.uv.y, 2.0) * 0.075;
        let side_wash = pow(1.0 - in.uv.x, 2.0) * 0.030;
        surface += vec3<f32>(0.22, 0.62, 0.78) * top_sheen
            + vec3<f32>(0.18, 0.52, 0.68) * side_wash;
        let depth = max(-dist, 0.0);
        let inner_bevel = pow(1.0 - clamp(depth / 14.0, 0.0, 1.0), 3.0);
        let dir_bias = 0.55 + 0.45 * clamp(1.0 - in.uv.y, 0.0, 1.0);
        surface += in.border_color.rgb * inner_bevel * dir_bias * 0.30;
        let volume = pow(1.0 - clamp(in.uv.y / 0.65, 0.0, 1.0), 3.0) * 0.035;
        surface += vec3<f32>(0.25, 0.75, 1.0) * volume;
    } else {
        // Liquid-ceramic glaze: soft heightfield normal (2x slope), clamped
        // specular/Fresnel, normalized low-frequency meniscus sheen, and a
        // subtle pointer-reactive displacement damped by viscosity/velocity.
        let amp = in.glaze.x;
        let freq = in.glaze.y;
        let spec_power = max(in.glaze.z, 8.0);
        let visc = clamp(globals.ceramic_viscosity, 0.15, 0.99);
        let eps = 1.0;
        // Pointer influence follows recent motion, not elapsed session time:
        // zero velocity yields zero displacement so the glaze never fades out.
        // Map pointer into this panel's local UV space so glaze reacts only
        // when the pointer is near this panel (not a bogus offset from 0,0).
        let pointer_uv = (globals.pointer_pos - in.panel_origin) / in.panel_size;
        let pointer_inside = step(0.0, pointer_uv.x) * step(pointer_uv.x, 1.0)
            * step(0.0, pointer_uv.y) * step(pointer_uv.y, 1.0);
        let pointer_dist = length((in.uv - pointer_uv) * vec2<f32>(2.0, 1.0));
        let speed = clamp(length(globals.pointer_vel), 0.0, 1.0);
        let pointer_w = exp(-pointer_dist * 6.0) * (1.0 - visc) * speed * pointer_inside;
        let h = glaze_height(in.local_pos.x, in.local_pos.y, amp, freq, visc)
            * (1.0 - in.uv.y * 0.35)
            + pointer_w * 0.25;
        let hx = (glaze_height(in.local_pos.x + eps, in.local_pos.y, amp, freq, visc)
                - glaze_height(in.local_pos.x - eps, in.local_pos.y, amp, freq, visc)) * 0.5;
        let hy = (glaze_height(in.local_pos.x, in.local_pos.y + eps, amp, freq, visc)
                - glaze_height(in.local_pos.x, in.local_pos.y - eps, amp, freq, visc)) * 0.5;
        let n = normalize(vec3<f32>(-hx * 1.0, -hy * 1.0, 1.0));
        let ndotl = max(dot(n, light_dir), 0.0);
        let spec = clamp(pow(max(dot(n, half_vec), 0.0), spec_power), 0.0, 0.18);
        let fresnel = clamp(pow(1.0 - max(n.z, 0.0), 3.0), 0.0, 0.16);
        let glaze = vec3<f32>(0.04, 0.16, 0.20);
        surface = mix(surface, glaze, 0.65)
            + vec3<f32>(0.55, 0.95, 1.0) * (spec * 0.24 + fresnel * 0.12 + h * 0.006)
            + in.fill_color.rgb * ndotl * 0.45;
        // Wide continuous meniscus sheen; normalized by a 1.0 reference amp.
        let norm_amp = clamp(amp, 0.0, 1.0);
        let sheen = (0.5 + 0.5 * sin(in.uv.x * 3.2))
            * pow(1.0 - in.uv.y, 2.0) * norm_amp;
        // Broad continuous liquid-ceramic meniscus: one smooth sinusoidal
        // light band with Gaussian falloff (no discrete lines).
        let wave_y = 0.62 + 0.12 * sin(in.uv.x * 7.5 + 0.6);
        let dy = (in.uv.y - wave_y) / 0.26;
        let meniscus = exp(-dy * dy) * norm_amp * 0.10;
        surface += vec3<f32>(0.025, 0.085, 0.110) * sheen
            + vec3<f32>(0.35, 0.78, 1.0) * meniscus;
    }

    let graded = apply_grade(surface, globals.color_grade);
    let rim = clamp(in.border_color.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let final_rgb = mix(graded, rim, border_mask);
    let shadow_a = shadow_mask * min(in.border_color.a, 0.55) * opacity * 0.55;
    let shadow_rgb = rim * 0.35;
    let panel_a = fill_mask * opacity;
    let panel_rgb = aces_filmic(final_rgb * max(globals.exposure, 0.5));
    // Straight-alpha Porter-Duff over for ALPHA_BLENDING target: panel over shadow.
    let out_a = panel_a + shadow_a * (1.0 - panel_a);
    let out_rgb = (panel_rgb * panel_a + shadow_rgb * shadow_a * (1.0 - panel_a))
        / max(out_a, 0.0001);
    return vec4<f32>(out_rgb, out_a);
}
