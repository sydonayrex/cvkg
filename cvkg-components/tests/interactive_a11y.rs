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
        log.lock().unwrap().push(format!("slider:{v:.2}"));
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
        move |v: String| log.lock().unwrap().push(format!("select:{v}")),
    );
    assert!(select.on_key_event("ArrowDown", no_modifiers()));

    let log = Arc::clone(&seen);
    let menu = ContextMenu::new(vec![
        ContextMenuItem::new("Copy").on_click(move || log.lock().unwrap().push("copy".into())),
    ]);
    assert!(menu.on_key_event("Enter", no_modifiers()));
    assert!(menu.on_key_event("Escape", no_modifiers()));

    let log = Arc::clone(&seen);
    let dropdown = DropdownMenu::new(
        Text::new("Open"),
        vec![DropdownItem::new("First", move || {
            log.lock().unwrap().push("dropdown".into())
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
            move || log.lock().unwrap().push("dock".into()),
        )]);
    assert!(dock.on_key_event("Enter", no_modifiers()));

    let canvas = cvkg_components::ScribingStone::new();
    assert!(
        !canvas.on_key_event("Delete", no_modifiers()),
        "empty canvas"
    );

    let calls = seen.lock().unwrap().clone();
    assert!(calls.iter().any(|c| c.starts_with("slider:")));
    assert_eq!(calls.iter().filter(|c| c.as_str() == "select:b").count(), 1);
    assert!(calls.iter().any(|c| c == "copy"));
    assert!(calls.iter().any(|c| c == "dropdown"));
}
