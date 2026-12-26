//! Shared component-state and focus-gating helpers for IDE extras.
//!
//! Global event handlers registered through `Renderer::register_handler` receive
//! every event in the frame, so keyboard handlers must check that their owning
//! component actually has focus. These helpers keep that gate in one place and
//! store the flag in CVKG system component state keyed per component instance.

use cvkg_core::{Event, Rect, Renderer, load_system_state, update_system_state};
use std::sync::Arc;

/// Read a boolean component-state flag.
pub(crate) fn read_bool(key: u64) -> bool {
    let s = load_system_state();
    s.get_component_state::<bool>(key)
        .and_then(|v| v.read().ok().map(|g| *g))
        .unwrap_or(false)
}

/// Write a boolean component-state flag.
pub(crate) fn write_bool(key: u64, value: bool) {
    update_system_state(move |s| {
        let mut s = s.clone();
        s.set_component_state(key, value);
        s
    });
}

/// Flip a boolean component-state flag, returning the new value.
pub(crate) fn toggle_bool(key: u64) -> bool {
    let next = !read_bool(key);
    write_bool(key, next);
    next
}

/// Register `focusin`/`focusout` handlers that maintain the focus gate `key`.
///
/// Calling this once per component render makes global `keydown` handlers inert
/// until the component is focused, preventing unrelated panes from reacting to
/// the same key press.
pub(crate) fn register_focus_gate(renderer: &mut dyn Renderer, key: u64, _rect: Rect) {
    renderer.register_handler(
        "focusin",
        Arc::new(move |event: Event| {
            if matches!(event, Event::FocusIn) {
                write_bool(key, true);
            }
        }),
    );
    renderer.register_handler(
        "focusout",
        Arc::new(move |event: Event| {
            if matches!(event, Event::FocusOut) {
                write_bool(key, false);
            }
        }),
    );
}
