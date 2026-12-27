# cvkg

Umbrella facade for the CVKG framework. Depend on this crate to get the core surface and a renderer selected by feature flags.

## Purpose

Re-exports the CVKG crates so an application depends on one package:

```rust
use cvkg::prelude::*;
```

It also enforces the renderer choice at compile time: enabling more than one of `native`, `gpu` or `web` is an error, not a silent fallback.

## Boundaries

This crate implements no rendering, layout, widgets or platform logic. It re-exports workspace crates and wires their feature flags.

## Dependency graph

```mermaid
graph LR
    cvkg["cvkg<br/>(facade)"] --> cvkg-core
    cvkg --> cvkg-scene
    cvkg --> cvkg-layout
    cvkg --> cvkg-themes
    cvkg --> cvkg-anim
    cvkg --> cvkg-macros
    cvkg --> cvkg-components
    cvkg --> cvkg-render-gpu
    cvkg --> cvkg-render-native
    cvkg --> cvkg-vdom
    cvkg --> cvkg-scheduler

    cvkg-render-native --> cvkg-render-gpu
    cvkg-render-native --> cvkg-vdom
```

`cvkg-render-native` wraps `cvkg-render-gpu` with a `winit` window, an event loop and the AccessKit bridge. The `gpu` and `web` features both enable `cvkg-render-gpu`; `web` is the browser (wasm32) integration.

## Usage

```toml
[dependencies]
cvkg = { version = "0.4", features = ["native"] } # exactly one renderer
```

```rust
use cvkg::prelude::*;

struct App;

impl View for App {
    type Body = VStack;

    fn body(self) -> Self::Body {
        VStack::new(12.0)
            .child(Text::new("Hello from CVKG"))
            .child(Button::new("Go", || {}))
    }
}

fn main() {
    cvkg::native::NativeRenderer::run(App, None);
}
```

## Feature flags

| Flag | Effect |
|---|---|
| `native` | Desktop backend: `cvkg-render-native` (winit + AccessKit) |
| `gpu` | Direct `wgpu` rendering through `cvkg-render-gpu` |
| `web` | Browser rendering through `cvkg-render-gpu` on wasm32 |
| `headless` | No window or GPU; VDOM and component evaluation for tests and servers |
| `render-3d` | Enables `cvkg-render-3d` |
| `physics` | Enables `cvkg-physics` |
| `flow` | Enables `cvkg-flow` |
| `framemanifest` | Merges crate frame budgets for the scheduler |

`native`, `gpu` and `web` are mutually exclusive; enabling two is a compile error. Consumers on wasm32 must also add the target (`rustup target add wasm32-unknown-unknown`).

## Modules

- `cvkg::core` re-exports `cvkg-core` (views, events, state, geometry, ARIA).
- `cvkg::components` re-exports `cvkg-components`.
- `cvkg::layout`, `cvkg::scene`, `cvkg::anim`, `cvkg::themes` re-export their crates.
- `cvkg::native` is `cvkg-render-native` (feature `native`).
- `cvkg::render` is `cvkg-render-gpu` (feature `gpu`); `cvkg::web` is the same crate on wasm.
- `cvkg::headless` provides `CvkgHeadless` for windowless evaluation and, with the `headless` feature, `SoftwareSession` plus `run_json_lines` for CPU-rendered interactive sessions and JSON CLI harnesses.

## Testing

```bash
cargo test -p cvkg
cargo run -p cvkg --features native --example counter
```

## Documentation

- [Tutorial book](../docs/book/src/SUMMARY.md)
- [Component index](../COMPONENTS.md)
- [API stability](../docs/quality/api-stability.md)
