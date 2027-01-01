//! SDF raymarching: compute march vs closed-form intersection.

use cvkg_gpu_harness::gpu::{Harness, expect_no_validation_error};
use cvkg_gpu_harness::reference;

const SHADER: &str = r#"
struct Ray {
    origin: vec3<f32>,
    _pad0: f32,
    dir: vec3<f32>,
    _pad1: f32,
};
struct Params {
    max_steps: u32,
    epsilon: f32,
    max_dist: f32,
    _pad: u32,
};
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var<storage, read> rays: array<Ray>;
@group(0) @binding(2) var<storage, read_write> hits: array<vec4<f32>>; // t, nxyz

fn sd_sphere(pt: vec3<f32>, c: vec3<f32>, r: f32) -> f32 {
    return length(pt - c) - r;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= arrayLength(&rays)) { return; }
    let r = rays[idx];
    var t = 0.0;
    var hit = -1.0;
    for (var i = 0u; i < p.max_steps; i = i + 1u) {
        let pt = r.origin + r.dir * t;
        let d = sd_sphere(pt, vec3<f32>(0.0, 0.0, 0.0), 1.0);
        if (d < p.epsilon) {
            hit = t;
            break;
        }
        t = t + d;
        if (t > p.max_dist) { break; }
    }
    let pt = r.origin + r.dir * max(t, 0.0);
    let n = normalize(pt - vec3<f32>(0.0, 0.0, 0.0));
    hits[idx] = vec4<f32>(hit, n.x, n.y, n.z);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Ray {
    origin: [f32; 3],
    _pad0: f32,
    dir: [f32; 3],
    _pad1: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    max_steps: u32,
    epsilon: f32,
    max_dist: f32,
    _pad: u32,
}

fn march(harness: &Harness, rays: &[Ray], params: Params) -> Vec<[f32; 4]> {
    let ray_bytes = bytemuck::cast_slice(rays);
    let rbuf = harness.storage_buffer("sdf-rays", ray_bytes, wgpu::BufferUsages::empty());
    let hbuf = harness.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sdf-hits"),
        size: (rays.len() * 16) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let uniform = harness.uniform("sdf-params", &params);
    let layout = harness.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("sdf-bgl"),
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
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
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
        label: Some("sdf-bg"),
        layout: &layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: rbuf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: hbuf.as_entire_binding() },
        ],
    });
    let module = harness.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("sdf"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = harness.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("sdf-pipeline"),
        layout: Some(&harness.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sdf-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        })),
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    expect_no_validation_error(harness, "sdf-march", || {
        let mut encoder = harness
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sdf") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sdf-pass"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.dispatch_workgroups((rays.len() as u32).div_ceil(64), 1, 1);
        }
        harness.queue.submit(Some(encoder.finish()));
    });

    let raw = harness.read_storage(&hbuf, (rays.len() * 16) as u64);
    raw.chunks_exact(16)
        .map(|c| {
            [
                f32::from_le_bytes([c[0], c[1], c[2], c[3]]),
                f32::from_le_bytes([c[4], c[5], c[6], c[7]]),
                f32::from_le_bytes([c[8], c[9], c[10], c[11]]),
                f32::from_le_bytes([c[12], c[13], c[14], c[15]]),
            ]
        })
        .collect()
}

#[test]
fn sdf_sphere_hits_match_closed_form() {
    let Some(harness) = Harness::new() else {
        eprintln!("[gpu-guard] skipping sdf: no adapter");
        return;
    };
    // 10k fixed-seed rays aimed near a unit sphere at the origin.
    let mut rays = Vec::with_capacity(10_000);
    let mut state = 0x1234_5678u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f64 / 16777216.0
    };
    for _ in 0..10_000 {
        let ox = -3.0 + next() * 0.5;
        let oy = -1.5 + next() * 3.0;
        let oz = -3.0 + next() * 0.5;
        let tx = -0.8 + next() * 1.6;
        let ty = -0.8 + next() * 1.6;
        let tz = 0.5 + next() * 0.6;
        let d = reference::normalize([tx - ox, ty - oy, tz - oz]);
        rays.push(Ray {
            origin: [ox as f32, oy as f32, oz as f32],
            _pad0: 0.0,
            dir: [d[0] as f32, d[1] as f32, d[2] as f32],
            _pad1: 0.0,
        });
    }
    let params = Params { max_steps: 256, epsilon: 1e-4, max_dist: 10.0, _pad: 0 };
    let hits = march(&harness, &rays, params);

    let mut errors = Vec::new();
    let mut abs_errors = Vec::new();
    let mut normal_sum = 0.0f64;
    let mut normal_count = 0u32;
    for (ray, h) in rays.iter().zip(&hits) {
        let origin = [ray.origin[0] as f64, ray.origin[1] as f64, ray.origin[2] as f64];
        let dir = [ray.dir[0] as f64, ray.dir[1] as f64, ray.dir[2] as f64];
        let want = reference::ray_sphere(origin, dir, [0.0, 0.0, 0.0], 1.0);
        match want {
            Some((t_ref, n_ref)) => {
                // Chord thickness through the unit sphere for this ray.
                let t_ca = -reference::dot(origin, dir);
                let closest = [
                    origin[0] + dir[0] * t_ca,
                    origin[1] + dir[1] * t_ca,
                    origin[2] + dir[2] * t_ca,
                ];
                let d2 = reference::dot(closest, closest);
                let chord = 2.0 * (1.0 - d2).max(0.0).sqrt();
                if chord < 2.0 * params.epsilon as f64 {
                    continue;
                }
                assert!(h[0] > 0.0, "missed a hit ray: t={}", h[0]);
                let err = (h[0] as f64 - t_ref).abs();
                errors.push(err);
                abs_errors.push(err);
                let n_got = [h[1] as f64, h[2] as f64, h[3] as f64];
                let c = reference::dot(n_ref, n_got).clamp(-1.0, 1.0);
                normal_sum += c.acos().to_degrees();
                normal_count += 1;
            }
            None => {
                // Zero misses on anything thicker than 2*epsilon: only assert
                // that rays that do hit report t > 0.
            }
        }
    }
    errors.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = errors[errors.len() / 2];
    let p99 = errors[(errors.len() as f64 * 0.99) as usize];
    assert!(median < 1e-4, "median |t| error {median}");
    assert!(p99 < 1e-3, "p99 |t| error {p99}");
    let mean_n = normal_sum / normal_count as f64;
    assert!(mean_n < 1.0, "mean normal error {mean_n}°");
    let _ = abs_errors;
}
