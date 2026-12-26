//! Dirty-region wiring tests for `SoftwareRenderer` and `DirtyRegionManager`.

use cvkg_core::{DirtyRegionManager, Rect, Renderer, View};
use cvkg_render_software::SoftwareRenderer;

/// Two overlapping marks must coalesce into a single union rectangle.
#[test]
fn overlapping_mark_dirty_coalesces_to_union() {
    let mut manager = DirtyRegionManager::new();
    manager.mark_dirty(Rect::new(0.0, 0.0, 10.0, 10.0));
    manager.mark_dirty(Rect::new(5.0, 4.0, 10.0, 12.0));
    assert_eq!(manager.regions().len(), 1);
    assert_eq!(manager.regions()[0], Rect::new(0.0, 0.0, 15.0, 16.0));
    let generation = manager.generation();
    manager.clear();
    assert!(manager.is_empty());
    assert_eq!(manager.generation(), generation + 1);
}

/// Draw calls and clip pushes must accumulate screen-space dirty regions.
#[test]
fn software_renderer_accumulates_dirty_regions() {
    let mut renderer = SoftwareRenderer::new(200, 100);
    assert!(renderer.dirty_regions().is_empty());
    renderer.fill_rect(Rect::new(10.0, 20.0, 30.0, 40.0), [1.0, 0.0, 0.0, 1.0]);
    renderer.push_clip_rect(Rect::new(0.0, 0.0, 80.0, 80.0));
    renderer.pop_clip_rect();
    assert!(!renderer.dirty_regions().is_empty());
    assert!(
        renderer
            .dirty_regions()
            .regions()
            .iter()
            .any(|r| r.x <= 10.0 && r.y <= 20.0 && r.width >= 30.0 && r.height >= 40.0)
    );
}

/// A view rendering through `SoftwareRenderer` leaves a non-empty dirty region list.
#[test]
fn rendered_view_marks_dirty_regions() {
    struct BoxView;
    impl View for BoxView {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.fill_rect(rect, [0.2, 0.3, 0.4, 1.0]);
        }
    }
    let mut renderer = SoftwareRenderer::with_color(120, 80, [0.05, 0.07, 0.10, 1.0]);
    BoxView.render(&mut renderer, Rect::new(5.0, 5.0, 50.0, 30.0));
    assert_eq!(renderer.dirty_regions().len(), 1);
    assert_eq!(
        renderer.dirty_regions().regions()[0],
        Rect::new(5.0, 5.0, 50.0, 30.0)
    );
}
