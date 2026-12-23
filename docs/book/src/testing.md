# Testing

CVKG is tested at several levels; the workspace has thousands of them.

| Level | Tooling | Example |
|---|---|---|
| Unit | `cargo test -p <crate>` | layout math, theme conversion |
| Snapshot | `insta` (`.snap` files) | component render trees |
| Render/interaction | `cvkg_core::testing::MockRenderer` | draw calls, event dispatch |
| Accessibility | `cvkg-test` conformance harness | role mappings, contrast |
| Language conformance | `cvkg-genui` fixture runner | generative UI programs |

## A render test

`MockRenderer` records draw calls and event handlers, and can dispatch
synthetic events:

```rust
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Rect, View};
use cvkg_components::Button;

let mut renderer = MockRenderer::new();
Button::new("Save", || {})
    .render(&mut renderer, Rect::new(0.0, 0.0, 120.0, 40.0));

assert!(!renderer.calls.is_empty());
```

## Snapshot tests

Snapshot tests live beside their components (`cvkg-components/tests/snapshots/`).
Review a change with:

```bash
cargo insta review
cargo test -p cvkg-components --test snapshot_tests
```

## Running everything

```bash
cargo test --workspace
cargo test -p cvkg-layout
cargo test -p cvkg-layout tests::test_hstack_basic
```

## The CI gates

The CI workflow (`.github/workflows/ci.yml`) runs, in order:

1. `python3 scripts/check_version_pins.py`
2. `python3 scripts/check_msrv.py`
3. `python3 scripts/check_api_contract.py`
4. `cargo check --workspace`
5. `cargo test --workspace --tests --lib --bins`
6. `cargo clippy --workspace --all-targets -- -D warnings`
7. `cargo fmt -- --check`
8. `COMPONENTS.md` freshness

The workflow runs on every push to `main` and every pull request (and can also
be dispatched manually). Run the same commands locally before releasing.

Next: [Generative UI](genui.md).
