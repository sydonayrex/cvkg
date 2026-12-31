use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::time::Duration;

/// RunestoneDecoder - A text component that "deciphers" ancient runes into digital text.
/// Section 4.12: "Reading the Runes -- Temporal data reconstruction."
/// Also available as `Decoder` via `cvkg::prelude::*` or directly via `use RunestoneDecoder as Decoder`.
pub use RunestoneDecoder as Decoder;

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
#[doc(alias = "Decoder")]
pub struct RunestoneDecoder {
    pub text: String,
    pub duration: Duration,
    pub start_time: f32,
}

impl RunestoneDecoder {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            duration: Duration::from_secs(2),
            start_time: 0.0,
        }
    }

    pub fn with_duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }
}

impl View for RunestoneDecoder {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "RunestoneDecoder");
        renderer.fill_rounded_rect(rect, 6.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 6.0, theme::border_strong(), 1.0);
        renderer.draw_text_raw(
            "DECIPHER",
            rect.x + 8.0,
            rect.y + 6.0,
            10.0,
            theme::text_muted(),
        );
        let font_size = (rect.height * 0.36).clamp(14.0, 26.0);
        let text_y = rect.y + rect.height * 0.48;
        let progress = if crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion()
        {
            1.0
        } else {
            let t = renderer.elapsed_time();
            ((t - self.start_time) / self.duration.as_secs_f32()).clamp(0.0, 1.0)
        };
        let bar = Rect::new(
            rect.x + 8.0,
            rect.y + rect.height - 10.0,
            rect.width - 16.0,
            4.0,
        );
        renderer.fill_rounded_rect(bar, 2.0, theme::border_strong());
        renderer.fill_rounded_rect(
            Rect::new(bar.x, bar.y, bar.width * progress, bar.height),
            2.0,
            theme::accent(),
        );
        if crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion()
        {
            // Reduced motion: snap directly to the fully deciphered text.
            renderer.draw_text_raw(&self.text, rect.x + 8.0, text_y, font_size, theme::text());
            renderer.pop_vnode();
            return;
        }
        let t = renderer.elapsed_time();

        let runes = [
            'ᚠ', 'ᚢ', 'ᚦ', 'ᚨ', 'ᚱ', 'ᚲ', 'ᚷ', 'ᚹ', 'ᚺ', 'ᚻ', 'ᚼ', 'ᛁ', 'ᛃ', 'ᛇ', 'ᛈ', 'ᛉ', 'ᛊ',
            'ᛏ', 'ᛒ', 'ᛖ', 'ᛗ', 'ᛚ', 'ᛜ', 'ᛟ', 'ᛞ',
        ];

        let mut display_text = String::new();
        let chars: Vec<char> = self.text.chars().collect();

        for (i, &c) in chars.iter().enumerate() {
            let char_progress = (progress * chars.len() as f32) - i as f32;
            let char_progress = char_progress.clamp(0.0, 1.0);

            if char_progress >= 1.0 {
                display_text.push(c);
            } else if char_progress > 0.0 {
                // Cycle runes based on time
                let rune_idx = ((t * 20.0 + i as f32) as usize) % runes.len();
                display_text.push(runes[rune_idx]);
            } else {
                // Hidden or first rune
                display_text.push(' ');
            }
        }

        let color = theme::accent(); // Cyan deciphering glow
        renderer.draw_text_raw(&display_text, rect.x + 8.0, text_y, font_size, color);
        renderer.pop_vnode();
    }
}
