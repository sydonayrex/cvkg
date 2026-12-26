#[path = "common/ide_visual.rs"]
mod ide_visual;

use std::collections::HashMap;
use std::sync::Arc;

use cvkg_components::docking::controller::{
    DockDrag, DockState, dock_state_hash, handle_dock_event, load_dock_state, save_dock_state,
};
use cvkg_components::docking::layout_solver::{solve_layout, split_key, stable_group_key};
use cvkg_core::docking::{Axis, Floating, Layout, Node, Panel, Split, Tabs};
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Event, Rect, View};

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
    assert!(
        rects
            .iter()
            .all(|d| !d.is_floating && d.tab_group.is_none())
    );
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
    assert!(
        (clamped[0].rect.width - 354.6).abs() < 0.01,
        "{:?}",
        clamped[0]
    );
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

fn pointer_down(x: f32, y: f32) -> Event {
    Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

fn pointer_move(x: f32, y: f32) -> Event {
    Event::PointerMove {
        x,
        y,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

fn pointer_up(x: f32, y: f32) -> Event {
    Event::PointerUp {
        x,
        y,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

#[test]
fn dock_state_roundtrip_and_hash() {
    let mut state = DockState::default();
    state.ratios.insert("editor|terminal".into(), 0.42);
    state.active_tabs.insert("a|b".into(), 1);
    state
        .floating_rects
        .insert("float".into(), Rect::new(10.0, 20.0, 100.0, 80.0));
    save_dock_state(7, state);
    let loaded = load_dock_state(7);
    assert_eq!(loaded.ratios.get("editor|terminal"), Some(&0.42));
    assert_eq!(loaded.active_tabs.get("a|b"), Some(&1));
    assert_eq!(
        loaded.floating_rects.get("float"),
        Some(&Rect::new(10.0, 20.0, 100.0, 80.0))
    );
    assert_eq!(dock_state_hash(0), 0x1D0C_0000);
    assert_ne!(dock_state_hash(1), dock_state_hash(2));
}

#[test]
fn divider_drag_updates_ratio_and_releases() {
    let layout = Layout {
        root: split_h(0.3, panel("editor"), panel("terminal")),
    };
    let bounds = Rect::new(0.0, 0.0, 400.0, 200.0);
    let key = split_key(&panel("editor"), &panel("terminal"));
    let mut state = DockState::default();
    // Divider center at x = 0.3 * (400 - 6) + 3 = 121.2
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(121.0, 100.0)
    ));
    assert!(matches!(state.drag, Some(DockDrag::SplitResize { key: ref k, .. }) if k == &key));
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_move(200.0, 100.0)
    ));
    assert!(
        (state.ratios[&key] - 0.5).abs() < 0.02,
        "{:?}",
        state.ratios
    );
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_up(200.0, 100.0)
    ));
    assert!(state.drag.is_none());
}

#[test]
fn tab_click_selects_active_tab() {
    let tabs = Tabs {
        tabs: vec!["a".into(), "b".into()],
        active: 0,
    };
    let layout = Layout {
        root: Node::Tabs(tabs),
    };
    let bounds = Rect::new(0.0, 0.0, 400.0, 200.0);
    let mut state = DockState::default();
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(300.0, 16.0)
    ));
    assert_eq!(state.active_tabs.get("a|b"), Some(&1));
}

#[test]
fn floating_titlebar_drag_moves_panel() {
    let layout = Layout {
        root: Node::Floating(Floating {
            panel_id: "float".into(),
            x: 50.0,
            y: 50.0,
            width: 120.0,
            height: 100.0,
        }),
    };
    let bounds = Rect::new(0.0, 0.0, 400.0, 300.0);
    let mut state = DockState::default();
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(80.0, 60.0)
    ));
    assert!(matches!(state.drag, Some(DockDrag::PanelDrag { .. })));
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_move(120.0, 90.0)
    ));
    let rect = state.floating_rects["float"];
    assert!(
        (rect.x - 90.0).abs() < 0.01 && (rect.y - 80.0).abs() < 0.01,
        "{rect:?}"
    );
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_up(120.0, 90.0)
    ));
    assert!(state.drag.is_none());
}

#[test]
fn mock_renderer_registers_dock_handlers() {
    use cvkg_components::docking_workspace::DockingWorkspace;
    let layout = Layout {
        root: split_h(0.5, panel("editor"), panel("terminal")),
    };
    let host = EmptyHost;
    let workspace = DockingWorkspace::from_layout(&layout, &host);
    let mut renderer = MockRenderer::new();
    workspace.render(&mut renderer, Rect::new(0.0, 0.0, 600.0, 400.0));
    assert!(renderer.handler_count("pointerdown") > 0);
}

#[test]
fn rendered_divider_and_tabs_hit_test_in_center_rect() {
    use cvkg_components::docking_workspace::DockingWorkspace;
    let workspace_id = 0xD0C_0001;
    let layout = Layout {
        root: Node::Split(Split {
            axis: Axis::Horizontal,
            ratio: 0.5,
            first: Box::new(Node::Tabs(Tabs {
                tabs: vec!["editor".into(), "notes".into()],
                active: 0,
            })),
            second: Box::new(panel("terminal")),
        }),
    };
    let host = EmptyHost;
    let workspace = DockingWorkspace::from_layout(&layout, &host).workspace_id(workspace_id);
    let full = Rect::new(0.0, 0.0, 600.0, 400.0);
    // center_rect = x 200..600, y 40..372 (bottom_height 0).
    let center = Rect::new(200.0, 40.0, 400.0, 332.0);
    let split_key = split_key(
        &Node::Tabs(Tabs {
            tabs: vec!["editor".into(), "notes".into()],
            active: 0,
        }),
        &panel("terminal"),
    );
    let divider_x = center.x + (center.width - 6.0) * 0.5 + 3.0;
    let mut renderer = MockRenderer::new();
    workspace.render(&mut renderer, full);

    // Pointerdown on the rendered divider starts a split resize.
    renderer.dispatch(pointer_down(divider_x, 150.0));
    let state = load_dock_state(workspace_id);
    assert!(
        matches!(state.drag, Some(DockDrag::SplitResize { ref key, axis: Axis::Horizontal }) if key == &split_key),
        "expected divider hit at rendered x={divider_x}, got {:?}",
        state.drag
    );
    renderer.dispatch(pointer_move(divider_x + 60.0, 150.0));
    assert!(load_dock_state(workspace_id).ratios[&split_key] > 0.5);
    renderer.dispatch(pointer_up(divider_x + 60.0, 150.0));

    // Pointerdown at the second tab's rendered header cell selects it.
    let tab_x = center.x + center.width * 0.25 * 1.5;
    renderer.dispatch(pointer_down(tab_x, center.y + 12.0));
    assert_eq!(
        load_dock_state(workspace_id)
            .active_tabs
            .get("editor|notes"),
        Some(&1)
    );
}

#[test]
fn drag_survives_rerender_mid_gesture() {
    use cvkg_components::docking_workspace::DockingWorkspace;
    let workspace_id = 0xD0C_0002;
    let layout = Layout {
        root: split_h(0.3, panel("editor"), panel("terminal")),
    };
    let host = EmptyHost;
    let workspace = DockingWorkspace::from_layout(&layout, &host).workspace_id(workspace_id);
    let full = Rect::new(0.0, 0.0, 600.0, 400.0);
    let center = Rect::new(200.0, 40.0, 400.0, 332.0);
    let key = split_key(&panel("editor"), &panel("terminal"));
    let divider_x = center.x + (center.width - 6.0) * 0.3 + 3.0;

    let mut renderer = MockRenderer::new();
    workspace.render(&mut renderer, full);
    renderer.dispatch(pointer_down(divider_x, 150.0));
    assert!(matches!(
        load_dock_state(workspace_id).drag,
        Some(DockDrag::SplitResize { .. })
    ));

    // A re-render mid-drag replaces all handlers; drag state must persist.
    let mut renderer2 = MockRenderer::new();
    workspace.render(&mut renderer2, full);
    renderer2.dispatch(pointer_move(divider_x + 80.0, 150.0));
    let state = load_dock_state(workspace_id);
    assert!(
        state.ratios.get(&key).copied().unwrap_or(0.3) > 0.45,
        "ratio did not advance across re-render: {:?}",
        state.ratios
    );
    renderer2.dispatch(pointer_up(divider_x + 80.0, 150.0));
    assert!(load_dock_state(workspace_id).drag.is_none());
}

#[test]
fn find_divider_hits_nested_split_before_parent() {
    let nested = split_h(0.4, panel("a"), panel("b"));
    let root = Node::Split(Split {
        axis: Axis::Vertical,
        ratio: 0.5,
        first: Box::new(nested),
        second: Box::new(panel("c")),
    });
    let layout = Layout { root };
    let bounds = Rect::new(0.0, 0.0, 400.0, 200.0);
    // Outer vertical divider is at y = 0.5 * 194 = 97.
    // Nested horizontal divider lives inside first child [0..97] at x = 0.4 * 394 + 3 = 160.6.
    let mut state = DockState::default();
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(160.0, 50.0)
    ));
    assert!(matches!(
        state.drag,
        Some(DockDrag::SplitResize { ref key, axis: Axis::Horizontal }) if key == "a|b"
    ));
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(200.0, 98.0)
    ));
    assert!(matches!(
        state.drag,
        Some(DockDrag::SplitResize {
            axis: Axis::Vertical,
            ..
        })
    ));
}

#[test]
fn find_tab_header_and_floating_require_pointer_hit() {
    let layout = Layout {
        root: Node::Split(Split {
            axis: Axis::Horizontal,
            ratio: 0.5,
            first: Box::new(Node::Tabs(Tabs {
                tabs: vec!["first".into(), "second".into()],
                active: 0,
            })),
            second: Box::new(Node::Floating(Floating {
                panel_id: "float".into(),
                x: 220.0,
                y: 20.0,
                width: 120.0,
                height: 100.0,
            })),
        }),
    };
    let bounds = Rect::new(0.0, 0.0, 400.0, 200.0);
    let mut state = DockState::default();
    // Clicking in the second half (outside first tab header and outside floating titlebar)
    // must not select the first tab group.
    assert!(!handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(210.0, 10.0)
    ));
    assert!(state.active_tabs.is_empty());
    assert!(state.drag.is_none());
    // Clicking the first tab header selects it.
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(40.0, 10.0)
    ));
    assert_eq!(state.active_tabs.get("first|second"), Some(&0));
    // Clicking the floating titlebar starts a panel drag.
    assert!(handle_dock_event(
        0,
        &layout,
        bounds,
        &mut state,
        &pointer_down(240.0, 28.0)
    ));
    assert!(matches!(state.drag, Some(DockDrag::PanelDrag { ref id, .. }) if id == "float"));
}

struct EmptyHost;
impl cvkg_components::docking_workspace::DockingPanelHost for EmptyHost {
    fn panel_body(&self, _id: &str) -> Option<cvkg_core::AnyView> {
        None
    }
}

/// Host supplying distinguishable labeled bodies for dock panel ids.
struct LabelHost;
impl cvkg_components::docking_workspace::DockingPanelHost for LabelHost {
    fn panel_body(&self, id: &str) -> Option<cvkg_core::AnyView> {
        let color = match id {
            "editor" => [0.16, 0.22, 0.30, 1.0],
            "terminal" => [0.12, 0.18, 0.16, 1.0],
            "files" => [0.20, 0.18, 0.26, 1.0],
            _ => [0.16, 0.16, 0.20, 1.0],
        };
        Some(
            LabeledBody {
                id: id.into(),
                color,
            }
            .erase(),
        )
    }
}

#[derive(Clone)]
struct LabeledBody {
    id: String,
    color: [f32; 4],
}
impl View for LabeledBody {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        renderer.fill_rect(rect, self.color);
        let text = [0.90, 0.93, 0.98, 1.0];
        let dim = [0.66, 0.73, 0.82, 1.0];
        renderer.draw_text_raw(&self.id, rect.x + 12.0, rect.y + 26.0, 14.0, text);
        let lines = [
            "use cvkg_core::{Rect, View};",
            "fn main() -> Result<(), Error> {",
            "    let layout = solve(&root, bounds);",
            "    for pane in layout { render(&pane); }",
            "    Ok(())",
            "}",
            "$ cargo test -p cvkg-components",
            "  finished in 0.32s",
        ];
        for (i, line) in lines.iter().enumerate() {
            if rect.height < 40.0 + i as f32 * 20.0 {
                break;
            }
            renderer.draw_text_raw(
                line,
                rect.x + 12.0,
                rect.y + 52.0 + i as f32 * 20.0,
                12.0,
                if i % 2 == 0 { text } else { dim },
            );
        }
    }
}

#[test]
fn render_split_layout_and_divider() {
    use cvkg_components::docking_workspace::DockingWorkspace;
    let layout = Layout {
        root: split_h(0.3, panel("editor"), panel("terminal")),
    };
    let workspace = DockingWorkspace::from_layout(&layout, &LabelHost);
    let png = ide_visual::render_frame(&workspace, 800, 400);
    ide_visual::save_review_png("docking_split", &png);
    let bg = ide_visual::ide_background_rgba();
    // After the 40px header and 200px sidebar, the split begins at x = 200, y = 40.
    // 0.3 * (600 - 6) = 178.2 -> left panel [200, 378.2], divider [378.2, 384.2].
    ide_visual::assert_region_not_background(&png, Rect::new(210.0, 60.0, 150.0, 300.0), bg, 1000);
    ide_visual::assert_region_not_background(&png, Rect::new(379.0, 60.0, 4.0, 300.0), bg, 100);
    ide_visual::assert_region_not_background(&png, Rect::new(400.0, 60.0, 350.0, 300.0), bg, 1000);
    ide_visual::assert_legible(&png, 200, 3.0);
}

#[derive(Clone)]
struct SidebarBody;
impl View for SidebarBody {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let items = [
            "  src/",
            "    main.rs",
            "    lib.rs",
            "  Cargo.toml",
            "  tests/",
        ];
        for (i, item) in items.iter().enumerate() {
            renderer.draw_text_raw(
                item,
                rect.x + 10.0,
                rect.y + 14.0 + i as f32 * 20.0,
                13.0,
                [0.82, 0.86, 0.94, 1.0],
            );
        }
    }
}

#[test]
fn render_full_ide_shell() {
    use cvkg_components::docking_workspace::{DockingWorkspace, PanelPosition};
    let sidebar = SidebarBody;
    let status = cvkg_components::primitive::Text::new("main.rs    UTF-8    Rust");
    let layout = Layout {
        root: Node::Split(Split {
            axis: Axis::Horizontal,
            ratio: 0.68,
            first: Box::new(Node::Tabs(Tabs {
                tabs: vec!["main.rs".into(), "lib.rs".into(), "Cargo.toml".into()],
                active: 0,
            })),
            second: Box::new(Node::Tabs(Tabs {
                tabs: vec!["Terminal".into(), "Problems".into()],
                active: 0,
            })),
        }),
    };
    let workspace = DockingWorkspace::from_layout(&layout, &LabelHost)
        .workspace_id(42)
        .header_title("CVKG IDE")
        .panel("files", "Explorer", sidebar, PanelPosition::Left)
        .panel("status", "Status", status, PanelPosition::Bottom);
    let png = ide_visual::render_frame(&workspace, 1100, 680);
    ide_visual::save_review_png("docking_shell", &png);
    ide_visual::assert_legible(&png, 300, 3.0);
}

/// Recording handler used to verify `Event::FileDrop` reaches the host seam.
#[derive(Default)]
struct RecordingDropHandler {
    dropped: std::sync::Mutex<Vec<std::path::PathBuf>>,
}

impl cvkg_components::ide_seams::FileDropHandler for RecordingDropHandler {
    fn handle_drop(&self, paths: &[std::path::PathBuf]) {
        self.dropped.lock().unwrap().extend_from_slice(paths);
    }
}

#[test]
fn filedrop_handler_fires_with_zero_panels() {
    use cvkg_components::docking_workspace::DockingWorkspace;
    let handler = Arc::new(RecordingDropHandler::default());
    let workspace = DockingWorkspace::new().on_file_drop(handler.clone());
    let mut renderer = MockRenderer::new();
    workspace.render(&mut renderer, Rect::new(0.0, 0.0, 600.0, 400.0));
    renderer.dispatch(Event::FileDrop {
        x: 10.0,
        y: 20.0,
        path: "/proj/src/main.rs".into(),
    });
    assert_eq!(
        *handler.dropped.lock().unwrap(),
        vec![std::path::PathBuf::from("/proj/src/main.rs")]
    );
}

#[test]
fn full_ide_shell_is_interactive_and_not_static() {
    use cvkg_components::docking_workspace::{DockingWorkspace, PanelPosition};

    let workspace_id = 0xD0C_0026;
    // Clean any prior state for this workspace slot.
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        s.component_states.remove(&dock_state_hash(workspace_id));
        s
    });

    let layout = Layout {
        root: Node::Split(Split {
            axis: Axis::Horizontal,
            ratio: 0.25,
            first: Box::new(panel("explorer")),
            second: Box::new(Node::Split(Split {
                axis: Axis::Vertical,
                ratio: 0.7,
                first: Box::new(Node::Tabs(Tabs {
                    tabs: vec!["editor".into(), "diff".into()],
                    active: 0,
                })),
                second: Box::new(panel("terminal")),
            })),
        }),
    };
    let drop_handler = Arc::new(RecordingDropHandler::default());
    let workspace = DockingWorkspace::from_layout(&layout, &LabelHost)
        .workspace_id(workspace_id)
        .header_title("CVKG Full IDE")
        .sidebar_width(0.0)
        .panel(
            "inspector",
            "Inspector",
            LabeledBody {
                id: "inspector".into(),
                color: [0.18, 0.16, 0.26, 1.0],
            },
            PanelPosition::Floating {
                x: 800.0,
                y: 120.0,
                width: 260.0,
                height: 300.0,
            },
        )
        .on_file_drop(drop_handler.clone());

    let bg = ide_visual::ide_background_rgba();
    let png = ide_visual::render_frame(&workspace, 1100, 680);
    ide_visual::save_review_png("ide_shell_full", &png);
    ide_visual::assert_legible(&png, 800, 3.0);

    // Header displays the custom title (not the retired "Docking Workspace").
    ide_visual::assert_region_not_background(&png, Rect::new(0.0, 0.0, 240.0, 40.0), bg, 120);
    // Explorer occupies ~25% width: x 0..275, below header.
    ide_visual::assert_region_not_background(&png, Rect::new(10.0, 60.0, 240.0, 560.0), bg, 800);
    ide_visual::assert_region_not_background(&png, Rect::new(290.0, 60.0, 760.0, 200.0), bg, 800);
    // Terminal occupies the bottom band of the right split.
    ide_visual::assert_region_not_background(&png, Rect::new(300.0, 500.0, 700.0, 150.0), bg, 800);
    // Floating inspector at its clamped rect (x=800, y=120, w=260, h=300).
    // Verify its distinct body fill and titlebar text are actually rasterized.
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    let inspector_rgb = [45u8, 40u8, 66u8]; // [0.18, 0.16, 0.26] * 255 truncated
    let mut inspector_pixels = 0usize;
    for y in 150..410 {
        for x in 805..1055 {
            let px = img.get_pixel(x, y).0;
            if px[..3] == inspector_rgb {
                inspector_pixels += 1;
            }
        }
    }
    assert!(
        inspector_pixels > 5000,
        "floating inspector body fill missing ({inspector_pixels} matching pixels)"
    );

    // Interactive: outer divider drag 0.25 -> ~0.35, tab click, file drop.
    let mut renderer = MockRenderer::new();
    workspace.render(&mut renderer, Rect::new(0.0, 0.0, 1100.0, 680.0));
    let outer_key = split_key(
        &panel("explorer"),
        &Node::Split(Split {
            axis: Axis::Vertical,
            ratio: 0.7,
            first: Box::new(Node::Tabs(Tabs {
                tabs: vec!["editor".into(), "diff".into()],
                active: 0,
            })),
            second: Box::new(panel("terminal")),
        }),
    );
    // Divider center: 0.25 * (1100 - 6) + 3 = 276.5
    renderer.dispatch(pointer_down(276.0, 300.0));
    renderer.dispatch(pointer_move(380.0, 300.0));
    let state = load_dock_state(workspace_id);
    assert!(
        (state.ratios.get(&outer_key).copied().unwrap_or(0.25) - 0.35).abs() < 0.03,
        "outer divider drag did not move ratio to ~0.35: {:?}",
        state.ratios
    );
    renderer.dispatch(pointer_up(380.0, 300.0));

    // "diff" tab cell in editor|diff group (center rect starts x=280 after drag,
    // second tab x is in the right half of the center region, y within 32px header).
    let group_bounds = Rect::new(
        280.0 + (1100.0 - 6.0) * 0.35 + 6.0,
        40.0,
        1100.0 - (280.0 + (1100.0 - 6.0) * 0.35 + 6.0),
        640.0,
    );
    renderer.dispatch(pointer_down(
        group_bounds.x + group_bounds.width * 0.75,
        52.0,
    ));
    assert_eq!(
        load_dock_state(workspace_id).active_tabs.get("diff|editor"),
        Some(&1)
    );

    renderer.dispatch(Event::FileDrop {
        x: 400.0,
        y: 200.0,
        path: "/proj/src/shell.rs".into(),
    });
    assert_eq!(
        *drop_handler.dropped.lock().unwrap(),
        vec![std::path::PathBuf::from("/proj/src/shell.rs")]
    );

    // Floating inspector titlebar drag moves its persisted rect.
    renderer.dispatch(pointer_down(840.0, 130.0));
    renderer.dispatch(pointer_move(860.0, 150.0));
    let moved = load_dock_state(workspace_id)
        .floating_rects
        .get("inspector")
        .copied();
    assert_eq!(moved, Some(Rect::new(820.0, 140.0, 260.0, 300.0)));
    renderer.dispatch(pointer_up(860.0, 150.0));

    // Rendered floating panel must actually move with the persisted rect, not
    // stay at its initial declared coordinates.
    let moved_png = ide_visual::render_frame(&workspace, 1100, 680);
    ide_visual::save_review_png("ide_shell_full_moved", &moved_png);
    let moved_img = image::load_from_memory(&moved_png).unwrap().to_rgba8();
    let pixel_matches = |x: u32, y: u32| moved_img.get_pixel(x, y).0[..3] == inspector_rgb;
    assert!(
        !pixel_matches(810, 155),
        "old floating inspector region must be cleared after drag"
    );
    assert!(
        pixel_matches(830, 425),
        "moved floating inspector body must be rasterized at the new y offset"
    );
}
