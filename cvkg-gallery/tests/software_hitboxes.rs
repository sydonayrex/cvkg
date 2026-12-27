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

    // Every visible sidebar row is hit-testable and selects a component.
    let mut seen_components = std::collections::HashSet::new();
    for row in 0..40 {
        let y = 4.0 + 28.0 * (row as f32 + 0.5);
        if y >= 900.0 {
            break;
        }
        assert_eq!(
            session.click(75.0, y),
            EventResponse::Handled,
            "sidebar row {row} at y={y}"
        );
        let selected = GalleryState::global()
            .read()
            .selected_component
            .clone()
            .unwrap_or_default();
        assert!(
            !selected.is_empty(),
            "sidebar row {row} should select something"
        );
        seen_components.insert(selected);
    }
    assert!(seen_components.len() >= 20);
    reset("Button");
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

    let Some(hit) = session.hit_test(366.0, 22.0) else {
        panic!("toolbar segment hit");
    };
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
    let Some(select) = session.find_interactive("Choose an option") else {
        panic!("select node");
    };
    assert_eq!(
        session.click(
            select.rect.x + select.rect.width * 0.5,
            select.rect.y + select.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    let Some(dropdown) = session
        .interactive_nodes()
        .into_iter()
        .find(|n| n.component_type == "SelectDropdown")
    else {
        panic!("dropdown hit node");
    };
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
    let Some(trigger) = session.find_interactive("Open") else {
        panic!("popover trigger");
    };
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

    // Every live gallery entry keeps every interactive node's 3x3 sample
    // grid hit-testable through the software session, and center clicks are
    // handled.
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
            for fy in [0.2_f32, 0.5, 0.8] {
                for fx in [0.2_f32, 0.5, 0.8] {
                    let sx = node.rect.x + node.rect.width * fx;
                    let sy = node.rect.y + node.rect.height * fy;
                    let hit = session.hit_test(sx, sy);
                    assert!(
                        hit.is_some(),
                        "{}: {:?} sample ({sx},{sy}) must hit an interactive node",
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
                        "{}: sample of {:?} hit a non-descendant node",
                        meta.name, node
                    );
                }
            }
            let cx = node.rect.x + node.rect.width * 0.5;
            let cy = node.rect.y + node.rect.height * 0.5;
            assert_eq!(
                session.click(cx, cy),
                EventResponse::Handled,
                "{}: clicking {:?} at ({cx},{cy}) should be handled",
                meta.name,
                node
            );
        }
    }

    // JSON harness protocol drives the same session for external agents.
    reset("Button");
    let mut json_session = SoftwareSession::new(GalleryApp::new(), 1440, 900);
    let raw = json_session.handle_json(
        r#"[
            {"cmd":"render"},
            {"cmd":"nodes"},
            {"cmd":"click","x":75,"y":46},
            {"cmd":"render"},
            {"cmd":"click_label","label":"Primary Button"},
            {"cmd":"find","query":"Primary Button"},
            {"cmd":"png_base64"}
        ]"#,
    );
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) else {
        panic!("batch response should be valid JSON: {raw}");
    };
    let Some(results) = parsed.as_array() else {
        panic!("batch response should be an array");
    };
    assert_eq!(results[0]["ok"], true);
    assert!(results[1]["count"].as_u64().is_some_and(|count| count > 0));
    assert_eq!(results[2]["response"], "Handled");
    assert_eq!(results[4]["clicked"], true);
    assert_eq!(results[5]["node"]["label"], "Primary Button");
    assert!(
        results[6]["base64"]
            .as_str()
            .is_some_and(|encoded| encoded.starts_with("iVBOR"))
    );
    assert_eq!(
        GalleryState::global().read().selected_component.as_deref(),
        Some("Button")
    );
}
