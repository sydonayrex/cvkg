//! Headless visual integration tests for the theme showcases composed from
//! actual `cvkg_components` views: **Cyberpunk** and **Apocalyptic**.
//!
//! Both themes are driven through `cvkg_components::harness` palettes and
//! views (plus the shared display-only IDE panels) and rendered at 1344x756.
//! Each test asserts WCAG legibility, checks interior-column contrast, and
//! saves a review PNG under `<temp_dir>/opencode/ide-review/theme_<name>.png`.

#[path = "apocalyptic_composed.rs"]
mod apocalyptic_composed;
#[path = "cyberpunk_composed.rs"]
mod cyberpunk_composed;
#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::harness::{HarnessPalette, HarnessStyle};
use cvkg_core::Rect;
use cvkg_themes::{Theme, ThemeFlair};

fn save_and_check(name: &str, png: &[u8], regions: &[Rect]) {
    ide_visual::save_review_png(name, png);
    ide_visual::assert_legible(png, 150, 3.0);
    for region in regions {
        ide_visual::assert_region_contrast(png, *region, 4.5, 0.03);
    }
}

/// Cyberpunk theme: liquid-glass header, tabs, explorer/rail, editor with
/// inline diff + agent patch popover, right-hand viewport/graph/terminal, and
/// the floating AI chat dock, all driven by the `cvkg_components` harness.
#[test]
fn cyberpunk_neon_preset_renders_chrome() {
    let theme = Theme::cyberpunk_neon();
    assert_eq!(theme.flair(), Some(ThemeFlair::Cyberpunk));
    let palette = HarnessPalette::cyberpunk_palette(
        cvkg_components::theme::color("primary"),
        cvkg_components::theme::color("success"),
    );
    assert_eq!(palette.style, HarnessStyle::Cyberpunk);

    let png = cyberpunk_composed::render_frame(&cyberpunk_composed::CyberpunkIdeView);
    save_and_check(
        "theme_cyberpunk",
        &png,
        &[
            Rect::new(60.0, 106.0, 242.0, 590.0),
            Rect::new(310.0, 106.0, 692.0, 590.0),
            Rect::new(1008.0, 106.0, 312.0, 590.0),
        ],
    );
}

/// Apocalyptic theme: clay desktop, leather workspace card, metal cards on
/// leather backings, leather title bar with metal file menu, copilot, schema
/// graph, diagnostics, and terminal, all driven by the `cvkg_components` harness.
#[test]
fn post_apocalyptic_salvage_preset_renders_chrome() {
    let theme = Theme::post_apocalyptic_salvage();
    assert_eq!(theme.flair(), Some(ThemeFlair::PostApocalyptic));
    let palette = HarnessPalette::apocalyptic_palette(
        cvkg_components::theme::color("primary"),
        cvkg_components::theme::color("success"),
    );
    assert_eq!(palette.style, HarnessStyle::Apocalyptic);

    let png = apocalyptic_composed::render_frame(&apocalyptic_composed::ApocalypticIdeView);
    save_and_check(
        "theme_post_apocalyptic",
        &png,
        &[
            Rect::new(42.0, 140.0, 244.0, 350.0),
            Rect::new(324.0, 148.0, 648.0, 370.0),
            Rect::new(1014.0, 140.0, 288.0, 200.0),
        ],
    );
}
