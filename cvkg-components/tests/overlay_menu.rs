use cvkg_components::overlay::{OverlayAnchor, OverlayPlacement, resolve_overlay_rect};
use cvkg_core::Rect;

#[test]
fn overlay_flips_when_near_bottom_edge() {
    let anchor = OverlayAnchor {
        rect: Rect::new(100.0, 380.0, 40.0, 20.0),
        placement: OverlayPlacement::BottomStart,
    };
    let r = resolve_overlay_rect(anchor, (200.0, 120.0), Rect::new(0.0, 0.0, 800.0, 400.0));
    assert!(r.y < 380.0);
    assert!(r.x >= 0.0 && r.x + r.width <= 800.0);
}

use cvkg_components::menu_list::{MenuItem, MenuState};

#[test]
fn typeahead_selects_matching_item() {
    let mut s = MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("delete", "Delete"),
    ]);
    s.typeahead('d');
    assert_eq!(s.selected_id(), Some("delete"));
}
