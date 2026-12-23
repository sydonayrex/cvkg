# CVKG: Cyber Viking Kvasir Graph

CVKG is a hardware-accelerated user interface framework for Rust. It targets GPU backends (Vulkan, Metal, DirectX 12, WebGPU) through a declarative view system with physics-based animation.

## App-First Quickstart

Pick **one** rendering feature in `Cargo.toml`:

```toml
[dependencies]
cvkg = { version = "0.4", features = ["native"] } # desktop/winit; or "gpu" / "web"
```

```rust
use cvkg::prelude::*;

#[derive(Clone)]
struct Counter { count: Signal<i32> }

impl Default for Counter {
    fn default() -> Self { Self { count: use_signal(|| 0) } }
}

impl View for Counter {
    type Body = VStack;
    fn body(self) -> Self::Body {
        let dec = self.count.clone();
        let inc = self.count.clone();
        let label = self.count.clone();
        VStack::new(12.0)
            .child(Text::new(format!("Count: {}", label.get())).font_size(28.0))
            .child(HStack::new(8.0)
                .child(Button::new("-", move || dec.set(dec.get() - 1)))
                .child(Button::new("+", move || inc.set(inc.get() + 1))))
    }
}

fn main() { cvkg::native::NativeRenderer::run(Counter::default(), None); }
```

### For React / Dioxus Users

| React / Dioxus | CVKG |
|---|---|
| `useState` / `use_signal` | `use_signal` / `Signal<T>` |
| JSX / RSX | `View` trait + builder children |
| `onClick` | `Button::new(label, move || ...)` |
| `className` / style | `.padding()`, `.background()`, `.glass()` |
| component function | `impl View for MyComponent` or `view_component!` macro |

## Architecture

```mermaid
graph TD
    %% ========================
    %% SUBGRAPHS
    %% ========================
    subgraph Core ["Core Foundations"]
        cvkg-core["cvkg-core<br/>(View trait, state, geometry)"]
        cvkg-vdom["cvkg-vdom<br/>(Virtual DOM & diffing)"]
        cvkg-scene["cvkg-scene<br/>(Scene graph, AABB culling)"]
        cvkg-spatial["cvkg-spatial<br/>(QuadTree, BVH, SpatialHash)"]
    end

    subgraph Layout ["Layout & Animation"]
        cvkg-layout["cvkg-layout<br/>(Taffy flexbox/grid)"]
        cvkg-anim["cvkg-anim<br/>(Spring physics, particles)"]
    end

    subgraph Rendering ["GPU Rendering"]
        cvkg-render-gpu["cvkg-render-gpu<br/>(wgpu render graph)"]
        cvkg-render-3d["cvkg-render-3d<br/>(3D pipeline, Kvasir graph)"]
        cvkg-compositor["cvkg-compositor<br/>(Layer tree, damage tracking)"]
        cvkg-svg-filters["cvkg-svg-filters<br/>(SVG filter effects)"]
        cvkg-svg-serialize["cvkg-svg-serialize<br/>(SVG serialization)"]
    end

    subgraph Text ["Text"]
        cvkg-runic-text["cvkg-runic-text<br/>(HarfBuzz shaper, BiDi)"]
    end

    subgraph UI ["UI Layer"]
        cvkg-components["cvkg-components<br/>(Widget library)"]
        cvkg-themes["cvkg-themes<br/>(OKLCH color tokens)"]
        cvkg-flow["cvkg-flow<br/>(Node graph editor)"]
    end

    subgraph Platform ["Platform"]
        cvkg-render-native["cvkg-render-native<br/>(winit + AccessKit)"]
        cvkg-render-software["cvkg-render-software<br/>(CPU fallback)"]
    end

    subgraph Input ["Input"]
        cvkg-inputs["cvkg-inputs<br/>(HID backends)"]
    end

    subgraph Assets ["Assets"]
        cvkg-gltf["cvkg-gltf<br/>(glTF loader)"]
        cvkg-stl["cvkg-stl<br/>(STL parser)"]
    end

    subgraph Services ["Services & Tooling"]
        cvkg-cli["cvkg-cli<br/>(Dev server, asset pipeline)"]
        cvkg-webkit-server["cvkg-webkit-server<br/>(axum HTTP/WS)"]
        cvkg-physics["cvkg-physics<br/>(XPBD rigid body)"]
        cvkg-scheduler["cvkg-scheduler<br/>(Frame update ordering)"]
        cvkg-test["cvkg-test<br/>(Visual regression)"]
        cvkg-macros["cvkg-macros<br/>(hamr! proc macro)"]
    end

    subgraph Meta ["Meta / Infra"]
        cvkg-reflect["cvkg-reflect<br/>(Type metadata)"]
        cvkg-materials["cvkg-materials<br/>(Glass, Mica, Acrylic)"]
        cvkg-accessibility["cvkg-accessibility<br/>(A11y tree)"]
        cvkg-certification["cvkg-certification<br/>(Cross-crate tests)"]
        cvkg-telemetry["cvkg-telemetry<br/>(Metrics)"]
        cvkg-icons["cvkg-icons<br/>(Icon components)"]
    end

    subgraph Demos ["Demos / Apps"]
        cvkg["cvkg<br/>(Umbrella facade)"]
        berserker["berserker<br/>(Native tactical HUD)"]
        adele-web["adele-web<br/>(Web design explorer)"]
        niflheim_wasi["niflheim-wasi<br/>(WASI headless)"]
        berserker-fire-web["berserker-fire-web<br/>(WASM stress test)"]
        cvkg-gallery["cvkg-gallery<br/>(Component gallery)"]
        cvkg-game-hud["cvkg-game-hud<br/>(Game HUD overlay)"]
        cvkg-export-raster["cvkg-export-raster<br/>(PNG/GIF export)"]
    end

    %% ========================
    %% CORE LAYER
    %% ========================
    cvkg-scene --> cvkg-core
    cvkg-scene --> cvkg-vdom
    cvkg-scene --> cvkg-spatial
    cvkg-spatial --> cvkg-core
    cvkg-layout --> cvkg-core
    cvkg-layout --> cvkg-anim
    cvkg-anim --> cvkg-core

    %% ========================
    %% RENDERING LAYER
    %% ========================
    cvkg-render-gpu --> cvkg-core
    cvkg-render-gpu --> cvkg-compositor
    cvkg-render-gpu --> cvkg-svg-filters
    cvkg-render-gpu --> cvkg-svg-serialize
    cvkg-render-gpu --> cvkg-runic-text
    cvkg-render-gpu --> cvkg-vdom
    cvkg-render-gpu --> cvkg-anim
    cvkg-render-3d --> cvkg-core
    cvkg-render-3d --> cvkg-render-gpu
    cvkg-render-3d --> cvkg-spatial
    cvkg-render-3d-hierarchy --> cvkg-core
    cvkg-gltf --> cvkg-core
    cvkg-gltf --> cvkg-render-3d
    cvkg-stl --> cvkg-core
    cvkg-inputs --> cvkg-core
    cvkg-compositor --> cvkg-core

    %% ========================
    %% TEXT
    %% ========================
    cvkg-core --> cvkg-runic-text

    %% ========================
    %% UI LAYER
    %% ========================
    cvkg-components --> cvkg-core
    cvkg-components --> cvkg-vdom
    cvkg-components --> cvkg-layout
    cvkg-components --> cvkg-anim
    cvkg-components --> cvkg-runic-text
    cvkg-components --> cvkg-themes
    cvkg-components --> cvkg-render-gpu
    cvkg-components --> cvkg-render-native
    cvkg-themes --> cvkg-core
    cvkg-themes --> cvkg-anim
    cvkg-flow --> cvkg-core
    cvkg-flow --> cvkg-scene
    cvkg-flow --> cvkg-themes

    %% ========================
    %% PLATFORM
    %% ========================
    cvkg-render-native --> cvkg-core
    cvkg-render-native --> cvkg-render-gpu
    cvkg-render-native --> cvkg-runic-text
    cvkg-render-native --> cvkg-themes
    cvkg-render-native --> cvkg-vdom
    cvkg-render-software --> cvkg-core
    cvkg-render-software --> cvkg-runic-text

    %% ========================
    %% SERVICES
    %% ========================
    cvkg-cli --> cvkg-core
    cvkg-cli --> cvkg-physics
    cvkg-cli --> cvkg-anim
    cvkg-cli --> cvkg-macros
    cvkg-webkit-server --> cvkg-cli
    cvkg-physics --> cvkg-core
    cvkg-physics --> cvkg-scene
    cvkg-scheduler --> cvkg-core
    cvkg-test --> cvkg-core
    cvkg-test --> cvkg-vdom
    cvkg-test --> cvkg-scene
    cvkg-test --> cvkg-render-gpu
    cvkg-test --> cvkg-layout
    cvkg-test --> cvkg-anim
    cvkg-test --> cvkg-components
    cvkg-test --> cvkg-flow
    cvkg-test --> cvkg-macros
    cvkg-test --> cvkg-runic-text
    cvkg-macros --> cvkg-core
    cvkg-macros --> cvkg-components

    %% ========================
    %% META
    %% ========================
    cvkg-accessibility --> cvkg-core
    cvkg-certification --> cvkg-core
    cvkg-certification --> cvkg-runic-text
    cvkg-certification --> cvkg-scene
    cvkg-certification --> cvkg-spatial
    cvkg-certification --> cvkg-svg-serialize
    cvkg-certification --> cvkg-themes
    cvkg-telemetry --> cvkg-core
    cvkg-icons --> cvkg-core
    cvkg-icons --> cvkg-components

    %% ========================
    %% EXPORT
    %% ========================
    cvkg-export-raster --> cvkg-render-gpu

    %% ========================
    %% UMPIRE / DEMOS
    %% ========================
    cvkg --> cvkg-core
    cvkg --> cvkg-scene
    cvkg --> cvkg-layout
    cvkg --> cvkg-themes
    cvkg --> cvkg-anim
    cvkg --> cvkg-macros
    cvkg --> cvkg-components
    cvkg --> cvkg-render-gpu
    cvkg --> cvkg-render-native

    berserker --> cvkg
    berserker --> cvkg-core
    berserker --> cvkg-physics
    berserker --> cvkg-anim
    berserker --> cvkg-components
    berserker --> cvkg-themes
    berserker --> cvkg-vdom

    adele-web --> cvkg-core
    adele-web --> cvkg-render-gpu
    adele-web --> cvkg-components
    adele-web --> cvkg-themes
    adele-web --> cvkg-vdom
    adele-web --> cvkg-layout

    niflheim_wasi --> cvkg-core
    niflheim_wasi --> cvkg-components

    berserker-fire-web --> cvkg-core
    berserker-fire-web --> cvkg-render-gpu

    cvkg-gallery --> cvkg
    cvkg-gallery --> cvkg-components
    cvkg-gallery --> cvkg-core
    cvkg-gallery --> cvkg-render-software
    cvkg-gallery --> cvkg-runic-text

    cvkg-game-hud --> cvkg-anim
    cvkg-game-hud --> cvkg-components
    cvkg-game-hud --> cvkg-core

    %% ========================
    %% STYLING
    %% ========================
    classDef core fill:#1a1a2e,stroke:#1e293b,color:#e2e8f0,stroke-width:1px
    classDef layout fill:#1e1b4b,stroke:#6366f1,color:#a5b4fc,stroke-width:1px
    classDef gpu fill:#0f172a,stroke:#3b82f6,color:#38bdf8,stroke-width:1.5px
    classDef text fill:#1c1917,stroke:#78716c,color:#d6d3d1,stroke-width:1px
    classDef ui fill:#311042,stroke:#d946ef,color:#f472b6,stroke-width:1px
    classDef platform fill:#0c4a6e,stroke:#0ea5e9,color:#7dd3fc,stroke-width:1px
    classDef services fill:#14532d,stroke:#22c55e,color:#86efac,stroke-width:1px
    classDef meta fill:#3f3f46,stroke:#a1a1aa,color:#d4d4d8,stroke-width:1px
    classDef demo fill:#4a1d96,stroke:#a855f7,color:#c084fc,stroke-width:1.5px

    class cvkg-core,cvkg-vdom,cvkg-scene,cvkg-spatial,cvkg-render-3d,cvkg-render-3d-hierarchy,cvkg-gltf,cvkg-stl,cvkg-inputs core
    class cvkg-layout,cvkg-anim layout
    class cvkg-render-gpu,cvkg-compositor,cvkg-svg-filters,cvkg-svg-serialize gpu
    class cvkg-runic-text text
    class cvkg-components,cvkg-themes,cvkg-flow ui
    class cvkg-render-native,cvkg-render-software platform
    class cvkg-cli,cvkg-webkit-server,cvkg-physics,cvkg-scheduler,cvkg-test,cvkg-macros services
    class cvkg-reflect,cvkg-materials,cvkg-accessibility,cvkg-certification,cvkg-telemetry,cvkg-icons meta
    class cvkg,berserker,adele-web,niflheim_wasi,berserker-fire-web,cvkg-gallery,cvkg-game-hud,cvkg-export-raster,cvkg-render-3d,cvkg-gltf,cvkg-inputs,cvkg-stl demo
```

## Problem and Audience

CVKG targets developers who need custom-drawn interfaces with GPU performance but do not want to build a rendering engine from scratch. It provides a declarative view system, retained scene graph, flexbox/grid layout, spring-physics animation, and SVG support -- all compiling to native GPU pipelines or WebGPU.

## Shader and GPU backend support (P0-4)

- **WGSL is the source of truth.** All shaders live in `cvkg-render-gpu/src/shaders/*.wgsl` and are included as Rust strings from `cvkg-render-gpu/src/lib.rs`. Runtime material functions are generated from `MaterialGraph` definitions in `cvkg-render-gpu/src/material.rs`.
- **Composed programs are validated in CI.** The renderer assembles a shared preamble with a material body, effect modules and generated material code into one shader module per pipeline (`cvkg-render-gpu/src/shader_composition.rs`). Tests parse and validate every composed variant with naga for both the native and wasm shader sets. See [docs/quality/shader-validation.md](docs/quality/shader-validation.md).
- **SPIR-V is out of scope.** There are no hand-authored `.spv`/`.spvasm` files and no in-repo SPIR-V generation or consumption pipeline. `naga`/`wgpu` are built with SPIR-V *capability* features enabled, but that is not a supported artifact path and is not covered by golden tests. Backend translation (Vulkan/Metal/DX12/WebGPU) is performed by wgpu/Naga at runtime; CVKG does not ship or audit backend IR.
- **wasm caveat:** WebGL2/WebGPU on wasm32 uses separate single-texture shader variants because binding arrays are unavailable there. The wasm shaders are validated by naga on the host, but browser-level runtime verification is still outstanding (see [docs/platform/webkit-compatibility.md](docs/platform/webkit-compatibility.md)).

## Prerequisites

- **Rust**: 1.95 or later (Edition 2024; `rust-version` in `Cargo.toml`).
- **GPU**: Vulkan, Metal, or DX12 compatible hardware for native targets.
- **Linux system deps**: `libfontconfig1-dev`, `pkg-config`, `libx11-dev`, `libwayland-dev`.
- **WASM target**: `rustup target add wasm32-unknown-unknown`.

## Quick Start

```bash
git clone https://github.com/sydonayrex/cvkg.git && cd cvkg
rustup target add wasm32-unknown-unknown
cargo build --workspace
cargo test --workspace
cargo run -p demos/berserker
```

## Workspace Crate Map

| Crate | Role |
|---|---|
| cvkg | Umbrella facade selecting native or web backends |
| cvkg-core | View trait, state management, geometry types, renderer interface |
| cvkg-scene | Retained scene graph with AABB culling and dirty-rect tracking |
| cvkg-spatial | Spatial indexing: QuadTree, BVH, SpatialHash |
| cvkg-layout | Taffy-based flexbox and grid layout engine |
| cvkg-anim | Spring-physics solver (RK4), particle systems, morph/growth |
| cvkg-render-gpu | WGPU render graph, multi-pass pipeline, texture management |
| cvkg-render-3d | 3D rendering pipeline, Kvasir render graph, PBR materials |
| cvkg-render-3d-hierarchy | 3D transform hierarchy |
| cvkg-gltf | glTF 2.0 asset loader |
| cvkg-stl | STL file parser |
| cvkg-compositor | Layer tree orchestration, damage tracking, material routing |
| cvkg-render-native | Desktop windowing via winit, event loop, AccessKit bridge |
| cvkg-render-software | CPU-based rendering fallback |
| cvkg-inputs | HID input backends (gamepad, keyboard, mouse, touch) |
| cvkg-runic-text | HarfBuzz text shaper, BiDi, word-wrap, font discovery |
| cvkg-svg-filters | GPU SVG filter primitives (blur, color matrix, etc.) |
| cvkg-svg-serialize | SVG serialization via usvg and quick-xml |
| cvkg-components | Widget library: buttons, sliders, toggles, AI workflow panels |
| cvkg-themes | OKLCH color model, semantic design tokens |
| cvkg-flow | Interactive node graph editor with bezier edges |
| cvkg-cli | Dev server, asset pipeline, project scaffolding |
| cvkg-webkit-server | axum HTTP/WebSocket server for hot-reload |
| cvkg-physics | Rigid body simulation, collision detection, constraint solving |
| cvkg-scheduler | Frame update sequencing and timing |
| cvkg-test | Visual regression testing, pixel comparison |
| cvkg-macros | `hamr!` procedural macro for declarative views |
| cvkg-reflect | Runtime type reflection, property inspector |
| cvkg-materials | Material data models: Glass, Mica, Acrylic |
| cvkg-accessibility | Accessibility tree, focus management, screen reader bridge |
| cvkg-certification | Cross-crate integration test suites |
| cvkg-telemetry | Metrics collection |
| cvkg-icons | Icon component library |
| cvkg-gltf | glTF 2.0 asset loader |
| cvkg-stl | STL file parser |
| demos/berserker | Native tactical HUD demo application |
| demos/adele-web | Web design system explorer |
| demos/niflheim-wasi | Headless WASI validation target |
| demos/berserker-fire-web | WASM stress test (procedural fire/lightning) |
| cvkg-gallery | Component gallery browser |
| cvkg-game-hud | Game HUD overlay demo |
| cvkg-export-raster | PNG/GIF raster export from GPU frames |

## Documentation

- [Tutorial Book](docs/book/src/SUMMARY.md) -- The single tutorial path from hello world to generative UI.
- [Onboarding](docs/onboarding.md) -- Clone, build, run, make a change.
- [Architecture](docs/architecture.md) -- Crate topology, data flow, design decisions.
- [Troubleshooting](docs/troubleshooting.md) -- Build errors, runtime crashes, visual artifacts.
- [Component Index](COMPONENTS.md) -- Complete index of every UI component.
- [Web Bundle Size](docs/platform-web-bundle-size.md) -- WASM bundle size and performance notes.

### How-To Guides

- [Run a Demo](docs/howto/run-demo.md)
- [Run Tests](docs/howto/run-tests.md)
- [Build for Web](docs/howto/build-for-web.md)
- [Create a Component (Manual)](docs/howto/create-component.md)
- [Create Components (Macros)](docs/howto/creating-components.md)
- [Use the CLI](docs/howto/using-cli.md)
- [Generate a Theme](docs/howto/generate-theme.md)

## License

Eclipse Public License 2.0 -- see [LICENSE](LICENSE).

## Desktop harness quickstart (current)

```rust
use cvkg::prelude::*;
use cvkg::native::{NativeRenderer, NativeRunConfig};

fn main() {
    let config = NativeRunConfig {
        window: cvkg::core::WindowConfig { title: "My Harness".into(), size: (1400.0, 900.0), ..Default::default() },
        ..Default::default()
    };
    NativeRenderer::run_with_config(MyApp::default(), config);
}
```

- Example: `cargo run -p cvkg --features native --example agentic_harness_shell`
- File open/save dialogs: `cvkg::core::FileDialog` / `FileDialogMode` (rfd-backed); see `cvkg/examples/file_dialog_demo.rs`.
- Shortcut policy: `NativeRunConfig::shortcut_handler` / `enable_default_shortcuts`.
- App-layer integrations (not provided by CVKG): PTY/terminal, LSP, syntax highlighting, diff/git workflow, packaging/signing.
