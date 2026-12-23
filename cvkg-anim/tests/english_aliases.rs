//! English aliases for the Norse-named animation types exist.

fn assert_type<T>() {}

#[test]
fn anim_english_aliases() {
    assert_type::<cvkg_anim::Particle>();
    assert_type::<cvkg_anim::Emitter>();
}
