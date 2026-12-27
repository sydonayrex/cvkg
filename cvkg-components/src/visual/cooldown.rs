//! CooldownOverlay — Circular countdown timer component.
//!
//! Displays a circular progress indicator that counts down from a total time.
//! Commonly used for ability cooldowns in games or timed UI states.

use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};

fn next_widget_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn widget_hash(id: u64, name: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    name.hash(&mut h);
    h.finish()
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A circular countdown timer overlay.
///
/// Renders a ring that depletes over time, with optional text label.
///
/// # Examples
/// ```
/// use cvkg_components::visual::cooldown::CooldownOverlay;
/// let cooldown = CooldownOverlay::new(5.0, 3.0)
///     .label("Ready in 3s");
/// ```
#[derive(Clone)]
pub struct CooldownOverlay {
    /// Stable id for persistent countdown start time.
    instance_id: u64,
    /// Total duration of the cooldown in seconds.
    pub total: f32,
    /// Remaining time in seconds.
    pub remaining: f32,
    /// Optional label text displayed in the center.
    pub label: String,
    /// Size of the overlay in logical pixels.
    pub size: f32,
    /// Color of the cooldown ring.
    pub ring_color: [f32; 4],
    /// Background color of the track.
    pub track_color: [f32; 4],
    /// Width of the ring stroke.
    pub stroke_width: f32,
    /// When true, remaining time is driven by `renderer.elapsed_time()`.
    pub auto_tick: bool,
}

impl CooldownOverlay {
    /// Create a new CooldownOverlay with the given total and remaining time.
    pub fn new(total: f32, remaining: f32) -> Self {
        Self {
            instance_id: next_widget_id(),
            total,
            remaining,
            label: String::new(),
            size: 48.0,
            ring_color: theme::accent(),
            track_color: theme::surface(),
            stroke_width: 3.0,
            auto_tick: false,
        }
    }

    /// Count down automatically using the renderer's elapsed clock.
    pub fn auto_tick(mut self) -> Self {
        self.auto_tick = true;
        self
    }

    /// Remaining seconds after `elapsed` seconds have passed, clamped to `0..=total`.
    pub fn remaining_at(&self, elapsed: f32) -> f32 {
        (self.remaining - elapsed).clamp(0.0, self.total.max(0.0))
    }

    /// Set the label text.
    pub fn label(mut self, text: &str) -> Self {
        self.label = text.to_string();
        self
    }

    /// Set the size of the overlay.
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// Set the ring color.
    pub fn ring_color(mut self, color: [f32; 4]) -> Self {
        self.ring_color = color;
        self
    }

    /// Set the track color.
    pub fn track_color(mut self, color: [f32; 4]) -> Self {
        self.track_color = color;
        self
    }

    /// Set the stroke width.
    pub fn stroke_width(mut self, width: f32) -> Self {
        self.stroke_width = width;
        self
    }
}

impl View for CooldownOverlay {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Primitive view has no body")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "cooldown_start");
        let now = renderer.elapsed_time();
        let (started_at, set_started_at) = cvkg_vdom::use_state(id, None::<f32>);
        let started_at = if self.auto_tick && started_at.is_none() {
            set_started_at(Some(now));
            Some(now)
        } else {
            started_at
        };
        let elapsed = if self.auto_tick {
            started_at.map(|t0| now - t0).unwrap_or(0.0)
        } else {
            0.0
        };
        let remaining = self.remaining_at(elapsed);

        let cx = rect.x + rect.width / 2.0;
        let cy = rect.y + rect.height / 2.0;
        let outer_r = self.size / 2.0;
        let inner_r = outer_r - self.stroke_width;
        let progress = if self.total > 0.0 {
            (remaining / self.total).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Draw track (background ring) using concentric ellipses
        // Outer circle
        let outer_rect = Rect {
            x: cx - outer_r,
            y: cy - outer_r,
            width: outer_r * 2.0,
            height: outer_r * 2.0,
        };
        renderer.fill_ellipse(outer_rect, self.track_color);

        // Inner circle (to create ring effect) — only if stroke is wide enough
        if inner_r > 0.0 && self.stroke_width > 1.0 {
            let inner_rect = Rect {
                x: cx - inner_r,
                y: cy - inner_r,
                width: inner_r * 2.0,
                height: inner_r * 2.0,
            };
            renderer.fill_ellipse(inner_rect, theme::surface());
        }

        // Draw progress segments (approximated with small rectangles)
        if progress > 0.0 {
            let segments = (progress * 60.0).max(1.0) as i32;
            let angle_per_segment = progress * 2.0 * std::f32::consts::PI / segments as f32;
            let seg_width = self.stroke_width * 0.8;

            for i in 0..segments {
                let angle = -std::f32::consts::PI / 2.0 + i as f32 * angle_per_segment;
                let seg_cx = cx + angle.cos() * (outer_r - self.stroke_width / 2.0);
                let seg_cy = cy + angle.sin() * (outer_r - self.stroke_width / 2.0);
                let seg_size =
                    seg_width.min(angle_per_segment * (outer_r - self.stroke_width / 2.0) * 0.5);

                renderer.fill_rect(
                    Rect {
                        x: seg_cx - seg_size / 2.0,
                        y: seg_cy - seg_size / 2.0,
                        width: seg_size,
                        height: seg_size,
                    },
                    self.ring_color,
                );
            }
        }

        // Draw label text (numeric countdown when no explicit label is set).
        let display = if self.label.is_empty() {
            format!("{}s", remaining.ceil() as i32)
        } else {
            self.label.clone()
        };
        let text_size = (self.size * 0.3).max(10.0).min(16.0);
        let (tw, th) = renderer.measure_text(&display, text_size);
        renderer.draw_text_raw(
            &display,
            cx - tw / 2.0,
            cy - th / 2.0,
            text_size,
            theme::text(),
        );
    }
}
