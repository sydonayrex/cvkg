//! Headless software-session interaction checks for the Berserker demo.

#[path = "../src/native_main.rs"]
mod native_main;

use cvkg::headless::SoftwareSession;
use cvkg_core::{EventResponse, Rect};

fn in_rect(outer: Rect, x: f32, y: f32) -> bool {
    x >= outer.x && x <= outer.x + outer.width && y >= outer.y && y <= outer.y + outer.height
}

#[test]
fn berserker_click_boxes_work_in_software_session() {
    let mut session = SoftwareSession::new(
        native_main::BerserkerFireView::new(1280.0, 720.0),
        1280,
        720,
    );
    session.render();
    assert!(
        session.png().len() > 1000,
        "Berserker should render a PNG frame"
    );
    assert!(
        session
            .rgba()
            .chunks_exact(4)
            .any(|pixel| pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0),
        "Berserker frame should not be blank"
    );

    let nodes = session.interactive_nodes();
    assert!(nodes.iter().any(|n| n.component_type == "NornirBarItem"));
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.component_type == "NornirBarItem")
            .count(),
        5
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.component_type == "CornerButton")
            .count(),
        4
    );
    assert_eq!(
        nodes
            .iter()
            .filter(|n| n.component_type == "HeimdallDockItem")
            .count(),
        5
    );
    let Some(dpad) = nodes
        .iter()
        .find(|n| n.component_type == "DPadControl")
        .map(|node| node.rect)
    else {
        panic!("dpad node");
    };

    // Nornir menu bar: each item opens its menu, its first dropdown item is
    // hit-testable, and choosing it closes the menu.
    let menu_items: Vec<_> = nodes
        .iter()
        .filter(|n| n.component_type == "NornirBarItem")
        .cloned()
        .collect();
    let mut menu_right = 0.0_f32;
    for (index, item) in menu_items.iter().enumerate() {
        assert_eq!(
            session.click(
                item.rect.x + item.rect.width * 0.5,
                item.rect.y + item.rect.height * 0.5
            ),
            EventResponse::Handled
        );
        session.render();
        assert_eq!(
            session.view().active_menu_index(),
            Some(index),
            "menu {index} should open"
        );
        let open_nodes = session.interactive_nodes();
        assert!(
            open_nodes
                .iter()
                .any(|n| n.component_type == "ContextMenuItem"),
            "menu {index} should expose ContextMenuItem hit boxes"
        );
        // ContextMenu places the panel at the open item's left edge + 8px
        // padding, 8px top padding, 32px item height (36px for submenu items).
        let panel_x = menu_right + 8.0;
        let panel_y = 28.0;
        let first_item_y = panel_y + 8.0 + 16.0;
        assert_eq!(
            session.click(panel_x + 80.0, first_item_y),
            EventResponse::Handled,
            "menu {index} first item click"
        );
        session.render();
        assert_eq!(
            session.view().active_menu_index(),
            None,
            "menu {index} should close after item activation"
        );
        menu_right += item.rect.width;
    }

    // Corner counters are individually clickable.
    let corners: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "CornerButton")
        .collect();
    for (index, corner) in corners.iter().enumerate() {
        let cx = corner.rect.x + corner.rect.width * 0.5;
        let cy = corner.rect.y + corner.rect.height * 0.5;
        assert!(in_rect(corner.rect, cx, cy));
        assert_eq!(session.click(cx, cy), EventResponse::Handled);
        assert_eq!(session.view().counter_values()[index], 1);
    }
    assert_eq!(session.view().counter_values(), [1, 1, 1, 1]);

    // Dock items increment their matching counter (last two share counter 4)
    // and raise rage.
    let docks: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "HeimdallDockItem")
        .collect();
    for dock in &docks {
        assert_eq!(
            session.click(
                dock.rect.x + dock.rect.width * 0.5,
                dock.rect.y + dock.rect.height * 0.5
            ),
            EventResponse::Handled
        );
    }
    assert_eq!(session.view().counter_values(), [2, 2, 2, 3]);
    assert!(session.view().rage_value() > 0.0);

    // D-pad directional quadrants map to the right counters; center is neutral.
    let cx = dpad.x + dpad.width * 0.5;
    let cy = dpad.y + dpad.height * 0.5;
    let before = session.view().counter_values();
    assert_eq!(session.click(cx, cy), EventResponse::Handled);
    assert_eq!(session.view().counter_values(), before);
    let mut expected = before;
    for (dx, dy, index) in [
        (0.0, -45.0, 0usize),
        (0.0, 45.0, 1),
        (-45.0, 0.0, 2),
        (45.0, 0.0, 3),
    ] {
        assert_eq!(session.click(cx + dx, cy + dy), EventResponse::Handled);
        expected[index] += 1;
        assert_eq!(session.view().counter_values(), expected);
    }

    // Every interactive node's center must resolve to itself/a descendant and
    // remain handled by the software session.
    let nodes = session.interactive_nodes();
    for node in &nodes {
        let x = node.rect.x + node.rect.width * 0.5;
        let y = node.rect.y + node.rect.height * 0.5;
        let Some(hit) = session.hit_test(x, y) else {
            panic!("interactive center should hit");
        };
        let mut cur = Some(hit);
        let mut reached = false;
        while let Some(id) = cur {
            if id == node.id {
                reached = true;
                break;
            }
            cur = session.vdom().parents.get(&id).copied();
        }
        assert!(
            reached,
            "center of {:?} should hit itself or a descendant",
            node
        );
    }
}
