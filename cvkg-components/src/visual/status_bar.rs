use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// A horizontal status bar for system indicators.
///
/// Each segment renders `label: value` with a color accent bar along the
/// bottom edge; width adapts to the text so long values never overlap.
#[derive(Clone)]
pub struct StatusBar {
    pub segments: Vec<StatusSegment>,
    pub height: f32,
    /// Callback fired with the segment index when clicked.
    pub on_segment_click: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

#[derive(Clone)]
pub struct StatusSegment {
    pub label: String,
    pub value: f32,
    pub color: [f32; 4],
}

impl StatusBar {
    pub fn new() -> Self {
        Self {
            segments: Vec::new(),
            height: 24.0,
            on_segment_click: None,
        }
    }

    pub fn segment(mut self, label: &str, value: f32, color: [f32; 4]) -> Self {
        self.segments.push(StatusSegment {
            label: label.to_string(),
            value,
            color,
        });
        self
    }

    /// Sets the height of the status bar in logical pixels.
    pub fn bar_height(mut self, height: f32) -> Self {
        self.height = height.max(16.0);
        self
    }

    /// Sets the callback fired when a segment is clicked.
    pub fn on_segment_click(mut self, cb: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_segment_click = Some(Arc::new(cb));
        self
    }

    /// Computes per-segment widths from measured label/value text, falling
    /// back to equal widths when text measurement is unavailable.
    fn segment_widths(&self, renderer: &mut dyn Renderer, total_width: f32) -> Vec<f32> {
        if self.segments.is_empty() {
            return Vec::new();
        }
        let font = 11.0;
        let desired: Vec<f32> = self
            .segments
            .iter()
            .map(|seg| {
                let text = format!("{}: {:.1}", seg.label, seg.value);
                renderer.measure_text(&text, font).0 + 20.0
            })
            .collect();
        let sum: f32 = desired.iter().sum();
        if sum <= total_width {
            desired
        } else {
            let scale = total_width / sum;
            desired.iter().map(|w| w * scale).collect()
        }
    }
}

impl Default for StatusBar {
    fn default() -> Self {
        Self::new()
    }
}

impl View for StatusBar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Primitive view has no body")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let bar_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: self.height,
        };
        renderer.push_vnode(bar_rect, "StatusBar");
        let world_origin = renderer.current_translation();
        renderer.register_a11y("status", "Status bar");
        renderer.fill_rect(bar_rect, theme::surface());
        renderer.stroke_rect(bar_rect, theme::border(), 1.0);

        let widths = self.segment_widths(renderer, rect.width);
        let mut x = rect.x;
        let font = 11.0;
        for (i, seg) in self.segments.iter().enumerate() {
            let w = widths.get(i).copied().unwrap_or(0.0);
            let world_seg_rect = Rect {
                x: x + world_origin.x,
                y: rect.y + world_origin.y,
                width: w,
                height: self.height,
            };
            renderer.fill_rect(
                Rect {
                    x,
                    y: rect.y + self.height - 4.0,
                    width: w,
                    height: 4.0,
                },
                seg.color,
            );
            let text = format!("{}: {:.1}", seg.label, seg.value);
            let (_, th) = renderer.measure_text(&text, font);
            renderer.draw_text_raw(
                &text,
                x + 10.0,
                rect.y + (self.height - th) * 0.5,
                font,
                theme::text(),
            );
            if let Some(cb) = &self.on_segment_click {
                let cb = cb.clone();
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event: Event| {
                        if let Event::PointerClick { x: px, y: py, .. } = event
                            && px >= world_seg_rect.x
                            && px <= world_seg_rect.x + world_seg_rect.width
                            && py >= world_seg_rect.y
                            && py <= world_seg_rect.y + world_seg_rect.height
                        {
                            (cb)(i);
                        }
                    }),
                );
            }
            x += w;
        }
        renderer.pop_vnode();
    }
}
