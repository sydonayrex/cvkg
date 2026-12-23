//! Focus graph tests: registration order stability, traps, and save/restore.
//! Covers WS-F1 of plans/remaining-open-items-plan-2026-12-22.md.

use cvkg_core::{FocusCookie, FocusManager, FocusTrap};

fn id(s: &str) -> cvkg_core::FocusableId {
    s.into()
}

#[test]
fn registration_order_is_stable_and_dedupes() {
    let mut fm = FocusManager::new();
    fm.register("a");
    fm.register("b");
    fm.register("a"); // duplicate ignored
    fm.register("c");

    // Walk forward through the whole cycle.
    fm.focus("a");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("b"));
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("c"));
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("a")); // wraps
}

#[test]
fn unregister_removes_from_cycle_and_clears_focus() {
    let mut fm = FocusManager::new();
    fm.register("a");
    fm.register("b");
    fm.register("c");
    fm.focus("b");

    fm.unregister(&id("b"));
    assert!(fm.focused().is_none());
    fm.focus("a");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("c")); // b skipped
}

#[test]
fn traps_confine_tab_cycle_to_their_order() {
    let mut fm = FocusManager::new();
    fm.register("prompt");
    fm.register("list");
    fm.register("ok");

    // Open a modal trap containing only ok/cancel.
    fm.push_trap(FocusTrap::new("modal", vec![id("ok"), id("cancel")]));
    fm.focus("ok");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("cancel"));
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("ok")); // stays inside
    assert_eq!(fm.trap_count(), 1);

    // Closing the trap restores the outer cycle.
    fm.pop_trap();
    fm.focus("prompt");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("list"));
    assert_eq!(fm.trap_count(), 0);
}

#[test]
fn nested_traps_use_the_innermost() {
    let mut fm = FocusManager::new();
    fm.register("outer");
    fm.push_trap(FocusTrap::new("t1", vec![id("a"), id("b")]));
    fm.push_trap(FocusTrap::new("t2", vec![id("x"), id("y")]));
    fm.focus("x");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("y"));
    fm.pop_trap();
    fm.focus("a");
    assert_eq!(fm.focus_next().map(|x| x.as_str()), Some("b"));
}

#[test]
fn save_restore_cookie_returns_focus_after_popup_closes() {
    let mut fm = FocusManager::new();
    fm.register("prompt");
    fm.register("list");
    fm.focus("list");

    let cookie = fm.save_focus();
    // Simulate popup opening: trap + focus moves into it.
    fm.push_trap(FocusTrap::new("palette", vec![id("cmd1"), id("cmd2")]));
    fm.focus("cmd1");
    assert!(fm.focused().map(|x| x.as_str()) == Some("cmd1"));

    // Popup closes; restore.
    fm.pop_trap();
    assert!(fm.restore_focus(cookie));
    assert_eq!(fm.focused().map(|x| x.as_str()), Some("list"));
}

#[test]
fn restore_fails_gracefully_when_saved_element_was_unregistered() {
    let mut fm = FocusManager::new();
    fm.register("prompt");
    fm.register("temp");
    fm.focus("temp");
    let cookie = fm.save_focus();

    fm.unregister(&id("temp"));
    fm.focus("prompt");

    // Cookie points at a dead element: no panic, focus untouched.
    assert!(!fm.restore_focus(cookie));
    assert_eq!(fm.focused().map(|x| x.as_str()), Some("prompt"));
}

#[test]
fn empty_cookie_clears_focus() {
    let mut fm = FocusManager::new();
    fm.register("a");
    fm.focus("a");
    let none_cookie: FocusCookie = FocusCookie::default();
    assert!(fm.restore_focus(none_cookie));
    assert!(fm.focused().is_none());
}

#[test]
fn cookie_round_trips_through_serialization() {
    let mut fm = FocusManager::new();
    fm.register("prompt");
    fm.focus("prompt");
    let cookie = fm.save_focus();
    let json = serde_json::to_string(&cookie).unwrap();
    let back: FocusCookie = serde_json::from_str(&json).unwrap();
    assert_eq!(cookie, back);
    assert!(fm.restore_focus(back));
    assert_eq!(fm.focused().map(|x| x.as_str()), Some("prompt"));
}
