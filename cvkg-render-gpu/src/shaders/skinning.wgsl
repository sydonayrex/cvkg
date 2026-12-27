// Shader: skinning.wgsl
// Purpose: GPU-side vertex skinning and morph target blend shape interpolation.
//
// Bind Group 0: src_vertices (SkinnedVertex input) → dst_vertices (SkinnedOutput)
// The compute shader applies bone transforms to position and normal.
// UV, color, tangent are carried in a separate static buffer and read by the
// PBR vertex shader directly — they do not pass through the skinning compute.

struct SkinnedVertex {
    position: vec3<f32>,
    _pad_pos: f32,
    normal: vec3<f32>,
    _pad_norm: f32,
    joint_indices: vec4<u32>,
    joint_weights: vec4<f32>,
    uv: vec2<f32>,
    _pad2: vec2<f32>,
    color: vec4<f32>,
    tangent: vec4<f32>,
};

// Four vec4 rows = 64 bytes packed exactly like Rust `Vertex3D`:
//   row0 = position.xyz | normal.x
//   row1 = normal.yz | uv.xy
//   row2 = color.rgba
//   row3 = tangent.xyzw
// Using vec4 members avoids WGSL's 16-byte vec3 storage alignment padding,
// which would otherwise not match the packed vertex-buffer layout.
struct SkinnedOutput {
    row0: vec4<f32>,
    row1: vec4<f32>,
    row2: vec4<f32>,
    row3: vec4<f32>,
};

// Bind Group 0: Mesh geometry data.
@group(0) @binding(0) var<storage, read> src_vertices: array<SkinnedVertex>;
@group(0) @binding(1) var<storage, read_write> dst_vertices: array<SkinnedOutput>;

// Bind Group 1: Skeletal joint matrices.
@group(1) @binding(0) var<storage, read> joint_matrices: array<mat4x4<f32>>;

// Bind Group 2: Morph Target displacement buffers (reserved).
@group(2) @binding(0) var<storage, read> morph_positions: array<vec3<f32>>;
@group(2) @binding(1) var<uniform> morph_weights: vec4<f32>;

fn identity_mat4() -> mat4x4<f32> {
    return mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0)
    );
}

fn joint_matrix(index: u32) -> mat4x4<f32> {
    if (index >= arrayLength(&joint_matrices)) {
        return identity_mat4();
    }
    return joint_matrices[index];
}

// Compute shader entry point to perform skeletal evaluation.
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let idx = global_id.x;
    if (idx >= arrayLength(&src_vertices)) {
        return;
    }

    let input = src_vertices[idx];

    // 1. Interpolate morph targets
    var position = input.position;
    var normal = input.normal;

    // Add morph target displacements scaled by active weights
    let morph_offset = idx * 2u;
    if (morph_offset + 1u < arrayLength(&morph_positions)) {
        position += morph_positions[morph_offset] * morph_weights.x;
        position += morph_positions[morph_offset + 1u] * morph_weights.y;
    }

    // 2. Perform skeletal skinning blend. Guard out-of-range joint indices
    // and zero-weight vertices with an identity fallback so a malformed mesh
    // does not collapse every vertex to the origin.
    let weight_sum = dot(input.joint_weights, vec4<f32>(1.0));
    var bone_matrix = identity_mat4();
    if (weight_sum > 1.0e-6) {
        bone_matrix =
            joint_matrix(input.joint_indices.x) * input.joint_weights.x +
            joint_matrix(input.joint_indices.y) * input.joint_weights.y +
            joint_matrix(input.joint_indices.z) * input.joint_weights.z +
            joint_matrix(input.joint_indices.w) * input.joint_weights.w;
    }

    let skinned_pos = bone_matrix * vec4<f32>(position, 1.0);

    // NOTE: For correct normal transformation under non-uniform scaling, we should use the
    // inverse-transpose of the bone matrix. However, WGSL doesn't have a built-in matrix inverse.
    // The current approach (using the bone matrix directly) is correct for uniform scaling.
    // For non-uniform scaling, normals will be slightly distorted. A future improvement could
    // precompute inverse-transpose matrices on the CPU and pass them as a separate buffer.
    let skinned_norm = (bone_matrix * vec4<f32>(normal, 0.0)).xyz;
    let norm_len = length(skinned_norm);
    var out_normal = vec3<f32>(0.0, 0.0, 1.0);
    if (norm_len > 1.0e-6) {
        out_normal = skinned_norm / norm_len;
    }

    dst_vertices[idx].row0 = vec4<f32>(skinned_pos.xyz, out_normal.x);
    dst_vertices[idx].row1 = vec4<f32>(out_normal.y, out_normal.z, input.uv.x, input.uv.y);
    dst_vertices[idx].row2 = input.color;
    dst_vertices[idx].row3 = input.tangent;
}
