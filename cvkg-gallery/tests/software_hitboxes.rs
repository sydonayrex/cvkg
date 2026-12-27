//! Gallery hit-box and interaction checks driven through the headless
//! software session (real VDOM hit-testing + CPU pixels, no window/GPU).

use cvkg::headless::SoftwareSession;
use cvkg_core::{EventResponse, Rect};
use cvkg_gallery::GalleryApp;
use cvkg_gallery::state::{
    CanvasBackground, GalleryState, GalleryTheme, ViewportPreset, ViewportScale,
};

fn reset(selected: &str) {
    let handle = GalleryState::global();
    let mut state = handle.lock();
    *state = GalleryState::default();
    state.selected_component = Some(selected.to_string());
}

fn in_canvas(rect: Rect) -> bool {
    let canvas = Rect::new(240.0, 44.0, 1200.0, (900.0 - 44.0) * 0.6);
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    cx >= canvas.x
        && cx <= canvas.x + canvas.width
        && cy >= canvas.y
        && cy <= canvas.y + canvas.height
}

#[test]
fn gallery_hitboxes_and_interactions_work_in_software_session() {
    reset("Button");
    let mut session = SoftwareSession::new(GalleryApp::new(), 1440, 900);
    session.render();

    // Sidebar rows hit their own world-space rows.
    assert_eq!(session.click(75.0, 46.0), EventResponse::Handled);
    session.render();
    assert_eq!(
        GalleryState::global().read().selected_component.as_deref(),
        Some("Button")
    );

    // Toolbar segmented controls resolve the clicked segment, not all
    // chained segment handlers. Also verifies the props-panel Toggle does not
    // leak an overlapping hit box over the toolbar.
    assert_eq!(session.click(366.0, 22.0), EventResponse::Handled);
    session.render();
    assert_eq!(GalleryState::global().read().theme, GalleryTheme::Dark);

    let hit = session.hit_test(366.0, 22.0).expect("toolbar segment hit");
    assert_eq!(
        session.vdom().nodes[&hit].component_type,
        "HrungnirSegmented"
    );

    assert_eq!(session.click(554.0, 22.0), EventResponse::Handled);
    session.render();
    assert_eq!(
        GalleryState::global().read().scale,
        ViewportScale::Percent75
    );
    assert_eq!(session.click(857.5, 22.0), EventResponse::Handled);
    session.render();
    assert_eq!(
        GalleryState::global().read().canvas_bg,
        CanvasBackground::Checkered
    );
    assert_eq!(session.click(1062.0, 22.0), EventResponse::Handled);
    session.render();
    assert_eq!(
        GalleryState::global().read().viewport,
        ViewportPreset::Tablet
    );

    // Button showcase: each button owns its own bounds, not a shared origin.
    reset("Button");
    session.render();
    let buttons: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "Button" && in_canvas(n.rect))
        .collect();
    assert!(buttons.len() >= 5);
    let mut seen = std::collections::HashSet::new();
    for b in &buttons {
        let cx = b.rect.x + b.rect.width * 0.5;
        let cy = b.rect.y + b.rect.height * 0.5;
        assert_eq!(session.hit_test(cx, cy), Some(b.id), "button center hit");
        assert!(
            seen.insert((b.rect.y * 10.0) as i32),
            "buttons must not overlap"
        );
        assert_eq!(session.click(cx, cy), EventResponse::Handled);
    }
    session.render();

    // Select dropdown opens and its option hit node sits below the field.
    reset("Select");
    session.render();
    let select = session
        .find_interactive("Choose an option")
        .expect("select node");
    assert_eq!(
        session.click(
            select.rect.x + select.rect.width * 0.5,
            select.rect.y + select.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    let dropdown = session
        .interactive_nodes()
        .into_iter()
        .find(|n| n.component_type == "SelectDropdown")
        .expect("dropdown hit node");
    assert!(dropdown.rect.y >= select.rect.y + select.rect.height);
    let option_x = dropdown.rect.x + dropdown.rect.width * 0.5;
    let option_y = dropdown.rect.y + 32.0 + 16.0;
    assert_eq!(session.hit_test(option_x, option_y), Some(dropdown.id));
    assert_eq!(session.click(option_x, option_y), EventResponse::Handled);
    session.render();
    assert!(
        !session
            .interactive_nodes()
            .iter()
            .any(|n| n.component_type == "SelectDropdown"),
        "choosing an option should close the dropdown"
    );

    // Popover trigger has a real non-zero intrinsic hit box.
    reset("Popover");
    session.render();
    let trigger = session.find_interactive("Open").expect("popover trigger");
    assert!(trigger.rect.width > 0.0 && trigger.rect.height > 0.0);
    assert_eq!(
        session.hit_test(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        Some(trigger.id)
    );
    assert_eq!(
        session.click(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        EventResponse::Handled
    );

    // Every live gallery entry keeps its interactive nodes hit-testable at
    // their centers through the software session.
    for meta in cvkg_gallery::state::Registry::all()
        .into_iter()
        .filter(|meta| meta.live)
    {
        reset(meta.name);
        let mut session = SoftwareSession::new(GalleryApp::new(), 1440, 900);
        session.render();
        for node in session
            .interactive_nodes()
            .into_iter()
            .filter(|n| in_canvas(n.rect))
        {
            let cx = node.rect.x + node.rect.width * 0.5;
            let cy = node.rect.y + node.rect.height * 0.5;
            let hit = session.hit_test(cx, cy);
            assert!(
                hit.is_some(),
                "{}: {:?} center ({cx},{cy}) must hit an interactive node",
                meta.name,
                node
            );
            let mut cur = hit;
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
                "{}: center of {:?} hit a non-descendant node",
                meta.name, node
            );
        }
    }
}
