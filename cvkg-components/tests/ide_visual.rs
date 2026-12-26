use cvkg_components::Text;
use cvkg_core::{Rect, Renderer, View};

#[path = "common/ide_visual.rs"]
mod ide_visual;

/// Smoke fixture combining a bright `Text` glyph run with a known opaque red
/// accent bar, so legibility and framebuffer byte order are both exercised.
struct HarnessSmoke {
    label: Text,
}

impl View for HarnessSmoke {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Horizontal red -> gold bar: >= 120 distinct RGBA values plus a known
        // red-dominant left edge for verifying framebuffer byte order.
        renderer.draw_linear_gradient(
            Rect::new(4.0, 64.0, 120.0, 16.0),
            [1.0, 0.0, 0.0, 1.0],
            [1.0, 0.84, 0.0, 1.0],
            0.0,
        );
        self.label.render(renderer, rect);
    }
}

#[test]
fn renders_and_passes_legibility() {
    let view = HarnessSmoke {
        label: Text::new("IDE").font_size(48.0),
    };
    let png = ide_visual::render_frame(&view, 420, 180);
    ide_visual::assert_legible(&png, 100, 3.0);
    let bg = ide_visual::ide_background_rgba();
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(4.0, 64.0, 120.0, 16.0),
        bg,
        1000,
    );
    // Prove the Text glyphs themselves rasterized, independently of the gradient.
    ide_visual::assert_region_not_background(&png, Rect::new(0.0, 0.0, 200.0, 60.0), bg, 50);
    // Confirm u32 -> RGBA unpacking: the opaque red rect must decode with red
    // dominating green and blue, not BGR or ARGB ordering.
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    let px = img.get_pixel(8, 70).0;
    assert!(
        px[0] > 200 && px[1] < 40 && px[2] < 40 && px[3] >= 200,
        "unexpected RGBA byte order: {px:?}"
    );
    ide_visual::save_review_png("harness_smoke", &png);
}
