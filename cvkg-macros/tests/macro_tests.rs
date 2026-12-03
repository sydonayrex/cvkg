use cvkg_macros::view_component;

#[view_component]
fn my_view(label: String) {
    cvkg_components::Text::new(label)
}

#[test]
fn test_view_macro_expansion() {
    let v = my_view("Hello".to_string());
    // The view_component macro generates a struct with the fields from the function arguments
    assert_eq!(v.label, "Hello");
}

#[test]
fn test_cvkg_component_builder_missing_field_includes_name() {
    use cvkg_macros::cvkg_component;

    #[cvkg_component]
    struct TestComponent {
        name: String,
        value: u32,
    }

    // Build without setting the `name` field -- should panic with field name
    let err = std::panic::catch_unwind(|| {
        let _ = TestComponent::builder().value(42).build();
    });
    let msg = err
        .unwrap_err()
        .downcast::<String>()
        .map(|s| *s)
        .or_else(|e| e.downcast::<&'static str>().map(|s| (*s).to_string()))
        .unwrap_or_default();
    assert!(msg.contains("missing required field: name"), "{msg}");

    // Also verify fields are readable when fully built.
    let c = TestComponent::builder().name("ok".into()).value(1).build();
    assert_eq!(c.name, "ok");
    assert_eq!(c.value, 1);
}

#[test]
fn test_cvkg_component_fields_readable() {
    use cvkg_macros::cvkg_component;

    #[cvkg_component]
    struct ReadableComponent {
        name: String,
        value: u32,
    }

    let c = ReadableComponent::builder()
        .name("ok".into())
        .value(7)
        .build();
    assert_eq!(c.name, "ok");
    assert_eq!(c.value, 7);
}
