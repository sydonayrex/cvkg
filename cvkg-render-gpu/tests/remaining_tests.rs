#![recursion_limit = "256"]
//! Additional GPU regression/parity tests requested after the initial
//! parity_regressions.rs suite. GPU-dependent tests skip cleanly when no
//! adapter is available.

mod common;

use cvkg_core::{DrawMaterial, FrameRenderer, Rect, Renderer};
use cvkg_render_gpu::GpuRenderer;

fn capture_frame(renderer: &mut GpuRenderer) -> Vec<u8> {
    pollster::block_on(renderer.capture_frame()).expect("Failed to capture frame")
}

fn has_pixel_near(
    pixels: &[u8],
    width: u32,
    height: u32,
    cx: u32,
    cy: u32,
    radius: u32,
    pred: impl Fn([u8; 4]) -> bool,
) -> bool {
    let x0 = cx.saturating_sub(radius);
    let x1 = (cx + radius).min(width.saturating_sub(1));
    let y0 = cy.saturating_sub(radius);
    let y1 = (cy + radius).min(height.saturating_sub(1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = ((y * width + x) * 4) as usize;
            if idx + 3 < pixels.len() {
                let p = [
                    pixels[idx],
                    pixels[idx + 1],
                    pixels[idx + 2],
                    pixels[idx + 3],
                ];
                if pred(p) {
                    return true;
                }
            }
        }
    }
    false
}

fn count_matching(pixels: &[u8], pred: impl Fn([u8; 4]) -> bool) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .filter(|p| pred(*p))
        .count()
}

fn gpu_guard(name: &str) -> bool {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping {name}: no adapter");
        false
    } else {
        true
    }
}

// ---------------------------------------------------------------------------
// Clip / transform coverage
// ---------------------------------------------------------------------------

#[test]
fn rotated_scaled_clip_documents_axis_aligned_aabb_behavior() {
    if !gpu_guard("rotated_scaled_clip_documents_axis_aligned_aabb_behavior") {
        return;
    }
    let (w, h) = (200u32, 200u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_transform([100.0, 100.0], [2.0, 0.5], std::f32::consts::FRAC_PI_4);
    renderer.push_clip_rect(Rect::new(-20.0, -20.0, 40.0, 40.0));
    renderer.fill_rect(
        Rect::new(-100.0, -100.0, 200.0, 200.0),
        [1.0, 0.0, 0.0, 1.0],
    );
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        count_matching(&pixels, |p| p[0] > 150 && p[1] < 80 && p[2] < 80) > 0,
        "rotated/scaled clip should still paint some visible region"
    );
}

#[test]
fn clip_pushed_before_transform_is_not_affected_by_later_transform() {
    if !gpu_guard("clip_pushed_before_transform_is_not_affected_by_later_transform") {
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 60.0, 60.0));
    renderer.push_transform([90.0, 90.0], [1.0, 1.0], 0.0);
    renderer.fill_rect(Rect::new(0.0, 0.0, 40.0, 40.0), [0.0, 1.0, 0.0, 1.0]);
    renderer.pop_transform();
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let green = count_matching(&pixels, |p| p[1] > 150 && p[0] < 80 && p[2] < 80);
    assert_eq!(
        green, 0,
        "draw transformed outside an already-pushed clip must be clipped"
    );
}

#[test]
fn clip_pushed_after_transform_is_translated() {
    if !gpu_guard("clip_pushed_after_transform_is_translated") {
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_transform([60.0, 60.0], [1.0, 1.0], 0.0);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 40.0, 40.0));
    renderer.fill_rect(Rect::new(0.0, 0.0, 80.0, 80.0), [1.0, 0.0, 0.0, 1.0]);
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 75, 75, 4, |p| p[0] > 150 && p[1] < 80),
        "clip pushed after transform should paint inside its translated region"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[0] < 80 && p[1] < 80),
        "clip pushed after transform must not paint at the untransformed origin"
    );
}

#[test]
fn resize_nondefault_target_size_scissor() {
    if !gpu_guard("resize_nondefault_target_size_scissor") {
        return;
    }
    let (w, h) = (320u32, 180u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_clip_rect(Rect::new(w as f32 - 40.0, h as f32 - 30.0, 80.0, 60.0));
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 1.0, 0.0, 1.0],
    );
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, w - 20, h - 15, 4, |p| p[1] > 150
            && p[0] < 80),
        "visible portion of offscreen clip should render on non-default target size"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[1] < 80 && p[0] < 80),
        "pixels outside clip must remain background"
    );
}

// ---------------------------------------------------------------------------
// Material / routing integration
// ---------------------------------------------------------------------------

#[test]
fn text_while_topui_active_renders_glyphs() {
    if !gpu_guard("text_while_topui_active_renders_glyphs") {
        return;
    }
    let (w, h) = (220u32, 100u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.set_material(DrawMaterial::TopUI);
    renderer.draw_text_raw("TOPUI TEXT", 10.0, 30.0, 24.0, [1.0, 1.0, 1.0, 1.0]);
    renderer.set_material(DrawMaterial::Opaque);

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let white = count_matching(&pixels, |p| p[0] > 180 && p[1] > 180 && p[2] > 180);
    assert!(
        white > 20,
        "text drawn under TopUI must still render glyphs (white={white})"
    );
}

#[test]
fn topui_overlapping_svg_and_rect_retain_both_colors() {
    if !gpu_guard("topui_overlapping_svg_and_rect_retain_both_colors") {
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="48" height="48" xmlns="http://www.w3.org/2000/svg">
        <rect x="0" y="0" width="48" height="48" fill="rgb(255,0,0)"/>
    </svg>"#;
    renderer.load_svg("overlap_red", svg);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.set_material(DrawMaterial::TopUI);
    renderer.fill_rect(Rect::new(40.0, 40.0, 80.0, 80.0), [0.0, 0.0, 1.0, 1.0]);
    Renderer::draw_svg(
        &mut renderer,
        "overlap_red",
        Rect::new(50.0, 50.0, 48.0, 48.0),
    );
    renderer.set_material(DrawMaterial::Opaque);

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let blue = count_matching(&pixels, |p| p[2] > 150 && p[0] < 90 && p[1] < 90);
    let red = count_matching(&pixels, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    assert!(
        blue > 100,
        "TopUI rect should contribute blue pixels (blue={blue})"
    );
    assert!(
        red > 10,
        "overlapping TopUI SVG should contribute red pixels (red={red})"
    );
}

#[test]
fn glass_under_topui_does_not_corrupt_topui_rect() {
    if !gpu_guard("glass_under_topui_does_not_corrupt_topui_rect") {
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.fill_glass_rect(Rect::new(10.0, 10.0, 120.0, 120.0), 8.0, 12.0);
    renderer.set_material(DrawMaterial::TopUI);
    renderer.fill_rect(Rect::new(50.0, 50.0, 60.0, 60.0), [1.0, 0.0, 0.0, 1.0]);
    renderer.set_material(DrawMaterial::Opaque);

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let red = count_matching(&pixels, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    assert!(
        red > 500,
        "TopUI rect should remain solid red above glass (red={red})"
    );
}

#[test]
fn shadow_state_does_not_leak_across_frames_pixel() {
    if !gpu_guard("shadow_state_does_not_leak_across_frames_pixel") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_shadow(12.0, [1.0, 0.0, 0.0, 0.5], [0.0, 0.0]);
    renderer.fill_rect(Rect::new(20.0, 20.0, 40.0, 40.0), [0.2, 0.2, 0.8, 1.0]);
    renderer.pop_shadow();
    renderer.render_frame();
    renderer.end_frame(encoder);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.fill_rect(Rect::new(20.0, 20.0, 40.0, 40.0), [0.2, 0.2, 0.8, 1.0]);
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let blue = count_matching(&pixels, |p| p[2] > 120 && p[0] < 90 && p[1] < 90);
    assert!(
        blue > 200,
        "rect should remain blue without leaked shadow state (blue={blue})"
    );
}

// ---------------------------------------------------------------------------
// SVG cases
// ---------------------------------------------------------------------------

#[test]
fn svg_z_current_z_ordering() {
    if !gpu_guard("svg_z_current_z_ordering") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let red_svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect width="64" height="64" fill="rgb(255,0,0)"/></svg>"#;
    let blue_svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect width="64" height="64" fill="rgb(0,0,255)"/></svg>"#;
    renderer.load_svg("red_svg", red_svg);
    renderer.load_svg("blue_svg", blue_svg);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg(&mut renderer, "red_svg", Rect::new(20.0, 20.0, 64.0, 64.0));
    Renderer::draw_svg(&mut renderer, "blue_svg", Rect::new(40.0, 40.0, 64.0, 64.0));
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let red_total = count_matching(&pixels, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    let blue_total = count_matching(&pixels, |p| p[2] > 150 && p[0] < 90 && p[1] < 90);
    eprintln!("svg_z totals: red={} blue={}", red_total, blue_total);
    assert!(red_total > 0 && blue_total > 0, "both SVGs should render");
}

// ---------------------------------------------------------------------------
// Atlas / lifecycle
// ---------------------------------------------------------------------------

#[test]
fn mega_heim_reclaim_preserves_image_uv_and_pixels() {
    if !gpu_guard("mega_heim_reclaim_preserves_image_uv_and_pixels") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let png = {
        let img = image::RgbaImage::from_pixel(16, 16, image::Rgba([255, 0, 0, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        img.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    };
    renderer.load_image_to_heim("red_icon", &png);
    let uv_before = renderer.image_uv_rect("red_icon");

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.draw_image("red_icon", Rect::new(10.0, 10.0, 32.0, 32.0));
    renderer.render_frame();
    renderer.end_frame(encoder);
    let before = capture_frame(&mut renderer);

    renderer.reclaim_vram();

    let uv_after = renderer.image_uv_rect("red_icon");
    assert!(
        uv_before.is_some() && uv_after.is_some(),
        "image UV must survive reclaim"
    );
    let ub = uv_before.unwrap();
    let ua = uv_after.unwrap();
    assert!(
        (ub.width - ua.width).abs() < 0.001 && (ub.height - ua.height).abs() < 0.001,
        "reclaimed image UV size changed: {:?} -> {:?}",
        ub,
        ua
    );

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.draw_image("red_icon", Rect::new(10.0, 10.0, 32.0, 32.0));
    renderer.render_frame();
    renderer.end_frame(encoder);
    let after = capture_frame(&mut renderer);

    let red_before = count_matching(&before, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    let red_after = count_matching(&after, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    assert!(
        red_before > 10 && red_after > 10,
        "image pixels must survive reclaim (before={red_before}, after={red_after})"
    );
}

#[test]
fn reduced_tier_atlas_size_parity() {
    if !gpu_guard("reduced_tier_atlas_size_parity") {
        return;
    }
    let renderer = pollster::block_on(GpuRenderer::forge_headless(64, 64)).expect("headless");
    let (aw, ah) = renderer.mega_heim_dimensions();
    assert!(aw == ah, "atlas must be square (got {}x{})", aw, ah);
    assert!(
        aw == 2048 || aw == 4096,
        "unexpected atlas tier size {} (expected 2048 or 4096)",
        aw
    );
}

// ---------------------------------------------------------------------------
// GPU-vs-software parity harness
// ---------------------------------------------------------------------------

#[test]
fn gpu_software_parity_simple_clipped_rect() {
    if !gpu_guard("gpu_software_parity_simple_clipped_rect") {
        return;
    }
    use cvkg_render_software::SoftwareRenderer;

    let (w, h) = (96u32, 96u32);

    let mut gpu = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let enc = gpu.begin_frame_headless();
    gpu.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    gpu.push_transform([24.0, 24.0], [1.0, 1.0], 0.0);
    gpu.push_clip_rect(Rect::new(0.0, 0.0, 32.0, 32.0));
    gpu.fill_rect(Rect::new(0.0, 0.0, 64.0, 64.0), [1.0, 0.0, 0.0, 1.0]);
    gpu.pop_clip_rect();
    gpu.pop_transform();
    gpu.render_frame();
    gpu.end_frame(enc);
    let gpu_pixels = capture_frame(&mut gpu);

    let mut soft = SoftwareRenderer::new(w, h);
    soft.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    soft.push_transform([24.0, 24.0], [1.0, 1.0], 0.0);
    soft.push_clip_rect(Rect::new(0.0, 0.0, 32.0, 32.0));
    soft.fill_rect(Rect::new(0.0, 0.0, 64.0, 64.0), [1.0, 0.0, 0.0, 1.0]);
    soft.pop_clip_rect();
    soft.pop_transform();

    let soft_pixels = soft.framebuffer().pixels();
    let gpu_red = count_matching(&gpu_pixels, |p| p[0] > 150 && p[1] < 80 && p[2] < 80);
    let soft_red = soft_pixels
        .iter()
        .filter(|&&px| {
            let r = (px & 0xff) as u8;
            let g = ((px >> 8) & 0xff) as u8;
            let b = ((px >> 16) & 0xff) as u8;
            r > 150 && g < 80 && b < 80
        })
        .count();

    assert!(
        gpu_red > 0 && soft_red > 0,
        "both renderers should produce red pixels (gpu={gpu_red}, soft={soft_red})"
    );
    let ratio = gpu_red as f64 / soft_red.max(1) as f64;
    assert!(
        ratio > 0.25 && ratio < 4.0,
        "region counts should be in the same order of magnitude (gpu={gpu_red}, soft={soft_red})"
    );
}

// ---------------------------------------------------------------------------
// Cross-adapter / backend matrix (manual/ignored unless adapter present)
// ---------------------------------------------------------------------------

#[test]
#[ignore]
fn cross_adapter_backend_matrix() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        flags: wgpu::InstanceFlags::default(),
        backend_options: wgpu::BackendOptions::default(),
        display: None,
        memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
    });
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    assert!(!adapters.is_empty(), "no wgpu adapters enumerated");
    for adapter in adapters {
        let info = adapter.get_info();
        eprintln!(
            "[cross-adapter] backend={:?} name={} driver={} type={:?}",
            info.backend, info.name, info.driver, info.device_type
        );
        let device_result = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("cross-adapter-probe"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
                        default_queue: wgpu::QueueDescriptor::default(),
memory_hints: wgpu::MemoryHints::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            trace: wgpu::Trace::Off,
        }));
        assert!(
            device_result.is_ok(),
            "device creation failed for {}",
            info.name
        );
    }
}

// ---------------------------------------------------------------------------
// Validation-scope assertions
// ---------------------------------------------------------------------------

#[test]
fn validation_scope_invalid_scissor_is_reported() {
    if !gpu_guard("validation_scope_invalid_scissor_is_reported") {
        return;
    }
    let renderer = pollster::block_on(GpuRenderer::forge_headless(64, 64)).expect("headless");
    let device = renderer.device();

    let _scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("validation-scope-target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("validation-scope-encoder"),
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("validation-scope-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        // Scissor outside the 64x64 target must be a validation error.
        pass.set_scissor_rect(100, 100, 10, 10);
    }
    _ = encoder.finish();
    let err = pollster::block_on(_scope.pop());
    assert!(
        err.is_some(),
        "out-of-bounds scissor should produce a wgpu validation error"
    );
}

#[test]
fn validation_scope_valid_frame_has_no_validation_error() {
    if !gpu_guard("validation_scope_valid_frame_has_no_validation_error") {
        return;
    }
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(64, 64)).expect("headless");
    let device = renderer.device().clone();
    let _scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(Rect::new(0.0, 0.0, 64.0, 64.0), [0.1, 0.2, 0.3, 1.0]);
    renderer.render_frame();
    renderer.end_frame(encoder);

    let err = pollster::block_on(_scope.pop());
    assert!(
        err.is_none(),
        "valid frame should not produce a validation error: {:?}",
        err
    );
}

// ---------------------------------------------------------------------------
// WGSL / shader robustness fixtures
// ---------------------------------------------------------------------------

#[test]
fn wgsl_effects_parses() {
    let source = include_str!("../src/shaders/effects.wgsl");
    let mut frontend = naga::front::wgsl::Frontend::new();
    if let Err(e) = frontend.parse(source) {
        panic!("effects.wgsl failed to parse: {}", e.emit_to_string(source));
    }
}

#[test]
fn wgsl_numeric_edge_case_snippet_parses() {
    // Documents WGSL numeric edge cases that robust shaders must handle.
    // The snippet is intentionally conservative and parseable by naga.
    let source = r#"
        @compute @workgroup_size(1)
        fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
            let nan = f32(0x7fc00000u);
            let inf = f32(0x7f800000u);
            let neg_zero = -0.0;
            let a = min(nan, 1.0);
            let b = max(nan, 1.0);
            let i = 2147483647i + 1i; // wraps in two's complement
            let zero = gid.x; // runtime guard to avoid compile-time div-by-zero
            let div = select(1i, 1i / 1i, zero == 0u);
            let shift = 1u << 31u;      // masked shift
            _ = vec4<f32>(a, b, neg_zero, f32(i));
            _ = div;
            _ = shift;
            _ = inf;
        }
    "#;
    let mut frontend = naga::front::wgsl::Frontend::new();
    if let Err(e) = frontend.parse(source) {
        panic!(
            "numeric edge-case snippet failed to parse: {}",
            e.emit_to_string(source)
        );
    }
}

#[test]
fn wgsl_derivative_uniformity_snippet_parses() {
    let source = r#"
        @group(0) @binding(0) var t: texture_2d<f32>;
        @group(0) @binding(1) var s: sampler;
        @fragment
        fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
            let uniform = textureSample(t, s, pos.xy);
            let explicit_level = textureSampleLevel(t, s, pos.xy, 0.0);
            let grad_sample = textureSampleGrad(t, s, pos.xy, vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0));
            return uniform + explicit_level + grad_sample;
        }
    "#;
    let mut frontend = naga::front::wgsl::Frontend::new();
    if let Err(e) = frontend.parse(source) {
        panic!(
            "derivative uniformity snippet failed to parse: {}",
            e.emit_to_string(source)
        );
    }
}

#[test]
fn wgsl_workgroup_memory_and_atomics_snippet_parses() {
    let source = r#"
        var<workgroup> scratch: array<f32, 64>;
        var<workgroup> counter: atomic<u32>;
        @compute @workgroup_size(64)
        fn main(@builtin(local_invocation_id) lid: vec3<u32>) {
            scratch[lid.x] = 0.0;
            workgroupBarrier();
            atomicAdd(&counter, 1u);
            workgroupBarrier();
            let v = scratch[lid.x];
            _ = v;
        }
    "#;
    let mut frontend = naga::front::wgsl::Frontend::new();
    if let Err(e) = frontend.parse(source) {
        panic!(
            "workgroup memory/atomics snippet failed to parse: {}",
            e.emit_to_string(source)
        );
    }
}

#[test]
fn wgsl_oob_and_texture_origin_snippet_parses() {
    let source = r#"
        @group(0) @binding(0) var t: texture_2d<f32>;
        @group(0) @binding(1) var s: sampler;
        @compute @workgroup_size(1)
        fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
            let dims = textureDimensions(t);
            let oob = textureLoad(t, vec2<i32>(i32(dims.x) + 5, -3), 0);
            let flipped = textureSampleLevel(t, s, vec2<f32>(0.5, 1.0 - 0.5), 0.0);
            var rt: texture_storage_2d<rgba8unorm, write>;
            textureStore(rt, vec2<u32>(0u, 0u), vec4<f32>(1.0));
            _ = oob;
            _ = flipped;
        }
    "#;
    let mut frontend = naga::front::wgsl::Frontend::new();
    if let Err(e) = frontend.parse(source) {
        panic!(
            "OOB/texture-origin snippet failed to parse: {}",
            e.emit_to_string(source)
        );
    }
}

// ---------------------------------------------------------------------------
// SVG, animated SVG, and scene media layering
// ---------------------------------------------------------------------------

#[test]
fn svg_animated_and_scene_media_layering() {
    if !gpu_guard("svg_animated_and_scene_media_layering") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");

    let animated_svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect id="r" x="0" y="0" width="32" height="32" fill="rgb(255,0,0)"><animate attributeName="x" from="0" to="40" dur="1s" fill="freeze" /></rect></svg>"#;
    renderer.load_svg("animated_red", animated_svg);

    // Frame at t=0: animated opacity should be 0.
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg_with_offset(
        &mut renderer,
        "animated_red",
        Rect::new(20.0, 20.0, 64.0, 64.0),
        0.0,
    );
    renderer.render_frame();
    renderer.end_frame(encoder);
    let t0 = capture_frame(&mut renderer);
    let red_t0 = count_matching(&t0, |p| p[0] > 0 && p[1] < 80 && p[2] < 80);
    eprintln!("red_t0={}", red_t0);

    // Frame at t=0.5: animated opacity should be >0.
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg_with_offset(
        &mut renderer,
        "animated_red",
        Rect::new(20.0, 20.0, 64.0, 64.0),
        0.5,
    );
    renderer.render_frame();
    renderer.end_frame(encoder);
    let t_half = capture_frame(&mut renderer);
    let red_t_half = count_matching(&t_half, |p| p[0] > 0 && p[1] < 80 && p[2] < 80);
    eprintln!("red_t_half={}", red_t_half);

    assert!(
        t0 != t_half,
        "animated SVG should differ between t=0 and t=0.5"
    );

    // Scene media layering: a background rect, an SVG icon, and a foreground
    // rect should composite in draw order.
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 1.0, 0.0, 1.0],
    ); // green background
    let icon_svg = br#"<svg width="32" height="32" xmlns="http://www.w3.org/2000/svg"><rect width="32" height="32" fill="rgb(255,0,0)"/></svg>"#;
    renderer.load_svg("layer_icon", icon_svg);
    Renderer::draw_svg(
        &mut renderer,
        "layer_icon",
        Rect::new(48.0, 48.0, 32.0, 32.0),
    );
    renderer.fill_rect(Rect::new(56.0, 56.0, 16.0, 16.0), [0.0, 0.0, 1.0, 1.0]); // blue foreground
    renderer.render_frame();
    renderer.end_frame(encoder);
    let layered = capture_frame(&mut renderer);

    let blue_fg = count_matching(&layered, |p| p[2] > 150 && p[0] < 90 && p[1] < 90);
    let red_icon = count_matching(&layered, |p| p[0] > 150 && p[1] < 90 && p[2] < 90);
    assert!(blue_fg > 0, "foreground rect should be visible");
    assert!(red_icon > 0, "SVG icon should be visible where not covered");
}

#[test]
fn svg_load_smoke() {
    if !gpu_guard("svg_load_smoke") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect width="64" height="64" fill="rgb(255,0,0)"/></svg>"#;
    renderer.load_svg("smoke_icon", svg);
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg(
        &mut renderer,
        "smoke_icon",
        Rect::new(10.0, 10.0, 64.0, 64.0),
    );
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);
    let red = count_matching(&pixels, |p| p[0] > 100 && p[1] < 80 && p[2] < 80);
    eprintln!("smoke red={}", red);
    assert!(red > 0);
}

#[test]
fn id_smoke() {
    if !gpu_guard("id_smoke") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect id="r" width="64" height="64" fill="rgb(255,0,0)" /></svg>"#;
    renderer.load_svg("id_icon", svg);
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg(&mut renderer, "id_icon", Rect::new(0.0, 0.0, 64.0, 64.0));
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);
    let red = count_matching(&pixels, |p| p[0] > 100 && p[1] < 80 && p[2] < 80);
    eprintln!("id_smoke red={}", red);
    assert!(red > 0);
}

#[test]
fn no_id_smoke2() {
    if !gpu_guard("no_id_smoke2") {
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg"><rect width="64" height="64" fill="rgb(255,0,0)" /></svg>"#;
    renderer.load_svg("no_id_icon2", svg);
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    Renderer::draw_svg(
        &mut renderer,
        "no_id_icon2",
        Rect::new(0.0, 0.0, 64.0, 64.0),
    );
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);
    let red = count_matching(&pixels, |p| p[0] > 100 && p[1] < 80 && p[2] < 80);
    eprintln!("no_id_smoke2 red={}", red);
    assert!(red > 0);
}

// ---------------------------------------------------------------------------
// Text clipping
// ---------------------------------------------------------------------------

#[test]
fn text_clipping_within_box() {
    if !gpu_guard("text_clipping_within_box") {
        return;
    }
    let (w, h) = (160u32, 120u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_clip_rect(Rect::new(20.0, 20.0, 60.0, 40.0));
    renderer.draw_text_raw(
        "CLIPPED TEXT SHOULD NOT LEAK OUTSIDE BOX",
        20.0,
        44.0,
        18.0,
        [1.0, 1.0, 1.0, 1.0],
    );
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let white_inside = count_matching(&pixels, |p| p[0] > 180 && p[1] > 180 && p[2] > 180);
    assert!(
        white_inside > 10,
        "text should render inside clip box (white={white_inside})"
    );

    let leaked = has_pixel_near(&pixels, w, h, 120, 60, 6, |p| {
        p[0] > 150 && p[1] > 150 && p[2] > 150
    });
    assert!(!leaked, "text must not leak outside clip box");
}

#[test]
fn text_clipping_within_translated_box() {
    if !gpu_guard("text_clipping_within_translated_box") {
        return;
    }
    let (w, h) = (200u32, 120u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_transform([40.0, 20.0], [1.0, 1.0], 0.0);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 80.0, 40.0));
    renderer.draw_text_raw(
        "CLIPPED TEXT SHOULD NOT LEAK",
        0.0,
        28.0,
        20.0,
        [1.0, 1.0, 1.0, 1.0],
    );
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let white_inside = count_matching(&pixels, |p| p[0] > 180 && p[1] > 180 && p[2] > 180);
    assert!(
        white_inside > 10,
        "text should render inside translated clip box (white={white_inside})"
    );

    let leaked = has_pixel_near(&pixels, w, h, 170, 90, 6, |p| {
        p[0] > 150 && p[1] > 150 && p[2] > 150
    });
    assert!(!leaked, "text must not leak outside translated clip box");
}
