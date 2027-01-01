//! White-furnace BRDF parity: GPU integral vs CPU integral of the same GGX BRDF.
//! Single-scatter GGX loses energy at high roughness, so the reference is the
//! CPU integral, NOT luminance 1.0.

use cvkg_gpu_harness::gpu::{Harness, expect_no_validation_error};
use cvkg_gpu_harness::reference;

const SHADER: &str = r#"
struct Params {
    roughness: f32,
    metallic: f32,
    samples: u32,
    _pad: f32,
    albedo: vec4<f32>,
};
@group(0) @binding(0) var<uniform> p: Params;

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(pos[idx], 0.0, 1.0);
}

const PI: f32 = 3.14159265358979;

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    var acc = vec3<f32>(0.0);
    let n = f32(p.samples);
    let a = max(p.roughness * p.roughness, 1e-4);
    let a2 = a * a;
    let k = (p.roughness + 1.0) * (p.roughness + 1.0) / 8.0;
    let g1v = 1.0 / (1.0 * (1.0 - k) + k);
    let f0 = vec3<f32>(0.04) + (p.albedo.xyz - vec3<f32>(0.04)) * p.metallic;
    for (var i = 0u; i < p.samples; i = i + 1u) {
        let u1 = (f32(i) + 0.5) / n;
        let u2 = abs(fract(f32(i) * 0.61803398875 + 0.5));
        let cos_t = sqrt((1.0 - u1) / (1.0 + (a2 - 1.0) * u1));
        let sin_t = sqrt(1.0 - cos_t * cos_t);
        let phi = 2.0 * PI * u2;
        let h = vec3<f32>(sin_t * cos(phi), sin_t * sin(phi), cos_t);
        let c = h.z;
        let l = vec3<f32>(2.0 * c * h.x, 2.0 * c * h.y, 2.0 * c * c - 1.0);
        let n_dot_l = l.z;
        if (n_dot_l > 0.0) {
            let g1l = n_dot_l / (n_dot_l * (1.0 - k) + k);
            let fr = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - c, 5.0);
            acc += fr * g1v * g1l / n;
        }
    }
    return vec4<f32>(acc, 1.0);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    roughness: f32,
    metallic: f32,
    samples: u32,
    _pad: f32,
    albedo: [f32; 4],
}

fn run_furnace(harness: &Harness, roughness: f32, metallic: f32, samples: u32) -> [f64; 3] {
    let albedo = [0.5f32; 3];
    let params = Params {
        roughness,
        metallic,
        samples,
        _pad: 0.0,
        albedo: [albedo[0], albedo[1], albedo[2], 0.0],
    };
    let uniform = harness.uniform("furnace-params", &params);
    let layout = harness.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("furnace-bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let bg = harness.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("furnace-bg"),
        layout: &layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let module = harness.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("furnace"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = harness.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("furnace-pipeline"),
        layout: Some(&harness.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("furnace-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        })),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });

    let size = 8u32;
    let texture = harness.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("furnace-target"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    expect_no_validation_error(harness, "furnace", || {
        let mut encoder = harness
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("furnace") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("furnace-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
        harness.queue.submit(Some(encoder.finish()));
    });

    let bytes = harness.read_texture(&texture, size, size);
    let pixels = harness.decode_rgba16f(&bytes);
    let mut mean = [0.0f64; 3];
    for px in &pixels {
        for c in 0..3 {
            mean[c] += px[c] as f64;
        }
    }
    for c in 0..3 {
        mean[c] /= pixels.len() as f64;
    }
    mean
}

#[test]
fn white_furnace_matches_cpu_integral() {
    let Some(harness) = Harness::new() else {
        eprintln!("[gpu-guard] skipping white_furnace: no adapter");
        return;
    };
    let samples = 1024u32;
    for roughness in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        for metallic in [0.0f32, 1.0] {
            let gpu = run_furnace(&harness, roughness, metallic, samples);
            let cpu = reference::furnace_reference(
                roughness as f64,
                metallic as f64,
                [0.5, 0.5, 0.5],
                samples,
            );
            for c in 0..3 {
                let rel = ((gpu[c] - cpu[c]) / cpu[c].max(1e-6)).abs();
                assert!(
                    rel < 0.02,
                    "furnace r={roughness} m={metallic} ch={c}: gpu={} cpu={} rel={rel}",
                    gpu[c], cpu[c]
                );
            }
        }
    }
}
