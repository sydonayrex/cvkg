// P1-12 WASM variant — regenerated 2026-11-21 (P0-3).
// Derived from material_opaque.wgsl; kept in sync so composed WGSL validation
// covers the wasm target. in.tex_index is ignored; only texture slot 0 exists.
// Do not hand-edit: regenerate with scripts/validate_shaders.py --sync-wasm.

//! Material shader — Opaque/2D rendering path.
//! Handles all non-glass material modes: 0 (solid), 1 (neon), 2 (texture),
//! 3 (rounded), 4 (ellipse), 6 (text), 8 (glow), 9 (lightning), 10 (rune),
//! 12 (heatmap), 13 (PBR surface), 14 (raymarched reflections),
//! 15 (animated linear gradient), 16 (radial grad), 17 (stroke),
//! 18 (drop shadow), 19 (dashed), 20 (9-slice), 21 (raymarched cube).
//! Excludes: 7 (glass) — handled by material_glass.wgsl.



// --- Group 3: Gradient stop texture (for multi-stop gradients, material_id 30/31) ---
@group(3) @binding(0) var t_grad_stops: texture_2d<f32>;
@group(3) @binding(1) var s_grad_stops: sampler;

/// Sample a multi-stop gradient from the stop texture.
/// num_stops: number of gradient stops (max 32)
/// t: interpolation parameter [0, 1]
/// angle: angle in radians (used for linear gradient direction)
/// is_radial: true for radial gradient, false for linear
/// fallback_color: color to use if no stops are available
fn sample_gradient(
    num_stops: u32,
    t: f32,
    angle: f32,
    is_radial: bool,
    fallback_color: vec4<f32>,
) -> vec4<f32> {
    if num_stops == 0u {
        return fallback_color;
    }
    if num_stops == 1u {
        let stop0 = textureLoad(t_grad_stops, vec2<i32>(0, 0), 0);
        return vec4<f32>(stop0.rgb, 1.0);
    }

    let clamped_t = clamp(t, 0.0, 1.0);

    // Find the two surrounding stops and interpolate
    for (var i = 0u; i < 31u; i = i + 1u) {
        if i + 1u >= num_stops {
            break;
        }
        let stop_i = textureLoad(t_grad_stops, vec2<i32>(i32(i), 0), 0);
        let stop_j = textureLoad(t_grad_stops, vec2<i32>(i32(i + 1u), 0), 0);

        let pos_i = stop_i.a;
        let pos_j = stop_j.a;

        if clamped_t >= pos_i && clamped_t <= pos_j {
            let range = pos_j - pos_i;
            let local_t = select((clamped_t - pos_i) / range, 0.0, range <= 0.0);
            let c_i = vec4<f32>(stop_i.rgb, 1.0);
            let c_j = vec4<f32>(stop_j.rgb, 1.0);
            return mix(c_i, c_j, local_t);
        }
    }

    // Fallback: if t is beyond all stops, return the last stop
    let last_idx = num_stops - 1u;
    let last_stop = textureLoad(t_grad_stops, vec2<i32>(i32(last_idx), 0), 0);
    return vec4<f32>(last_stop.rgb, 1.0);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var color = in.color;
    let fw = length(vec2(dpdx(in.logical.x), dpdy(in.logical.y)));

    // ── High-Fidelity SDF Clipping ───────────────────────────────────────
    let p_clip_pos = in.clip.xy * scene.scale_factor;
    let p_clip_size = in.clip.zw * scene.scale_factor;
    let pixel_pos = in.clip_position.xy;

    let clip_d = sd_box(pixel_pos - (p_clip_pos + p_clip_size * 0.5), p_clip_size * 0.5);

    // Analytic AA widths (fwidth requires uniform control flow, so evaluate
    // every SDF/stroke/chamfer derivative before branching on material_id).
    let clip_w = aa_field_width(clip_d);
    var clip_alpha = aa_sdf_coverage(clip_d, clip_w);

    if (in.clip.z > 15000.0) { clip_alpha = 1.0; }
    color.a *= clip_alpha;

    let aa_half_size = in.size * 0.5;
    let aa_safe_half = max(aa_half_size, vec2<f32>(0.001));
    let aa_squircle_n = select(0.0, in.slice.y, in.slice.y > 1.5);
    let rect_d = select(
        sd_round_rect(in.logical - aa_half_size, aa_half_size - in.radius, in.radius),
        sd_squircle(in.logical - aa_half_size, aa_half_size, aa_squircle_n),
        aa_squircle_n > 1.5
    );
    let ellipse_d = length((in.logical - aa_half_size) / aa_safe_half) - 1.0;
    // Ellipse SDF is normalized by half-size; convert fw to the same units.
    let ellipse_w = max(fw / max(min(aa_safe_half.x, aa_safe_half.y), 1.0), 0.001);
    let stroke_thickness = max(in.slice.x, 1.0);
    let stroke_center_d = rect_d + stroke_thickness * 0.5;
    let rect_w = aa_field_width(rect_d);
    let stroke_w = aa_field_width(stroke_center_d);

    // Diagonal chamfer / geometric slice (Mjolnir Slice): analytic diagonal
    // coverage instead of a binary discard that breaks MSAA edge coverage.
    let slice_angle_rad = in.slice.x * 0.01745329251;
    let slice_normal_dir = vec2<f32>(cos(slice_angle_rad), sin(slice_angle_rad));
    let slice_d = dot(in.world_pos, slice_normal_dir) - in.slice.y;
    let slice_w = aa_field_width(slice_d);
    if (in.slice.z > 0.5) {
        color.a *= aa_sdf_coverage(slice_d, slice_w);
    }

    // SVG Path/Stroke Tracing Animation
    // Works for any non-glass material that has valid path length data (uv.y > 0)
    // and a tracing threshold set (slice.w < 0.999).
    // Restricted to material_id == 0u (excludes 7u (GLASS) indirectly) so it doesn't falsely discard radial gradients (16u) or other shapes.
    let trace_t = in.uv.x / max(in.uv.y, 0.0001);
    let trace_w = aa_field_width(trace_t);
    if (in.material_id == 0u && in.uv.y > 0.0 && in.slice.w < 0.999) {
        color.a *= aa_sdf_coverage(trace_t - in.slice.w, trace_w);
    }

    // Dashed came/stroke phase (derivative computed in uniform control flow).
    let dash_perimeter = (in.uv.x + in.uv.y) * max(in.size.x, in.size.y);
    let dash_period = max(in.slice.y, 1.0) + max(in.slice.z, 1.0);
    let dash_phase = (dash_perimeter + scene.time * 20.0) % dash_period;

    if in.material_id == 1u {
        // Neon Line
        color = in.color * 1.5;
    } else if in.material_id == 3u {
        // Rounded rect / squircle SDF mask: symmetric analytic coverage.
        color.a *= aa_sdf_coverage(rect_d, rect_w);
    } else if in.material_id == 4u {
        // Ellipse SDF mask: normalized field with derivative-matched width.
        color.a *= aa_sdf_coverage(ellipse_d, ellipse_w);
    } else if in.material_id == 8u {
        // Neon Glow (Gungnir)
        let center = in.size * 0.5;
        let dist = length(in.logical - center) / max(in.size.x, in.size.y);
        let glow = exp(-dist * 4.0) * 1.5;
        color = vec4<f32>(color.rgb * glow, color.a);
    } else if in.material_id == 9u {
        let d = length((in.uv - 0.5) * vec2<f32>(1.0, 4.0));
        color = theme.primary_neon * neon_glow(d, 0.01, 0.2);
    } else if in.material_id == 10u {
        let p = (in.uv - 0.5) * 2.0;
        let d = min(sd_segment(p, vec2(-0.5, -0.8), vec2(0.5, 0.8)), sd_segment(p, vec2(0.5, -0.8), vec2(-0.5, 0.8)));
        color = theme.rune_glow * neon_glow(d, 0.02, 0.15) * theme.rune_opacity;
    } else if in.material_id == 16u {
        // Radial Gradient Logic
        let dist = length(in.uv - 0.5) * 2.0;
        let t = clamp(dist, 0.0, 1.0);
        let end_color = vec4<f32>(in.slice.rgb, in.slice.a);
        color = mix(in.color, end_color, t);
    } else if in.material_id == 17u {
        // Lead-came / stroke band with derivative-matched analytic coverage.
        color.a *= aa_band_coverage(stroke_center_d, stroke_thickness * 0.5, stroke_w);
    } else if in.material_id == 19u {
        // Dashed came/stroke: analytic AA on both the band and dash ends.
        let band_alpha = aa_band_coverage(stroke_center_d, stroke_thickness * 0.5, stroke_w);
        let dash_alpha = aa_sdf_coverage(dash_phase - max(in.slice.y, 1.0), max(fw, 0.5));
        color.a *= band_alpha * dash_alpha;
    } else if in.material_id == 2u || in.material_id == 6u {
        let tex_color = textureSampleLevel(t_diffuse, s_diffuse, in.uv, 0.0);
        if in.material_id == 6u {
            // Apply subpixel typography (LCD horizontal masking) by blending each subpixel component independently.
            // CONTRACT: If the texture contains a subpixel coverage mask (RenderMode::Subpixel), we blend color
            // channels using the mask's RGB components. For grayscale, tex_color.rgb is vec3(1.0) and tex_color.a is alpha.
            color = vec4<f32>(in.color.rgb * tex_color.rgb, in.color.a * tex_color.a);
        } else {
            color *= tex_color;
        }
    } else if in.material_id == 12u {
        let val = textureSampleLevel(t_diffuse, s_diffuse, in.uv, 0.0).r;
        color = vec4<f32>(heatmap_palette(val), in.color.a);
    } else if in.material_id == 20u {
        let tex_color = textureSampleLevel(t_diffuse, s_diffuse, in.uv, 0.0);
        color *= tex_color;
    } else if in.material_id == 15u {
        // ── Mode 15: Animated Linear Gradient ──
        // Rotates a linear gradient across the element based on elapsed time to create dynamic flow.
        let angle = in.uv.x + scene.time * 0.5;
        let t = dot(in.logical / in.size - 0.5, vec2(cos(angle), sin(angle))) + 0.5;
        let end_color = vec4<f32>(in.slice.rgb, in.color.a);
        color = mix(in.color, end_color, clamp(t, 0.0, 1.0));
    } else if in.material_id == 30u {
        // ── Mode 30: Multi-stop Linear Gradient ──
        // Computes linear interpolation parameter from UV and angle (stored in slice.x).
        let grad_angle = in.slice.x;
        let num_stops = u32(in.slice.y);
        let dir = vec2<f32>(cos(grad_angle), sin(grad_angle));
        let t_val = dot(in.uv - 0.5, dir) + 0.5;
        color = sample_gradient(num_stops, t_val, grad_angle, false, in.color);
    } else if in.material_id == 31u {
        // ── Mode 31: Multi-stop Radial Gradient ──
        // Computes radial interpolation parameter from UV distance to center.
        let num_stops = u32(in.slice.y);
        let t_val = length(in.uv - 0.5) * 2.0;
        color = sample_gradient(num_stops, t_val, 0.0, true, in.color);
    } else if in.material_id == 18u {
        // ── Mode 18: Drop Shadow ──
        // Renders a soft drop shadow outside the margins of the rounded rectangle using smoothstep of the SDF.
        let margin = in.uv.x;
        let blur = max(in.uv.y, 1.0);
        let original_size = in.size - 2.0 * margin;
        let half_size = original_size * 0.5;
        let p = in.logical - margin - half_size;
        let d = sd_round_rect(p, half_size - in.radius, in.radius);
        color.a *= smoothstep(blur, 0.0, d);
    } else if in.material_id == 13u {
        // ── Mode 13: 3D Surface — Basic PBR Lighting ──
        // Simulates realistic lighting on a 3D surface mesh using diffuse, specular, fresnel reflection, and fog depth cues.
        let metallic = in.slice.x;
        let roughness = in.slice.y;
        let opacity  = in.slice.z;
        let n = normalize(in.normal);
        let light_dir = normalize(scene.light_direction);
        let light_color = scene.light_color;
        let n_dot_l = max(dot(n, light_dir), 0.0);
        let diffuse = n_dot_l * light_color;
        let view_dir = normalize(scene.camera_pos - in.world_pos_3d);
        let half_dir = normalize(light_dir + view_dir);
        let n_dot_h = max(dot(n, half_dir), 0.0);
        let shininess = mix(8.0, 256.0, 1.0 - roughness);
        let spec = pow(n_dot_h, shininess) * light_color;
        let f0 = mix(vec3<f32>(0.04), in.color.rgb, metallic);
        let fresnel = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - max(dot(n, -view_dir), 0.0), 5.0);
        let ambient = scene.ambient_color.rgb * scene.ambient_color.w;
        var lit_color = in.color.rgb * (ambient + diffuse);
        lit_color += spec * mix(vec3<f32>(1.0), in.color.rgb, metallic) * fresnel;
        let depth = in.clip_position.z;
        let fog_factor = clamp(1.0 - depth * 0.0005, 0.7, 1.0);
        lit_color *= fog_factor;
        color = vec4<f32>(lit_color, in.color.a * opacity);
    } else if in.material_id == 14u {
        // ── Mode 14: Raymarched Reflections ──
        // Renders reflections by marching a ray through a procedural 3D scene and computing lighting/reflection vectors.
        let ro = vec3<f32>(in.uv.x - 0.5, in.uv.y - 0.5, -2.0);
        let rd = normalize(vec3<f32>(in.uv.x - 0.5, in.uv.y - 0.5, 1.0));
        let t = ray_march(ro, rd);
        if t > 0.0 {
            let p = ro + rd * t;
            let n = calc_normal(p);
            let light_dir = normalize(vec3<f32>(1.0, 1.0, -1.0));
            let diff = max(dot(n, light_dir), 0.2);
            let ref_rd = reflect(rd, n);
            let ref_t = ray_march(p + n * 0.01, ref_rd);
            var reflection_color = vec3<f32>(0.05, 0.05, 0.1);
            if ref_t > 0.0 { reflection_color = mix(theme.primary_neon.rgb, theme.shatter_neon.rgb, 0.5); }
            color = vec4<f32>(mix(in.color.rgb * diff, reflection_color, 0.3), 1.0);
        } else { discard; }
    } else if in.material_id == 21u {
        // ── Mode 21: Raymarched Cube ──
        // Procedurally raymarches a rotating 3D box, applying specular lighting and rim lighting.
        let uv_local = (in.uv - 0.5) * 2.0;
        let ro = vec3<f32>(0.0, 0.0, -2.5);
        let rd = normalize(vec3<f32>(uv_local.x, uv_local.y, 1.5));
        let m = rotX(in.slice.x) * rotY(in.slice.y) * rotZ(in.slice.z);
        var t = 0.0;
        var hit = false;
        var d = 0.0;
        for (var i = 0; i < 16; i++) {
            let p = m * (ro + rd * t);
            d = sd_box_3d(p, vec3(0.5, 0.5, 0.5));
            if d < 0.001 { hit = true; break; }
            t += d;
            if t > 5.0 { break; }
        }
        if hit {
            let p = m * (ro + rd * t);
            let eps = vec2(0.001, 0.0);
            let n = normalize(vec3(
                sd_box_3d(p + eps.xyy, vec3(0.5)) - sd_box_3d(p - eps.xyy, vec3(0.5)),
                sd_box_3d(p + eps.yxy, vec3(0.5)) - sd_box_3d(p - eps.yxy, vec3(0.5)),
                sd_box_3d(p + eps.yyx, vec3(0.5)) - sd_box_3d(p - eps.yyx, vec3(0.5))
            ));
            let light_dir = normalize(vec3(1.0, 1.0, -2.0));
            let diff = max(dot(n, light_dir), 0.1);
            let rim = pow(1.0 - max(dot(n, -rd), 0.0), 3.0) * 0.5;
            color = vec4<f32>(in.color.rgb * diff + rim, in.color.a);
        } else {
            discard;
        }
    } else if in.material_id == 30u {
        // ── Mode 30: Multi-stop Linear Gradient ──
        // Gradient stops are stored in t_grad_stops: RGB = color, A = position (0-1).
        // in.slice.x = angle in radians, in.slice.y = num_stops.
        let num_stops = u32(in.slice.y);
        let angle = in.slice.x;
        let dir = vec2<f32>(cos(angle), sin(angle));
        let t = dot(in.uv - 0.5, dir) + 0.5;
        color = sample_gradient(num_stops, t, angle, false, in.color);
    } else if in.material_id == 31u {
        // ── Mode 31: Multi-stop Radial Gradient ──
        // Gradient stops are stored in t_grad_stops: RGB = color, A = position (0-1).
        // in.slice.x = unused, in.slice.y = num_stops.
        let num_stops = u32(in.slice.y);
        let t = length(in.uv - 0.5) * 2.0;
        color = sample_gradient(num_stops, t, 0.0, true, in.color);
    }

    // Rage effect (applied to all opaque modes)
    let rage = scene.berzerker_rage;
    if rage > 0.05 {
        let noise_coord = in.logical * 0.05 + vec2(scene.time * 0.5);
        let n = fbm(noise_coord);
        let pulse = 0.5 + 0.5 * sin(scene.time * 10.0 * rage);
        let rage_color = mix(theme.ember_core, theme.shatter_neon, pulse * 0.3);
        let original_alpha = color.a;
        color = mix(color, rage_color, n * rage * 0.7);
        color.a = original_alpha;
        if rage > 0.8 {
            color.r *= 1.1;
            color.b *= 0.9;
        }
    }

    if color.a <= 0.0 { discard; }
    return color;
}

/// Apply battle-worn surface damage: scratches, cracks, burn marks.
/// damage_level: [0.0, 1.0] — 0 = pristine, 1 = heavily damaged.
/// damage_seed: per-component random seed for variation.
/// w: caller-supplied screen-space derivative width (`max(fwidth(noise),
///    0.001)`) of the procedural noise field, computed in uniform control flow.
fn worn_surface(
    uv: vec2<f32>,
    base_color: vec4<f32>,
    damage_level: f32,
    damage_seed: f32,
    w: f32,
) -> vec4<f32> {
    var color = base_color;

    // Scratches: high-frequency noise along a directional gradient
    let scratch_dir = normalize(vec2(0.7, 0.3) + vec2(damage_seed * 0.2, damage_seed * 0.15));
    let scratch_uv = vec2(dot(uv, scratch_dir), dot(uv, vec2(-scratch_dir.y, scratch_dir.x)));
    let scratch = fbm(scratch_uv * 80.0 + damage_seed * 10.0);
    let scratch_mask = aa_threshold_coverage(scratch, 0.75, w) * damage_level;

    // Cracks: larger, branching fractures
    let crack_n = fbm(uv * 12.0 + damage_seed * 7.0);
    let crack_mask = aa_threshold_coverage(crack_n, 0.705, w) * damage_level * 0.6;

    // Burn marks: radial dark patches
    let burn_center = vec2(fract(damage_seed * 3.7), fract(damage_seed * 5.3));
    let burn_dist = distance(uv, burn_center);
    let burn_mask = (1.0 - aa_threshold_coverage(burn_dist, 0.3, w)) * damage_level * vnoise(uv * 5.0) * 0.7;

    // Apply: scratches lighten (exposed metal), cracks and burns darken
    let new_rgb = color.rgb + vec3<f32>(scratch_mask * 0.25 - crack_mask * 0.4 - burn_mask * 0.5);
    color = vec4<f32>(new_rgb, color.a);

    return color;
}
