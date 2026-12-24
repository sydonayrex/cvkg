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

use cvkg_components::menu_list::{MenuAction, MenuItem, MenuKey, MenuState};

#[test]
fn typeahead_selects_matching_item() {
    let mut s = MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("delete", "Delete"),
    ]);
    s.typeahead('d');
    assert_eq!(s.selected_id(), Some("delete"));
}

#[test]
fn up_down_wraps_across_ends() {
    let mut s = MenuState::new(vec![
        MenuItem::action("a", "A"),
        MenuItem::action("b", "B"),
        MenuItem::action("c", "C"),
    ]);
    // new() selects first enabled item
    assert_eq!(s.selected_id(), Some("a"));

    // Up from first wraps to last
    s.move_prev();
    assert_eq!(s.selected_id(), Some("c"));

    // Down from last wraps to first
    s.move_next();
    assert_eq!(s.selected_id(), Some("a"));

    // Down moves forward normally
    s.move_next();
    assert_eq!(s.selected_id(), Some("b"));
}

#[test]
fn movement_skips_disabled_items() {
    let mut s = MenuState::new(vec![
        MenuItem::action("a", "A"),
        MenuItem::action("b", "B").disabled(),
        MenuItem::action("c", "C"),
        MenuItem::action("d", "D").disabled(),
    ]);
    assert_eq!(s.selected_id(), Some("a"));

    // Down skips disabled b -> lands on c
    s.move_next();
    assert_eq!(s.selected_id(), Some("c"));

    // Down skips disabled d and wraps to a
    s.move_next();
    assert_eq!(s.selected_id(), Some("a"));

    // Up from a wraps and skips disabled d -> lands on c
    s.move_prev();
    assert_eq!(s.selected_id(), Some("c"));
}

#[test]
fn enter_activates_selected_item() {
    let mut s = MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("delete", "Delete"),
    ]);
    // select "delete"
    s.move_next();
    assert_eq!(s.selected_id(), Some("delete"));

    let action = s.on_key(MenuKey::Enter);
    assert_eq!(action, Some(MenuAction::Activate("delete".to_owned())));
}

#[test]
fn escape_dismisses_menu() {
    let mut s = MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("delete", "Delete"),
    ]);
    let action = s.on_key(MenuKey::Escape);
    assert_eq!(action, Some(MenuAction::Dismiss));
}
