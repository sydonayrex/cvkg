#![allow(dead_code)]
//! Headless analytic GPU harness support (folded in from the standalone crate).
//!
//! Renders offscreen, reads pixels back, and asserts against analytic
//! references — never against screenshots. Fixed seed, fixed camera, no
//! accumulated time. `push_error_scope` stays empty; any NaN/Inf fails.

/// A headless wgpu device plus alignment/poll utilities.
pub struct Harness {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
}

impl Harness {
    /// Create a headless device. Returns `None` when no adapter is available
    /// (tests skip cleanly).
    pub fn new() -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            flags: wgpu::InstanceFlags::default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: None,
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .ok()?;
        let adapter_info = adapter.get_info();
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("cvkg-gpu-harness"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            default_queue: wgpu::QueueDescriptor::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::default(),
            trace: wgpu::Trace::Off,
        }))
        .ok()?;
        Some(Self {
            device,
            queue,
            adapter_info,
        })
    }

    /// Block until all submissions finish.
    pub fn poll(&self) {
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// Copy a COPY_SRC buffer into a MAP_READ staging buffer and read it.
    pub fn read_storage(&self, src: &wgpu::Buffer, size: u64) -> Vec<u8> {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback-staging"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback-copy") });
        enc.copy_buffer_to_buffer(src, 0, &staging, 0, size);
        self.queue.submit(Some(enc.finish()));
        self.read_buffer(&staging)
    }

    /// Map a buffer and copy its bytes out.
    pub fn read_buffer(&self, buffer: &wgpu::Buffer) -> Vec<u8> {
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.poll();
        rx.recv().expect("map_async callback never fired").expect("map failed");
        let data = {
            let view = slice.get_mapped_range().expect("mapped range");
            view.to_vec()
        };
        buffer.unmap();
        data
    }

    /// Create a storage buffer, upload data, and return it.
    pub fn storage_buffer(&self, label: &str, bytes: &[u8], extra: wgpu::BufferUsages) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | extra,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    /// Create a uniform buffer from a bytemuck-able value.
    pub fn uniform<T: bytemuck::Pod>(&self, label: &str, value: &T) -> wgpu::Buffer {
        let bytes = bytemuck::bytes_of(value);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    /// Copy a texture into a staging buffer and read it back as tightly packed
    /// rows of `texel_bytes`.
    pub fn read_texture(&self, texture: &wgpu::Texture, width: u32, height: u32) -> Vec<u8> {
        let texel_bytes = 8u32; // Rgba16Float
        let unpadded = width * texel_bytes;
        let padded = unpadded.div_ceil(256) * 256;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded as u64) * (height as u64),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("readback") });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let raw = self.read_buffer(&staging);
        let mut out = Vec::with_capacity((unpadded * height) as usize);
        for row in 0..height {
            let start = (row * padded) as usize;
            out.extend_from_slice(&raw[start..start + unpadded as usize]);
        }
        out
    }

    /// Decode Rgba16Float bytes to f32 RGBA quadruples, asserting none are NaN/Inf.
    pub fn decode_rgba16f(&self, bytes: &[u8]) -> Vec<[f32; 4]> {
        assert_eq!(bytes.len() % 8, 0, "rgba16f must be 8 bytes per texel");
        let mut out = Vec::with_capacity(bytes.len() / 8);
        for chunk in bytes.as_chunks::<8>().0 {
            let px = [
                f16_to_f32(u16::from_le_bytes([chunk[0], chunk[1]])),
                f16_to_f32(u16::from_le_bytes([chunk[2], chunk[3]])),
                f16_to_f32(u16::from_le_bytes([chunk[4], chunk[5]])),
                f16_to_f32(u16::from_le_bytes([chunk[6], chunk[7]])),
            ];
            assert!(px.iter().all(|v| v.is_finite()), "NaN/Inf in readback: {px:?}");
            out.push(px);
        }
        out
    }
}

/// IEEE 754 binary16 → binary32.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = (bits as u32 & 0x8000) << 16;
    let exp = (bits >> 10) & 0x1f;
    let frac = bits & 0x3ff;
    if exp == 0 {
        if frac == 0 {
            f32::from_bits(sign)
        } else {
            let mut m = frac as f32 / 1024.0;
            if sign != 0 {
                m = -m;
            }
            m * 2.0f32.powi(-14)
        }
    } else if exp == 31 {
        f32::from_bits(sign | 0x7f80_0000 | ((frac as u32) << 13))
    } else {
        f32::from_bits(sign | (((exp as u32) + (127 - 15)) << 23) | ((frac as u32) << 13))
    }
}

/// Run `f` inside a validation error scope; panic if the scope reports an error.
pub fn expect_no_validation_error(harness: &Harness, label: &str, f: impl FnOnce()) {
    let scope = harness.device.push_error_scope(wgpu::ErrorFilter::Validation);
    f();
    harness.poll();
    let err = pollster::block_on(scope.pop());
    assert!(err.is_none(), "[{label}] validation error: {err:?}");
}

// CPU reference implementations for analytic assertions.

use std::f64::consts::PI;

/// Cook-Torrance GGX BRDF integrand for one incident direction, uniform white
/// environment. Matches the WGSL furnace shader term-for-term.
pub fn ggx_integrand(
    n_dot_l: f64,
    n_dot_v: f64,
    v_dot_h: f64,
    n_dot_h: f64,
    roughness: f64,
    metallic: f64,
    albedo: [f64; 3],
) -> [f64; 3] {
    if n_dot_l <= 0.0 {
        return [0.0; 3];
    }
    let a = (roughness * roughness).max(1e-4);
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom * denom);
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let g1v = n_dot_v / (n_dot_v * (1.0 - k) + k);
    let g1l = n_dot_l / (n_dot_l * (1.0 - k) + k);
    let f0 = [
        0.04 + (albedo[0] - 0.04) * metallic,
        0.04 + (albedo[1] - 0.04) * metallic,
        0.04 + (albedo[2] - 0.04) * metallic,
    ];
    let mut out = [0.0; 3];
    for c in 0..3 {
        let f = f0[c] + (1.0 - f0[c]) * (1.0 - v_dot_h).powi(5);
        let spec = d * g1v * g1l * f / (4.0 * n_dot_v * n_dot_l + 1e-6);
        let diff = (1.0 - metallic) * albedo[c] / PI * (1.0 - f);
        out[c] = (diff + spec) * n_dot_l;
    }
    out
}

/// White-furnace directional-hemispherical reflectance of the same GGX BRDF,
/// using GGX NDF importance sampling: with `v = n`, the estimator weight
/// reduces to `F(l,v) * G1v * G1l` (the pdf and geometry terms cancel).
pub fn furnace_reference(
    roughness: f64,
    metallic: f64,
    albedo: [f64; 3],
    samples: u32,
) -> [f64; 3] {
    let mut acc = [0.0; 3];
    let n = samples as f64;
    let a = (roughness * roughness).max(1e-4);
    let a2 = a * a;
    let k = (roughness + 1.0) * (roughness + 1.0) / 8.0;
    let g1v = 1.0 / (1.0 * (1.0 - k) + k);
    let f0 = [
        0.04 + (albedo[0] - 0.04) * metallic,
        0.04 + (albedo[1] - 0.04) * metallic,
        0.04 + (albedo[2] - 0.04) * metallic,
    ];
    for i in 0..samples {
        let u1 = (i as f64 + 0.5) / n;
        let u2 = ((i as f64 * 0.618_033_988_75 + 0.5).fract()).abs();
        let cos_t = ((1.0 - u1) / (1.0 + (a2 - 1.0) * u1)).sqrt();
        let sin_t = (1.0 - cos_t * cos_t).sqrt();
        let phi = 2.0 * PI * u2;
        let h = [sin_t * phi.cos(), sin_t * phi.sin(), cos_t];
        // l = 2(v·h)h - v with v = n
        let c = h[2];
        let l = [2.0 * c * h[0], 2.0 * c * h[1], 2.0 * c * c - 1.0];
        let n_dot_l = l[2];
        if n_dot_l <= 0.0 {
            continue;
        }
        let g1l = n_dot_l / (n_dot_l * (1.0 - k) + k);
        let f = f0.map(|f0c| f0c + (1.0 - f0c) * (1.0 - c).powi(5));
        for ch in 0..3 {
            acc[ch] += f[ch] * g1v * g1l / n;
        }
    }
    acc
}

pub fn normalize(v: [f64; 3]) -> [f64; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / len, v[1] / len, v[2] / len]
}

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Analytic sphere-ray intersection. Returns (t, normal) if hit.
pub fn ray_sphere(
    origin: [f64; 3],
    dir: [f64; 3],
    center: [f64; 3],
    radius: f64,
) -> Option<(f64, [f64; 3])> {
    let oc = [
        origin[0] - center[0],
        origin[1] - center[1],
        origin[2] - center[2],
    ];
    let b = dot(oc, dir);
    let c = dot(oc, oc) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    if t <= 0.0 {
        return None;
    }
    let p = [
        origin[0] + dir[0] * t,
        origin[1] + dir[1] * t,
        origin[2] + dir[2] * t,
    ];
    let n = normalize([p[0] - center[0], p[1] - center[1], p[2] - center[2]]);
    Some((t, n))
}

/// Analytic height-field normal for `y = A sin(2πx) sin(2πz)`.
pub fn height_normal(x: f64, z: f64, amplitude: f64) -> [f64; 3] {
    let two_pi = 2.0 * PI;
    let dx = amplitude * two_pi * (two_pi * x).cos() * (two_pi * z).sin();
    let dz = amplitude * two_pi * (two_pi * x).sin() * (two_pi * z).cos();
    normalize([-dx, 1.0, -dz])
}

pub fn height(x: f64, z: f64, amplitude: f64) -> f64 {
    amplitude * (2.0 * PI * x).sin() * (2.0 * PI * z).sin()
}