use cvkg::prelude::*;

#[test]
fn prelude_exports_blessed_state() {
    // Blessed path: Dioxus-familiar signal handle.
    let count = use_signal(|| 0_i32);
    assert_eq!(count.get(), 0);
    count.set(1);
    assert_eq!(count.get(), 1);
}

#[test]
fn prelude_exports_solid_style_signal() {
    let (count, set_count) = create_signal(0_i32);
    assert_eq!(count(), 0);
    set_count(2);
    assert_eq!(count(), 2);
}
