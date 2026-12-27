//! Interactive components expose ARIA semantics through `View::aria_properties`.

use std::sync::{Arc, Mutex};

use cvkg_components::{
    Collapsible, Combobox, ContextMenu, ContextMenuItem, DropdownItem, DropdownMenu,
    MimirSpotlight, MjolnirSlider, NativeSelect, Popover, Text, VirtualList, YggdrasilTree,
};
use cvkg_core::{AriaRole, KeyModifiers, View};

fn no_modifiers() -> KeyModifiers {
    KeyModifiers {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    }
}

fn aria<V: View>(view: &V) -> cvkg_core::AriaProperties {
    view.aria_properties()
        .unwrap_or_else(|| panic!("{} has no ARIA properties", std::any::type_name::<V>()))
}

#[test]
fn interactive_components_expose_aria_roles_and_labels() {
    let cases: Vec<(&str, AriaRole, cvkg_core::AriaProperties)> = vec![
        (
            "DropdownMenu",
            AriaRole::Menu,
            aria(&DropdownMenu::new(Text::new("Open"), Vec::new())),
        ),
        (
            "ContextMenu",
            AriaRole::Menu,
            aria(&ContextMenu::new(Vec::new())),
        ),
        (
            "Popover",
            AriaRole::Dialog,
            aria(&Popover::new(Text::new("Open"), Text::new("Body"))),
        ),
        (
            "MimirSpotlight",
            AriaRole::Dialog,
            aria(&MimirSpotlight::new()),
        ),
        (
            "YggdrasilTree",
            AriaRole::Tree,
            aria(&YggdrasilTree::new(Vec::new(), |_| {}, |_| {})),
        ),
        (
            "Collapsible",
            AriaRole::Button,
            aria(&Collapsible::new("Details", Text::new("Body"), true)),
        ),
        (
            "MjolnirSlider",
            AriaRole::Slider,
            aria(&MjolnirSlider::new("Volume", 0.5, 0.0..=1.0, |_| {})),
        ),
        (
            "VirtualList",
            AriaRole::Listbox,
            aria(&VirtualList::new(vec![1, 2, 3], 20.0, |n: &i32, _| {
                Text::new(n.to_string())
            })),
        ),
        (
            "NativeSelect",
            AriaRole::Combobox,
            aria(&NativeSelect::new(
                vec![("a".to_string(), "A".to_string())],
                "a",
                |_| {},
            )),
        ),
        (
            "Combobox",
            AriaRole::Combobox,
            aria(&Combobox::new(vec!["a".to_string()])),
        ),
    ];

    for (name, role, props) in cases {
        assert_eq!(props.role, role, "{name} role");
        assert!(!props.label.is_empty(), "{name} has an accessible label");
    }
}

#[test]
fn interactive_state_is_exposed() {
    let collapsible = Collapsible::new("Details", Text::new("Body"), true);
    assert_eq!(aria(&collapsible).expanded, Some(true));

    let closed =
        NativeSelect::new(vec![("a".to_string(), "A".to_string())], "a", |_| {}).disabled(true);
    let props = aria(&closed);
    assert!(props.disabled);
    assert_eq!(props.expanded, Some(false));
}

#[test]
fn keyboard_activation_reaches_component_callbacks() {
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    let log = Arc::clone(&seen);
    let slider = MjolnirSlider::new("Volume", 0.5, 0.0..=1.0, move |v: f32| {
        log.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(format!("slider:{v:.2}"));
    });
    assert!(slider.on_key_event("ArrowRight", no_modifiers()));
    assert!(slider.on_key_event("Home", no_modifiers()));
    assert!(!slider.on_key_event("Tab", no_modifiers()));

    let log = Arc::clone(&seen);
    let select = NativeSelect::new(
        vec![
            ("a".to_string(), "A".to_string()),
            ("b".to_string(), "B".to_string()),
        ],
        "a",
        move |v: String| {
            log.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(format!("select:{v}"))
        },
    );
    assert!(select.on_key_event("ArrowDown", no_modifiers()));

    let log = Arc::clone(&seen);
    let menu = ContextMenu::new(vec![ContextMenuItem::new("Copy").on_click(move || {
        log.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push("copy".into())
    })]);
    assert!(menu.on_key_event("Enter", no_modifiers()));
    assert!(menu.on_key_event("Escape", no_modifiers()));

    let log = Arc::clone(&seen);
    let dropdown = DropdownMenu::new(
        Text::new("Open"),
        vec![DropdownItem::new("First", move || {
            log.lock()
                .unwrap_or_else(|e| e.into_inner())
                .push("dropdown".into())
        })],
    );
    assert!(dropdown.on_key_event("Enter", no_modifiers()));

    let popover = Popover::new(Text::new("Open"), Text::new("Body")).open(true);
    assert!(popover.on_key_event("Escape", no_modifiers()));

    let log = Arc::clone(&seen);
    let dock =
        cvkg_components::chrome::HeimdallDock::new(vec![cvkg_components::chrome::DockItem::new(
            "files",
            "Files",
            move || {
                log.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push("dock".into())
            },
        )]);
    assert!(dock.on_key_event("Enter", no_modifiers()));

    let canvas = cvkg_components::ScribingStone::new();
    assert!(
        !canvas.on_key_event("Delete", no_modifiers()),
        "empty canvas"
    );

    let calls = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert!(calls.iter().any(|c| c.starts_with("slider:")));
    assert_eq!(calls.iter().filter(|c| c.as_str() == "select:b").count(), 1);
    assert!(calls.iter().any(|c| c == "copy"));
    assert!(calls.iter().any(|c| c == "dropdown"));
}

// ── VDOM click hit-box regressions ─────────────────────────────────────────

mod vdom_hitbox_tests {
    use super::*;
    use cvkg_components::breadcrumb::{Breadcrumb, BreadcrumbItem};
    use cvkg_components::m3_components::FAB;
    use cvkg_core::{Event, EventResponse, Never, Rect, Renderer};
    use cvkg_vdom::VDom;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn click(x: f32, y: f32) -> Event {
        Event::PointerClick {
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

    /// Mimics a layout container slot: pushes a translated node and renders
    /// the child with a zero-origin local rect, as VStack/AnyView do.
    struct OffsetSlot<T> {
        rect: Rect,
        child: T,
    }

    impl<T: View> View for OffsetSlot<T> {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
            renderer.push_vnode(self.rect, "OffsetSlot");
            self.child.render(
                renderer,
                Rect::new(0.0, 0.0, self.rect.width, self.rect.height),
            );
            renderer.pop_vnode();
        }
    }

    #[test]
    fn fab_registers_its_click_handler_on_its_own_root_vnode() {
        let clicks = Arc::new(AtomicUsize::new(0));
        let c = clicks.clone();
        let fab = FAB::new("+").on_click(move || {
            c.fetch_add(1, Ordering::SeqCst);
        });
        let vdom = VDom::build(&fab, Rect::new(0.0, 0.0, 56.0, 56.0));
        assert!(
            !vdom.event_handlers.is_empty(),
            "FAB click handler must not be dropped at the root"
        );
        let resp = vdom.dispatch_event(click(28.0, 28.0));
        assert_eq!(resp, EventResponse::Handled);
        assert_eq!(clicks.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn fab_click_uses_offset_slot_world_bounds() {
        let clicks = Arc::new(AtomicUsize::new(0));
        let c = clicks.clone();
        let view = OffsetSlot {
            rect: Rect::new(40.0, 100.0, 56.0, 56.0),
            child: FAB::new("+").on_click(move || {
                c.fetch_add(1, Ordering::SeqCst);
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 300.0));
        assert_eq!(
            vdom.dispatch_event(click(20.0, 20.0)),
            EventResponse::Ignored,
            "click outside the translated FAB must not hit"
        );
        assert_eq!(clicks.load(Ordering::SeqCst), 0);
        assert_eq!(
            vdom.dispatch_event(click(68.0, 128.0)),
            EventResponse::Handled
        );
        assert_eq!(clicks.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn breadcrumb_item_clicks_are_chained_and_world_space_under_offset() {
        let selected = Arc::new(Mutex::new(Vec::<usize>::new()));
        let log = selected.clone();
        let bc = Breadcrumb::new(vec![
            BreadcrumbItem::new("Home"),
            BreadcrumbItem::new("Docs"),
        ])
        .on_select(move |idx| log.lock().unwrap_or_else(|e| e.into_inner()).push(idx));

        let view = OffsetSlot {
            rect: Rect::new(40.0, 100.0, 300.0, 32.0),
            child: bc,
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 300.0));

        // First item (Home) and last item (Docs) both need their handlers kept.
        let resp_home = vdom.dispatch_event(click(40.0 + 20.0, 100.0 + 16.0));
        let resp_docs = vdom.dispatch_event(click(40.0 + 58.0, 100.0 + 16.0));
        assert_eq!(resp_home, EventResponse::Handled);
        assert_eq!(resp_docs, EventResponse::Handled);
        let got = selected.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(got, vec![0, 1], "both breadcrumb items must be clickable");
    }
}

#[cfg(test)]
mod vdom_migration_tests {
    use super::*;
    use cvkg_components::dropdown_menu::DropdownItem;
    use cvkg_components::theme_switch::{ThemeMode, ThemeSwitch};
    use cvkg_components::toast::{ToastKind, ToastManager};
    use cvkg_components::{AutoComplete, HeidruMask};
    use cvkg_core::{Event, EventResponse, Never, Rect, Renderer};
    use cvkg_vdom::VDom;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn click(x: f32, y: f32) -> Event {
        Event::PointerClick {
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

    fn down(x: f32, y: f32) -> Event {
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

    struct OffsetSlot<T> {
        rect: Rect,
        child: T,
    }

    impl<T: View> View for OffsetSlot<T> {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
            renderer.push_vnode(self.rect, "OffsetSlot");
            self.child.render(
                renderer,
                Rect::new(0.0, 0.0, self.rect.width, self.rect.height),
            );
            renderer.pop_vnode();
        }
    }

    #[test]
    fn theme_switch_segments_hit_test_in_world_space_under_offset() {
        let seen = Arc::new(Mutex::new(Vec::<ThemeMode>::new()));
        let log = seen.clone();
        let switch = ThemeSwitch::new()
            .on_mode_change(move |m| log.lock().unwrap_or_else(|e| e.into_inner()).push(m));
        let view = OffsetSlot {
            rect: Rect::new(50.0, 120.0, 150.0, 34.0),
            child: switch,
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));

        // Second segment (Dark) is centered around x = 50 + 75 = 125.
        let resp = vdom.dispatch_event(click(125.0, 137.0));
        assert_eq!(resp, EventResponse::Handled);
        let seen = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert_eq!(seen, vec![ThemeMode::Dark]);
    }

    #[test]
    fn dropdown_menu_panel_item_is_clickable_under_offset() {
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let menu = DropdownMenu::new(
            Text::new("Open"),
            vec![DropdownItem::new("First", move || {
                h.fetch_add(1, Ordering::SeqCst);
            })],
        )
        .is_open(true);
        let view = OffsetSlot {
            rect: Rect::new(40.0, 100.0, 160.0, 32.0),
            child: menu,
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Panel starts 4px below the trigger; first item has 8px padding.
        let resp = vdom.dispatch_event(down(50.0, 100.0 + 32.0 + 4.0 + 12.0));
        assert_eq!(resp, EventResponse::Handled);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn context_menu_item_is_clickable_under_offset() {
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        let menu = ContextMenu::new(vec![ContextMenuItem::new("Duplicate").on_click(
            move || {
                h.fetch_add(1, Ordering::SeqCst);
            },
        )])
        .position(12.0, 10.0)
        .open(true);
        let view = OffsetSlot {
            rect: Rect::new(60.0, 90.0, 1.0, 1.0),
            child: menu,
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Menu panel starts at slot origin + position; first item is inset 4px / 8px.
        let resp = vdom.dispatch_event(down(60.0 + 12.0 + 10.0, 90.0 + 10.0 + 8.0 + 8.0));
        assert_eq!(resp, EventResponse::Handled);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn autocomplete_dropdown_option_is_clickable_under_offset() {
        let selected = Arc::new(Mutex::new(Vec::<String>::new()));
        let make = |selected: Arc<Mutex<Vec<String>>>| {
            AutoComplete::new(
                "vdom-migration-autocomplete-unique",
                vec!["Alpha".to_string(), "Beta".to_string()],
                |_| {},
                move |value| {
                    selected
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(value)
                },
            )
        };
        let view = OffsetSlot {
            rect: Rect::new(50.0, 100.0, 240.0, 38.0),
            child: make(selected.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        assert_eq!(
            vdom.dispatch_event(click(60.0, 110.0)),
            EventResponse::Handled
        );

        // Re-render so the open dropdown and its hit node exist.
        let view = OffsetSlot {
            rect: Rect::new(50.0, 100.0, 240.0, 38.0),
            child: make(selected.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Dropdown item 0 starts at world y = 100 + 38 + 4 + 4.
        assert_eq!(
            vdom.dispatch_event(click(100.0, 100.0 + 38.0 + 4.0 + 8.0)),
            EventResponse::Handled
        );
        assert_eq!(
            *selected.lock().unwrap_or_else(|e| e.into_inner()),
            vec!["Alpha".to_string()]
        );
    }

    #[test]
    fn heidru_mask_dropdown_option_is_clickable_under_offset() {
        let chosen = Arc::new(Mutex::new(Vec::<String>::new()));
        let make = |chosen: Arc<Mutex<Vec<String>>>| {
            HeidruMask::new()
                .persona("Scribe")
                .personas(vec!["Scribe".to_string(), "Analyst".to_string()])
                .on_select(move |name| chosen.lock().unwrap_or_else(|e| e.into_inner()).push(name))
        };
        let view = OffsetSlot {
            rect: Rect::new(50.0, 100.0, 240.0, 48.0),
            child: make(chosen.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Click the trigger to open the persona dropdown.
        assert_eq!(
            vdom.dispatch_event(click(150.0, 120.0)),
            EventResponse::Handled
        );

        let view = OffsetSlot {
            rect: Rect::new(50.0, 100.0, 240.0, 48.0),
            child: make(chosen.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Second option: trigger bottom + 4 + 28 + half of 26.
        let y = 100.0 + 48.0 + 4.0 + 28.0 + 13.0;
        assert_eq!(vdom.dispatch_event(click(150.0, y)), EventResponse::Handled);
        assert_eq!(
            *chosen.lock().unwrap_or_else(|e| e.into_inner()),
            vec!["Analyst".to_string()]
        );
    }

    #[test]
    fn toast_close_button_is_clickable_under_offset() {
        let dismissed = Arc::new(Mutex::new(Vec::<u64>::new()));
        let log = dismissed.clone();
        let mut manager = ToastManager::new().with_dismiss_callback(move |id| {
            log.lock().unwrap_or_else(|e| e.into_inner()).push(id);
        });
        manager.persistent("Saved", "All good", ToastKind::Info);
        let view = OffsetSlot {
            rect: Rect::new(50.0, 100.0, 360.0, 80.0),
            child: manager,
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 600.0, 400.0));
        // Toast width 320, right margin 16, padding 16, close 16x16.
        let x = 50.0 + (360.0 - 320.0 - 16.0) + 320.0 - 16.0 - 16.0 + 8.0;
        let y = 100.0 + 16.0 + 12.0 + 8.0;
        assert_eq!(vdom.dispatch_event(click(x, y)), EventResponse::Handled);
        assert_eq!(
            *dismissed.lock().unwrap_or_else(|e| e.into_inner()),
            vec![0]
        );
    }

    use cvkg_components::interactive::select::{
        ColorPicker as SelectColorPicker, Dropdown, Picker, Select,
    };
    use cvkg_components::{Button, Checkbox, Color, Toggle};

    struct DirectAt<T> {
        rect: Rect,
        child: T,
    }

    impl<T: View> View for DirectAt<T> {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
            self.child.render(renderer, self.rect);
        }
    }

    struct TwoButtons {
        a: Arc<Mutex<usize>>,
        b: Arc<Mutex<usize>>,
    }

    impl View for TwoButtons {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
            let a = self.a.clone();
            Button::new("A", move || {
                *a.lock().unwrap_or_else(|e| e.into_inner()) += 1
            })
            .render(renderer, Rect::new(40.0, 50.0, 100.0, 30.0));
            let b = self.b.clone();
            Button::new("B", move || {
                *b.lock().unwrap_or_else(|e| e.into_inner()) += 1
            })
            .render(renderer, Rect::new(180.0, 50.0, 100.0, 30.0));
        }
    }

    #[test]
    fn sibling_top_level_vnodes_are_both_hit_testable() {
        let a = Arc::new(Mutex::new(0usize));
        let b = Arc::new(Mutex::new(0usize));
        let view = TwoButtons {
            a: a.clone(),
            b: b.clone(),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 200.0));
        assert_eq!(
            vdom.dispatch_event(click(90.0, 65.0)),
            EventResponse::Handled
        );
        assert_eq!(
            vdom.dispatch_event(click(230.0, 65.0)),
            EventResponse::Handled
        );
        assert_eq!(*a.lock().unwrap_or_else(|e| e.into_inner()), 1);
        assert_eq!(*b.lock().unwrap_or_else(|e| e.into_inner()), 1);
    }

    #[test]
    fn button_toggle_checkbox_own_hit_bounds_at_nonzero_rect() {
        let clicks = Arc::new(Mutex::new(0usize));
        let c = clicks.clone();
        let view = DirectAt {
            rect: Rect::new(50.0, 80.0, 120.0, 36.0),
            child: Button::new("Direct", move || {
                *c.lock().unwrap_or_else(|e| e.into_inner()) += 1
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 300.0));
        assert_eq!(
            vdom.dispatch_event(click(110.0, 98.0)),
            EventResponse::Handled
        );
        assert_eq!(*clicks.lock().unwrap_or_else(|e| e.into_inner()), 1);

        let toggles = Arc::new(Mutex::new(Vec::<bool>::new()));
        let log = toggles.clone();
        let view = DirectAt {
            rect: Rect::new(50.0, 80.0, 200.0, 30.0),
            child: Toggle::new("Direct toggle", false, move |v| {
                log.lock().unwrap_or_else(|e| e.into_inner()).push(v)
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 300.0));
        assert_eq!(
            vdom.dispatch_event(click(60.0, 95.0)),
            EventResponse::Handled
        );
        assert_eq!(
            *toggles.lock().unwrap_or_else(|e| e.into_inner()),
            vec![true]
        );

        let checks = Arc::new(Mutex::new(Vec::<bool>::new()));
        let log = checks.clone();
        let view = DirectAt {
            rect: Rect::new(50.0, 80.0, 22.0, 22.0),
            child: Checkbox::new(false, move |v| {
                log.lock().unwrap_or_else(|e| e.into_inner()).push(v)
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 400.0, 300.0));
        assert_eq!(
            vdom.dispatch_event(click(61.0, 91.0)),
            EventResponse::Handled
        );
        assert_eq!(
            *checks.lock().unwrap_or_else(|e| e.into_inner()),
            vec![true]
        );
    }

    #[test]
    fn select_dropdown_and_only_its_own_popup_are_clickable_at_nonzero_rect() {
        let selected = Arc::new(Mutex::new(Vec::<u32>::new()));
        let make = |selected: Arc<Mutex<Vec<u32>>>| {
            Select::new("direct-select-hit-test-unique")
                .option("One", 1u32)
                .option("Two", 2u32)
                .selected(0)
                .on_change(move |v| selected.lock().unwrap_or_else(|e| e.into_inner()).push(v))
        };
        let view = DirectAt {
            rect: Rect::new(50.0, 80.0, 200.0, 38.0),
            child: make(selected.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        assert_eq!(
            vdom.dispatch_event(click(150.0, 99.0)),
            EventResponse::Handled
        );

        let view = DirectAt {
            rect: Rect::new(50.0, 80.0, 200.0, 38.0),
            child: make(selected.clone()),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Popup starts at y = 80 + 38 + 4; second option occupies +32..+64.
        assert_eq!(
            vdom.dispatch_event(click(150.0, 80.0 + 38.0 + 4.0 + 48.0)),
            EventResponse::Handled
        );
        assert_eq!(*selected.lock().unwrap_or_else(|e| e.into_inner()), vec![2]);
    }

    #[test]
    fn dropdown_picker_and_color_picker_hit_bounds_are_world_aligned() {
        let chosen = Arc::new(Mutex::new(Vec::<usize>::new()));
        let log = chosen.clone();
        let view = DirectAt {
            rect: Rect::new(60.0, 90.0, 180.0, 32.0),
            child: Dropdown::new(
                0,
                vec!["Alpha".to_string(), "Beta".to_string()],
                move |idx| log.lock().unwrap_or_else(|e| e.into_inner()).push(idx),
            ),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        assert_eq!(
            vdom.dispatch_event(click(150.0, 106.0)),
            EventResponse::Handled
        );
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        assert_eq!(
            vdom.dispatch_event(click(100.0, 90.0 + 32.0 + 4.0 + 15.0)),
            EventResponse::Handled
        );
        assert_eq!(*chosen.lock().unwrap_or_else(|e| e.into_inner()), vec![0]);

        let picks = Arc::new(Mutex::new(Vec::<usize>::new()));
        let log = picks.clone();
        let view = DirectAt {
            rect: Rect::new(70.0, 100.0, 120.0, 32.0),
            child: Picker::new(0, vec!["A".to_string(), "B".to_string()], move |idx| {
                log.lock().unwrap_or_else(|e| e.into_inner()).push(idx)
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        assert_eq!(
            vdom.dispatch_event(click(130.0, 116.0)),
            EventResponse::Handled
        );
        // Clicking outside the picker must not trigger it.
        let _ = vdom.dispatch_event(click(5.0, 5.0));
        assert_eq!(*picks.lock().unwrap_or_else(|e| e.into_inner()), vec![1]);

        let colors = Arc::new(Mutex::new(Vec::<[f32; 4]>::new()));
        let log = colors.clone();
        let view = DirectAt {
            rect: Rect::new(80.0, 120.0, 200.0, 32.0),
            child: SelectColorPicker::new(Color::new(0.2, 0.4, 0.8, 1.0), move |c| {
                log.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(c.as_array())
            }),
        };
        let vdom = VDom::build(&view, Rect::new(0.0, 0.0, 500.0, 400.0));
        // Swatch index 2 (red): x = 80 + 60 + 2*(32.5+5) + 16, y = 120+5+11.
        let swatch_x = 80.0 + 60.0 + 2.0 * (32.5 + 5.0) + 16.0;
        assert_eq!(
            vdom.dispatch_event(click(swatch_x, 136.0)),
            EventResponse::Handled
        );
        assert_eq!(
            *colors.lock().unwrap_or_else(|e| e.into_inner()),
            vec![[0.9, 0.2, 0.2, 1.0]]
        );
    }
}
