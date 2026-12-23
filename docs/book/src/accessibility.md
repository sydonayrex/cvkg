# Accessibility

CVKG treats accessibility as part of the view model, not an add-on.

## ARIA properties

`cvkg_core::AriaProperties` carries role, label, description and state:

```rust
use cvkg_core::{AriaProperties, AriaRole};

let aria = AriaProperties::new(AriaRole::Button, "Save order")
    .disabled(false)
    .expanded(false);
```

`AriaRole` covers the common roles (`Button`, `Checkbox`, `Combobox`,
`Dialog`, `Grid`, `Listbox`, `Menu`, `Progressbar`, `Radio`, `Slider`,
`Switch`, `Tab`, `Table`, `Textbox`, `Toolbar`, `Tree`, …). Components emit
these through `register_a11y`; the VDOM forwards them to the accessibility
tree.

## Companions

Interactive components can bundle focus and ARIA behavior:

```rust
use cvkg_components::integration::CompanionBundle;

let companions = CompanionBundle::focusable()
    .with_role("button")
    .with_label("Save");
```

`FocusableCompanion` tracks focus state; `A11yCompanion` holds the role,
label and description.

## Keyboard and focus

- `FocusManager` owns the focus order and supports traps and
  save/restore cookies.
- Overlays (dialogs, popovers, command palettes) should push a focus trap
  while open and restore focus on close.
- Interactive controls should respond to Enter/Space, Escape and arrow keys as
  appropriate.

## Reduced motion

```rust
if cvkg_core::is_reduced_motion() {
    // jump to the final state instead of animating
}
```

The OS preference is detected per platform; animations should snap when it is
set.

## Screen readers

`cvkg-accessibility` contains the platform-facing tree and the
`ScreenReaderBridge` trait: a platform-agnostic announcement API with polite
and assertive priorities. Platform crates provide concrete bridges; headless
tests use the null bridge.

## Verifying accessibility

```bash
cargo test -p cvkg-components --test accessibility_tests
cargo test -p cvkg-core --test focus_graph
cargo test -p cvkg-test
```

The tests check contrast ratios, focus indicators, ARIA labels, roles,
keyboard activation and escape handling. `cvkg-test` ships a conformance
harness for role mappings across assistive technologies.

Next: [Animation and motion](animation.md).
