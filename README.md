# CVKG: Cyber Viking Kvasir Graph

CVKG is a hardware-accelerated UI framework for Rust. You describe an interface as a tree of views; CVKG lays it out with flexbox/grid, animates it with spring physics, and draws it through `wgpu` (Vulkan, Metal, DirectX 12, WebGPU) or a software fallback.

It ships a design system (OKLCH themes, semantic tokens, density, APCA contrast checks), a large component library, an accessibility layer, and a generative UI runtime for model-written interfaces. Recent additions include agentic UI view-state models and components (tool-call/approval cards, session/activity lists, diff review, markdown/code blocks) for agent workflow surfaces, plus reusable IDE harness components powering the Cyberpunk and Apocalyptic theme showcases.

## Build your first app

Pick one rendering feature in `Cargo.toml`:

```toml
[dependencies]
cvkg = { version = "0.6", features = ["native"] } # desktop (winit); or "gpu" / "web"
```

```rust
use cvkg::prelude::*;

#[derive(Clone)]
struct Counter {
    count: Signal<i32>,
}

impl Default for Counter {
    fn default() -> Self {
        Self { count: use_signal(|| 0) }
    }
}

impl View for Counter {
    type Body = VStack;

    fn body(self) -> Self::Body {
        let dec = self.count.clone();
        let inc = self.count.clone();
        let label = self.count.clone();
        VStack::new(12.0)
            .child(Text::new(format!("Count: {}", label.get())).font_size(28.0))
            .child(
                HStack::new(8.0)
                    .child(Button::new("-", move || dec.set(dec.get() - 1)))
                    .child(Button::new("+", move || inc.set(inc.get() + 1))),
            )
    }
}

fn main() {
    cvkg::native::NativeRenderer::run(Counter::default(), None);
}
```

Run the same example from this repository:

```bash
cargo run -p cvkg --features native --example counter
```

### Coming from React or Dioxus

| React / Dioxus | CVKG |
|---|---|
| `useState` / `use_signal` | `use_signal` / `Signal<T>` |
| JSX / RSX | `View` trait plus builder children |
| `onClick` | `Button::new(label, move \|\| ...)` |
| `className` / style | `.padding()`, `.background()`, `.glass()` |
| component function | `impl View for MyComponent` or `view_component!` |

## Prerequisites

- Rust 1.101 or later (Edition 2024; 2026 Cargo toolchain; `rust-version` in `Cargo.toml`).
- A Vulkan, Metal or DX12 capable GPU for native targets, or the software renderer.
- Linux system libraries: `libfontconfig1-dev`, `pkg-config`, `libx11-dev`, `libwayland-dev`, `libxkbcommon-dev`, `libasound2-dev`.
- For the web target: `rustup target add wasm32-unknown-unknown`.

## Documentation

Start with the tutorial book, then use the reference material as needed.

- [Tutorial book](docs/book/src/SUMMARY.md): the single path from hello world to generative UI, theming and contributing.
- [Custom fonts](docs/book/src/custom-fonts.md): register your own typefaces for all renderers and text measurement.
- [Micro-animation examples](demos/micro-animations/index.html): 10 color schemes x 16 static/animated SVG interaction pairs.
- [Component index](COMPONENTS.md): every component that implements `View`, with English names.
- [Architecture](docs/architecture.md): crate topology and design decisions.
- [API stability](docs/quality/api-stability.md): which crates and symbols carry compatibility guarantees.
- [Release policy](docs/quality/release-policy.md): versioning, tags and the consumer contract.
- [Naming map](docs/naming-map.md): Norse names and their English aliases.
- [Troubleshooting](docs/troubleshooting.md): build, runtime and rendering failures.
- [Onboarding](docs/onboarding.md): clone, build and make a change.
- [AI agent quickstart](docs/ai-agent-quickstart.md): a short, agent-oriented summary.

How-to guides live in [docs/howto](docs/howto): run a demo, run tests, build for web, create a component, use the CLI, generate a theme.

## Architecture

```mermaid
graph LR
    App["Your app<br/>(impl View)"] --> Facade["cvkg facade<br/>(prelude, features)"]
    Facade --> Components["cvkg-components<br/>(widgets, forms, chrome)"]
    Facade --> Vdom["cvkg-vdom<br/>(diffing, signals)"]
    Facade --> RenderNative["cvkg-render-native<br/>(winit, desktop)"]
    Facade --> RenderGpu["cvkg-render-gpu<br/>(wgpu, GPU + web)"]
    Components --> Core["cvkg-core<br/>(View, events, ARIA, geometry)"]
    Vdom --> Core
    Components --> Layout["cvkg-layout<br/>(flexbox / grid)"]
    Layout --> Core
    Components --> Themes["cvkg-themes<br/>(OKLCH tokens)"]
    Components --> Text["cvkg-runic-text<br/>(shaping, BiDi)"]
    RenderNative --> Scene["cvkg-scene + cvkg-compositor<br/>(scene graph, damage)"]
    RenderGpu --> Scene
    Scene --> Core
    Cli["cvkg-cli<br/>(dev server, tooling)"] --> GenUi["cvkg-genui<br/>(generative UI runtime)"]
    GenUi --> Core
```

Dependencies point one way: `cvkg-core` never depends on a widget, renderer or platform crate.

## Workspace crate map

The workspace has 47 members. Each crate has its own README with its purpose, boundaries, dependency graph and API overview.

| Crate | Role |
|---|---|
| cvkg | Umbrella facade selecting native or web backends |
| cvkg-core | View trait, state, geometry, events, ARIA, renderer interface |
| cvkg-vdom | Virtual DOM diffing and reactive signals |
| cvkg-scene | Retained scene graph with AABB culling |
| cvkg-spatial | Spatial indexing: quadtree, BVH, spatial hash |
| cvkg-layout | Taffy-based flexbox and grid layout |
| cvkg-anim | Spring physics (RK4), easing, animation trees |
| cvkg-physics | Rigid body simulation and collision solving |
| cvkg-flow | Node graph editing |
| cvkg-scheduler | Frame and task scheduling |
| cvkg-render-gpu | wgpu render graph, SVG filters, text and material passes |
| cvkg-render-native | Desktop windowing, event loop, AccessKit bridge |
| cvkg-render-software | CPU rendering fallback |
| cvkg-render-3d | 3D pipeline: lights, shadows, culling |
| cvkg-render-3d-hierarchy | 3D transform hierarchy |
| cvkg-compositor | Layer tree, damage tracking, material routing |
| cvkg-runic-text | Text shaping (rustybuzz), BiDi, wrapping, glyph rasterization |
| cvkg-svg-serialize | SVG serialization |
| cvkg-svg-filters | GPU SVG filter primitives |
| cvkg-gltf | glTF 2.0 loader |
| cvkg-stl | STL parser |
| cvkg-inputs | Gamepad, keyboard, mouse and touch input |
| cvkg-components | Widget library, English aliases, and agentic UI workflow components |
| cvkg-themes | OKLCH color model, semantic tokens, themes |
| cvkg-icons | Icon registry and icon component |
| cvkg-charts | Chart data contracts |
| cvkg-blocks | Plain-data block graph |
| cvkg-hooks | Lightweight lifecycle hooks |
| cvkg-genui | Generative UI runtime: parse, evaluate, act, project |
| cvkg-telemetry | Opt-in, local accessibility and performance metrics |
| cvkg-accessibility | Accessibility tree, focus, screen reader bridge |
| cvkg-certification | Cross-crate integration test suites |
| cvkg-test | Visual regression and conformance harness |
| cvkg-reflect | Runtime type metadata and property access |
| cvkg-materials | Material data models: glass, mica, acrylic |
| cvkg-macros | `hamr!`, `#[derive(View)]`, `view_component!`, `#[state]` |
| cvkg-cli | CLI, dev server, component registry, generative UI devtools |
| cvkg-webkit-server | axum HTTP/WebSocket server for hot reload |
| cvkg-platform-core | Platform contract implemented by render targets |
| cvkg-platform-native | Native desktop platform marker |
| cvkg-platform-web | Browser platform marker |
| cvkg-gallery | Component gallery browser |
| cvkg-game-hud | Game HUD overlay demo |
| cvkg-export-raster | PNG/GIF export from rendered frames |
| demos/berserker | Native tactical HUD demo |
| demos/adele-web | Web design system explorer (WASM) |
| demos/niflheim-wasi | Headless WASI validation target |
| demos/ui-replicas | Desktop and CLI/TUI UI replicas built with CVKG, rendered headlessly |

## Problem and audience

CVKG is for developers who need custom-drawn interfaces with GPU performance but do not want to build a rendering engine from scratch. It gives you a declarative view system, a retained scene graph, flexbox/grid layout, spring animation and SVG support, compiling to native GPU pipelines or WebGPU.

## Shader and GPU backend support

- **WGSL is the source of truth.** Shaders live in `cvkg-render-gpu/src/shaders/*.wgsl` and are included as Rust strings from `cvkg-render-gpu/src/lib.rs`. Runtime material functions are generated from `MaterialGraph` definitions in `cvkg-render-gpu/src/material.rs`.
- **Composed programs are validated in CI.** The renderer assembles a shared preamble, material body, effect modules and generated material code into one shader module per pipeline (`cvkg-render-gpu/src/shader_composition.rs`). Tests parse and validate every composed variant with naga for both the native and wasm shader sets. See [docs/quality/shader-validation.md](docs/quality/shader-validation.md).
- **SPIR-V is out of scope.** There are no hand-authored `.spv`/`.spvasm` files and no in-repo SPIR-V generation. `naga`/`wgpu` are built with SPIR-V capabilities enabled, but that is not a supported artifact path and has no golden tests. Backend translation (Vulkan/Metal/DX12/WebGPU) happens inside wgpu/Naga at runtime; CVKG does not ship or audit backend IR.
- **Web limitation:** WebGL2/WebGPU on wasm32 uses separate single-texture shader variants because binding arrays are unavailable. The wasm shaders are validated by naga on the host, and a Chromium DOM smoke runs the built wasm in CI. Pixel-level verification and WebKit remain outstanding (see [docs/platform/webkit-compatibility.md](docs/platform/webkit-compatibility.md)).

## Where it runs

- Desktop: Linux, macOS and Windows through `winit`.
- Web: `wasm32-unknown-unknown` with WebGPU/WebGL2.
- No iOS or Android backend yet; see `docs/platform-ios-feasibility.md`.
- Headless: the `headless` feature for tests, servers and generative UI.

## Desktop harness quickstart

```rust
use cvkg::prelude::*;
use cvkg::native::{NativeRenderer, NativeRunConfig};

fn main() {
    let config = NativeRunConfig {
        window: cvkg::core::WindowConfig {
            title: "My Harness".into(),
            size: (1400.0, 900.0),
            ..Default::default()
        },
        ..Default::default()
    };
    NativeRenderer::run_with_config(MyApp::default(), config);
}
```

```bash
cargo run -p cvkg --features native --example agentic_harness_shell
```

- File dialogs: `cvkg::core::FileDialog` / `FileDialogMode` (rfd-backed); see `cvkg/examples/file_dialog_demo.rs`.
- Shortcut policy: `NativeRunConfig::shortcut_handler` and `enable_default_shortcuts`.
- App-layer integrations CVKG does not provide: real PTY, LSP, syntax-highlighting engines, diff/git workflow, packaging and signing. The framework exposes hooks for them (see the tutorial's contributing chapter).

## Contributing

Run the same gates CI runs:

```bash
cargo check --workspace
cargo test --workspace --tests --lib --bins
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt -- --check
python3 scripts/check_version_pins.py
python3 scripts/check_msrv.py
python3 scripts/check_api_contract.py
python3 scripts/check_book.py
```

CI runs on every push to `main` and every pull request: the check/test/clippy/fmt gate plus shader validation, a wasm32 workspace check and a desktop smoke job (`.github/workflows/ci.yml`), and the Chromium browser smoke of the wasm demo (`.github/workflows/browser-matrix.yml`).

## License

Eclipse Public License 2.0: see [LICENSE](LICENSE).
