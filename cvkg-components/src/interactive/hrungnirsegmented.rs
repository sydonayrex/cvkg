use crate::game::palette::hud_layout;
use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::Arc;

// Named after Hrungnir, whose heart was stone with three sharp corners.

/// A horizontal group of mutually exclusive options with glass styling.
/// Also available as `SegmentedControl` via `cvkg::prelude::*` or directly via `use HrungnirSegmented as SegmentedControl`.
#[doc(alias = "SegmentedControl")]
pub struct HrungnirSegmented {
    pub segments: Vec<String>,
    pub selected: usize,
    pub style: SegmentedStyle,
    pub on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    pill_x: f32,
    pill_width: f32,
    #[allow(dead_code)]
    anim: cvkg_anim::SpringSolver,
}

/// Standard English alias for HrungnirSegmented.
pub use HrungnirSegmented as SegmentedControl;

pub enum SegmentedStyle {
    Glass,
    Capsule,
    Iconic,
    Labeled,
}

impl HrungnirSegmented {
    pub fn new(segments: Vec<String>, selected: usize) -> Self {
        Self {
            segments,
            selected,
            style: SegmentedStyle::Glass,
            on_select: None,
            pill_x: 0.0,
            pill_width: 0.0,
            anim: cvkg_anim::SpringSolver::new(cvkg_anim::SpringParams::snappy(), 0.0, 0.0),
        }
    }

    pub fn style(mut self, style: SegmentedStyle) -> Self {
        self.style = style;
        self
    }

    pub fn on_select(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(callback));
        self
    }
}

impl View for HrungnirSegmented {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // WHY local coordinates: push_vnode(rect) shifts the renderer translation by
        // (rect.x, rect.y). The GPU draw calls then ADD renderer_translation to every
        // vertex position. Using absolute rect.x/rect.y here would create a double-offset
        // (elements rendered at 2× intended position). All coords below are LOCAL
        // (origin = 0, 0 within the vnode boundary) so the final screen position is:
        //   vertex_local + renderer_translation = vertex_local + (rect.x, rect.y) ✓
        // CONTRACT: every draw call inside this block must use local coords.
        //           pop_vnode() MUST be called at the end to release the translation.
        renderer.push_vnode(rect, "HrungnirSegmented");
        renderer.register_a11y("radiogroup", "Segmented control");

        // Local dimensions — origin is (0, 0) inside the vnode.
        let w = rect.width;
        let h = rect.height;

        // Glass platter background using local rect
        let radius = match self.style {
            SegmentedStyle::Capsule => h / 2.0,
            _ => 8.0,
        };
        let local_rect = cvkg_core::Rect {
            x: 0.0,
            y: 0.0,
            width: w,
            height: h,
        };
        renderer.fill_rounded_rect(local_rect, radius, theme::surface_elevated());

        // Sliding pill indicator — x is local (pill_x is already relative to platter origin)
        let pill_rect = cvkg_core::Rect {
            x: self.pill_x,
            y: 2.0,
            width: self.pill_width,
            height: h - 4.0,
        };
        renderer.fill_rounded_rect(pill_rect, 6.0, [1.0, 1.0, 1.0, 0.15]);

        // Segment labels — anchored to each segment's exact local cell so text
        // and its sliding pill read as one aligned unit.
        let item_width = w / self.segments.len().max(1) as f32;
        for (i, label) in self.segments.iter().enumerate() {
            let cell = cvkg_core::Rect {
                x: i as f32 * item_width,
                y: 0.0,
                width: item_width,
                height: h,
            };
            let color = if i == self.selected {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                [0.7, 0.7, 0.75, 1.0]
            };
            let text_x = hud_layout::center_x(renderer, cell, label, 12.0);
            let text_y = hud_layout::center_y(cell, 12.0);
            renderer.draw_text_raw(label, text_x, text_y, 12.0, color);
        }

        // One coordinate-gated handler for the whole control. Registering a
        // handler per segment on the same VNode would chain them and fire every
        // segment callback for a single click.
        if let Some(callback) = self.on_select.clone()
            && !self.segments.is_empty()
        {
            let origin = renderer.current_translation();
            let count = self.segments.len();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = event
                        && x >= origin.x
                        && x <= origin.x + w
                        && y >= origin.y
                        && y <= origin.y + h
                    {
                        let idx = (((x - origin.x) / item_width) as usize).min(count - 1);
                        callback(idx);
                    }
                }),
            );
        }

        // MUST match every push_vnode — without this the translation stack leaks,
        // causing all subsequent components to render off-screen.
        renderer.pop_vnode();
    }
}

#[cfg(test)]
mod hrungnir_tests {
    use super::*;

    #[test]
    fn test_segmented_new() {
        let seg = HrungnirSegmented::new(vec!["A".into(), "B".into()], 0);
        assert_eq!(seg.segments.len(), 2);
        assert_eq!(seg.selected, 0);
        assert!(matches!(seg.style, SegmentedStyle::Glass));
    }

    #[test]
    fn test_segmented_select() {
        let seg =
            HrungnirSegmented::new(vec!["A".into(), "B".into(), "C".into()], 0).on_select(|_idx| {
                // callback
            });
        assert_eq!(seg.selected, 0);
    }

    #[test]
    fn test_segmented_style() {
        let seg = HrungnirSegmented::new(vec!["A".into()], 0).style(SegmentedStyle::Capsule);
        assert!(matches!(seg.style, SegmentedStyle::Capsule));
    }

    #[test]
    fn test_segmented_single() {
        let seg = HrungnirSegmented::new(vec!["Only".into()], 0);
        assert_eq!(seg.segments.len(), 1);
    }

    #[test]
    fn test_segmented_many() {
        let seg = HrungnirSegmented::new(
            vec!["One".into(), "Two".into(), "Three".into(), "Four".into()],
            3,
        );
        assert_eq!(seg.segments.len(), 4);
        assert_eq!(seg.selected, 3);
    }
}
