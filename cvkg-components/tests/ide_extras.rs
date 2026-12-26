#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_core::ide::file_model::DiagnosticSeverity;
use cvkg_core::{Rect, View};
use cvkg_components::ide_extras::citation_chip::CitationChip;
use cvkg_components::ide_extras::linter_palette::{
    LinterColorScheme, LinterPalette, LinterRole, color_for, draw_squiggle, glyph_for,
    render_linter_legend, role_from_severity,
};
use ide_visual::{IDE_BACKGROUND, assert_legible, assert_region_not_background, contrast_ratio, ide_background_rgba, relative_luminance, render_frame, save_review_png};

fn rgb_u8(c: [f32; 4]) -> [u8; 3] {
    [
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
    ]
}

fn bg_luminance() -> f32 {
    relative_luminance(rgb_u8(IDE_BACKGROUND))
}

#[test]
fn linter_scheme_contrast_and_roles() {
    let scheme = LinterColorScheme::for_test_dark();
    let roles = [
        LinterRole::Error,
        LinterRole::Warning,
        LinterRole::Info,
        LinterRole::Hint,
        LinterRole::Unused,
        LinterRole::Deprecated,
        LinterRole::Suppressed,
    ];
    for role in roles {
        let c = color_for(&scheme, role);
        assert_eq!(c[3], 1.0, "role {role:?} must be opaque");
        let ratio = contrast_ratio(relative_luminance(rgb_u8(c)), bg_luminance());
        assert!(ratio >= 3.0, "role {role:?} contrast {ratio:.2} < 3.0");
    }
    let mut glyphs = std::collections::HashSet::new();
    for role in roles {
        assert!(glyphs.insert(glyph_for(role)), "duplicate glyph for {role:?}");
    }
    assert_eq!(role_from_severity(DiagnosticSeverity::Error), LinterRole::Error);
    assert_eq!(role_from_severity(DiagnosticSeverity::Warning), LinterRole::Warning);
    assert_eq!(role_from_severity(DiagnosticSeverity::Info), LinterRole::Info);
    assert_eq!(role_from_severity(DiagnosticSeverity::Hint), LinterRole::Hint);
    assert_eq!(scheme.squiggle_thickness, 1.5);
    assert_eq!(scheme.gutter_marker_width, 3.0);
}

#[test]
fn linter_default_is_theme_derived_and_builder_overrides() {
    let default = LinterColorScheme::default();
    assert_eq!(default.error, cvkg_components::theme::error_color());
    assert_eq!(default.warning, cvkg_components::theme::warning());
    let overridden = default.clone().with_role(LinterRole::Error, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(overridden.error, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(overridden.warning, default.warning);
}

#[test]
fn linter_squiggle_stays_within_rect() {
    use cvkg_core::testing::MockRenderer;
    let mut renderer = MockRenderer::new();
    let rect = Rect::new(10.0, 20.0, 100.0, 3.0);
    draw_squiggle(&mut renderer, rect, LinterRole::Error, &LinterColorScheme::for_test_dark());
    for call in &renderer.calls {
        match call {
            cvkg_core::testing::DrawCall::FillRect { rect: r, .. } => {
                assert!(r.x >= rect.x && r.x + r.width <= rect.x + rect.width + 0.01);
                assert!(r.y >= rect.y && r.y + r.height <= rect.y + rect.height + 0.01);
            }
            cvkg_core::testing::DrawCall::DrawLine { x1, y1, x2, y2, .. } => {
                assert!(*x1 >= rect.x && *x2 <= rect.x + rect.width + 0.01);
                assert!(*y1 >= rect.y && *y2 <= rect.y + rect.height + 0.01);
            }
            _ => {}
        }
    }
    assert!(!renderer.calls.is_empty());
}

#[test]
fn linter_palette_renders_legibly() {
    let scheme = LinterColorScheme::for_test_dark();
    let view = LinterPalette { scheme: &scheme, show_legend: true };
    let png = render_frame(&view, 420, 80);
    assert_legible(&png, 200, 3.0);
    save_review_png("linter_palette", &png);
    let mut legend_renderer = cvkg_core::testing::MockRenderer::new();
    render_linter_legend(&mut legend_renderer, Rect::new(0.0, 0.0, 420.0, 80.0), &scheme);
    assert!(!legend_renderer.calls.is_empty());
}

struct CitationProse;

impl View for CitationProse {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let text = cvkg_components::theme::text();
        renderer.draw_text_raw("Layout invariants are defined in", rect.x + 8.0, rect.y + 5.0, 14.0, text);
        let chip = CitationChip::new("[1]", "docs/spec.md")
            .preview("Section 2: layout invariants")
            .active(true);
        chip.render(renderer, Rect::new(rect.x + 8.0, rect.y + 32.0, 340.0, 100.0));
        let broken = CitationChip::new("[2]", "missing/file.rs").broken(true);
        broken.render(renderer, Rect::new(rect.x + 8.0, rect.y + 138.0, 340.0, 28.0));
    }
}

#[test]
fn citation_chip_renders_pill_and_preview() {
    let png = render_frame(&CitationProse, 420, 180);
    save_review_png("citation_chip", &png);
    assert_legible(&png, 180, 3.0);
    assert_region_not_background(&png, Rect::new(0.0, 30.0, 220.0, 28.0), ide_background_rgba(), 120);
    assert_region_not_background(&png, Rect::new(0.0, 62.0, 320.0, 70.0), ide_background_rgba(), 200);

    let broken = CitationChip::new("[2]", "missing/file.rs").broken(true);
    let broken_png = render_frame(&broken, 420, 48);
    assert_legible(&broken_png, 60, 3.0);
}
