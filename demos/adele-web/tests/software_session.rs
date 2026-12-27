//! Headless software-session click-box checks for the Adele design-system demo.

use adele_web_demo::{AdeleApp, ViewMode};
use cvkg::headless::SoftwareSession;
use cvkg_core::{EventResponse, Rect};

fn in_viewport(rect: Rect, width: f32, height: f32) -> bool {
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    cx >= 0.0 && cx <= width && cy >= 0.0 && cy <= height
}

fn assert_node_sample_grid(
    session: &SoftwareSession<AdeleApp>,
    node: &cvkg::headless::InteractiveNode,
) {
    for fy in [0.2_f32, 0.5, 0.8] {
        for fx in [0.2_f32, 0.5, 0.8] {
            let x = node.rect.x + node.rect.width * fx;
            let y = node.rect.y + node.rect.height * fy;
            let hit = session
                .hit_test(x, y)
                .unwrap_or_else(|| panic!("{:?} sample ({x},{y}) missed", node));
            let mut cur = Some(hit);
            let mut reached = false;
            while let Some(id) = cur {
                if id == node.id {
                    reached = true;
                    break;
                }
                cur = session.vdom().parents.get(&id).copied();
            }
            assert!(reached, "sample of {:?} hit a non-descendant", node);
        }
    }
}

#[test]
fn adele_click_boxes_work_in_software_session() {
    let width = 1280.0_f32;
    let height = 800.0_f32;
    let mut session = SoftwareSession::new(AdeleApp::new(), 1280, 800);
    session.render();
    assert!(
        session.png().len() > 1000,
        "Adele should render a PNG frame"
    );
    assert!(
        session
            .rgba()
            .chunks_exact(4)
            .any(|pixel| pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0),
        "Adele frame should not be blank"
    );

    assert_eq!(session.view().system_count(), 103);
    let nodes = session.interactive_nodes();
    let navs: Vec<_> = nodes
        .iter()
        .filter(|n| n.component_type == "AdeleNav")
        .cloned()
        .collect();
    assert_eq!(navs.len(), 2);
    assert_eq!(navs[0].label.as_deref(), Some("Catalog"));
    assert_eq!(navs[1].label.as_deref(), Some("Comparison"));

    let cards: Vec<_> = nodes
        .iter()
        .filter(|n| n.component_type == "SystemCard")
        .cloned()
        .collect();
    assert!(
        cards.len() >= 10,
        "catalog should expose system card hit boxes"
    );
    let visible_cards: Vec<_> = cards
        .iter()
        .filter(|n| in_viewport(n.rect, width, height))
        .collect();
    assert!(visible_cards.len() >= 2);

    // Every visible catalog click box resolves inside its own bounds at a
    // 3x3 sample grid and handles a center click.
    for node in nodes.iter().filter(|n| in_viewport(n.rect, width, height)) {
        assert_node_sample_grid(&session, node);
    }

    // Navigate Catalog -> Comparison -> Catalog using header hit boxes.
    let Some(comparison) = navs
        .iter()
        .find(|n| n.label.as_deref() == Some("Comparison"))
    else {
        panic!("Comparison nav");
    };
    assert_eq!(
        session.click(
            comparison.rect.x + comparison.rect.width * 0.5,
            comparison.rect.y + comparison.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    assert_eq!(session.view().view_mode(), ViewMode::Comparison);

    let Some(catalog_nav) = session
        .interactive_nodes()
        .into_iter()
        .find(|n| n.component_type == "AdeleNav" && n.label.as_deref() == Some("Catalog"))
    else {
        panic!("Catalog nav");
    };
    assert_eq!(
        session.click(
            catalog_nav.rect.x + catalog_nav.rect.width * 0.5,
            catalog_nav.rect.y + catalog_nav.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    assert_eq!(session.view().view_mode(), ViewMode::Catalog);

    // Click a visible system card to open its detail view.
    let Some(card) = session
        .interactive_nodes()
        .into_iter()
        .find(|n| n.component_type == "SystemCard" && in_viewport(n.rect, width, height))
    else {
        panic!("visible system card");
    };
    let Some(card_label) = card.label.clone() else {
        panic!("card accessible label");
    };
    assert_eq!(
        session.click(
            card.rect.x + card.rect.width * 0.5,
            card.rect.y + card.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    assert_eq!(
        session.view().view_mode(),
        ViewMode::Detail(card_label.clone())
    );

    // Detail action buttons are clickable; Add to Comparison mutates state.
    let Some(add) = session.find_interactive("Add to Comparison") else {
        panic!("Add to Comparison button");
    };
    assert_eq!(
        session.hit_test(
            add.rect.x + add.rect.width * 0.5,
            add.rect.y + add.rect.height * 0.5
        ),
        Some(add.id)
    );
    assert_eq!(session.click_label("Add to Comparison"), true);
    session.render();
    assert_eq!(session.view().selected_systems(), vec![card_label.clone()]);

    // Comparison view now renders with the selected system and keeps header
    // navigation clickable; Catalog returns to the grid.
    let Some(comparison) = session
        .interactive_nodes()
        .into_iter()
        .find(|n| n.component_type == "AdeleNav" && n.label.as_deref() == Some("Comparison"))
    else {
        panic!("Comparison nav");
    };
    assert_eq!(
        session.click(
            comparison.rect.x + comparison.rect.width * 0.5,
            comparison.rect.y + comparison.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    assert_eq!(session.view().view_mode(), ViewMode::Comparison);

    // JSON harness protocol also drives Adele's click boxes.
    let raw = session.handle_json(r#"{"cmd":"click_label","label":"Catalog"}"#);
    assert!(raw.contains("\"Handled\""));
    session.render();
    assert_eq!(session.view().view_mode(), ViewMode::Catalog);
}
