//! DPad (directional pad) control for game UI.
//!
//! A cross-shaped input control with 4 directional buttons.

use crate::{spring_hook::motion_reduced, theme};
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// DPad direction callback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DPadDirection {
    /// Up direction.
    Up,
    /// Down direction.
    Down,
    /// Left direction.
    Left,
    /// Right direction.
    Right,
}

/// DPad control with 4 directional buttons arranged in a cross.
///
/// ## Accessibility
/// - Role: `button` for each direction
/// - Keyboard: Arrow keys map to directions
/// - ARIA: Each direction button has `aria-label` for "Up", "Down", "Left", "Right"
/// - Reduced motion: respects `is_reduced_motion()` for press animation
#[derive(Clone)]
pub struct DPadControl {
    /// Callback for directional input.
    pub on_direction: Option<Arc<dyn Fn(DPadDirection) + Send + Sync>>,
    /// Whether the DPad is enabled.
    pub enabled: bool,
    /// Button size.
    pub button_size: f32,
}

impl Default for DPadControl {
    fn default() -> Self {
        Self::new()
    }
}

impl DPadControl {
    /// Create a new DPadControl.
    pub fn new() -> Self {
        Self {
            on_direction: None,
            enabled: true,
            button_size: 32.0,
        }
    }

    /// Set the direction callback.
    pub fn on_direction(
        mut self,
        callback: impl Fn(DPadDirection) + Send + Sync + 'static,
    ) -> Self {
        self.on_direction = Some(Arc::new(callback));
        self
    }

    /// Enable or disable the DPad.
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Set button size.
    pub fn button_size(mut self, size: f32) -> Self {
        self.button_size = size;
        self
    }
}

/// Returns the direction hit by `(x, y)` for a DPad laid out in `rect`.
///
/// Each quadrant around the center maps to its nearest directional button;
/// clicks on the neutral center pad return `None`.
pub fn dpad_direction_at(rect: Rect, button_size: f32, x: f32, y: f32) -> Option<DPadDirection> {
    let s = button_size;
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    let dx = x - cx;
    let dy = y - cy;
    if dx.abs() <= s * 0.5 && dy.abs() <= s * 0.5 {
        return None;
    }
    if dx.abs() > dy.abs() {
        Some(if dx > 0.0 {
            DPadDirection::Right
        } else {
            DPadDirection::Left
        })
    } else {
        Some(if dy > 0.0 {
            DPadDirection::Down
        } else {
            DPadDirection::Up
        })
    }
}

/// Maps an arrow key name to its DPad direction.
pub fn dpad_direction_for_key(key: &str) -> Option<DPadDirection> {
    match key {
        "ArrowUp" | "Up" => Some(DPadDirection::Up),
        "ArrowDown" | "Down" => Some(DPadDirection::Down),
        "ArrowLeft" | "Left" => Some(DPadDirection::Left),
        "ArrowRight" | "Right" => Some(DPadDirection::Right),
        _ => None,
    }
}

impl View for DPadControl {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions_untranslated(rect, "DPadControl", Vec::new());
        renderer.register_a11y("group", "Directional control");

        let s = self.button_size;
        let center_x = rect.x + rect.width / 2.0;
        let center_y = rect.y + rect.height / 2.0;

        if let Some(cb) = &self.on_direction
            && self.enabled
        {
            let pointer_cb = cb.clone();
            let origin = renderer.current_translation();
            let hit_rect = rect.offset(origin.x, origin.y);
            let button_size = s;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && let Some(dir) = dpad_direction_at(hit_rect, button_size, x, y)
                    {
                        (pointer_cb)(dir);
                    }
                }),
            );

            let cb = cb.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if let Event::KeyDown { key, .. } = event
                        && let Some(dir) = dpad_direction_for_key(&key)
                    {
                        (cb)(dir);
                    }
                }),
            );
        }

        // Background circle
        renderer.fill_ellipse(
            Rect {
                x: center_x - s,
                y: center_y - s,
                width: s * 2.0,
                height: s * 2.0,
            },
            theme::with_alpha(theme::surface_elevated(), 0.7),
        );

        // Draw directional buttons
        let button_color = if self.enabled {
            theme::accent()
        } else {
            theme::with_alpha(theme::text_muted(), 0.5)
        };

        // Direction buttons with non-color glyph cues and accessible labels.
        let buttons = [
            (
                DPadDirection::Up,
                "^",
                Rect {
                    x: center_x - s / 2.0,
                    y: center_y - s - s,
                    width: s,
                    height: s,
                },
            ),
            (
                DPadDirection::Down,
                "v",
                Rect {
                    x: center_x - s / 2.0,
                    y: center_y + s,
                    width: s,
                    height: s,
                },
            ),
            (
                DPadDirection::Left,
                "<",
                Rect {
                    x: center_x - s - s,
                    y: center_y - s / 2.0,
                    width: s,
                    height: s,
                },
            ),
            (
                DPadDirection::Right,
                ">",
                Rect {
                    x: center_x + s,
                    y: center_y - s / 2.0,
                    width: s,
                    height: s,
                },
            ),
        ];
        let glyph_color = if self.enabled {
            theme::bg()
        } else {
            theme::text_muted()
        };
        for (dir, glyph, button_rect) in buttons {
            renderer.register_a11y("button", &format!("{:?}", dir));
            renderer.fill_rounded_rect(button_rect, s / 4.0, button_color);
            let (tw, th) = renderer.measure_text(glyph, s * 0.42);
            renderer.draw_text_raw(
                glyph,
                button_rect.x + (button_rect.width - tw) * 0.5,
                button_rect.y + (button_rect.height - th) * 0.5,
                s * 0.42,
                glyph_color,
            );
        }

        // Center (neutral) button
        let center_rect = Rect {
            x: center_x - s / 2.0,
            y: center_y - s / 2.0,
            width: s,
            height: s,
        };
        renderer.fill_rounded_rect(center_rect, s / 4.0, theme::surface());
        renderer.stroke_rounded_rect(center_rect, s / 4.0, theme::border(), 1.0);

        // Reduced motion suppresses the pulse indicator on the neutral pad.
        if !motion_reduced() && self.enabled {
            let t = renderer.elapsed_time();
            let pulse = 0.2 + 0.15 * (t * 3.0).sin();
            renderer.fill_ellipse(
                Rect {
                    x: center_x - s * 0.12,
                    y: center_y - s * 0.12,
                    width: s * 0.24,
                    height: s * 0.24,
                },
                theme::with_alpha(theme::accent(), pulse),
            );
        }

        renderer.pop_vnode();
    }
}
