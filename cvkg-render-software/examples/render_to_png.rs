//! Render a view headlessly with the software renderer and write a PNG.
//!
//! This is the pixel half of headless verification: `CvkgHeadless` (in the
//! `cvkg` facade) gives you the VDOM, layout and telemetry without a window,
//! and this example turns actual draw calls into an inspectable image that a
//! human or a vision model can review.
//!
//! Run it:
//!
//! ```bash
//! cargo run -p cvkg-render-software --example render_to_png -- /tmp/cvkg.png
//! ```

use cvkg_core::{Never, Rect, Renderer, View};
use cvkg_export_raster::{CapturedFrame, encode_png};
use cvkg_render_software::SoftwareRenderer;

/// A small dashboard-ish composition drawn with the software renderer.
struct Panel;

impl View for Panel {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Panel draws directly")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Background.
        renderer.fill_rect(rect, [0.05, 0.06, 0.10, 1.0]);

        // Card surface with a border.
        let card = Rect::new(
            rect.x + 32.0,
            rect.y + 32.0,
            rect.width - 64.0,
            rect.height - 64.0,
        );
        renderer.fill_rounded_rect(card, 16.0, [0.13, 0.16, 0.24, 1.0]);
        renderer.stroke_rounded_rect(card, 16.0, [0.28, 0.36, 0.52, 1.0], 2.0);

        // Accent orb.
        renderer.fill_ellipse(
            Rect::new(card.x + 24.0, card.y + 24.0, 56.0, 56.0),
            [0.98, 0.55, 0.20, 1.0],
        );

        // Text: title, subtitle and a value beside the progress bar.
        renderer.draw_text_raw(
            "Headless render",
            card.x + 96.0,
            card.y + 30.0,
            20.0,
            [0.88, 0.92, 0.98, 1.0],
        );
        renderer.draw_text_raw(
            "software backend, no window",
            card.x + 96.0,
            card.y + 58.0,
            12.0,
            [0.55, 0.63, 0.76, 1.0],
        );
        renderer.draw_text_raw(
            "68%",
            card.x + 24.0,
            card.y + 92.0,
            12.0,
            [0.55, 0.75, 0.68, 1.0],
        );

        // Progress track and fill.
        let track = Rect::new(card.x + 24.0, card.y + 110.0, card.width - 48.0, 12.0);
        renderer.fill_rounded_rect(track, 6.0, [0.20, 0.24, 0.34, 1.0]);
        renderer.fill_rounded_rect(
            Rect::new(track.x, track.y, track.width * 0.68, track.height),
            6.0,
            [0.30, 0.78, 0.62, 1.0],
        );

        // Two small stat pills.
        for (index, color) in [[0.36, 0.55, 0.95, 1.0], [0.90, 0.36, 0.55, 1.0]]
            .into_iter()
            .enumerate()
        {
            renderer.fill_rounded_rect(
                Rect::new(
                    card.x + 24.0 + index as f32 * 104.0,
                    card.y + 140.0,
                    92.0,
                    26.0,
                ),
                8.0,
                color,
            );
        }
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        _proposal: cvkg_core::layout::SizeProposal,
    ) -> cvkg_core::Size {
        cvkg_core::Size {
            width: 480.0,
            height: 260.0,
        }
    }
}

fn main() {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/tmp/cvkg.png".to_string());
    let width = 480u32;
    let height = 260u32;

    let mut renderer = SoftwareRenderer::new(width, height);
    let viewport = Rect::new(0.0, 0.0, width as f32, height as f32);
    Panel.render(&mut renderer, viewport);

    // Packed framebuffer (R in the lowest byte) to tightly packed RGBA8.
    let rgba: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|pixel| {
            [
                (pixel & 0xFF) as u8,
                ((pixel >> 8) & 0xFF) as u8,
                ((pixel >> 16) & 0xFF) as u8,
                ((pixel >> 24) & 0xFF) as u8,
            ]
        })
        .collect();

    let frame = CapturedFrame {
        width,
        height,
        rgba,
    };
    let png = encode_png(&frame).expect("encode PNG");
    std::fs::write(&output, &png).expect("write PNG");

    let distinct: std::collections::BTreeSet<u32> =
        renderer.framebuffer().pixels().iter().copied().collect();
    println!(
        "wrote {output} ({width}x{height}, {} bytes, {} distinct colors)",
        png.len(),
        distinct.len()
    );
    assert!(distinct.len() > 4, "the frame should not be a flat color");
}
