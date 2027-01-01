//! Compute-subdivision tessellation tests: exact counts, shared-edge cracks,
//! displacement, normals, and UVs. wgpu has no classic hull shader, so this
//! uses compute subdivision (a compute grid is NOT counted as a mesh-shader
//! pass).

use cvkg_gpu_harness::gpu::{Harness, expect_no_validation_error};
use cvkg_gpu_harness::reference;

const SHADER: &str = r#"
struct Vtx {
    p0: vec4<f32>, // xyz position, w = u
    p1: vec4<f32>, // xyz normal,   w = v
    p2: vec4<f32>, // xyz tangent,  w = 0
    p3: vec4<f32>, // xyz bitangent,w = 0
};

struct Params {
    factor: u32,
    origin_x: f32,
    origin_z: f32,
    extent: f32,
    amplitude: f32,
};
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage, read_write> verts: array<Vtx>;
@group(0) @binding(2) var<storage, read_write> tris: array<u32>;

@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let n = p.factor;
    let i = gid.x;
    let j = gid.y;
    if (i > n || j > n) { return; }
    let u = f32(i) / f32(n);
    let v = f32(j) / f32(n);
    let x = p.origin_x + u * p.extent;
    let z = p.origin_z + v * p.extent;
    let two_pi = 6.28318530717958;
    let y = p.amplitude * sin(two_pi * x) * sin(two_pi * z);
    let dx = p.amplitude * two_pi * cos(two_pi * x) * sin(two_pi * z);
    let dz = p.amplitude * two_pi * sin(two_pi * x) * cos(two_pi * z);
    let normal = normalize(vec3<f32>(-dx, 1.0, -dz));
    let tangent = normalize(vec3<f32>(1.0, dx, 0.0));
    let bitangent = normalize(cross(normal, tangent));
    let idx = j * (n + 1u) + i;
    verts[idx] = Vtx(
        vec4<f32>(x, y, z, u),
        vec4<f32>(normal, v),
        vec4<f32>(tangent, 0.0),
        vec4<f32>(bitangent, 0.0),
    );
    // Emit two triangles per cell: (i,j),(i+1,j),(i,j+1) and (i+1,j),(i+1,j+1),(i,j+1).
    if (i < n && j < n) {
        let base = (j * n + i) * 6u;
        let a = j * (n + 1u) + i;
        let b = a + 1u;
        let c = a + (n + 1u);
        let d = c + 1u;
        tris[base + 0u] = a;
        tris[base + 1u] = b;
        tris[base + 2u] = c;
        tris[base + 3u] = b;
        tris[base + 4u] = d;
        tris[base + 5u] = c;
    }
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vtx {
    p0: [f32; 4],
    p1: [f32; 4],
    p2: [f32; 4],
    p3: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    factor: u32,
    origin_x: f32,
    origin_z: f32,
    extent: f32,
    amplitude: f32,
    _pad: [u32; 3],
}

struct Patch {
    verts: Vec<Vtx>,
    tris: Vec<u32>,
    factor: u32,
}

fn subdivide(harness: &Harness, factor: u32, origin_x: f32, origin_z: f32, amplitude: f32) -> Patch {
    let extent = 1.0f32;
    let n = factor;
    let vert_bytes = ((n + 1) * (n + 1)) as usize * std::mem::size_of::<Vtx>();
    let tri_bytes = (n * n) as usize * 6 * 4;

    let params = Params { factor, origin_x, origin_z, extent, amplitude, _pad: [0; 3] };
    let uniform = harness.uniform("tess-params", &params);
    let vbuf = harness.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tess-verts"),
        size: vert_bytes as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let tbuf = harness.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("tess-tris"),
        size: tri_bytes as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let layout = harness.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tess-bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });
    let bg = harness.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("tess-bg"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: vbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: tbuf.as_entire_binding() },
        ],
    });
    let module = harness.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("tess"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = harness.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("tess-pipeline"),
        layout: Some(&harness.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tess-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        })),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    expect_no_validation_error(harness, "tess-subdivide", || {
        let mut encoder = harness
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("tess") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("tess-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups(n + 1, n + 1, 1);
        }
        harness.queue.submit(Some(encoder.finish()));
    });

    let verts = harness
        .read_storage(&vbuf, vert_bytes as u64)
        .chunks_exact(std::mem::size_of::<Vtx>())
        .map(|c| *bytemuck::from_bytes::<Vtx>(c))
        .collect();
    let tris = harness
        .read_storage(&tbuf, tri_bytes as u64)
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    harness.poll();
    Patch { verts, tris, factor }
}

#[test]
fn tessellation_counts_and_cracks() {
    let Some(harness) = Harness::new() else {
        eprintln!("[gpu-guard] skipping tessellation: no adapter");
        return;
    };
    let a = subdivide(&harness, 4, 0.0, 0.0, 0.05);
    let b = subdivide(&harness, 8, 1.0, 0.0, 0.05);
    assert_eq!(a.verts.len(), 25);
    assert_eq!(a.tris.len(), 2 * 4 * 4 * 3);
    assert_eq!(b.verts.len(), 81);

    // Shared-edge crack: patch A right edge vs patch B left edge.
    let n_a = 4u32;
    let n_b = 8u32;
    for k in 0..=n_a {
        let va = a.verts[(k * (n_a + 1) + n_a) as usize];
        let vb = b.verts[(2 * k * (n_b + 1)) as usize];
        let gap = ((va.p0[0] - vb.p0[0]).powi(2)
            + (va.p0[1] - vb.p0[1]).powi(2)
            + (va.p0[2] - vb.p0[2]).powi(2))
        .sqrt();
        assert!(gap < 1e-5, "crack at k={k}: gap={gap}");
    }

    // Displacement error vs analytic.
    for v in &a.verts {
        let want = reference::height(v.p0[0] as f64, v.p0[2] as f64, 0.05) as f32;
        let err = (v.p0[1] - want).abs();
        assert!(err < 1e-4, "displacement error {err}");
    }

    // Normal angular error vs CPU finite differences.
    let mut sum = 0.0f64;
    let mut max = 0.0f64;
    for v in &a.verts {
        let want = reference::height_normal(v.p0[0] as f64, v.p0[2] as f64, 0.05);
        let got = [v.p1[0] as f64, v.p1[1] as f64, v.p1[2] as f64];
        let c = reference::dot(want, got).clamp(-1.0, 1.0);
        let deg = c.acos().to_degrees();
        sum += deg;
        max = max.max(deg);
    }
    let mean = sum / a.verts.len() as f64;
    assert!(mean < 0.5, "mean normal error {mean}°");
    assert!(max < 2.0, "max normal error {max}°");

    // UVs at the edge match, and tangent handedness is right-handed.
    for k in 0..=n_a {
        let v = a.verts[(k * (n_a + 1) + n_a) as usize];
        assert!((v.p0[3] - 1.0).abs() < 1e-6, "edge u should be 1");
        assert!((v.p1[3] - (k as f32 / n_a as f32)).abs() < 1e-6, "edge v mismatch");
    }
    for v in &a.verts {
        let t = [v.p2[0] as f64, v.p2[1] as f64, v.p2[2] as f64];
        let b = [v.p3[0] as f64, v.p3[1] as f64, v.p3[2] as f64];
        let nrm = [v.p1[0] as f64, v.p1[1] as f64, v.p1[2] as f64];
        let h = reference::cross(t, b);
        assert!(reference::dot(h, nrm) > 0.0, "left-handed tangent frame");
    }
}
