//! VDOM focus trap tests: traps confine Tab cycling to their nodes.
//! Covers WS-F1 of plans/remaining-open-items-plan-2026-12-22.md.

use cvkg_core::KvasirId;
use cvkg_vdom::{AriaProps, LayoutRect, NodeId, VDom, VNode};
use std::collections::HashMap;

fn create_node(id: u64, c_type: &str, children: Vec<NodeId>) -> VNode {
    VNode {
        id: KvasirId(id),
        key: None,
        component_type: c_type.to_string(),
        props: HashMap::new(),
        state: None,
        layout: LayoutRect {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
        },
        children,
        aria_role: "presentation".to_string(),
        aria_props: AriaProps::default(),
        portal_target: None,
        world_space: None,
        theme_override: None,
        color_palette: u16::MAX,
        sdf_shape: None,
        companions: HashMap::new(),
    }
}

/// Build: root(0) -> [outside(1), modal(2) -> [ok(3), cancel(4)]]
fn build() -> VDom {
    let mut vdom = VDom::new();
    vdom.root = Some(KvasirId(0));
    vdom.nodes.insert(
        KvasirId(0),
        create_node(0, "Root", vec![KvasirId(1), KvasirId(2)]),
    );
    vdom.nodes
        .insert(KvasirId(1), create_node(1, "Prompt", vec![]));
    vdom.nodes.insert(
        KvasirId(2),
        create_node(2, "Modal", vec![KvasirId(3), KvasirId(4)]),
    );
    vdom.nodes.insert(KvasirId(3), create_node(3, "Ok", vec![]));
    vdom.nodes
        .insert(KvasirId(4), create_node(4, "Cancel", vec![]));
    vdom
}

#[test]
fn trap_confines_focus_cycling_to_its_nodes() {
    let vdom = build();
    // Trap covers only the modal subtree.
    vdom.push_focus_trap(vec![KvasirId(2), KvasirId(3), KvasirId(4)]);
    assert_eq!(vdom.trap_count(), 1);

    vdom.focus_node(KvasirId(3));
    vdom.focus_next();
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(4)));
    vdom.focus_next();
    // Wraps inside the trap, never escapes to node 1.
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(2)));
}

#[test]
fn popping_trap_restores_full_document_order() {
    let vdom = build();
    vdom.push_focus_trap(vec![KvasirId(3), KvasirId(4)]);
    vdom.focus_node(KvasirId(4));
    vdom.focus_next();
    // Confined: wraps within trap.
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(3)));

    let removed = vdom.pop_focus_trap();
    assert_eq!(removed, Some(vec![KvasirId(3), KvasirId(4)]));
    assert_eq!(vdom.trap_count(), 0);

    vdom.focus_node(KvasirId(4));
    vdom.focus_next();
    // No trap: full DFS order (0,1,2,3,4) with wrap.
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(0)));
}

#[test]
fn nested_traps_use_the_innermost() {
    let vdom = build();
    vdom.push_focus_trap(vec![KvasirId(1), KvasirId(2), KvasirId(3), KvasirId(4)]);
    vdom.push_focus_trap(vec![KvasirId(3)]);
    vdom.focus_node(KvasirId(3));
    vdom.focus_next();
    // Innermost trap has one node: stays put.
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(3)));
    vdom.pop_focus_trap();
    vdom.focus_next();
    // Outer trap: 3 -> 4.
    assert_eq!(*vdom.focused_node.lock().unwrap(), Some(KvasirId(4)));
}
