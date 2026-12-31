//! Floating holographic runic projection with reduced-motion snap.

use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};

/// Injectable palette for [`HolographicRunestone`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct HologramPalette {
    pub glow: [f32; 4],
    pub glyph: [f32; 4],
}

impl Default for HologramPalette {
    fn default() -> Self {
        Self {
            glow: theme::accent(),
            glyph: theme::text(),
        }
    }
}

impl HologramPalette {
    /// Override the projection glow color.
    pub fn with_glow(mut self, c: [f32; 4]) -> Self {
        self.glow = c;
        self
    }
    /// Override the glyph color.
    pub fn with_glyph(mut self, c: [f32; 4]) -> Self {
        self.glyph = c;
        self
    }
}

/// A floating, semi-transparent 3D runic element.
///
/// Purely decorative display view: float, scanline flicker and multi-layer
/// projection animate from `renderer.elapsed_time()` and snap to the static
/// center frame when `crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState).suppresses_motion()` or `NO_ANIMATIONS` is set.
#[doc(alias = "HolographicDisplay")]
pub struct HolographicRunestone {
    pub rune: char,
    pub size: f32,
    pub palette: Option<HologramPalette>,
}

impl HolographicRunestone {
    /// Create a rune projection of `size` pixels.
    pub fn new(rune: char, size: f32) -> Self {
        Self {
            rune,
            size,
            palette: None,
        }
    }
    /// Override the projection palette.
    pub fn palette(mut self, palette: HologramPalette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl View for HolographicRunestone {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HolographicRunestone");
        let p = self.palette.clone().unwrap_or_default();
        let reduced = crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion();
        let t = if reduced {
            0.0
        } else {
            renderer.elapsed_time()
        };
        let center_x = rect.x + rect.width / 2.0;
        let center_y = rect.y + rect.height / 2.0;
        let float_y = if reduced { 0.0 } else { (t * 2.0).sin() * 8.0 };
        let scale = if reduced {
            1.0
        } else {
            1.0 + (t * 3.0).cos() * 0.05
        };
        let flicker = if reduced || (t * 20.0).sin() <= 0.95 {
            1.0
        } else {
            0.45
        };
        let mut glow = p.glow;
        glow[3] *= flicker;

        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border_strong(), 1.0);
        // Holographic scanlines and frame brackets.
        let mut scanline = p.glow;
        scanline[3] *= 0.18;
        let mut sy = rect.y + 12.0;
        while sy < rect.y + rect.height - 8.0 {
            renderer.draw_line(
                rect.x + 8.0,
                sy,
                rect.x + rect.width - 8.0,
                sy,
                scanline,
                0.5,
            );
            sy += 12.0;
        }
        let b = 10.0;
        renderer.draw_line(
            rect.x + 4.0,
            rect.y + 4.0,
            rect.x + 4.0 + b,
            rect.y + 4.0,
            p.glow,
            1.0,
        );
        renderer.draw_line(
            rect.x + 4.0,
            rect.y + 4.0,
            rect.x + 4.0,
            rect.y + 4.0 + b,
            p.glow,
            1.0,
        );
        renderer.draw_line(
            rect.x + rect.width - 4.0 - b,
            rect.y + rect.height - 4.0,
            rect.x + rect.width - 4.0,
            rect.y + rect.height - 4.0,
            p.glow,
            1.0,
        );
        renderer.draw_line(
            rect.x + rect.width - 4.0,
            rect.y + rect.height - 4.0 - b,
            rect.x + rect.width - 4.0,
            rect.y + rect.height - 4.0,
            p.glow,
            1.0,
        );
        for i in 0..3 {
            let offset = i as f32 * 2.0 * scale;
            let mut c = p.glyph;
            c[3] *= 0.75 / (i + 1) as f32;
            renderer.draw_text_raw(
                &self.rune.to_string(),
                center_x - self.size / 2.0 + offset,
                center_y - self.size / 2.0 + float_y + offset,
                self.size * scale,
                c,
            );
        }

        renderer.gungnir(
            Rect {
                x: center_x - self.size * 0.6,
                y: center_y + self.size * 0.6 + float_y,
                width: self.size * 1.2,
                height: 10.0,
            },
            glow,
            5.0,
            0.3,
        );
        renderer.pop_vnode();
    }
}

/// Standard English alias for HolographicRunestone.
pub use HolographicRunestone as HolographicDisplay;
