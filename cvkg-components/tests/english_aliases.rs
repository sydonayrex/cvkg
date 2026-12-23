//! Every Norse-named component listed by the naming map has an English alias.

use cvkg_components::prelude::*;
use cvkg_core::AnyView;

fn assert_type<T>() {}

#[test]
fn naming_map_aliases_exist() {
    assert_type::<BreadcrumbTrail<AnyView>>();
    assert_type::<Editor>();
    assert_type::<AccordionItem<AnyView>>();
    assert_type::<CodeBlock>();
    assert_type::<AINode>();
    assert_type::<Rate>();
    assert_type::<SkeletonPlaceholder>();
    assert_type::<Stream>();
    assert_type::<Table<i32>>();
    assert_type::<Pulse>();
    assert_type::<MediaTimeline<AnyView>>();
    assert_type::<ToastHost>();
    assert_type::<ToastMessage>();
    assert_type::<ToastStyle>();
    assert_type::<ToastPosition>();
    assert_type::<Toolbar>();
    assert_type::<MediaCarousel>();
    assert_type::<Card<AnyView>>();
    assert_type::<OrnamentalStyle>();
}

#[cfg(feature = "experimental-stubs")]
#[test]
fn gated_naming_map_aliases_exist() {
    assert_type::<Swipe<AnyView>>();
    assert_type::<Time<AnyView>>();
}
