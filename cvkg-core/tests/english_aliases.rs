//! English aliases for the Norse-named core types exist.

fn assert_type<T>() {}

#[test]
fn core_english_aliases() {
    assert_type::<cvkg_core::Id>();
    assert_type::<cvkg_core::Key>();
    assert_type::<cvkg_core::Registry>();
}
