//! DOM input, hit-testing and declarative shortcuts for the canvas demo (P1-5).
//!
//! The web demo renders into a single `<canvas>`. This module gives it a small
//! but real interaction model: a shared geometry-aware accessibility tree,
//! focus traversal, pointer hit-testing against the deepest matching node, a
//! text caret with editing commands, and shortcuts authored once with the
//! shared `cvkg_core::KeyShortcut` API. State is exposed for browser tests and
//! key activity is announced through the P1-3 live region.
//!
//! The old fixed three-region table is gone: [`crate::a11y_tree::A11yTree`] is
//! now the single source of truth for geometry, hit testing and focus. The
//! tree is intentionally small and hand-authored (it mirrors the panels the
//! demo paints); it is **not** derived from a scene graph.

use std::cell::RefCell;

use crate::a11y_tree::{A11yTree, NodeId, SEARCH_FIELD_ID, demo_tree};

/// Shortcut table: authored once, matched with platform-normalized modifiers.
///
/// `Shift+Tab` is listed explicitly because the shared matcher compares all
/// modifiers exactly, so a bare `Tab` binding would not fire on reverse
/// traversal.
const SHORTCUTS: [(&str, &str); 4] = [
    ("Ctrl+K", "focus_search"),
    ("Escape", "clear_text"),
    ("Tab", "next_region"),
    ("Shift+Tab", "prev_region"),
];

/// Observable input state for tests and debugging.
#[derive(Debug, Default, Clone)]
pub struct InputState {
    /// Whether the canvas currently has DOM focus.
    pub focused: bool,
    /// Last normalized key name (`a`, `ArrowDown`, `Escape`, ...).
    pub last_key: String,
    /// Human-readable modifier summary, e.g. `ctrl+shift`.
    pub modifiers: String,
    /// Last normalized shortcut string, if parsing succeeded.
    pub last_shortcut: String,
    /// Last pointer position in canvas-local pixels.
    pub pointer: (f32, f32),
    /// Index of the legacy region subtree (0 sidebar, 1 search, 2 detail)
    /// containing the focused node. Kept for existing consumers and tests.
    pub focused_region: usize,
    /// Id of the focused accessibility node, or `0` when none is focused.
    pub focused_node: NodeId,
    /// Accessible name of the focused node.
    pub focused_label: String,
    /// Text buffer of the editable region.
    pub text: String,
    /// Caret position as a byte index into `text`.
    pub caret: usize,
    /// Last action taken (`none`, `focus_search`, `insert`, ...).
    pub last_action: String,
}

thread_local! {
    static INPUT_STATE: RefCell<InputState> = RefCell::new(InputState::default());
    /// The shared accessibility tree. Pure Rust, so it exists on the host too
    /// and the same hit/focus logic is exercised by `cargo test`.
    static A11Y_TREE: RefCell<A11yTree> = const { RefCell::new(A11yTree::new()) };
}

fn modifier_label(mods: &cvkg_core::KeyModifiers) -> String {
    let mut parts = Vec::new();
    if mods.ctrl {
        parts.push("ctrl");
    }
    if mods.alt {
        parts.push("alt");
    }
    if mods.shift {
        parts.push("shift");
    }
    if mods.meta {
        parts.push("meta");
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join("+")
    }
}

/// Ensure the shared tree exists, then run `f` with exclusive access.
///
/// The first call seeds the demo tree from the current text buffer; later
/// calls preserve focus and text edits. Unknown ids never panic here — all
/// tree methods return `Option`/`bool`.
fn with_tree<R>(f: impl FnOnce(&mut A11yTree) -> R) -> R {
    A11Y_TREE.with(|slot| {
        let mut tree = slot.borrow_mut();
        if tree.is_empty() {
            *tree = demo_tree(&current_state().text);
        }
        f(&mut tree)
    })
}

/// Snapshot of the shared accessibility tree.
///
/// Used by the DOM bridge to mirror every node, and by tests to inspect the
/// model without touching thread-local state directly.
pub fn tree_snapshot() -> A11yTree {
    with_tree(|tree| tree.clone())
}

/// Hit-test a canvas-local point and return the deepest matching node id.
///
/// Ties are resolved by smaller area and then document order, matching
/// [`A11yTree::hit_test`]. Returns `None` outside every node.
pub fn hit_test_node(x: f32, y: f32) -> Option<NodeId> {
    with_tree(|tree| tree.hit_test(x, y))
}

/// Hit-test a canvas-local point and return its legacy region index.
///
/// Retained for existing consumers: the deepest node is resolved through the
/// tree, then mapped to the sidebar/search/detail subtree it belongs to.
/// Returns `None` for points outside every region (including the root node).
pub fn hit_test(x: f32, y: f32) -> Option<usize> {
    with_tree(|tree| tree.hit_test(x, y).and_then(|id| tree.region_index(id)))
}

#[cfg(test)]
pub(crate) fn set_state_for_tests(state: InputState) {
    INPUT_STATE.with(|slot| *slot.borrow_mut() = state);
}

/// Snapshot of the current input state.
pub fn current_state() -> InputState {
    INPUT_STATE.with(|slot| slot.borrow().clone())
}

/// Return the declarative action bound to a key/modifier pair, if any.
pub fn match_shortcut(key: &str, mods: &cvkg_core::KeyModifiers) -> Option<&'static str> {
    SHORTCUTS.iter().find_map(|(binding, action)| {
        cvkg_core::KeyShortcut::parse(binding)
            .ok()
            .filter(|shortcut| shortcut.matches_on(key, *mods, cvkg_core::ShortcutPlatform::Other))
            .map(|_| *action)
    })
}

/// Copy the focused node's identity and region into the observable state.
fn reflect_focus(state: &mut InputState, tree: &A11yTree, id: NodeId) {
    state.focused_node = id;
    if let Some(node) = tree.get(id) {
        state.focused_label = node.label.clone();
        if let Some(region) = tree.region_index(id) {
            state.focused_region = region;
        }
    }
}

/// Keep the search field's text value in the tree in sync with the buffer.
fn reflect_text(tree: &mut A11yTree, state: &InputState) {
    tree.set_value(SEARCH_FIELD_ID, Some(state.text.clone()));
}

fn apply_action(action: &str, state: &mut InputState, tree: &mut A11yTree) {
    state.last_action = action.to_string();
    match action {
        "focus_search" => {
            if tree.set_focus(Some(SEARCH_FIELD_ID)) {
                reflect_focus(state, tree, SEARCH_FIELD_ID);
            }
            state.focused_region = 1;
            state.caret = state.text.len();
        }
        "clear_text" => {
            state.text.clear();
            state.caret = 0;
            reflect_text(tree, state);
        }
        "next_region" => {
            if let Some(id) = tree.focus_next() {
                reflect_focus(state, tree, id);
            }
        }
        "prev_region" => {
            if let Some(id) = tree.focus_prev() {
                reflect_focus(state, tree, id);
            }
        }
        _ => {}
    }
}

fn edit_text(key: &str, state: &mut InputState) {
    match key {
        "Backspace" | "Back" => {
            if state.caret > 0 {
                let previous = state.text[..state.caret]
                    .char_indices()
                    .next_back()
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                state.text.replace_range(previous..state.caret, "");
                state.caret = previous;
            }
            state.last_action = "delete_backward".to_string();
        }
        "Delete" => {
            if state.caret < state.text.len() {
                let next = state.text[state.caret..]
                    .char_indices()
                    .nth(1)
                    .map(|(i, _)| state.caret + i)
                    .unwrap_or(state.text.len());
                state.text.replace_range(state.caret..next, "");
            }
            state.last_action = "delete_forward".to_string();
        }
        "ArrowLeft" | "Left" => {
            state.caret = state.text[..state.caret]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            state.last_action = "caret_left".to_string();
        }
        "ArrowRight" | "Right" => {
            state.caret = state.text[state.caret..]
                .char_indices()
                .nth(1)
                .map(|(i, _)| state.caret + i)
                .unwrap_or(state.text.len());
            state.last_action = "caret_right".to_string();
        }
        "Home" => {
            state.caret = 0;
            state.last_action = "caret_home".to_string();
        }
        "End" => {
            state.caret = state.text.len();
            state.last_action = "caret_end".to_string();
        }
        value if value.chars().count() == 1 => {
            state.text.insert_str(state.caret, value);
            state.caret += value.len();
            state.last_action = "insert".to_string();
        }
        _ => {
            state.last_action = "ignored".to_string();
        }
    }
}

/// Install keyboard/pointer listeners on the canvas.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn install_input_handlers(canvas_id: &str) -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;

    let document = web_sys::window()
        .ok_or_else(|| wasm_bindgen::JsValue::from_str("no window"))?
        .document()
        .ok_or_else(|| wasm_bindgen::JsValue::from_str("no document"))?;
    let canvas = document
        .get_element_by_id(canvas_id)
        .ok_or_else(|| wasm_bindgen::JsValue::from_str("canvas missing"))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| wasm_bindgen::JsValue::from_str("not a canvas"))?;

    canvas.set_attribute("tabindex", "0")?;
    canvas.set_attribute("aria-label", "CVKG design system explorer canvas")?;

    let focus = Closure::<dyn FnMut()>::new(move || {
        INPUT_STATE.with(|s| s.borrow_mut().focused = true);
        let _ = crate::announce_to_a11y("Canvas focused");
    });
    canvas.add_event_listener_with_callback("focus", focus.as_ref().unchecked_ref())?;
    focus.forget();

    let blur = Closure::<dyn FnMut()>::new(move || {
        INPUT_STATE.with(|s| s.borrow_mut().focused = false);
    });
    canvas.add_event_listener_with_callback("blur", blur.as_ref().unchecked_ref())?;
    blur.forget();

    let keydown =
        Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |event: web_sys::KeyboardEvent| {
            let raw = event.key();
            let key = cvkg_core::normalize_key_name(&raw).unwrap_or(raw);
            let mods = cvkg_core::KeyModifiers {
                shift: event.shift_key(),
                ctrl: event.ctrl_key(),
                alt: event.alt_key(),
                meta: event.meta_key(),
            };
            let action = match_shortcut(&key, &mods).map(str::to_string);
            let registry = cvkg_core::ActionRegistry::new(vec![]);
            let contexts = cvkg_core::KeyContextStack::new();
            let _ = cvkg_core::dispatch_key_event(&registry, &contexts, &key, mods, |_, _| {
                action.is_some()
            });

            // Work on a snapshot so the shared tree is never borrowed while
            // INPUT_STATE is mutably borrowed (a re-entrant event would then
            // panic). The snapshot is written back before any bridge sync.
            let mut tree = tree_snapshot();
            let (announcement, focus_announcement) = INPUT_STATE.with(|slot| {
                let mut state = slot.borrow_mut();
                state.last_key = key.clone();
                state.modifiers = modifier_label(&mods);
                state.last_shortcut = if action.is_some() {
                    format!("{}+{key}", modifier_label(&mods))
                } else {
                    String::new()
                };
                if let Some(action) = &action {
                    apply_action(action, &mut state, &mut tree);
                } else if tree.focused() == Some(SEARCH_FIELD_ID) {
                    edit_text(&key, &mut state);
                    reflect_text(&mut tree, &state);
                } else {
                    state.last_action = "ignored".to_string();
                }
                let focus_note = if matches!(
                    action.as_deref(),
                    Some("focus_search" | "next_region" | "prev_region")
                ) && !state.focused_label.is_empty()
                {
                    Some(format!("Focused {}", state.focused_label))
                } else {
                    None
                };
                (format!("{} {}", state.last_action, state.text), focus_note)
            });
            A11Y_TREE.with(|slot| *slot.borrow_mut() = tree);
            log::info!("[web-input] keydown key={key} action={announcement}");
            let _ = crate::announce_to_a11y(&announcement);
            if let Some(note) = focus_announcement {
                let _ = crate::announce_to_a11y(&note);
            }
            crate::sync_a11y_vdom();
            crate::sync_a11y_tree();
            crate::schedule_render();
            if key == "Tab" || key == "Escape" {
                return;
            }
            event.prevent_default();
        });
    canvas.add_event_listener_with_callback("keydown", keydown.as_ref().unchecked_ref())?;
    keydown.forget();

    let pointer =
        Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
            let (x, y) = (event.offset_x() as f32, event.offset_y() as f32);
            let mut tree = tree_snapshot();
            let hit = tree.hit_test(x, y);
            let (announcement, focused) = INPUT_STATE.with(|slot| {
                let mut state = slot.borrow_mut();
                state.pointer = (x, y);
                match hit.and_then(|id| tree.focus_target(id)) {
                    Some(id) => {
                        tree.set_focus(Some(id));
                        reflect_focus(&mut state, &tree, id);
                        let label = state.focused_label.clone();
                        (format!("Focused {label}"), Some(id))
                    }
                    None => ("Focused Canvas".to_string(), None),
                }
            });
            if focused.is_none() {
                let _ = tree.set_focus(None);
                INPUT_STATE.with(|slot| {
                    let mut state = slot.borrow_mut();
                    state.focused_node = 0;
                    state.focused_label.clear();
                });
            }
            A11Y_TREE.with(|slot| *slot.borrow_mut() = tree);
            let _ = crate::announce_to_a11y(&announcement);
            crate::sync_a11y_vdom();
            crate::sync_a11y_tree();
            crate::schedule_render();
        });
    canvas.add_event_listener_with_callback("pointerdown", pointer.as_ref().unchecked_ref())?;
    pointer.forget();

    Ok(())
}

/// Non-wasm stub with the same public surface.
#[cfg(not(target_arch = "wasm32"))]
pub fn install_input_handlers(_canvas_id: &str) -> Result<(), String> {
    Err("DOM input is only available on wasm32".to_string())
}

/// Apply text committed through the offscreen DOM text proxy. Keeps the
/// canvas text buffer and the shared tree value in sync with IME and
/// assistive-technology input.
pub fn apply_proxy_text(value: &str) {
    INPUT_STATE.with(|slot| {
        let mut state = slot.borrow_mut();
        state.text = value.to_string();
        state.caret = value.chars().count();
        state.last_action = "proxy_input".to_string();
    });
    with_tree(|tree| {
        tree.set_value(SEARCH_FIELD_ID, Some(value.to_string()));
    });
}

/// Snapshot of the current input state as a JSON string (for tests/debugging).
pub fn input_state_json() -> String {
    current_state().to_json()
}

impl InputState {
    /// Serialize to a small JSON object for browser tests.
    pub fn to_json(&self) -> String {
        format!(
            "{{\"focused\":{},\"last_key\":\"{}\",\"modifiers\":\"{}\",\"last_shortcut\":\"{}\",\"pointer\":[{},{}],\"focused_region\":{},\"focused_node\":{},\"focused_label\":\"{}\",\"text\":\"{}\",\"caret\":{},\"last_action\":\"{}\"}}",
            self.focused,
            escape(&self.last_key),
            escape(&self.modifiers),
            escape(&self.last_shortcut),
            self.pointer.0,
            self.pointer.1,
            self.focused_region,
            self.focused_node,
            escape(&self.focused_label),
            escape(&self.text),
            self.caret,
            escape(&self.last_action),
        )
    }
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// wasm-bindgen export used by browser tests to read the input snapshot.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn input_state_json_js() -> String {
    input_state_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y_tree::{ROOT_ID, SEARCH_PANEL_ID, SIDEBAR_ID, TECH_FILTER_ID};

    #[test]
    fn proxy_text_updates_canvas_state() {
        super::apply_proxy_text("hello");
        let state = super::INPUT_STATE.with(|slot| slot.borrow().clone());
        assert_eq!(state.text, "hello");
        assert_eq!(state.caret, 5);
        assert_eq!(state.last_action, "proxy_input");
        assert_eq!(
            tree_snapshot()
                .get(SEARCH_FIELD_ID)
                .and_then(|node| node.value.as_deref()),
            Some("hello")
        );
    }

    #[test]
    fn modifier_labels_are_stable() {
        assert_eq!(modifier_label(&cvkg_core::KeyModifiers::default()), "none");
        let mods = cvkg_core::KeyModifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(modifier_label(&mods), "ctrl+shift");
    }

    #[test]
    fn json_snapshot_is_parseable_shape() {
        let json = input_state_json();
        assert!(json.starts_with('{') && json.ends_with('}'));
        assert!(json.contains("\"caret\""));
        assert!(json.contains("\"focused_node\""));
        assert!(json.contains("\"focused_label\""));
    }

    #[test]
    fn hit_test_finds_the_expected_regions() {
        assert_eq!(hit_test(100.0, 100.0), Some(0));
        assert_eq!(hit_test(400.0, 100.0), Some(1));
        assert_eq!(hit_test(400.0, 250.0), Some(2));
        assert_eq!(hit_test(790.0, 590.0), None);
    }

    #[test]
    fn hit_test_node_resolves_deepest_target() {
        assert_eq!(hit_test_node(100.0, 100.0), Some(SIDEBAR_ID));
        assert_eq!(hit_test_node(100.0, 160.0), Some(TECH_FILTER_ID));
        assert_eq!(hit_test_node(400.0, 100.0), Some(SEARCH_FIELD_ID));
        assert_eq!(hit_test_node(400.0, 165.0), Some(SEARCH_PANEL_ID));
        assert_eq!(hit_test_node(790.0, 590.0), Some(ROOT_ID));
    }

    #[test]
    fn declarative_shortcuts_match_native_and_web_modifiers() {
        let ctrl = cvkg_core::KeyModifiers {
            ctrl: true,
            ..Default::default()
        };
        let meta = cvkg_core::KeyModifiers {
            meta: true,
            ..Default::default()
        };
        let shift = cvkg_core::KeyModifiers {
            shift: true,
            ..Default::default()
        };
        assert_eq!(match_shortcut("k", &ctrl), Some("focus_search"));
        // Authoring uses Ctrl as primary: on non-Apple platforms Meta must not
        // silently stand in for it.
        assert_eq!(match_shortcut("k", &meta), None);
        let parsed = cvkg_core::KeyShortcut::parse("Ctrl+K").expect("valid shortcut");
        assert!(parsed.matches_on("k", meta, cvkg_core::ShortcutPlatform::Apple));
        assert_eq!(
            match_shortcut("Escape", &cvkg_core::KeyModifiers::default()),
            Some("clear_text")
        );
        assert_eq!(
            match_shortcut("a", &cvkg_core::KeyModifiers::default()),
            None
        );
        assert_eq!(
            match_shortcut("Tab", &cvkg_core::KeyModifiers::default()),
            Some("next_region")
        );
        assert_eq!(match_shortcut("Tab", &shift), Some("prev_region"));
    }

    #[test]
    fn actions_move_tree_focus_in_document_order() {
        let mut state = InputState::default();
        let mut tree = demo_tree("");
        apply_action("focus_search", &mut state, &mut tree);
        assert_eq!(tree.focused(), Some(SEARCH_FIELD_ID));
        assert_eq!(state.focused_region, 1);
        assert_eq!(state.focused_label, "Search field");
        apply_action("next_region", &mut state, &mut tree);
        assert_eq!(tree.focused(), Some(crate::a11y_tree::DETAIL_PANEL_ID));
        assert_eq!(state.focused_region, 2);
        apply_action("prev_region", &mut state, &mut tree);
        assert_eq!(tree.focused(), Some(SEARCH_FIELD_ID));
        apply_action("clear_text", &mut state, &mut tree);
        assert_eq!(
            tree.get(SEARCH_FIELD_ID).and_then(|n| n.value.as_deref()),
            Some("")
        );
    }

    #[test]
    fn caret_editing_commands_are_bounded() {
        let mut state = InputState {
            text: "abc".to_string(),
            caret: 3,
            ..Default::default()
        };
        edit_text("Backspace", &mut state);
        assert_eq!((state.text.as_str(), state.caret), ("ab", 2));
        edit_text("ArrowLeft", &mut state);
        assert_eq!(state.caret, 1);
        edit_text("X", &mut state);
        assert_eq!((state.text.as_str(), state.caret), ("aXb", 2));
        state.caret = 0;
        edit_text("Backspace", &mut state);
        assert_eq!((state.text.as_str(), state.caret), ("aXb", 0));
    }
}
