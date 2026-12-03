use cvkg_core::{A11yCompanion, EmptyView, FocusableCompanion, View};
/// Compile-time test: the expanded macro must produce a companion_states() method.
/// This test verifies the macro expansion, not runtime behavior.
use cvkg_macros::{require, view_component};

#[view_component]
#[require(FocusableCompanion, A11yCompanion)]
fn my_button(_label: String) {
    EmptyView
}

#[view_component]
fn plain_button(_label: String) {
    EmptyView
}

#[test]
fn test_view_component_with_require_produces_companion_states() {
    let btn = my_button("Click".into());
    let companions = btn.companion_states();
    assert_eq!(companions.len(), 2);
    assert_eq!(companions[0].type_name(), "FocusableCompanion");
    assert_eq!(companions[1].type_name(), "A11yCompanion");
}

#[test]
fn test_view_component_without_require_returns_empty() {
    let btn = plain_button("Go".into());
    let companions = btn.companion_states();
    assert!(companions.is_empty());
}
