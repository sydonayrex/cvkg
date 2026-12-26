#[path = "common/ide_visual.rs"]
mod ide_visual;

use std::collections::HashMap;

use cvkg_components::docking::layout_solver::{solve_layout, split_key, stable_group_key};
use cvkg_core::Rect;
use cvkg_core::docking::{Axis, Floating, Layout, Node, Panel, Split, Tabs};

fn split_h(ratio: f32, first: Node, second: Node) -> Node {
    Node::Split(Split {
        axis: Axis::Horizontal,
        ratio,
        first: Box::new(first),
        second: Box::new(second),
    })
}

fn panel(id: &str) -> Node {
    Node::Panel(Panel { id: id.into() })
}

#[test]
fn horizontal_split_uses_ratio_and_leaves_gutter() {
    let root = split_h(0.5, panel("l"), panel("r"));
    let bounds = Rect::new(0.0, 0.0, 400.0, 200.0);
    let rects = solve_layout(&root, bounds, 6.0, 0.1, &HashMap::new());
    assert_eq!(rects.len(), 2);
    assert_eq!(rects[0].id, "l");
    assert_eq!(rects[1].id, "r");
    assert_eq!(rects[0].rect.width, 197.0);
    assert_eq!(rects[1].rect.x, 203.0);
    assert_eq!(rects[1].rect.width, 197.0);
    assert!((rects[0].rect.width + rects[1].rect.width) - (bounds.width - 6.0) < 0.001);
    assert!(rects[0].rect.x + rects[0].rect.width <= rects[1].rect.x);
    assert!(rects.iter().all(|d| !d.is_floating && d.tab_group.is_none()));
}

#[test]
fn ratio_override_and_clamping() {
    let root = split_h(0.5, panel("l"), panel("r"));
    let key = split_key(
        &Node::Panel(Panel { id: "l".into() }),
        &Node::Panel(Panel { id: "r".into() }),
    );
    let mut ratios = HashMap::new();
    ratios.insert(key.clone(), 0.25);
    let rects = solve_layout(&root, Rect::new(0.0, 0.0, 400.0, 200.0), 6.0, 0.1, &ratios);
    assert!((rects[0].rect.width - 98.5).abs() < 0.01, "{:?}", rects[0]);

    ratios.insert(key, 0.99);
    let clamped = solve_layout(&root, Rect::new(0.0, 0.0, 400.0, 200.0), 6.0, 0.1, &ratios);
    assert!((clamped[0].rect.width - 354.6).abs() < 0.01, "{:?}", clamped[0]);
}

#[test]
fn floating_rect_clamps_inside_bounds() {
    let node = Node::Floating(Floating {
        panel_id: "float".into(),
        x: -20.0,
        y: 500.0,
        width: 900.0,
        height: 900.0,
    });
    let bounds = Rect::new(10.0, 20.0, 300.0, 200.0);
    let rects = solve_layout(&node, bounds, 6.0, 0.1, &HashMap::new());
    assert_eq!(rects.len(), 1);
    let d = &rects[0];
    assert_eq!(d.id, "float");
    assert!(d.is_floating);
    assert_eq!(d.rect.x, 10.0);
    assert!(d.rect.y <= 20.0 + 200.0 - d.rect.height + 0.01);
    assert!(d.rect.x + d.rect.width <= bounds.x + bounds.width + 0.01);
    assert!(d.rect.y + d.rect.height <= bounds.y + bounds.height + 0.01);
}

#[test]
fn tabs_reserve_full_bounds_and_report_group() {
    let tabs = Tabs {
        tabs: vec!["a".into(), "b".into()],
        active: 1,
    };
    let key = stable_group_key(&tabs.tabs);
    assert_eq!(key, "a|b");
    assert_eq!(stable_group_key(&["b".into(), "a".into()]), "a|b");

    let bounds = Rect::new(5.0, 7.0, 300.0, 200.0);
    let rects = solve_layout(&Node::Tabs(tabs), bounds, 6.0, 0.1, &HashMap::new());
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].id, "b");
    assert_eq!(rects[0].rect, bounds);
    assert_eq!(rects[0].tab_group.as_deref(), Some("a|b"));
}

#[test]
fn split_key_is_order_independent_and_stable() {
    let root = Node::Split(Split {
        axis: Axis::Vertical,
        ratio: 0.4,
        first: Box::new(Node::Tabs(Tabs {
            tabs: vec!["z".into(), "a".into()],
            active: 0,
        })),
        second: Box::new(panel("m")),
    });
    let mirrored = Node::Split(Split {
        axis: Axis::Horizontal,
        ratio: 0.9,
        first: Box::new(panel("m")),
        second: Box::new(Node::Tabs(Tabs {
            tabs: vec!["a".into(), "z".into()],
            active: 1,
        })),
    });
    assert_eq!(split_key(&root, &mirrored), "a|m|z");
}

#[test]
fn layout_fixture_parses() {
    let layout = Layout {
        root: split_h(0.3, panel("editor"), panel("terminal")),
    };
    assert_eq!(layout.node_count(), 3);
}
