# Nodal coordinate migration — status

Companion to [`nodal-coordinate-migration.md`](./nodal-coordinate-migration.md).
Tracks which phases of the migration plan are landed on `main` and which
are still open.

**Plan file:** [`docs/nodal-coordinate-migration.md`](./nodal-coordinate-migration.md)
(10 phases total), plus an Option B that bundles Phase 0 + Phase 8 for
early shippability.

## Status snapshot

| Phase | Title | Status | Commits |
|-------|-------|--------|---------|
| **B.0** | Delete competing GPU-side event system (in `cvkg-render-gpu`) | **landed** | `9995795` |
| **B.1** | Drop redundant `fire_renderer_handlers` sites and the function itself | **landed** | `b1622b7` |
| **B.2** | Regression test for VDom-dispatch routing | **landed** | `cfa4162` |
| **1** | Document local rect semantics; add `world_rect(id)` accessor | **landed** | `eec00a4` |
| **2** | Readers route through cumulative offset, not absolute rect | **landed** | `06f0702` |
| 3a | Layout engine opt-in `local_mode` (`compute_layout_local`) | **landed** | `472e67a` |
| 3b | Renderer translation stack (`push_translation`/`pop_translation`) | **landed** | `c11c2af`, `a8df815`, `290dc1c`, `64d6391` |
| 3c | Consumer migration — switch `compute_layout` → `compute_layout_local` | **landed** | `a8df815`, `e5fef3f` |
| 3 | Fully remove the absolute-flatten upstream walking | **landed** (legacy absolute APIs retained for backward compat) | `01b73cf` |
| 4 | Diff churning — only the parent's `Update` fires when it moves | **landed** | `01b73cf` |
| 5 | Physics + `AnimatedBox` local-rect semantics | **landed** | `5c217be` |
| 6 | `WorldSpacePanel` 3D composition via `world_space_position` | **landed** | `5c217be` |
| **7** | AccessKit bridge routes through `resolved_position` | **landed** | `032eac0` |
| 8 | Input dispatch through VDOM (one-shot bundle with Phase 0) | **landed** | `9995795`, `b1622b7`, `cfa4162` |
| 9–10 | Tests + final verification | **landed** (regression tests landed per phase; see below) | `5c217be`, `032eac0`, `40ad140` |

## What is landed

### Phase B (event registry collapse)
- `cvkg-render-gpu/src/api/mod.rs`: removed `push_vnode`/`pop_vnode`/`register_handler`
  overrides on the Renderer impl. The trait's default no-op impls now apply,
  forcing registration to flow through `VNodeRenderer`.
- `cvkg-render-gpu/src/renderer/{mod,init,frame,draw}.rs`: removed
  `event_handlers: HashMap<String, …>` and `vnode_stack: Vec<(Rect, &str)>`
  fields, initializers, and per-frame clears. `RenderStateSnapshot.vnode_depth`
  is set to `0` (kept for snapshot-struct compat only).
- `cvkg-render-gpu/src/api/mod.rs`: removed `clear_event_handlers` and
  `get_handlers` inherent methods on `GpuRenderer`.
- `cvkg-render-native/src/main_loop.rs`: removed all 25 redundant
  `fire_renderer_handlers(...)` call sites (each had a nearby
  `vdom.dispatch_event(...)` already), deleted the function itself, and
  removed the unused `gpu_arc` capture in the AccessKit handler.

**Why this first:** the GPU flat map was the original bug (every registered
handler fired for every event; each self-hit-tested coordinates; first-handler-wins
race conditions). Removing it exposes `cvkg-vdom`'s NodeId-keyed map as the
single source of truth.

### Phase 1 (local-rect documentation + accessor)
- `cvkg-vdom/src/vnode.rs`: `VNode.layout` documented as local
  (offsets from parent content origin, NOT absolute screen);
  `LayoutRect` struct doc-commented accordingly.
- `cvkg-vdom/src/lib.rs`: added `pub fn world_rect(id: NodeId)` on
  `VDom`. Walks the parent chain summing local offsets up to root.
  `WorldSpacePanel` ancestors short-circuit with `tracing::warn!` and
  return `None` (the 3D-projected resolution is Phase 6).

### Phase 2 (readers use the cumulative offset)
- `cvkg-vdom/src/lib.rs`: `hit_test_recursive` now takes an
  accumulated `(offset_x, offset_y)` and threads it through children.
  WorldSpacePanel ancestors return `None`. SDF is tested against
  `(local_x, local_y) = (x, y) - offset`, matching local-rect semantics.
- `cvkg-vdom/src/lib.rs`: `validate_node_sync` now compares
  `vdom.layout.x/y/w/h` against `scene.local_rect.x/y/w/h` (both sides
  are local). Previously compared against `scene.world_rect`.

### Regression test added with Phase B.2
- `cvkg-render-native/src/tests.rs::pointer_click_via_vdom_dispatch_fires_registrations`
  pins the contract: a registered `pointerclick` handler fires through
  `VDom::dispatch_event` once `VDom::event_handlers` is populated.
  Future re-introductions of the flat fan-out will be caught.

### Phase 3b (renderer translation stack)
Per-`push_vnode` translation tracking so drawing primitives can work in
local coordinates:

- **`cvkg-core/src/renderer_trait.rs`**: `push_translation(Vec2)`,
  `pop_translation()`, and `current_translation() -> Vec2` on the
  `Renderer` trait with default no-op impls.
- **`cvkg-core/src/frame_renderer.rs`**: the current translation is stored
  in a genuine `thread_local! { Cell<u64> }` (`RENDERER_TRANSLATION`),
  exposed through `current_renderer_translation()` /
  `set_renderer_translation()`. It is thread-local (not a process-global
  atomic) because each native window renders on its own thread and must not
  observe another window's offset.
- **`cvkg-vdom/src/lib.rs`**: `VNodeRenderer` maintains a
  `Vec<[f32; 2]>` translation stack. `push_vnode` stores the local
  rect's x/y; `pop_translation` restores the previous offset.
- **`cvkg-render-native/src/renderer.rs`**: `NativeRenderer` maintains
  a `Vec<glam::Vec2>` translation stack mirroring the VDOM's, and mirrors
  it into the thread-local so primitives can query it without a trait call.
- **`cvkg-render-gpu/src/api/draw.rs`**: oriented-quad fill, line, rect,
  and rounded rect overlay `cvkg_core::current_renderer_translation()`.
  All 7 `current_transform()` call sites updated.

### Phase 3c (consumer migration)
Migrated remaining `compute_layout` (absolute) call sites to local-mode APIs:

- `cvkg-components/src/grid.rs`: `Grid::render` / `Grid::intrinsic_size`
  call `compute_layout_rects_local`.
- `cvkg-layout/src/taffy_engine.rs`: added
  `HStack::compute_layout_incremental_local`.
- `cvkg-layout/src/progressive.rs`: `ProgressiveLayoutContext` calls
  `compute_layout_incremental_local`.
- `cvkg-layout/src/lib.rs`: Grid test uses `compute_layout_rects_local`.
- `cvkg-test/tests/remaining_journeys.rs`: HStack test uses
  `compute_layout_local`.
- `cvkg-layout/benches/layout_benches.rs`: all 4 HStack benchmarks updated.

### Phase 5 (physics + AnimatedBox local-rect semantics)
Committed in `5c217be`:
- `cvkg-vdom/src/physics.rs`: regression tests
  (`spring_animates_local_rect_and_settles`, `spring_resting_is_noop`).
  `Spring::tick` only mutates its own `current` signal — no descendant
  `layout` propagation.
- `cvkg-vdom/src/animated.rs`: "Coordinate convention (nodal-coordinate
  migration, Phase 5)" doc comment on `AnimatedBox::bounds_signal`.
  `AnimatedBox` stores/forwards a local `bounds_signal`; composition happens
  at read time through `VDom::world_rect`.

### Phase 6 (WorldSpacePanel 3D composition)
Committed in `5c217be`:
- `cvkg-vdom/src/vnode.rs`: `ResolvedPosition` enum
  (`ScreenSpace(LayoutRect)` | `WorldSpace(WorldSpaceResolvedPos)`) and
  `WorldSpaceResolvedPos` struct.
- `cvkg-vdom/src/lib.rs`: `world_space_position(id)` walks from the node up
  to the first `WorldSpacePanel` ancestor, accumulating local offsets.
- `cvkg-vdom/src/lib.rs`: `resolved_position(id)` is the single dispatcher —
  tries `world_space_position`, falls back to `world_rect`.
- 6 new tests in `cvkg-vdom/tests/world_space_panel_tests.rs` (11 total).

### Phase 7 (AccessKit)
- Both `set_bounds` sites in `cvkg-vdom/src/accesskit_bridge.rs` route through
  `resolved_position`. The `ResolvedPosition::None` arm emits
  `accesskit::Rect::ZERO` (valid nodes always resolve; a local-rect fallback
  would place an unresolvable node at the wrong screen position).

### Phases 9–10 (tests + verification)
Regression coverage landed alongside each phase rather than as a single
trailing pass:
- `cvkg-vdom/tests/vdom_integration_tests.rs`: `test_diff_churn_local_rects_no_descendant_updates`,
  `test_world_rect_composes_local_offsets`, `berserker_click_box_regression`,
  and the `phase6_*` click-box stability / pointer-capture tests.
- `cvkg-vdom/tests/world_space_panel_tests.rs`: full WorldSpacePanel matrix.
- `cvkg-scene/tests/journey_tests.rs`: pointer coords routed through
  `vdom.world_rect(button_id)`.

## Stale-consumer audit (2026-07-11)

Grep of the whole workspace for direct `VNode.layout.{x,y}` reads outside
`cvkg-vdom` (the plan's Phase 10 final grep):

**Fixed:**
- `cvkg-scene/tests/journey_tests.rs` — `journey_button_click_flow` computed
  the click coordinate from `button_node.layout.{x,y} + dims/2`. Since
  `layout` is now parent-relative, this placed the click at the local offset,
  not the on-screen center. Routed through `vdom.world_rect(button_id)`.

**Confirmed benign:**
- `cvkg/src/headless.rs:177` — reads the **root** node's `layout` only
  (`x/y == 0`; world == local for the root).
- `cvkg-components/src/visual/effects.rs:290` — calls
  `self.content.layout()` (`&dyn LayoutView`), not `VNode.layout`.
- `cvkg-scene/src/lib.rs` — `SceneNode.local_rect` / `SceneNode.world_rect`
  are the scene graph's own rects; they do not read `VNode.layout`.

## Remaining work

Phase 3's *producer* side is intentionally partial: most `cvkg-components`
primitives still call the absolute `compute_layout` API, and the legacy
absolute path is retained for backward compatibility. This does **not**
affect the nodal-coordinate contract — composition through
`world_rect`/`resolved_position` is the single source of truth — but it means
not every component yet *produces* local rects end-to-end. The blast radius:

```bash
rg -n 'fn render\(&self, renderer: &mut dyn' cvkg-components/src/ | head
rg -n 'compute_layout' cvkg-layout/src/
```

To finish: migrate each `cvkg-components` primitive to local-rect semantics
(one at a time, with a parent-cumulative-offset regression test), then remove
the absolute `compute_layout` API. This is multi-day work and does not block
the architectural goals already landed.

## Search hints for the next session

- `// TODO(nodal-coord-migration): Phase 3` — marker comments flag remaining
  absolute-API call sites.
- `git log --grep "nodal-coord"` — chronological order of landed phases.
- `vdom.world_rect(id)` — absolute 2D bounds.
- `vdom.world_space_position(id)` — position inside a `WorldSpacePanel` subtree.
- `vdom.resolved_position(id)` — single dispatcher: WorldSpace or ScreenSpace.
