# cvkg-components

Composable UI component library for CVKG.

## Purpose

`cvkg-components` provides reusable views built on CVKG core traits (`View`, `Renderer`, layout/theme primitives). It covers common app UI (buttons, inputs, lists, tables, dialogs, navigation, charts), agentic workflow UI (activity/session/tool-call/diff/code-block views), game HUD widgets, and reusable IDE harness pieces used by the Cyberpunk/Apocalyptic theme showcases.

## What’s inside

- **Primitives & layout:** stacks/containers, text/typography helpers, scroll and overlay primitives.
- **Input & forms:** buttons, fields, pickers, selectors, validation/form helpers.
- **Data display:** tables/data grid, charts, trees, markdown/code/diff viewers.
- **Navigation & overlays:** tabs, menus, command palette, drawers/dialogs/popovers/tooltips.
- **Agentic UI:** `ActivityCenter`, `SessionList`, `ToolCallCard`, `DiffView`, `CodeBlockView` and related agentic docs/state models.
- **Game UI:** HUD and game-facing components under `game/` and related modules.
- **Harness/theme showcase building blocks:** `harness` module (Cyberpunk/Apocalyptic palettes and reusable IDE view composition helpers).

For the full exported surface, see [`src/lib.rs`](./src/lib.rs) and the workspace component index: [`../COMPONENTS.md`](../COMPONENTS.md).

## Boundaries

- **In scope:** reusable UI components, composition helpers, and design-token helpers.
- **Out of scope:** windowing/event loop (`cvkg-render-native`), GPU backend (`cvkg-render-gpu`), core traits/state (`cvkg-core`), app shell (`cvkg`).

## Notes

- Some modules are platform-gated (for example clipboard support via `arboard` is not available on `wasm32`).
- Prefer theme tokens/palettes and measured layout helpers over hard-coded mockup geometry.

## Dependency graph

```mermaid
graph LR
    A[cvkg-components] --> B[cvkg-core]
    A --> C[cvkg-layout]
    A --> D[cvkg-themes]
    A --> E[cvkg-vdom]
    A --> F[cvkg-anim]
    A --> G[cvkg-scene]
    A --> H[cvkg-runic-text]
    A --> I[cvkg-render-gpu]
```

(See `Cargo.toml` for the complete dependency list.)

## Example

```rust
use cvkg_components::harness::{HarnessPalette, harness_header};
use cvkg_core::{Rect, Renderer, View};

# fn demo(renderer: &mut dyn Renderer) {
let palette = HarnessPalette::cyberpunk_palette([0.34, 0.86, 0.92, 1.0], [0.46, 0.86, 0.58, 1.0]);
harness_header(
    Rect { x: 0.0, y: 0.0, width: 1200.0, height: 54.0 },
    &palette,
    "CVKG",
    "CYBERPUNK",
    "workspace",
).render(renderer, Rect { x: 0.0, y: 0.0, width: 1200.0, height: 54.0 });
# }
```
