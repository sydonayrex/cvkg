//! Standard media validation: SVG (static + animated), PNG rasterization,
//! raymarched volumetric physics, all canonical + procedural materials,
//! glyph/text rendering, text editing, highlighting, lint/diff colors, and
//! terminal rendering — exercised on both the software and GPU backends.
//!
//! GPU tests self-skip when no Vulkan adapter is available (same guard as
//! `headless_render.rs` / `visual_regression.rs`). Software tests always run.
//!
//! Materials without a surface renderer (procedural-only presets: mud,
//! brushed metal, pebbled bison leather, water puddles, solid resin) are
//! validated as PBR data: presets must be in physical range and pairwise
//! distinct. Their on-screen representation is exercised through the
//! canonical `MaterialKind` surfaces that share the same shader pipeline.

mod common;

use cvkg_components::{
    CodeLine, HarnessCodeEditor, HarnessPalette, LiquidKind, MaterialKind, MaterialPreset,
    PtyTerminal, SolidKind, TextEditor, TokenColor, draw_material_surface, highlight,
};
use cvkg_core::{FrameRenderer, Rect, Renderer, View};
use cvkg_materials::ProceduralMaterial;
use cvkg_render_gpu::GpuRenderer;
use cvkg_render_software::SoftwareRenderer;

const W: u32 = 320;
const H: u32 = 240;
const BG: [f32; 4] = [0.02, 0.02, 0.03, 1.0];

/// Count framebuffer pixels differing from the background by more than
/// `delta` in any channel.
fn count_non_bg(px: &[u32], bg: [u8; 4], delta: u8) -> usize {
    px.iter()
        .filter(|&&p| {
            let (r, g, b, a) = (
                (p & 0xff) as u8,
                ((p >> 8) & 0xff) as u8,
                ((p >> 16) & 0xff) as u8,
                ((p >> 24) & 0xff) as u8,
            );
            (r as i16 - bg[0] as i16).unsigned_abs() > delta as u16
                || (g as i16 - bg[1] as i16).unsigned_abs() > delta as u16
                || (b as i16 - bg[2] as i16).unsigned_abs() > delta as u16
                || a != bg[3]
        })
        .count()
}

fn bg_u8(c: [f32; 4]) -> [u8; 4] {
    [
        (c[0].clamp(0.0, 1.0) * 255.0) as u8,
        (c[1].clamp(0.0, 1.0) * 255.0) as u8,
        (c[2].clamp(0.0, 1.0) * 255.0) as u8,
        (c[3].clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

fn fixture(rel: &str) -> Vec<u8> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(rel);
    std::fs::read(&path).unwrap_or_else(|e| panic!("read fixture {path:?}: {e}"))
}

fn animated_fixtures() -> Vec<&'static str> {
    vec![
        "../docs/micro-animations/button-press-animated.svg",
        "../docs/micro-animations/focus-ring-animated.svg",
        "../docs/micro-animations/hover-lift-animated.svg",
        "../docs/micro-animations/toggle-animated.svg",
        "../cvkg-components/src/visual/loader.svg",
    ]
}

/// Fixtures whose animated attributes are visible on the software SVG
/// rasterizer. `loader.svg` animates only a `<mask>` stroke-dashoffset and a
/// group-level `opacity` — the software rasterizer recurses groups without
/// applying group opacity or masks, so those animations parse correctly but
/// cannot change pixels there. (The GPU path renders them.)
fn software_visible_animated_fixtures() -> Vec<&'static str> {
    vec![
        "../docs/micro-animations/button-press-animated.svg",
        "../docs/micro-animations/focus-ring-animated.svg",
        "../docs/micro-animations/hover-lift-animated.svg",
        "../docs/micro-animations/toggle-animated.svg",
    ]
}

fn static_fixtures() -> Vec<&'static str> {
    vec![
        "../docs/micro-animations/button-press-static.svg",
        "../docs/micro-animations/focus-ring-static.svg",
        "../docs/micro-animations/hover-lift-static.svg",
        "../docs/micro-animations/toggle-static.svg",
    ]
}

// ── SVG: software backend ────────────────────────────────────────────────────

#[test]
fn svg_static_fixtures_render_on_software() {
    for rel in static_fixtures() {
        let data = fixture(rel);
        let mut r = SoftwareRenderer::with_color(W, H, BG);
        r.load_svg("fixture", &data);
        r.draw_svg("fixture", Rect::new(10.0, 10.0, 200.0, 200.0));
        let n = count_non_bg(r.framebuffer().pixels(), bg_u8(BG), 8);
        assert!(n > 50, "{rel}: expected visible SVG pixels, got {n}");
    }
}

#[test]
fn svg_animated_fixtures_advance_with_time_on_software() {
    // Probe at 1.0s: the fixtures have durations 2.4s–4s and their keyTimes
    // place meaningful motion at t≈1s. (Some fixtures, e.g. focus-ring, are
    // intentionally static for the first ~18% of their timeline.)
    for rel in software_visible_animated_fixtures() {
        let data = fixture(rel);
        let mut r0 = SoftwareRenderer::with_color(W, H, BG);
        r0.load_svg("fixture", &data);
        r0.draw_svg_with_offset("fixture", Rect::new(10.0, 10.0, 200.0, 200.0), 0.0);
        let mut r1 = SoftwareRenderer::with_color(W, H, BG);
        r1.load_svg("fixture", &data);
        r1.draw_svg_with_offset("fixture", Rect::new(10.0, 10.0, 200.0, 200.0), 1.0);
        let px0 = r0.framebuffer().pixels();
        let px1 = r1.framebuffer().pixels();
        assert!(
            px0.iter().zip(px1.iter()).any(|(a, b)| a != b),
            "{rel}: animated SVG should differ between t=0 and t=1.0"
        );
    }
}

// ── SVG: GPU backend ──────────────────────────────────────────────────────────

#[tokio::test]
async fn svg_fixtures_render_on_gpu() {
    let _process_lock = crate::common::gpu_process_lock();
    let _gpu_lock = crate::common::gpu_lock().await;
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping svg_fixtures_render_on_gpu: no adapter");
        return;
    }
    for rel in animated_fixtures().into_iter().chain(static_fixtures()) {
        let data = fixture(rel);
        let mut renderer = GpuRenderer::forge_headless(W, H)
            .await
            .expect("headless renderer");
        let encoder = renderer.begin_frame_headless();
        renderer.fill_rect(Rect::new(0.0, 0.0, W as f32, H as f32), BG);
        renderer.load_svg("fixture", &data);
        // Inherent GpuRenderer::draw_svg shadows the trait method; use the
        // trait entry point so the call signature matches the software path.
        Renderer::draw_svg(&mut renderer, "fixture", Rect::new(10.0, 10.0, 200.0, 200.0));
        renderer.render_frame();
        renderer.end_frame(encoder);
        let pixels = renderer.capture_frame().await.expect("capture");
        let non_bg = pixels
            .as_chunks::<4>().0.iter()
            .filter(|p| {
                let b = bg_u8(BG);
                (p[0] as i16 - b[0] as i16).unsigned_abs() > 8
                    || (p[1] as i16 - b[1] as i16).unsigned_abs() > 8
                    || (p[2] as i16 - b[2] as i16).unsigned_abs() > 8
            })
            .count();
        assert!(non_bg > 50, "{rel}: expected visible SVG pixels on GPU, got {non_bg}");
    }
}

// ── PNG rasterization ─────────────────────────────────────────────────────────

fn sample_png() -> Vec<u8> {
    use image::{ImageFormat, Rgba, RgbaImage};
    let img = RgbaImage::from_fn(4, 4, |x, y| match (x, y) {
        (0, 0) => Rgba([255, 0, 0, 255]),
        (1, 0) => Rgba([0, 255, 0, 255]),
        (2, 0) => Rgba([0, 0, 255, 255]),
        (3, 0) => Rgba([255, 255, 0, 255]),
        _ => Rgba([40, 40, 60, 255]),
    });
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).expect("encode png");
    buf.into_inner()
}

#[test]
fn png_rasterizes_on_software() {
    let mut r = SoftwareRenderer::with_color(8, 8, BG);
    r.load_image("logo", &sample_png());
    assert!(r.has_image("logo"));
    r.draw_image("logo", Rect::new(0.0, 0.0, 4.0, 4.0));
    let px = r.framebuffer().pixels();
    let unpack = |i: usize| {
        let p = px[i];
        [
            (p & 0xff) as u8,
            ((p >> 8) & 0xff) as u8,
            ((p >> 16) & 0xff) as u8,
            ((p >> 24) & 0xff) as u8,
        ]
    };
    // Top-left source pixel is opaque red; top row should carry the four
    // distinct source colors in order.
    assert!(unpack(0)[0] > 200 && unpack(0)[1] < 60, "pixel (0,0) should be red: {:?}", unpack(0));
    assert!(unpack(1)[1] > 200, "pixel (1,0) should be green: {:?}", unpack(1));
    assert!(unpack(2)[2] > 200, "pixel (2,0) should be blue: {:?}", unpack(2));
    assert!(
        unpack(3)[0] > 200 && unpack(3)[1] > 200,
        "pixel (3,0) should be yellow: {:?}",
        unpack(3)
    );
}

#[tokio::test]
async fn png_rasterizes_on_gpu() {
    let _process_lock = crate::common::gpu_process_lock();
    let _gpu_lock = crate::common::gpu_lock().await;
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping png_rasterizes_on_gpu: no adapter");
        return;
    }
    let mut renderer = GpuRenderer::forge_headless(8, 8)
        .await
        .expect("headless renderer");
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(Rect::new(0.0, 0.0, 8.0, 8.0), BG);
    renderer.load_image("logo", &sample_png());
    renderer.draw_image("logo", Rect::new(0.0, 0.0, 4.0, 4.0));
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = renderer.capture_frame().await.expect("capture");
    // Pixel (0,0) must be red-dominant (allowing tonemapping headroom).
    assert!(pixels[0] > 120 && pixels[1] < 90 && pixels[2] < 90, "GPU pixel (0,0) should be red: {:?}", &pixels[..4]);
    // Pixel (2,0) must be blue-dominant.
    let i = 2 * 4;
    assert!(pixels[i + 2] > 120 && pixels[i] < 90, "GPU pixel (2,0) should be blue: {:?}", &pixels[i..i + 4]);
}

// ── Materials: all 14 canonical surfaces on software ─────────────────────────

const ALL_KINDS: [MaterialKind; 14] = [
    MaterialKind::Liquid(LiquidKind::LiquidGlass),
    MaterialKind::Liquid(LiquidKind::LiquidMetal),
    MaterialKind::Liquid(LiquidKind::LiquidCeramic),
    MaterialKind::Liquid(LiquidKind::LiquidPorcelain),
    MaterialKind::Liquid(LiquidKind::LiquidResin),
    MaterialKind::Solid(SolidKind::SolidGlass),
    MaterialKind::Solid(SolidKind::SolidCeramic),
    MaterialKind::Solid(SolidKind::SolidPorcelain),
    MaterialKind::Solid(SolidKind::StainedGlass),
    MaterialKind::Solid(SolidKind::Leather),
    MaterialKind::Solid(SolidKind::MachinedMetal),
    MaterialKind::Solid(SolidKind::Clay),
    MaterialKind::Solid(SolidKind::PrismaticMetal),
    MaterialKind::Solid(SolidKind::SolidResin),
];

#[test]
fn all_canonical_materials_render_distinctly_on_software() {
    let mut frames: Vec<Vec<u8>> = Vec::new();
    for kind in ALL_KINDS {
        let preset = MaterialPreset::for_kind(kind);
        let mut r = SoftwareRenderer::with_color(W, H, BG);
        draw_material_surface(&mut r, Rect::new(8.0, 8.0, W as f32 - 16.0, H as f32 - 16.0), &preset, None);
        let px: Vec<u8> = r
            .framebuffer()
            .pixels()
            .iter()
            .flat_map(|p| p.to_le_bytes())
            .collect();
        let n = count_non_bg(r.framebuffer().pixels(), bg_u8(BG), 8);
        assert!(n > 200, "{kind:?}: material surface should fill its rect, got {n} non-bg pixels");
        for (j, other) in frames.iter().enumerate() {
            assert_ne!(&px, other, "{kind:?} identical to kind #{j}");
        }
        frames.push(px);
    }
}

#[test]
fn procedural_only_materials_have_physical_presets() {
    // Mud, brushed metal, pebbled bison leather, and water puddles have PBR
    // data presets but no canonical surface; validate the data. (Solid resin
    // now has a full canonical surface — see ALL_KINDS above.)
    let kinds = [
        ProceduralMaterial::Mud,
        ProceduralMaterial::BrushedMetal,
        ProceduralMaterial::PebbledBisonLeather,
        ProceduralMaterial::LiquidWater,
        ProceduralMaterial::LiquidResin,
        ProceduralMaterial::Clay,
        ProceduralMaterial::PrismaticMetal,
        ProceduralMaterial::LiquidMetal,
        ProceduralMaterial::LiquidPorcelain,
        ProceduralMaterial::SolidResin,
    ];
    let mut bases = Vec::new();
    for kind in kinds {
        let spec = cvkg_materials::ProceduralPbrSpec::preset(kind);
        assert!(spec.metallic.is_finite() && (0.0..=1.0).contains(&spec.metallic), "{kind:?} metallic out of range");
        assert!(spec.roughness.is_finite() && (0.0..=1.0).contains(&spec.roughness), "{kind:?} roughness out of range");
        assert!(spec.ior >= 1.0 && spec.ior <= 2.5, "{kind:?} ior out of range: {}", spec.ior);
        assert!(spec.clearcoat.is_finite() && (0.0..=1.0).contains(&spec.clearcoat), "{kind:?} clearcoat out of range");
        assert!(spec.base_color.iter().all(|c| (0.0..=1.0).contains(c)), "{kind:?} base_color out of range");
        assert!(spec.pattern_id > 0, "{kind:?} pattern_id must select a generator");
        assert!(
            !bases.contains(&spec.base_color),
            "{kind:?} shares base_color with an earlier preset"
        );
        bases.push(spec.base_color);
    }
}

// ── Raymarched volumetric physics ─────────────────────────────────────────────

#[test]
fn volumetric_core_and_ribbon_render_on_software() {
    let mut r = SoftwareRenderer::with_color(W, H, BG);
    r.draw_volumetric_core(
        [W as f32 / 2.0, H as f32 / 2.0],
        60.0,
        [0.2, 0.8, 1.0, 1.0],
        [1.0, 0.4, 0.9, 1.0],
        0.8,
    );
    r.draw_volumetric_ribbon(
        [20.0, 20.0, W as f32 - 40.0, 40.0],
        6.0,
        0.05,
        0.0,
        [0.3, 0.9, 0.6],
        [0.1, 0.4, 1.0],
        1.0,
    );
    let n = count_non_bg(r.framebuffer().pixels(), bg_u8(BG), 8);
    assert!(n > 200, "volumetric primitives should paint visible glow, got {n}");
}

#[tokio::test]
async fn volumetric_raymarching_renders_on_gpu() {
    let _process_lock = crate::common::gpu_process_lock();
    let _gpu_lock = crate::common::gpu_lock().await;
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping volumetric_raymarching_renders_on_gpu: no adapter");
        return;
    }
    let mut renderer = GpuRenderer::forge_headless(W, H)
        .await
        .expect("headless renderer");
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(Rect::new(0.0, 0.0, W as f32, H as f32), BG);
    renderer.draw_volumetric_core(
        [W as f32 / 2.0, H as f32 / 2.0],
        60.0,
        [0.2, 0.8, 1.0, 1.0],
        [1.0, 0.4, 0.9, 1.0],
        0.8,
    );
    renderer.draw_volumetric_ribbon(
        [20.0, 20.0, W as f32 - 40.0, 40.0],
        6.0,
        0.05,
        0.0,
        [0.3, 0.9, 0.6],
        [0.1, 0.4, 1.0],
        1.0,
    );
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = renderer.capture_frame().await.expect("capture");
    let b = bg_u8(BG);
    let non_bg = pixels
        .as_chunks::<4>().0.iter()
        .filter(|p| {
            (p[0] as i16 - b[0] as i16).unsigned_abs() > 8
                || (p[1] as i16 - b[1] as i16).unsigned_abs() > 8
                || (p[2] as i16 - b[2] as i16).unsigned_abs() > 8
        })
        .count();
    assert!(non_bg > 200, "GPU volumetric raymarching should paint glow, got {non_bg}");
}

// ── Glyphs / text ─────────────────────────────────────────────────────────────

#[test]
fn glyph_measurement_and_drawing_on_software() {
    let mut r = SoftwareRenderer::new(200, 60);
    let (w_short, h) = r.measure_text("Hi", 16.0);
    let (w_long, _) = r.measure_text("Hello, World!", 16.0);
    assert!(w_short > 0.0 && h > 0.0, "measure_text must be positive");
    assert!(w_long > w_short, "longer string must measure wider");
    r.draw_text_raw("Hi", 8.0, 20.0, 16.0, [1.0, 1.0, 1.0, 1.0]);
    let n = count_non_bg(r.framebuffer().pixels(), [0, 0, 0, 255], 8);
    assert!(n > 10, "draw_text_raw should paint glyph pixels, got {n}");
}

#[tokio::test]
async fn glyph_rendering_on_gpu() {
    let _process_lock = crate::common::gpu_process_lock();
    let _gpu_lock = crate::common::gpu_lock().await;
    if !crate::common::gpu_available() {
        eprintln!("[gpu-guard] skipping glyph_rendering_on_gpu: no adapter");
        return;
    }
    let mut renderer = GpuRenderer::forge_headless(200, 60)
        .await
        .expect("headless renderer");
    let encoder = renderer.begin_frame_headless();
    renderer.fill_rect(Rect::new(0.0, 0.0, 200.0, 60.0), [0.0, 0.0, 0.0, 1.0]);
    renderer.draw_text_raw("Hi", 8.0, 20.0, 16.0, [1.0, 1.0, 1.0, 1.0]);
    renderer.render_frame();
    renderer.end_frame(encoder);
    let pixels = renderer.capture_frame().await.expect("capture");
    let bright = pixels
        .as_chunks::<4>().0.iter()
        .filter(|p| p[0] > 40 || p[1] > 40 || p[2] > 40)
        .count();
    assert!(bright > 10, "GPU glyph rendering should paint pixels, got {bright}");
}

// ── Text editing, highlighting, lint/diff colors, terminal ───────────────────

#[test]
fn text_editor_model_edits() {
    let mut editor = TextEditor::new(|_| {});
    let mut state = cvkg_components::text_editor::EditorState::default();
    editor.insert_text(&mut state, "fn main() {}");
    assert_eq!(editor.text, "fn main() {}");
    editor.delete_backward(&mut state);
    assert_eq!(editor.text, "fn main() {");
    editor.insert_text(&mut state, "}");
    assert_eq!(editor.text, "fn main() {}");
}

#[test]
fn highlight_roles_have_distinct_colors() {
    // The default theme intentionally aliases some roles onto shared tokens
    // (Keyword/Operator/Attribute/DiagnosticWarning all use `warning`;
    // Function/Macro use `accent`; StringLit/Lifetime use `success`).
    // So assert only that every role is opaque and that semantically
    // distinct roles do not collapse onto each other.
    let theme = highlight::HighlightTheme::default();
    let roles = [
        highlight::HighlightRole::Normal,
        highlight::HighlightRole::Keyword,
        highlight::HighlightRole::StringLit,
        highlight::HighlightRole::Comment,
        highlight::HighlightRole::Number,
        highlight::HighlightRole::Function,
        highlight::HighlightRole::Type,
        highlight::HighlightRole::Operator,
        highlight::HighlightRole::Punctuation,
        highlight::HighlightRole::Variable,
        highlight::HighlightRole::DiagnosticError,
        highlight::HighlightRole::DiagnosticWarning,
    ];
    for role in roles {
        let c = highlight::role_color_in(role, &theme);
        assert!(c[3] > 0.0, "{role:?} must be opaque-ish");
        assert!(c[..3].iter().all(|v| v.is_finite()), "{role:?} color must be finite");
    }
    let distinct = |a: highlight::HighlightRole, b: highlight::HighlightRole| {
        assert_ne!(
            highlight::role_color_in(a, &theme),
            highlight::role_color_in(b, &theme),
            "{a:?} and {b:?} must not share a color"
        );
    };
    distinct(highlight::HighlightRole::Keyword, highlight::HighlightRole::Comment);
    distinct(highlight::HighlightRole::Function, highlight::HighlightRole::Type);
    distinct(highlight::HighlightRole::DiagnosticError, highlight::HighlightRole::Normal);
    distinct(highlight::HighlightRole::Number, highlight::HighlightRole::StringLit);
    distinct(highlight::HighlightRole::Punctuation, highlight::HighlightRole::Operator);
    // The opaque test-dark palette uses distinct accents for most roles but
    // intentionally aliases Normal/Variable to the same text color; assert it
    // is fully opaque and covers a broad palette (>= 10 distinct colors).
    let dark = highlight::HighlightTheme::for_test_dark();
    let mut distinct_colors: Vec<[f32; 4]> = Vec::new();
    for (i, &c) in dark.roles.iter().enumerate() {
        assert!(c[3] > 0.0, "dark role #{i} must be opaque");
        if !distinct_colors.contains(&c) {
            distinct_colors.push(c);
        }
    }
    assert!(
        distinct_colors.len() >= 10,
        "test-dark palette should expose at least 10 distinct role colors, got {}",
        distinct_colors.len()
    );
}

#[test]
fn harness_code_editor_renders_diff_and_lint_colors() {
    let palette = HarnessPalette::cyberpunk_palette([0.4, 0.8, 1.0, 1.0], [0.2, 0.9, 0.4, 1.0]);
    // Diff add/del gutter backgrounds must differ from each other.
    assert_ne!(palette.diff_add_gutter, palette.diff_del_gutter);
    assert_ne!(palette.diff_add_bg, palette.diff_del_bg);
    let lines = vec![
        CodeLine {
            number: 1,
            runs: vec![("let x = 1;".to_string(), TokenColor::Text)],
            diff: Some('+'),
        },
        CodeLine {
            number: 2,
            runs: vec![("let x = 2;".to_string(), TokenColor::Text)],
            diff: Some('-'),
        },
        CodeLine::plain(3, "fn main() {}"),
    ];
    let view = HarnessCodeEditor::new(Rect::new(0.0, 0.0, W as f32, H as f32), "demo.rs", lines);
    let mut r = SoftwareRenderer::with_color(W, H, BG);
    view.render(&mut r, Rect::new(0.0, 0.0, W as f32, H as f32));
    let n = count_non_bg(r.framebuffer().pixels(), bg_u8(BG), 8);
    assert!(n > 100, "code editor should paint gutter, text and diff marks, got {n}");
}

#[test]
fn terminal_view_renders_chrome_on_software() {
    let view = PtyTerminal::new(0x7e57_0001).title("term");
    let mut r = SoftwareRenderer::with_color(W, H, BG);
    view.render(&mut r, Rect::new(0.0, 0.0, W as f32, H as f32));
    let n = count_non_bg(r.framebuffer().pixels(), bg_u8(BG), 8);
    assert!(n > 100, "terminal should paint chrome/content, got {n}");
}
