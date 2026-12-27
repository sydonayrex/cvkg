// P1-12 WASM variant — regenerated 2026-11-21 (P0-3).
// Derived from bloom.wgsl; kept in sync so composed WGSL validation
// covers the wasm target. t_diffuse is a single texture.
// Do not hand-edit: regenerate with scripts/validate_shaders.py --sync-wasm.

// Identity fragment shader for backdrop copies.
// Samples from the main scene texture (t_diffuse) to preserve the backdrop image.
@fragment
fn fs_copy(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sample from the scene texture (Group 0, index 0) instead of the environment texture.
    let color = textureSample(t_diffuse, s_diffuse, in.uv);
    return vec4<f32>(color.rgb, 1.0);
}

// Extract bright regions of the scene for bloom post-processing.
// Uses a luminance gate and soft threshold so ordinary UI surfaces do not
// bloom; only high-energy light/emissive pixels contribute above the gate.
const BLOOM_THRESHOLD: f32 = 0.8;

@fragment
fn fs_bloom_extract(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = textureSample(t_diffuse, s_diffuse, in.uv);
    let brightness = dot(color.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let excess = max(brightness - BLOOM_THRESHOLD, 0.0);
    if excess > 0.0 {
        return vec4<f32>(color.rgb * (excess / max(brightness, 1.0e-4)), 1.0);
    }
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

// The scene buffer stores display-referred colors (matching the software
// renderer), not linear light, so the composite pass must not apply ACES or a
// second gamma encode to ordinary UI colors.
//
// When the output format is an sRGB format the hardware applies linear->sRGB
// encoding on write. The composite pipeline overrides this constant to 1.0 so
// the shader pre-decodes its display-referred color and the hardware encode
// cancels it out, preserving the exact display value.
override OUTPUT_SRGB: f32 = 0.0;

// Composite fragment shader combining the base scene and the blurred bloom texture.
@fragment
fn fs_composite(in: VertexOutput) -> @location(0) vec4<f32> {
    let scene_color = textureSample(t_diffuse, s_diffuse, in.uv);
    let bloom_color = textureSample(t_env, s_env, in.uv);

    // Restrained bloom fusion: subtle glow instead of a full-screen haze.
    // SDR colors pass through unchanged so GPU gamma matches the software reference.
    var display_color = clamp(
        scene_color.rgb + (bloom_color.rgb * 0.30),
        vec3<f32>(0.0),
        vec3<f32>(1.0),
    );

    // Color-blindness simulation is applied to the final display-referred
    // composite image so it also affects bloom highlights.
    display_color = apply_color_blind(display_color);

    if (OUTPUT_SRGB > 0.5) {
        display_color = srgb_to_linear_vec3(display_color);
    }

    return vec4<f32>(display_color, 1.0);
}