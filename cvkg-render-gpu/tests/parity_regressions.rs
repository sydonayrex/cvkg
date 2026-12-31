#![recursion_limit = "256"]
//! GPU regression tests for renderer parity bugs.
//!
//! These focus on cases where the GPU renderer diverged from software/VNode
//! semantics: clip translation, offscreen scissor clamping, SVG culling under
//! transforms, TopUI/material-id routing, and per-frame material state leaks.

mod common;

use cvkg_core::{DrawMaterial, FrameRenderer, Rect, Renderer};
use cvkg_render_gpu::GpuRenderer;

fn capture_frame(renderer: &mut GpuRenderer) -> Vec<u8> {
    pollster::block_on(renderer.capture_frame()).expect("Failed to capture frame")
}

fn count_matching(pixels: &[u8], width: u32, height: u32, pred: impl Fn([u8; 4]) -> bool) -> usize {
    pixels
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .filter(|p| pred(*p))
        .count()
        .min((width * height) as usize)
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
    let x1 = (cx + radius).min(width - 1);
    let y0 = cy.saturating_sub(radius);
    let y1 = (cy + radius).min(height - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = ((y * width + x) * 4) as usize;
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
    false
}

/// Clip rects are authored in local node space. A translated clip must clip in
/// world space (same contract as cvkg-render-software / VNode renderer).
#[test]
fn clip_rect_is_translated_to_world_space() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping clip_rect_is_translated_to_world_space: no adapter");
        return;
    }
    let (w, h) = (200u32, 200u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );

    // Translation is active before the child clip is pushed (VNode-style
    // nesting): the clip is authored in local node space and must resolve to
    // world space.
    renderer.push_transform([80.0, 80.0], [1.0, 1.0], 0.0);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 50.0, 50.0));
    // This rect would fill most of the frame if clip stayed at local origin.
    renderer.fill_rect(Rect::new(0.0, 0.0, 120.0, 120.0), [1.0, 0.0, 0.0, 1.0]);
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 90, 90, 4, |p| p[0] > 200
            && p[1] < 60
            && p[2] < 60),
        "expected red inside translated clip"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 150, 90, 4, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "pixels outside translated clip must remain background (clip was not translated?)"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "local-origin area must not be painted when clip was translated away"
    );
}

/// Partially offscreen clips must clamp to the render target; rendering should
/// still produce the visible in-bounds pixels (no invalid scissor).
#[test]
fn partially_offscreen_clip_renders_visible_region() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!(
            "[gpu-guard] skipping partially_offscreen_clip_renders_visible_region: no adapter"
        );
        return;
    }
    let (w, h) = (100u32, 100u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    // Clip extends beyond the framebuffer's right/bottom edge.
    renderer.push_clip_rect(Rect::new(70.0, 70.0, 80.0, 80.0));
    renderer.fill_rect(Rect::new(0.0, 0.0, 200.0, 200.0), [0.0, 1.0, 0.0, 1.0]);
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 85, 85, 4, |p| p[1] > 200 && p[0] < 60),
        "visible portion of offscreen-clipped draw should render"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 20, 20, 4, |p| p[1] < 40 && p[0] < 40),
        "pixels outside the clip must not be painted"
    );
}

/// SVGs are culled/drawn in world space. A translated SVG must not be dropped by
/// local-space culling and must appear at the translated position.
#[test]
fn svg_draw_respects_translation() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping svg_draw_respects_translation: no adapter");
        return;
    }
    let (w, h) = (200u32, 200u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="40" height="40" xmlns="http://www.w3.org/2000/svg">
        <rect x="0" y="0" width="40" height="40" fill="rgb(255,0,0)"/>
    </svg>"#;
    renderer.load_svg("test_red_box", svg);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );

    renderer.push_transform([120.0, 120.0], [1.0, 1.0], 0.0);
    // Local origin; world position is (120, 120) after transform.
    // Call the trait method explicitly: an inherent method with a different
    // signature shadows `Renderer::draw_svg`.
    Renderer::draw_svg(
        &mut renderer,
        "test_red_box",
        Rect::new(0.0, 0.0, 40.0, 40.0),
    );
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 140, 140, 6, |p| p[0] > 180
            && p[1] < 80
            && p[2] < 80),
        "translated SVG should render at its world position"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "SVG must not be rendered at untransformed local origin"
    );
}

/// A rect drawn under explicit TopUI material must remain a solid color. The
/// glyph shader uses material id 6; TopUI routing must not rewrite non-glyph
/// rects to that id or they sample the glyph atlas instead of drawing color.
#[test]
fn top_ui_rect_stays_solid_color() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping top_ui_rect_stays_solid_color: no adapter");
        return;
    }
    let (w, h) = (128u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.set_material(DrawMaterial::TopUI);
    renderer.fill_rect(Rect::new(20.0, 20.0, 60.0, 60.0), [0.0, 0.0, 1.0, 1.0]);
    renderer.set_material(DrawMaterial::Opaque);

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let blue = count_matching(&pixels, w, h, |p| p[2] > 180 && p[0] < 60 && p[1] < 60);
    assert!(
        blue > 2500,
        "TopUI rect should render as solid blue (got {blue} blue pixels); material-id collision would sample glyph atlas"
    );
}

/// Nested clips must intersect in world space after transforms.
#[test]
fn nested_clip_intersects_in_world_space() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping nested_clip_intersects_in_world_space: no adapter");
        return;
    }
    let (w, h) = (200u32, 200u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_transform([50.0, 50.0], [1.0, 1.0], 0.0);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 100.0, 100.0)); // world 50..150
    renderer.push_clip_rect(Rect::new(60.0, 60.0, 100.0, 100.0)); // world 110..210, intersect => 110..150
    renderer.fill_rect(
        Rect::new(-100.0, -100.0, 400.0, 400.0),
        [1.0, 0.0, 0.0, 1.0],
    );
    renderer.pop_clip_rect();
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 130, 130, 3, |p| p[0] > 200 && p[1] < 60),
        "intersection of nested world-space clips should paint"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 70, 70, 3, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "area inside parent but outside nested clip must remain background"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 170, 170, 3, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "area outside parent clip must remain background"
    );
}

/// Negative clip origins must clamp to the render target (no invalid scissor).
#[test]
fn negative_origin_clip_renders_visible_region() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping negative_origin_clip_renders_visible_region: no adapter");
        return;
    }
    let (w, h) = (100u32, 100u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_clip_rect(Rect::new(-30.0, -30.0, 80.0, 80.0));
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [1.0, 0.0, 0.0, 1.0],
    );
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[0] > 200 && p[1] < 60),
        "visible region of negative-origin clip should render"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 70, 70, 4, |p| p[0] < 40
            && p[1] < 40
            && p[2] < 40),
        "pixels outside negative-origin clip must remain background"
    );
}

/// Text uses glyph material id 6. Under a translated clip it must be clipped in
/// world space and must not be culled/misplaced by local-space clip math.
#[test]
fn text_is_clipped_in_world_space() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping text_is_clipped_in_world_space: no adapter");
        return;
    }
    let (w, h) = (240u32, 120u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let encoder = renderer.begin_frame_headless();

    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_transform([20.0, 20.0], [1.0, 1.0], 0.0);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 70.0, 50.0)); // world 20..90 x 20..70
    renderer.draw_text_raw(
        "CLIPPED TEXT SHOULD NOT LEAK",
        0.0,
        28.0,
        24.0,
        [1.0, 1.0, 1.0, 1.0],
    );
    renderer.pop_clip_rect();
    renderer.pop_transform();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let white_inside = count_matching(&pixels, w, h, |p| p[0] > 180 && p[1] > 180 && p[2] > 180);
    assert!(
        white_inside > 20,
        "text should render inside translated clip (white pixels={white_inside})"
    );

    // Region far right of the clip but on the same text baseline; without
    // world-space clipping, long text leaks here.
    let leaked = has_pixel_near(&pixels, w, h, 180, 45, 8, |p| {
        p[0] > 120 && p[1] > 120 && p[2] > 120
    });
    assert!(
        !leaked,
        "text leaked outside translated clip; clip rect was likely not transformed/intersected in world space"
    );
}

/// SVG icons in TopUI context must still render (context-aware material routing)
/// and must not be dropped by local-space culling when translated.
#[test]
fn top_ui_svg_renders_under_transform() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping top_ui_svg_renders_under_transform: no adapter");
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="32" height="32" xmlns="http://www.w3.org/2000/svg">
        <rect x="0" y="0" width="32" height="32" fill="rgb(0,255,0)"/>
    </svg>"#;
    renderer.load_svg("test_green_icon", svg);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.set_material(DrawMaterial::TopUI);
    renderer.push_transform([90.0, 90.0], [1.0, 1.0], 0.0);
    Renderer::draw_svg(
        &mut renderer,
        "test_green_icon",
        Rect::new(0.0, 0.0, 32.0, 32.0),
    );
    renderer.pop_transform();
    renderer.set_material(DrawMaterial::Opaque);

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    assert!(
        has_pixel_near(&pixels, w, h, 105, 105, 6, |p| p[1] > 170
            && p[0] < 80
            && p[2] < 80),
        "TopUI SVG should render at transformed world position"
    );
    assert!(
        has_pixel_near(&pixels, w, h, 10, 10, 4, |p| p[1] < 40),
        "TopUI SVG must not render at local origin"
    );
}

/// A translated SVG outside the active world-space clip must not draw.
#[test]
fn svg_outside_world_clip_is_culled() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping svg_outside_world_clip_is_culled: no adapter");
        return;
    }
    let (w, h) = (160u32, 160u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");
    let svg = br#"<svg width="32" height="32" xmlns="http://www.w3.org/2000/svg">
        <rect x="0" y="0" width="32" height="32" fill="rgb(255,0,255)"/>
    </svg>"#;
    renderer.load_svg("test_magenta_icon", svg);

    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 40.0, 40.0)); // world clip near origin
    renderer.push_transform([100.0, 100.0], [1.0, 1.0], 0.0);
    // Local rect is (0,0,32,32), but world position is (100,100), outside clip.
    Renderer::draw_svg(
        &mut renderer,
        "test_magenta_icon",
        Rect::new(0.0, 0.0, 32.0, 32.0),
    );
    renderer.pop_transform();
    renderer.pop_clip_rect();

    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let magenta = count_matching(&pixels, w, h, |p| p[0] > 170 && p[2] > 170 && p[1] < 80);
    assert_eq!(
        magenta, 0,
        "SVG outside world clip must not render (found {magenta} magenta pixels)"
    );
}

/// Material/draw state must not leak across frames. A TopUI frame followed by a
/// normal text frame must still render text.
#[test]
fn material_state_does_not_leak_across_frames() {
    let _gpu_lock = crate::common::gpu_lock();
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping material_state_does_not_leak_across_frames: no adapter");
        return;
    }
    let (w, h) = (256u32, 128u32);
    let mut renderer = pollster::block_on(GpuRenderer::forge_headless(w, h)).expect("headless");

    // Frame 1: put renderer into TopUI state.
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.set_material(DrawMaterial::TopUI);
    renderer.fill_rect(Rect::new(10.0, 10.0, 30.0, 30.0), [0.2, 0.2, 0.8, 1.0]);
    renderer.render_frame();
    renderer.end_frame(encoder);

    // Frame 2: no material set; state reset must restore normal routing.
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(
        Rect::new(0.0, 0.0, w as f32, h as f32),
        [0.0, 0.0, 0.0, 1.0],
    );
    renderer.draw_text_raw("Parity", 20.0, 40.0, 28.0, [1.0, 1.0, 1.0, 1.0]);
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = capture_frame(&mut renderer);

    let white = count_matching(&pixels, w, h, |p| p[0] > 200 && p[1] > 200 && p[2] > 200);
    assert!(
        white > 20,
        "text should render after a TopUI frame (got {white} white pixels); material state leaked across frames"
    );
}
