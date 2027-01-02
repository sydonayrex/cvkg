# Changelog

## v0.6.15 - 2027-01-02

- **Mixed-size text baseline alignment (`c14d939c`):** Aligned `editor/gutter.rs` (fold arrows, markers, and line numbers) vertically with `TextEditor` code lines using `font_scale`, and fixed remaining mixed-size `draw_text_raw` baseline mismatches in `tyr_security.rs`, `agent_chat.rs`, `a11y_inspector.rs`, `ide_extras/reasoning_accordion.rs`, `ide_extras/artifact_pane.rs`, and `ide_extras/split_button.rs`. Verified `0` remaining nearby mismatches across `cvkg-components/src/` and confirmed density-scaled hit-testing stays aligned in `autocomplete`, `command_palette`, and `scheduler`.

## v0.6.14 - 2027-01-01

- **Software renderer visual parity (`911389db`, `b41e62f3`):** Implemented `SoftwareRenderer` overrides for previously silent no-op `Renderer` trait defaults: `bifrost` (translucent frosted-glass fallback + cyan rim stroke), `draw_radial_gradient`, `draw_drop_shadow`, `stroke_polygon`, and `fill_polygon` (even-odd scanline fill with non-finite guards).
- **Headless `berserker_fire_demo`:** Extracted `render_scene(renderer: &mut dyn Renderer, ...)`, switched `draw_triangle_fuse` to `&mut dyn Renderer`, fixed telemetry header text baseline (`y: 42.0` → `16.0`), updated stale `"CVKG v0.2.8 GPU"` label, and added `--headless` `SoftwareSession` PNG output.

## v0.6.13 - 2027-01-01

- **Real software text measurement:** `SoftwareRenderer::measure_text()` now shapes via `cvkg_runic_text` when `feature = "text"` is enabled (matching `GpuRenderer::measure_text_impl`), falling back to `chars * size * 0.6` only when text shaping is disabled or unavailable.
- **Global density, typography scale & adaptive layouts (`3dfaa873`, `5f6772c7`):** Added `TextEditor::font_size` + `.font_size(...)` (replacing 19 hardcoded `13.0` sites); re-exported `Density`/`use_density`/`use_density_multiplier` and added `density_scale`/`font_scale` helpers in `cvkg-components::theme`; wired `density_scale` into `Button`, menu/dropdown/row heights (`composites`, `autocomplete`, `asset_browser`, `command_palette`, `collaboration`), 31 `pad`/`padding`/`gap`/`spacing`/`sidebar_w` constants, and `alert.rs` `corner_radius`; wrapped 137 hardcoded `draw_text_raw` font sizes in `font_scale(...)` across `multi_agent_orchestrator/visual.rs`, `agentic_docs/office.rs`, `agent_chat.rs`, and `advanced.rs`; added `Breakpoint::default_density()` and `From<cvkg_core::responsive::Breakpoint>` for `cvkg_components::responsive::Breakpoint`; added viewport-driven `set_density_from_viewport` in native/software frame loops and global `set_font_scale`/`use_font_scale`; made `asset_browser`, `command_palette`, and `scheduler` container-aware.
- **Manifest & test hygiene:** Moved unused `cvkg-runic-text` and `serde` to `[dev-dependencies]` in `cvkg-certification/Cargo.toml` and `tempfile` to `[dev-dependencies]` in `cvkg-cli/Cargo.toml`. Confirmed `cvkg-render-gpu --lib` passes 216/216 with `--test-threads=1` (parallel SIGSEGV is a multi-threaded Vulkan driver race).

## v0.6.12 - 2026-12-31

- **Codebase audit P0/P1/P2 fixes (`16d1437b`..`5cbc2671`):**
  - **Concurrency & deadlocks:** Switched `fallback_runtime()` to multi-thread so `Suspense::new_async` resolves; made `update_system_state` lock-free; snapshotted and `catch_unwind`-wrapped subscriber callbacks in `State`/`frame_renderer`, `AssetServer` (with drop-stop watcher thread), `theme_switch`, and `notify_conflict`; serialized `State::set` `tvar`/`swap` updates; made `FRAME_DIRTY_FLAGS` process-global with RAII `CurrentEffectGuard` and `AgentGuard`; switched `TokenStream` generation to `AtomicU64`; fixed `ComputedSignal` TOCTOU stale overwrites and `NativeAssetManager` `rcu` retry duplicate spawns; guarded `RodioAudioEngine::drop` off-thread drops; moved `InputSystem` backend polling outside write locks.
  - **GPU & 3D rendering:** Rebuilt blur/bloom env bind groups in `resize()`; assigned disjoint per-mip `kawase_uniform_buffers` slots across glass/bloom/backdrop_region; added per-cascade CSM bind groups so `vs_shadow` reads each cascade VP; transposed row-uploaded 3D model matrices in WGSL (synced WASM shaders); routed `draw_mesh_3d` through `submit_mesh_3d` (`Vertex3D` stride); aligned 3D depth test to `Clear(1.0)`/`LessEqual`; invalidated cached Kvasir graph for pending 3D meshes; added `submit_mesh_3d_matrix` capacity guard; wired `on_uncaptured_error` to atomic `has_fatal_error` and removed dead `MAP_READ` particle copy; fixed `mesh_pbr.wgsl` radiance and removed duplicate `material_opaque.wgsl` branches.
  - **Media pipeline:** Serialized SVG `Path` `d`/`transform`, `Image`, and `Text` nodes, validated XML NCNames, safely CDATA-wrapped `<style>`, validated `inject_children`, handled non-finite SVG floats, and emitted local `Group` transforms; hardened `encode_gif` dims/RGBA length/delay; capped binary STL pre-allocation, validated ASCII STL finiteness/triangle cap, fixed short-read detection, and bounds-checked `compute_normals`; checked `usize::checked_mul` and path-jailed external URIs in `cvkg-gltf`, assigned `Rgba8Unorm` to linear textures, guarded player NaN/bounds, and preserved ortho camera params; tracked `temp_in_use` in `cvkg-svg-filters`, fixed `color_matrix`/`offset`/`apply_drop_shadow`/3x3 `convolve` shaders, and used `checked_mul`; fixed OpenType `fvar` 16.16 parsing, `generate_sdf` bounds, emoji overflow, UTF-8 `break_text_simple`, icon XML escaping, and NaN guards in `cvkg-materials`.
  - **Server, CLI & security:** Held `wasm_server` session mutex across `tick()` and refilled fuel per tick; handled `broadcast::RecvError::Lagged` in HMR/hot-reload sockets; hardened `sanitize_html` and rejected `Origin: null` by default; used constant-time auth token comparison; bounded Prometheus `"path"` labels and moved file watcher to `spawn_blocking` without following symlinks; validated `Scaffolder` crate names; fixed `PatchEngine` IDs with FNV-1a; fixed `init_dashboard_state()` via `get_or_init`, removed dead 60fps loop, and cleaned unused manifest deps.
  - **Core, UI, charts, physics & scene:** Fixed `LayoutCache` generation and `None`/`0` keys, `evaluate_sh_l2` bounds/finite guards, `merge_manifests!`, `#[cvkg_gallery_component]`, AccessKit root ID, and keyed `VDomPatch::Move`; fixed `motion_distance_at` OOB, `virtual_list`/`virtual_window`, `SpringSolverQuat`/`rotate_hue` `Inf` loops, `UndoManager` `f64` timestamps, `FixedStepClock`/RK4/SPH/XPBD/HUD `dt` guards, `AspectRatio`/`taffy_engine`/`compute_tangents`/`convex_hull`, XML `escape_attr`, and `Color::relative_luminance`; guarded ragged heatmaps, `Histogram::bins(0)`, HUD `max <= 0`, funnel/radar/bar/line/scatter/pie/candlestick/treemap/`TacticalGauge`/`chart_spec` numerics, and `Patch::Move` cycles/`add_node` missing parents; added `CertificationSuite::unresolved_count()` and telemetry ring buffer/`clear()`/`record_frame` guards.
  - **Scripts, docs & examples/demos:** Updated `publish_workspace.py` (`tomllib` discovery, `--no-verify`/`--allow-dirty` gating, private table stripping, `CARGO_REGISTRY_TOKEN` env var), `check_no_new_unwraps.py` (`#[cfg(test)]` skip), `bump_workspace_version.py`, `api_contract.json`, `generate_api_spec.py`, `generate_gallery_docs.py`, `gen_component_index.py`, and `cvkg-skills`/`cvkg-reflect` docs; fixed example dir/re-entry/unwrap/`static mut`/resize guards; cached `GpuRenderer` in untracked `demos/adele-web`, clamped `demos/niflheim-web` dims, and removed hardcoded path in `demos/ui-replicas`.

- **GPU logging cleanup:** Collapsed startup GPU adapter/backend/driver/vendor/tier
  reporting into a single `INFO` line for both windowed and headless init paths,
  and demoted per-frame/per-draw diagnostics (`Frame presented`,
  `AURORA: binding background_pipeline`, surface/present-mode messages, `DRAW_SVG`)
  to `DEBUG`/`TRACE` so logs no longer fill with repetitive output.
- **Text rasterization fidelity fixes:** Fixed reduced text fidelity at high DPI and after fullscreen/monitor changes. Root causes: (1) `fill_rect_with_full_params_and_slice` pixel-snapped `x/y` and `width/height` separately, then snapped the edges again, shifting glyph quads up to one physical pixel against their atlas cells — snapping now happens once, on the edges, with `logical`/`size` derived from the snapped edges; (2) `resize()` early-returned when pixel dimensions matched, leaving `ctx.scale_factor` stale on DPI-only changes — scale-only changes now reconfigure the surface and clear the shaped cache; (3) `draw_shaped_text_aligned` centered physical-pixel glyph advances against a logical-width rect, drifting centered/right-aligned text by `(sf − 1) × text_w` — shaped metrics are now converted to logical units and vertical placement uses the real layout-box height; (4) `draw_text_impl` shaped with no max width, so long labels overflowed and clipped at rect edges — labels now shape with `Some(rect.width)` + `WordWrap`. The shaped-text cache key now includes the scale factor, and `measure_text_impl` returns logical (not physical) measurements.
- **Present-mode selection honors surface capabilities:** `select_present_mode()` previously forced `Immediate` unconditionally, which makes `Surface::configure` fail on surfaces that do not advertise it. It now picks `Immediate` > `Mailbox` > `Fifo` from the advertised modes, with `Fifo` as the guaranteed fallback.
- **Build fixes:** Synced all workspace and internal dependency versions to 0.6.12 (previously stuck at 0.6.10/0.6.11 skew, which broke `cargo build`); replaced the removed `LruCache::retain` (lru 0.18) with collect-then-pop eviction in `SvgSubsystem::mark_source_dirty`; fixed a stray profiling variable and a format-string/borrow error introduced by the input-lag profiling instrumentation in `main_loop.rs`.
- **Third-party dependency refresh:** Ran a semver-compatible `cargo update` (lockfile only; `Cargo.lock` is gitignored). `cargo audit` went from 77 → 41 vulnerabilities — all remaining advisories are wasmtime 46.0.3 (see v0.6.13 plan). No `Cargo.toml` dependency requirements were changed.
- **wasmtime 46 → 52.0.1 port:** Updated `wasmtime` and `wasmtime-wasi` in `cvkg-webkit-server` from 46 to 52.0.1, eliminating all 41 remaining `cargo audit` vulnerabilities (every one was wasmtime 46.0.3). The only API drift was in `WasiCtxBuilder::preopened_dir`: `DirPerms`/`FilePerms` were merged into a single `FsPerms` parameter, so the hardened read-only preopen now uses `FsPerms::ReadOnly`. `WasiP1Ctx`, `add_to_linker_sync`, `WasiCtxBuilder::build_p1`, fuel metering, and `Store`/`Instance` APIs are unchanged. `cargo audit` now reports **0 vulnerabilities** (9 unmaintained-crate warnings only: chrono, rustybuzz, ttf-parser, paste, pin-utils, serial, zbus_names, and similar — no newer releases exist). Workspace check is clean; `cvkg-webkit-server` security tests pass (5/5). The `niflheim_wasi_verification` test still fails, as before this port: it tries to build a `niflheim-wasi-demo` package that does not exist anywhere in the workspace.
- **Input-lag fix (clicks taking 1–3s to register):** Root cause was not the accessibility tree — `update_if_active` is lazy on Unix and only runs its closure while the adapter is `Pending`. The real bug: `View::changed()` defaults to `false` and no view in the codebase overrides it, so after a click mutated state the native loop never rebuilt the VDOM. Hit-testing kept using the pre-click tree, so new/changed nodes did not exist until an unrelated rebuild (resize, or the 8.33ms `about_to_wait` poll happening to fire while `needs_update`/`has_active_springs` was true). Fix: a global reactive-generation counter (`cvkg_core::reactive_generation()`) bumped by every mutation path (`State::set`/`set_direct`/`set_with_metadata`, `Binding::set`, `Signal::set_with_flags`). Each `WindowData` snapshots the generation at its last `VDom::build`; the redraw loop rebuilds when the generation has moved, and `about_to_wait` requests a redraw on generation movement too. The initial-tree `build_accesskit_tree` request is gated on the same generation check, so repeated requests against an unchanged tree are no-ops. Also removed a stray per-call `eprintln!` from `VDom::hit_test`. Regression test: `signal_set_bumps_global_reactive_generation`.

## v0.6.11 - 2026-12-31

- **Rasterization FPS fix:** Fixed desktop app rasterization running at only 3-6 FPS instead of >30 FPS. Root cause: `wgpu::PresentMode::Fifo` enforces V-Sync, which caps frame rates and forces halving (60→30→15→7.5 FPS) when frames miss the vblank window. Fixed by modifying `select_present_mode()` to force `Immediate` present mode with priority: `Immediate` > `Mailbox` > `Fifo` (fallback only). This removes the V-Sync ceiling, allowing the GPU to run at its natural frame rate. Tearing is acceptable for desktop UI responsiveness; users can enable vsync through their window compositor or GPU driver settings if needed.
- **Hitbox/click drift fix:** Fixed interaction point misalignment during window resize and fullscreen toggle. Root cause: coordinate space mismatch when VDOM is rebuilt after resize - parent chain `layout.x`/`layout.y` offsets retain stale values from before resize, causing `world_rect()` and `hit_test()` compositions to produce wrong positions. Fixed by ensuring root layout is always `(0,0)` with full window dimensions during VDOM build, and recomputing parent offsets from scratch.
- **Version bump:** Bumped all workspace and internal dependency versions from `0.6.10` to `0.6.11`.

- **GPU SVG rendering fixes:** Fixed `SvgTransform::default()` so `scale` defaults to
  `1.0` instead of `0.0`, preventing SVG paths with `id` attributes from collapsing
  to zero size. Fixed `draw_svg_with_order` `index_range` capture so indexed SVG
  paths emit their triangles. Improved world-space clip translation/intersection,
  physical scissor clamping to the render target, SVG culling under transforms,
  and `DrawMaterial::TopUI` routing so text/SVGs retain correct materials and
  z-order.
- **GPU regression tests:** Added `parity_regressions.rs` and `remaining_tests.rs`
  covering clip/transform cases, offscreen/negative scissor clamping, material and
  shadow-state leaks, SVG culling/ordering, atlas reclaim survival, reduced-tier
  atlas size, GPU/software semantic parity, validation-scope checks, and
  WGSL/shader robustness snippets.
- **Animated SVG demo:** Added `cvkg/examples/svg_animation_demo.rs`, which renders
  an SVG whose light follows its outer boundary via `animateMotion` through
  `SoftwareSession` and saves frame PNGs.

- **Procedural motion directing:** Added `cvkg-anim::cut` (`Shot`, `ShotFrame`,
  `ScreeningHarness`, `SoundtrackCue/Soundtrack`, `RecordingAudioSink`,
  `demo_procedural_short`, muted/audio-only screening checks) with an integer
  global cut clock and beat-local animation evaluation.
- **Motion gate hardening:** `MotionIntent` is now caller-declared
  (`ActiveAnimation::with_intent`, `MotionGate`/`motion_gate`), not inferred
  from `Animation` variants. Component motion paths route through the shared
  gate (`tick_gated_spring`/`use_gated_spring`), and
  `scripts/check_motion_gate.py` + CI prevent direct `is_reduced_motion()` bypasses.
- **Runnable demo evidence:** Added `cvkg-anim/examples/procedural_short_demo.rs`
  and a CI step that runs it; docs updated (`docs/ANIMATION_VOCABULARY.md`,
  `docs/procedural-motion-design.md`).
- **Signal/effect correctness:** `ClosureEffect::run()` restores `CURRENT_EFFECT` on panic,
  `end_tracking()` registers deduped read dependencies in `DependencyGraph`, and
  `set_with_flags()` compacts stale subscriber entries before dispatch. `State::notify`
  now uses conservative full fan-out when subscriber callbacks are anonymous (ID-based
  narrow fan-out could miss or mis-target), and dead `invoke_subscribers_by_id` was removed.
- **Dependency graph deduplication:** `cvkg_core::virtual_list::DependencyGraph` is now a
  re-export of the canonical `cvkg_core::dependency::DependencyGraph`, removing the duplicate
  implementation and drift risk.
- **Error boundaries and diagnostics:** `ErrorBoundary` uses `ComponentErrorState` as canonical
  state, records panic location (`render`/`intrinsic_size`), and restores renderer state on
  render panic. VDOM handler panics now log event/node/component/message while remaining caught.
- **Unsafe/invariant hardening:** removed `unsafe` from `XpbdSolver::get_three_mut` using
  validated disjoint `split_at_mut` borrows (with a regression test); native audio playback
  now refuses off-thread calls to preserve its `Send`/`Sync` confinement invariant.
- **Lints and manifests:** resolved blocking clippy lints across core/vdom/physics/scene/gpu
  and cleaned unused/misplaced dependencies in `cvkg-components` and `cvkg-test`.
- **Release maintenance:** bumped all workspace and internal dependency versions to `0.6.10`;
  `rust-version` remains `1.101`.

## v0.6.9 - 2026-12-30

- **VDOM hit-test coordinate fix:** `VNodeRenderer` now normalizes incoming
  absolute/world rects into local `VNode.layout` offsets (with a local-rect
  fallback), matching `world_rect()`/hit-test composition and preventing nested
  click/hit boxes from drifting by accumulated ancestor offsets.
- **Overlay hit policy:** modal/dialog/sheet/drawer backdrops remain blocking;
  non-modal dismiss backdrops (popover/dropdown/context menu/date picker) keep
  empty-area dismiss fallback without click-through to the menu-bar chrome.
- **Event-state cleanup:** pointer dispatch falls back to hit-test when a
  captured node is stale/missing, and node removal clears hovered/focus-trap
  state for removed subtrees.
- **SVG/animation parity:** shared SMIL evaluator (`cvkg-core::svg_animation`)
  with keyTimes/spline/discrete pacing, `<mpath>` resolution, `animateMotion`
  path flattening (lines, Béziers, arcs), `keyPoints`/`origin`/`rotate=auto`
  and arc-length distance sampling. Both software and GPU renderers apply
  deterministic per-id XML snapshot updates; GPU caches quantized animated
  frames and invalidates them via `mark_source_dirty`. Added `SvgFit`
  (`Meet`/`Slice`/`Stretch`) viewBox placement, gradient-stop/path-morph/stroke
  paint mutations, and `<title>`/`<desc>` accessibility propagation (live-region
  announcement plus VDOM `img` role/label in `VNodeRenderer` and
  `SoftwareSession`).
- **3D/scene wiring:** color-space discipline (`ColorSpace::Srgb`/`Linear`
  texture format selection), `FixedStepClock` deterministic advancement on
  software/GPU/native/Session surfaces, `ScrollConductor::camera_3d` wired to
  `Renderer::set_camera_3d`, and a DPR policy hook
  (`render_scale_factor`/`set_render_scale_factor`).
- **Release maintenance:** bumped all workspace and internal dependency versions
  to `0.6.9`; `rust-version` remains `1.101`.

## v0.6.8 - 2026-12-28

- **Filtered image downscaling:** software `draw_image`/`draw_texture` now use
  exact per-axis area-weighted downsampling (box filter) with bilinear
  upscaling and alpha-weighted color accumulation, fixing nearest-neighbor
  aliasing at integer downscale ratios. `GpuRenderer::load_image` generates a
  full triangle-filtered mipmap chain for trilinear minification.
- **SVG parity and quality:** software `draw_svg` now renders linear/radial
  gradient fills and dashed strokes, and caches parsed `usvg::Tree` by name
  instead of re-parsing every draw. GPU SVG tessellates `dasharray`/
  `dashoffset` by splitting Lyon paths into dash segments.
- **Mega-Heim atlas:** `SkylinePacker::PADDING = 2` reserves a gutter around
  packed entries to prevent linear-sampling bleed; images larger than 512px
  route to the mipmapped per-image texture array while small icons stay
  packed for batching.
- **Failure handling:** GPU image decode failure now registers a transparent
  1x1 placeholder instead of an opaque white block; `DefaultAssetManager` no
  longer caches load errors, allowing retries.
- **Release maintenance:** bumped all workspace and internal dependency versions
  to `0.6.8`; `rust-version` remains `1.101`.

## v0.6.7 - 2026-12-28

- **Software media rendering:** `SoftwareRenderer` now implements
  `Renderer::load_image`/`draw_image` with bilinear sampling and Porter-Duff
  alpha compositing (replacing the previous no-op that forced cell-by-cell
  rect mosaics for PNGs), `Renderer::load_svg`/`draw_svg` with named asset
  resolution and dirty-region tracking, and `Renderer::draw_texture` backed by
  `register_texture`/`register_rgba` plus `upload_data_texture`/`draw_heatmap`
  with bilinearly sampled R32F data and a GPU-matching heatmap palette.
- **SoftwareSession media persistence:** `load_image`, `load_svg`,
  `register_texture`, and `upload_data_texture` register assets reloaded into
  the fresh `SoftwareRenderer` on every `render()` rebuild.
- **Release maintenance:** bumped package versions to `0.6.7` while keeping
  internal path dependency pins at `0.6.6` (semver-compatible); `rust-version`
  remains `1.101`.

## v0.6.6 - 2026-12-28

- **Utility-first / atomic composition layer (`cvkg-layout`):** added
  `Utility`, single-purpose `Atom` declarations, `AtomRegistry` interning into
  deduplicated `AtomId`/`CompiledStyle`, `ResolvedStyle`, `TokenPalette`
  (`var(--token)` analogue), and direct bridges (`Utility::to_constrained`,
  `Utility::to_grid`, `Constrained<V>`, `Grid` helpers, `Breakpoints`/
  `responsive`). Per-child `LayoutView` constraints (`flex_shrink/basis`,
  `align_self`, `min/max width/height`, `line_clamp`) are wired into Taffy.
- **Taffy 0.17 upgrade:** bumped from pinned `=0.11` to `0.17` and adapted the
  layout engine to the new alignment, size, and `compute_layout_with_measure`
  APIs; layout tests and workspace checks pass.
- **Native surface styling (`cvkg-components`):** added `Surface`/
  `SurfaceStyle` with native linear/radial gradients, rounded gradient corner
  clipping, translucent fills, backdrop blur (`fill_glass_rect`), drop shadows,
  borders/inset hairlines, and hex crest clip; `Surface::from_utility` and
  `SurfaceStyle::from_resolved` bridges.
- **Mockup composites (`cvkg-components`):** `AppTopbar` (configurable height),
  `StatusChip`, `MetricTile`, `FormRow`, `SettingsCard`, `DangerCard` (inline
  hunk preview), `EmptyStatePanel`, `PillTabs`, `ToggleRow`, `ThemeSwatchGrid`,
  `SetupNav`, `KeystoneDock` (fixed hit targets), `SetupShell`, and
  `CompletionPopup` (inline ghost text + `Tab/↑↓/Esc` contract).
- **Semantic tokens & declarative GenUI (`cvkg-genui`):** `SemanticTokens::ruck_defaults()`
  (gold/status/line/on-gold colors + typography roles), CSS-var-style token
  resolution for GenUI element props, and `cvkg_composite_library()` /
  `cvkg_composite_schema()` / `cvkg_composite_params()` registering 14
  declarative composites.
- **Input and accessibility:** `Input::accessible_label` separate from
  placeholder; cursor/selection state changes (Ctrl+A/arrows/Home/End) now
  persist; `Text::line_clamp(N)` with wrapped ellipsis and `Text::from_utility`;
  fixed `keyboard_nav` `require_focus` focus-id type mismatch.
- **Focus and scroll durability:** key-aware `FocusSignature` restore across
  VDOM rebuilds (`SoftwareSession::render()` preserves focus), programmatic
  `set_scroll_offset`, `scroll_to_bottom`, `scroll_rect_into_view`,
  `get_scroll_offset`, and `Rect::translated` / `Renderer::world_rect` /
  `Renderer::hit_test_rect` helpers for world-space hit targets.
- **Release maintenance:** bumped all workspace and internal dependency versions
  to `0.6.6`; `rust-version` remains `1.101`.

## v0.6.5 - 2026-12-27

- **Input shortcut fix (software/headless sessions):** `Input` now reads
  `KeyDown` modifiers from the event (with global-state fallback), checks
  Ctrl/Cmd+A, undo/redo before printable-char insertion, and does not insert
  characters when Ctrl/Meta/Alt is held. Fixes Ctrl+A inserting `a` in text
  fields when modifiers were provided via `SoftwareSession` events.
- **SoftwareSession safety guard:** `SoftwareSession::key()` blocks dangerous
  system shortcuts (`Ctrl+Alt+Delete`/`Backspace`, `Ctrl+Alt+F1..F12`) and
  returns `EventResponse::Ignored` instead of dispatching them. The session
  remains an in-process VDOM/UI harness with a fixed command set (no shell/OS
  command execution).
- **Release maintenance:** bumped all workspace and internal dependency versions to
  `0.6.5`; `rust-version` remains `1.101`.

## v0.6.4 - 2026-12-27

- **VDOM audit (hygiene/accuracy):** `resolved_position()` avoids redundant
  world-space lookup; `VDomPatch::ClearHandlers` round-trips through serde; patch
  `Remove` recursively clears detached subtree nodes/handlers and stale
  focus/capture; `Replace` clears stale handlers for the replaced node id;
  AccessKit role mapping is centralized to prevent drift, and accessibility-tree
  inspection skips nodes explicitly hidden from screen readers.
- **Webkit server audit (hygiene/accuracy):** fixed `http_request_duration_seconds`
  metric label mismatch (method/path), made pkg JS entrypoint selection
  deterministic and filename-validated before HTML embedding, and made `/build`
  return a clear not-configured error instead of reporting success for a no-op.
- **Release maintenance:** bumped all workspace and internal dependency versions to
  `0.6.4`; `rust-version` remains `1.101`.

## v0.6.3 - 2026-12-27

- **World-space hit boxes:** migrated clickable/hover regions across components to
  window-space coordinates, preserved multiple handlers per VNode/event, added per-node
  coordinate gating for segmented/dropdown/pagination controls, and fixed overlay hit
  nodes for dropdowns, popovers, context menus, popconfirm, autocomplete, toast, and
  notification controls.
- **VDOM/renderer positioning:** added implicit-root handling for multi-root views,
  repaired stable-ID parent migration, added untranslated VNode bounds for components
  that draw in absolute coordinates, wired the new renderer hook through software, GPU,
  and native renderers, and made `VNodeRenderer::viewport_size()` reflect the active
  viewport.
- **Component fixes:** Button/Toggle/Checkbox/Select/Dropdown/Picker/ColorPicker/Tabs
  and DPad now own correct hit bounds at non-zero rects; HrungnirSegmented resolves the
  clicked segment only; Button exposes intrinsic sizing for Popover triggers; Select
  uses stable placeholder-derived IDs and its dropdown has its own hit node.
- **Headless software session:** added `cvkg::headless::SoftwareSession` with real VDOM
  hit-testing, pointer/keyboard dispatch, CPU rendering, PNG output, and interactive-node
  introspection; added `handle_json` / `run_json_lines` JSON command support and an
  external-agent CLI harness at `cvkg-gallery-session`.
- **Gallery and Berserker coverage:** added gallery hit-box regression tests across all
  live entries, sidebar rows, toolbar controls, and JSON commands; added Berserker
  software-session coverage for its menu bar, dropdown items, corner counters, dock,
  and D-pad, and fixed Berserker's custom button/dock local drawing plus DPad bounds.
- **Adele demo:** normalized array-valued attributes in the bundled `data.json` so all
  103 design systems load, added VDOM click boxes for header navigation, system cards,
  and detail actions, and added software-session coverage for those hit boxes.
- **Continued interaction audit:** fixed Slider world-coordinate click mapping,
  Combobox per-instance state and dropdown hit nodes, MentionInput suggestion
  alignment, NativeSelect open/select/close behavior, BifrostTabs close-handler
  dispatch and close-click selection, and AlertDialog/ConfirmationDialog pointer
  actions; added software-session interaction tests for these components and Popover
  open/backdrop dismissal.
- **GPU/WGSL correctness audit:** fixed CPU/WGSL uniform layout mismatches for
  color-blindness, SVG filter parameters, effect arguments and GI probe storage; fixed
  skinning output to match the 64-byte `Vertex3D` layout and copy static attributes;
  fixed the degenerate tone-mapping fullscreen triangle and the PBR opacity field; fixed
  color-blindness matrix column uploads and moved its application into the composite
  pass; fixed shadow `light_vp` scene-buffer offset writes; fixed deferred G-Buffer
  layouts, depth format/sample-count compatibility, missing shadow instance bindings,
  and 3D/scene render-graph ordering; fixed portal backdrop blur IDs, allocation, and
  full-screen copy; fixed SVG filter pipeline topology, gamma/LUT transfer math, and
  unsupported-mode handling; added standalone shader validation and headless GPU
  regression tests.
- **Animation/physics/compositor/input/3D correctness audit:** fixed compositor
  painter's-order flattening, empty-tree damage clearing, layer generation stamps,
  template isolated/shader-effect round-trips, and removal damage; fixed input chord
  and axis-range semantics, evdev enumeration paths/polling, and gamepad rumble
  clamping; fixed animation stagger averaging, spring retargeting, haptic gating,
  morph/particle/terrain/wind/ragdoll safety, and easing fallback; fixed 2D/3D world
  collision broad/narrow phase (collider offsets, 3D manifolds), sleep detection,
  snapshot restore, spatial query poses, shape-cast/raycast edge cases, heightmap/SPH/
  XPBD guards, and scene-graph flattening parent order; added regression tests.

- **Runic-text/scheduler/render-native/render-software/materials audit:** fixed
  multi-span text shaping so run glyph x positions carry cumulative offsets before
  wrapping/width decisions, fixed fallback glyph scaling to use fallback font
  units-per-em, fixed shaping glyph-index cache updates when replacing cached keys,
  hardened material ripple stepping against non-finite dt/coordinates/force, added
  serde derives for material spec/ripple types, clarified clamping/docs for material
  builders, and added regressions.

- **Procedural PBR materials (additive):** added `cvkg-materials::procedural`
  (`ProceduralMaterial`, `ProceduralPbrSpec`) with Gemini-guide preset data for
  18 procedural materials (5 liquids, 13 solids), including pattern/texture control
  parameters for shader consumers; existing `MaterialSpec` API unchanged.

- **Scene/glTF correctness audit:** scene graph remove patches now remove descendant
  subtrees (preventing orphaned nodes after parent removal) and spatial queries dedupe
  multi-cell hits; glTF import keeps node identity in glTF index space (parent/child/
  animation/skin targets) and animation player sizes transform arrays by max node index.

- **CLI animated progress bars:** added `cvkg-cli::progress` (`rifle_progress_bar`,
  `render_progress`, `animate_step`) with TTY in-place animation and non-TTY fallback;
  wired into `cvkg build` for asset/compile/build progress feedback.

- **CLI tank progress bar:** added 2-line matched-weight tank renderer/animator
  (`tank_progress_bar`, `animate_tank_step`) with thermal burn wake (`░▒▓█`), `ↂ`
  round projectile, left-kick recoil firing window (0.5%-5%), hit marker at 100%,
  non-TTY fallback, and compile-stage wiring in `cvkg build`.
- **Release maintenance:** bumped all workspace and internal dependency versions to
  `0.6.3`; `rust-version` remains `1.101`.

## v0.6.2 - 2026-12-26

- **GPU gamma/color parity:** the composite pass now preserves display-referred scene
  colors instead of applying ACES and double-encoding through sRGB targets. SDR colors
  match the software renderer, with an output-format pipeline override so hardware sRGB
  surfaces cancel the encode instead of washing out. All UI replica scenes now match
  software mean luminance within ~1 level (previously 3-5x too bright).
- **Inline SVG rendering on GPU:** `draw_svg`/`draw_svg_with_offset` now lazily parse and
  cache raw SVG markup when the model cache misses, matching the software renderer and
  restoring missing inline icons and SVG marks (e.g. the Claude star/quadfoil).
- **SDF/glass coverage fixes:** corrected the inverted `aa_sdf_coverage` sign so rounded
  rects, clips, and glass interiors render correctly, and guarded glass slice clipping
  so inactive slices do not discard glass fragments.
- **ScrollView layout:** implemented intrinsic sizing, layout, and `LayoutView` support so
  ScrollView content is laid out and visible instead of rendering blank.
- **WASI demo build:** gated windowing-dependent `cvkg-components` off for `wasm32-wasip1`
  and added a minimal WASI shell so `niflheim-wasi-demo` builds and loads in the WASM
  verification test.
- **Release and test maintenance:** regenerated the wasm shader variants, gallery docs and
  registry indexes, added the missing scene-consistency snapshot, refreshed the Niflheim
  GPU golden, and fixed the version-bump script so it no longer rewrites `rust-version`.

## v0.6.1 - 2026-12-26

- **GPU text rendering fixes:** route `GpuRenderer` shaping through the shared
  `cvkg-runic-text` engine, use `effective_default_family()` in measure/layout/draw,
  and collapse 4-byte Swash subpixel masks to single white coverage texels. Fixes
  wrong-glyph fallback, coloured fringing, and text rendering mismatches vs software.
- **GPU batching/instancing fix:** each draw call now owns one shared transform instance;
  batches split when `InstanceData` changes and batched quads are emitted once. Eliminates
  repeated/doubled text from conflicting vnode transforms and removes N-squared overdraw
  that amplified transparent/additive brightness.
- **Bloom restraint:** bloom extraction now uses a soft luminance threshold (`0.8`) instead
  of passing every non-black pixel, and composite strength is reduced (`0.6` -> `0.30`).
  Regenerated the wasm bloom shader; fixes excessive light bloom/haze in Berserker and
  downstream apps.
- **Berserker demo:** title-bar menu labels now use local coordinates inside their
  `push_vnode` item rects so they stay aligned with their menu boxes.
- **Docs and crates.io metadata:** improved crate descriptions, crate-level purpose docs,
  `cvkg-components` / `cvkg-skills` READMEs, quick examples for core/layout/themes, and
  regenerated `COMPONENTS.md`.
- **Hygiene:** made workspace clippy green, cleaned test/helper lints, hardened the WebKit
  auth-token and HTML sanitizer paths, added the `check_no_new_unwraps.py` CI ratchet, and
  increased `Map` sonar/grid contrast for `stub_remediation` legibility.

## v0.6.0 - 2026-12-26

- **Reusable IDE harness components:** added `cvkg_components::harness` with themeable
  `LiquidGlassHeader`, `HarnessTabStrip`, `HarnessActivityRail`, `HarnessTreePanel`,
  `HarnessCodeEditor`, `HarnessAgentPopover`, `HarnessStatusBar`, and `HarnessAiChatDock`,
  plus Apocalyptic chrome components (`HarnessMenuBar`, `HarnessAgentsPanel`,
  `HarnessCopilotPanel`, `HarnessProblemsPanel`). Palettes derive from theme tokens by
  default and support calibrated Cyberpunk and Apocalyptic styles.
- **IDE theme showcases composed from real components:** rewrote the Cyberpunk showcase
  (`cyberpunk_composed.rs`) and added the Apocalyptic showcase (`apocalyptic_composed.rs`)
  at 1344x756. The Apocalyptic desktop uses a textured clay backdrop, one large stitched
  leather workspace card, riveted metal cards backed by leather cards, a leather title bar
  with a metal file menu, AI Agent Copilot, data-structure graph, problems panel, and a
  terminal in the right column. The Cyberpunk showcase adds a floating AI Chat dock below
  the editor and moves the terminal into the right column.
- **Renderer support for showcase surfaces:** added `SdfPanel` ceramic panel rendering,
  volumetric caustic ribbon/core rasterization, selective bloom, and the GPU `ui_panel`
  shader plus matching renderer trait hooks and software-renderer parity.
- **Gamified theme suite:** introduced 3D PBR material-driven Chrome rendering for the
  six theme presets with regional contrast/legibility gates, plus the shared spring
  animation integration and `DiffView` / prompt-card component updates noted below.
- **CVKG liquid interface prototype (`cvkg_agent_liquid`):** built out the interface prototype with smoked-glass panels over a smooth dark vertical gradient, one ice-blue accent for rim glints and glass highlights, bright frosted-glass primary pills, and high-contrast content surfaces. Removed the multicolor backdrop blobs so no stray light bubbles show through the glass.
  - **Inbox and dock:** selected two-line session rows plus a bottom-left utility dock on one uniform glass surface, with each icon and label kept together: settings, git branch (`main`, `clean`), issues count (`3`), usage meter (`72%`), and dark/light theme toggle.
  - **Composer:** clearly bounded focused text input with draft text, visible caret, inline `Attach media` and `Send` controls, and a quiet row underneath for the model/service selector (`CVKG Forge 2 · via CVKG Cloud`), a context usage ring whose hover card shows `48k used` / `80k available` of `128k total`, and a compact policy dropdown showing `Autopilot`.
  - **Plan board:** removed the redundant four-step workflow chain and separate agents roster; kept a kanban board (`Todo` / `Doing` / `Review`) with owner initials, a next-action callout, and a selected-task inspector.
  - **Review surfaces:** embedded `DiffView` in the conversation above the approval card and `CodeBlockView` in the selected-task inspector; corrected row text vertical centering in both components.
- **Scene placement helper:** added `view_at` in `demos/ui-replicas/src/ui.rs` to render views at absolute rects without double-applying the vnode translation stack.
- **Workspace UI components:** `SessionList` gained `.selected(id)` / `.selected_id()`, two-line rows, measured label truncation, and clamped badge widths; `ApprovalCard`, `ToolCallCard`, and `ActivityCenter` now align text inside their controls and match intrinsic heights to rendered content.
- **Component showcase:** updated `cvkg_agent_components` with the shared placement helper, revised card heights, and a `CodeBlockView` example.
- **Tests:** expanded coverage for approval, tool-call, session, activity, diff, and markdown component behavior, including `SessionList` selection.
- **Docs:** updated `demos/ui-replicas/README.md` scene descriptions for the interface prototype and component showcase.
- **Skills:** expanded `cvkg-desktop-ui` with ground rules for legibility and contrast, icon and label placement on one surface, reduced busyness and duplicate panels, clean liquid glass over dark, CVKG `view_at` placement, shared component theme setup, and the UI replica review loop. Added `references/interface-recipes.md` with the concrete backdrop, glass, dock, composer, kanban, diff, and code recipes, and linked the updated skill from `cvkg-employment` and `cvkg-implementation-patterns`.

## v0.5.6 - 2026-12-25

- **Custom font API:** added a global font registry in `cvkg-runic-text` (`register_font_bytes`, `register_font_file`, `register_fonts`, `set_default_font_family`, `clear_default_font_family`, `set_load_system_fonts`, `with_shared_engine`) and re-exported it from the `cvkg` facade (`cvkg::runic_text` plus top-level registration helpers).
- **Shared text engine across renderers:** routed `GpuRenderer`, `SoftwareRenderer`, `VNodeRenderer`, `Renderer` trait defaults, `cvkg-components::Text` measurement, and `cvkg_runic_text::measure_text` through the shared engine so registered fonts apply to both layout sizing and rendering; removed hardcoded `"Inter"` / `"Jupiteroid"` defaults in favor of `effective_default_family()`.
- **RendererConfig font options:** added `custom_fonts` and `default_font_family` fields plus `.with_font_bytes()` / `.with_default_font_family()` builders; `GpuRenderer::set_config` registers fonts and clears shaped/glyph caches.
- **Docs & tests:** added `docs/book/src/custom-fonts.md` (linked from the book summary), clarified that `load_font_file` / `load_font_bytes` only validate bytes rather than register them, and added `cvkg-runic-text/tests/font_registry_tests.rs`.
- **Test fix:** relaxed the strict monotonicity assertion in `cvkg-test/tests/remaining_journeys.rs` to allow the small intentional overshoot of the documented `snappy` spring preset.

## v0.5.5 - 2026-12-25

- **Micro-animation integration:** added a shared spring driver (`use_spring` / `tick_spring`) with persistent per-component solvers, `request_redraw()`, and reduced-motion snapping; refactored `Button` onto it.
- **Declarative animation triggers:** implemented `OnHover`, `OnScroll`, `OnEnter`, and `OnExit` (previously structural placeholders) driven by persistent spring solvers and pointer/lifecycle state.
- **Style transitions and interpolation:** added `StyleTransition` / `TransitionSpeed` / `Style::blend()`, `AnimationValue` impls for `[f32; 4]`, `[f32; 2]`, and `AnimRect`, and `SpringValue` impls for `[f32; 4]` and `Rect`.
- **Self-driving motion:** `Motion<V>` now advances via `delta_time()` when `play()` is active; native `about_to_wait` keeps requesting frames while springs are in flight via `cvkg_core::has_active_springs()`.
- **Unified spring vocabulary:** aligned `cvkg-anim` and `cvkg-core::spring` presets with `docs/ANIMATION_VOCABULARY.md`, added `From` conversions between the two parameter types, and replaced the duplicate easing enum with a re-export of `cvkg_anim::Easing`.
- **Accessibility and headless time:** plumbed `is_reduced_motion()` / `NO_ANIMATIONS` into all spring solvers, `Animated<T>`, `Animated<V>`, `Motion<V>`, and `Style::blend()`; `VNodeRenderer` now reports real or forced `delta_time()` / `elapsed_time()` instead of `0.0`.
- **Tests:** added `cvkg-components/tests/animation_test.rs` with 11 deterministic micro-animation tests.
- **Examples:** added `demos/micro-animations/` with 320 static/animated SVG pairs (10 color schemes × 16 interactions), a generator script, and a browsable gallery; also added paired examples in `docs/micro-animations/`.

## v0.5.4 - 2026-12-24

- **Diff review component:** added unified diff parser/model and `DiffView` design-system component.
- **Tool call card component:** added `ToolCallCard` design-system component for agent tool-run status.

## v0.5.3 - 2026-12-24

- **Release packaging:** version bump for the agent UI component slice.

## v0.5.2 - 2026-12-24

- **Approval card component:** added `ApprovalCard` with typed decision actions.

## v0.5.1 - 2026-12-24

- **Agentic UI design-system foundation:** added UI view-state models (`AgentRunState`, `ToolRun`, `TranscriptBlock`, `ContextUsage`, `RunController`), overlay anchor/menu primitives, markdown parser + `CodeBlockView`, Markdown fenced-block rendering, and diff parser groundwork.
- **Demo fonts:** bundled G.I. font family for UI replicas and updated demo screens.
- **Issues board replica:** added `cvkg_issues` (2000x1005) in `demos/ui-replicas/src/cvkg_issues.rs`.

## v0.5.0 - 2026-12-24

Minor release. Adds shaped text and bundled fonts, app-shell layout primitives,
software-renderer parity, desktop/CLI UI replicas, and updates the required
2026 Cargo/Rust toolchain.

- **Toolchain:** declared MSRV moved to Rust 1.101 (2026 Cargo toolchain,
  Edition 2024) across the workspace and user-facing docs; Cargo 1.101 adds
  configurable default compilation profiles (`build.profile`/`install.profile`)
  and `trim-paths` support in profiles.
- **Optical text alignment: shaped line boxes now place the baseline with
  half-leading and report `n * line_height` as their height instead of counting
  ascent twice. Icons and labels in HStack/VStack menu rows, buttons, badges
  and pills now center on the same visual axis; 2D/SDF menu rows measured
  within ±2px ink-center delta. `Button` and `Badge` center their shaped line
  box rather than estimating from `font_size`.
- **Readable default typography:** `cvkg-runic-text` now bundles and loads
  Noto Sans (Regular/Bold), Noto Sans Mono, and Noto Serif synchronously, so
  headless, software, wasm, and native renders share a modern font family
  without system fonts. `Text` exposes `.wrap()`, `.truncate()`, `.text_align()`,
  `.letter_spacing()`, `.line_height()`, `.family()`, `.monospace()`, and
  `.weight()`; measurement now uses the real shaper (with accurate wrapping and
  single-line ellipsis) instead of a character-count estimate, and the
  multi-byte word-wrap bug after non-ASCII characters (em dashes, etc.) is
  fixed. `cvkg_runic_text::measure_text` exposes deterministic metrics to
  layout code.
- **Layout primitives for app shells:** `Alignment::Stretch` stretches children
  across the cross axis; `View::padding_xy` / `View::padding_sides` allow
  independent horizontal/vertical/side insets; `Surface<V>` is a reusable rounded
  surface with background, border, padding, fixed width/height and click
  handler; `NavigationSplitView` gained custom sidebar/detail backgrounds,
  divider color/width and a `chrome(false)` mode for fixed app shells.
- **Software renderer parity:** the software backend now supports a clip-rect
  stack, 2D translate/scale transforms (for `ScrollView`), raw SVG rendering
  via `usvg`/`tiny-skia`, and a corrected rounded-rect stroke SDF (borders
  previously never drew). The `Icon` component now implements layout sizing
  and its SVG stroke color is emitted as valid `#rrggbb`, so icons render in
  stacks on both software and GPU paths. Expanded the bundled default icon set
  with app-shell glyphs (folder, book, compass, puzzle, sparkles, paperclip,
  mic, terminal, code, layers, kanban, etc.).
- **Telemetry:** `average_fps()` no longer flaps to `0.0` when frames are
  recorded within clock resolution.
- **Skills:** added `cvkg-skills/cvkg-desktop-ui` covering app shells,
  `Surface`/`NavigationSplitView`, shaped `Text`, bundled icons, fixed-size
  circular avatars/badges, and the headless replica screenshot loop; updated
  `cvkg-employment` and `cvkg-implementation-patterns` with the new layout,
  text, and avatar contracts.
- **UI replication bar:** `demos/ui-replicas` now builds twelve screens purely
  from CVKG views and renders them headlessly to
  `demos/ui-replicas/screenshots/`: six desktop apps (Pi, Claude, Codex, Hermes
  Kanban, T3 Code, Hermes Chat) and six CLI/terminal harnesses (OpenCode, Grok,
  Crush, Kilo, Gemini, Incident). The desktop avatars use true fixed-diameter
  circles with centered labels, and wrapped text no longer re-flows the final
  word onto a phantom line because of subpixel width rounding. The framework
  gaps fixed above were found by building these screens.
- **Cleanup:** removed the stray tracked root screenshots `screen-new.png` and
  `screennew2.png` and temp render/debug artifacts.

## v0.4.8 - 2026-12-23

Feature release. Adds the generative-UI program layer, real glyph-run
layout on the GPU path, warning/dependency cleanup and a re-enabled
automated CI gate.

- **`cvkg-genui`:** new dependency-light crate (`serde`, `serde_json`,
  `cvkg-core`) with the generative UI language parser (fenced extraction,
  comment stripping, streaming with implicit closing), schema-aware
  materialization and structured error recovery, expression evaluator and
  built-ins, synchronous `$state` store, action plans, form validation,
  `Query`/`Mutation` lifecycle over a host tool registry, statement merge/GC,
  source serialization, the `]]>openui:` response envelope codec and the
  generative UI protocol projection core.
- **DevTools:** `cvkg-cli` gained a generative-UI panel and an `/api/genui`
  dashboard route backed by a published snapshot.
- Ports the generative UI 1.0 conformance fixtures (58 cases across grammar,
  entry, errors, evaluation, state, actions, editing and streaming) plus the
  interactions runner, streaming-equals-batch checks and renderer message
  cases as integration tests.
- **Curated component index:** `COMPONENTS.md` is regenerated from the code
  (only types implementing `View`, English names first, grouped by category)
  and now lists 340 components; `docs/COMPONENTS.md` points at it and the CI
  freshness check uses the real path.
- **MSRV:** the declared minimum is Rust 1.95 (the dependency floor), matching
  the README and onboarding; `scripts/check_msrv.py` keeps them in agreement.
- **English aliases:** every Norse-named public type in `docs/naming-map.md`
  now has an English alias, with documented alternatives where the proposed
  name was taken (`BreadcrumbTrail`, `SkeletonPlaceholder`, `MediaTimeline`,
  `MediaCarousel`, `ToastHost`, `OrnamentalStyle`).
- **Gallery coverage:** the gallery registry now includes every indexed
  component; components without a hand-built preview open a docs page instead
  of disappearing from search and the sidebar.
- **Tutorial book:** `docs/book/` is a 16-chapter mdBook covering getting
  started, views, layout, state, components, forms, theming, accessibility,
  animation, testing, generative UI, targets and contributing; historical
  audits moved to `docs/audits/`. `scripts/check_book.py` validates it in CI.
- **ARIA/keyboard coverage:** interactive components gained `aria_properties`
  (menus, popover, command palette, file tree, collapsible, slider, virtual
  list, native select, combobox, text editor, input bar, dock, list item,
  drawing canvas, node graph, orchestrator, form fields, scroll view) and
  keyboard activation where the component owns the callback (slider, native
  select, context/dropdown menu, list item, popover), covered by
  `cvkg-components/tests/interactive_a11y.rs`.

- **Real glyph-run layout on the GPU path:** `cvkg-render-gpu` now overrides
  `Renderer::layout_text` with `shape_layout` from cvkg-runic-text
  (rustybuzz + unicode-bidi). Editors persist and hit-test these layouts, so
  caret placement and selection hit-testing on the native/GPU path now use
  real shaped glyph positions (including bidi visual order) instead of
  prefix-measurement estimates. Renderers without a shaping engine keep the
  measurement-based core fallback (documented as such).
- Warning cleanup: removed dead `PtySession::visible_lines` field and the
  orphaned `strip_dcs_sequences` helper in `terminal.rs`; dropped the unused
  `w` measurement in the editor's highlight tail path.
- Dependency hygiene: `cvkg-themes` (cvkg-components) and `cvkg-render-gpu`
  (cvkg-test) moved to `[dev-dependencies]` where their tests use them;
  removed genuinely unused `cvkg-spatial` (cvkg-certification),
  `cvkg-physics` (cvkg-vdom), and `cvkg-themes` (demos/adele-web) entries.
  `tempfile` stays in cvkg-cli (used by test code the dependency linter
  cannot see).
- Removed the unused `LINE_H` constant from the editor interaction tests.
  Workspace now builds with zero warnings across all targets.
- **Workspace lint gate:** every clippy lint in the workspace is fixed, so
  `cargo clippy --workspace --all-targets -- -D warnings` passes, and the tree
  is `cargo fmt -- --check` clean. Generated gallery Rust files are formatted
  by their generator so regeneration stays clean.
- **wasm32 build fixed:** the native-only PTY terminal module is gated behind
  `cfg(not(target_arch = "wasm32"))`, so
  `cargo check --workspace --target wasm32-unknown-unknown` passes.
- **CI enabled:** the workflow now runs on pushes to `main` and on pull
  requests instead of manual dispatch only, with the version-pin, MSRV,
  tutorial-book, API-contract and `COMPONENTS.md` freshness checks ahead of
  compilation.
- **Software renderer correctness:** the VDOM translation stack is implemented
  (`push_vnode`/`pop_vnode` offset every primitive, matching the GPU
  contract), shaped text rasterizes subpixel masks instead of dropping them,
  rounded-rect SDFs use the nearest edge, ellipse strokes are anti-aliased, and
  the framebuffer is exposed mutably for compositing.
- **Layout and data display:** Taffy grid leaves are measured from their child
  `LayoutView`s (grid cells were 0x0), and `RunesTable` starts at the first row
  instead of treating the body's screen position as a scroll offset.
- **Themed surfaces:** `Breadcrumb` uses `theme::surface()`; `DatePicker`
  panels and text, `Tooltip` panel and label, and `Popover` panel follow the
  active theme; `Popover` sizes its trigger naturally and clamps its panel
  inside its bounds; `Tooltip` restores the previous z-index and exposes a
  tooltip ARIA role.
- **VDOM correctness:** mixed keyed/unkeyed children reconcile in their own
  order (a keyed sibling is no longer replaced), hit testing accounts for a
  root not at the origin, pointer-down focuses the nearest focusable ancestor,
  and the backdrop hit-test policy is a generic overlay/backdrop rule.
- **Device interfaces:** `KeyUp` and `KeyDown` agree on logical key names,
  unidentified physical keys fall back to the logical key, and deadzone
  helpers guard thresholds at or above full deflection.
- **WebGPU/GPU:** device limits are derived from the adapter instead of wgpu
  defaults, `forge_headless` returns a `Result` so callers can fall back, a
  uniformity guard test rejects implicit-derivative or filtered sampling inside
  control flow, and dead duplicate sources were removed.
- **Gallery and demos:** registry entries carry a `live` flag with docs-only
  pages for every indexed component, showcases are bounded to sensible sizes,
  and a render-sweep example exports each distinct showcase to a labelled
  montage. `niflheim-wasi` renders its demo into a recording renderer, and
  `niflheim-web` was rebuilt from source and verified in Chromium.
- **Headless export:** `cvkg-render-software` gained a `render_to_png` example
  that renders a view with the software backend and writes a PNG for visual
  (including multimodal) verification.

## v0.4.7 - 2026-12-23

Patch release. Closes the remaining open items of
`plans/remaining-open-items-plan-2026-12-22.md` (editor gestures, focus
graph, streaming, virtualization, test matrix).

- **Streaming SDK:** new `cvkg_components::streaming` module — SSE client with
  auth headers, bounded reconnect/backoff, structured JSON events
  (`Delta`/`ToolCall`/`Done`/`Error`/`Unknown`), cooperative cancellation, a
  typed error taxonomy, and bounded-channel backpressure. The agentic harness
  example now streams through it instead of a raw `TcpStream` client.
- **Highlighting seam:** `cvkg_components::highlight::HighlightProvider` lets
  app-layer engines (tree-sitter, LSP semantic tokens) plug into `TextEditor`;
  the built-in highlighter remains the default.
- **Multi-caret editing:** Ctrl/Alt+Click adds carets in `TextEditor`; edits
  apply at every caret (additive `extra_carets` state, undo-safe).
- **Bidi:** `cvkg_core::split_runs` splits text into directional runs; editor
  selection rects are emitted per run and mirrored for RTL lines. (Full UAX#9
  stays out of scope.)
- **Focus graph:** `FocusManager::save_focus`/`restore_focus` cookies for
  popup focus restore; VDOM `push_focus_trap`/`pop_focus_trap` confine Tab
  cycling to modal/popup subtrees. Harness popups use the manager instead of
  ad-hoc focus strings.
- **Fix:** component wheel handlers now register the canonical
  `"pointerwheel"` event name (previously `"wheel"` never matched dispatch in
  five components, so wheel scrolling was dead).
- **Tests:** `MockRenderer` records and dispatches event handlers; new suites
  cover editor gestures (word/line select, drag selection + autoscroll,
  scrollbar thumbs, IME preedit/commit, Ctrl+Click carets), the streaming SDK
  against a mock SSE server, focus cookies/traps, multi-caret edits, and the
  highlight seam.
- Renderer translation offset is now a true thread-local (`Cell<u64>`) instead
  of a process-global atomic, so concurrent windows cannot observe each
  other's offset.
- Added `Event::ImePreedit` and wired winit `Ime::Preedit` through the native
  backend; `Input` and `Textarea` render the in-progress composition inline
  and suppress the caret while composing.
- `rust-version` is now inherited by every workspace member, so the declared
  MSRV is actually enforced.
- Removed the dead `NativeRenderer::register_handler` forward (event
  registration is owned by `VDom`).
- Relaxed the `wgpu`/`naga` pins to `29.0` and made `cvkg-svg-filters` use the
  workspace `wgpu` dependency.
- Added damage-tracking and material-routing tests to `cvkg-compositor`, and
  headless smoke tests to the `berserker` demo.
- Removed the stray `cvkg-render-kg-render-3d` directory (unreferenced
  leftover).
- Documentation: reconciled the nodal-coordinate migration status with the
  committed tree and corrected the CPU-fallback status in `docs/BENCHMARKS.md`.

## v0.4.6 - 2026-11-22

Patch release. Completes the last verification gaps in plan tasks 9 and 10.

- Added `cvkg-render-gpu/tests/filter_primitive_tests.rs` with `feMerge` and
  `feDropShadow` contract tests.
- Strengthened the docking/virtual-list test to 10,000 rows with a bounded draw
  count.
- No Rust API changed.

## v0.4.5 - 2026-11-22

Patch release. Removes the WebKit/iPhone CI proxy.

- `browser-matrix.yml` now runs only the Chromium smoke job.
- Browser verification docs mark Safari/iOS as out of scope.
- No Rust API changed.

## v0.4.4 - 2026-11-22

Patch release. Adds real WebKit browser verification to the workspace.

- Playwright WebKit 27.2 and iPhone 13 emulation pass the 21-check DOM smoke
  locally; Chromium passes through the same runner.
- The browser smoke runner uses a wide viewport with mobile device emulation so
  fixed-coordinate hit regions remain testable.
- `node_modules/` is ignored; the web demo pins Playwright in `package-lock.json`.

## v0.4.3 - 2026-11-22

Patch release. Streams input state into the mirrored web accessibility tree.

- `sync_a11y_vdom` rebuilds the VDOM tree after keydown, pointer, and text-proxy
  events, so mirrored labels and caret state stay current.
- VDOM nodes are mirrored parent-first, which fixes nested node insertion on
  WebKit and Chromium.
- DOM smoke now checks live VDOM label updates (21 checks).

## v0.4.2 - 2026-11-22

Patch release. Addresses the residual caveats from the cross-review rerun.

- Gallery writes go through `GalleryStateHandle`, an entity-backed handle with
  copy-on-write guards. The direct global `Mutex<GalleryState>` is gone.
- Web accessibility mirrors a VDOM-derived tree with world geometry in addition
  to the fixed hit regions and caret announcements.
- Button exposes `hovered`, `focused`, and `pressed` builders; the gallery
  variant matrix uses those real render branches.
- Added a manual `browser-matrix` CI workflow and browser smoke runner for
  Chromium, WebKit macOS, and iPhone 13 emulation.

## v0.4.1 - 2026-11-22

Patch release. Corrects the v0.4.0 release with the completed Task 18 Step 3.
All workspace pins move to `0.4.1`.

- `GalleryApp::render` publishes one entity-backed `GalleryState` snapshot per
  frame; `GalleryCanvas` reads that handle without taking the global mutex.
- `Entity<T>` is `Copy` for every `T`, allowing handles in thread-local arenas.
- Added regression tests for the frame snapshot and the canvas render path.

## v0.4.0 - 2026-11-22

Minor release. Consumers must pin every CVKG crate to `v0.4.0`; mixed
`0.3.x` and `0.4.x` path pins are rejected by `scripts/check_version_pins.py`.

### Added

- Typed entity handles, action/focus dispatch primitives, and the full
  accessibility companion tree.
- Bounded parser limits, exact visual fixtures, semantic `Style`, RTL
  direction helpers, and a docking layout model with JSON persistence.
- Component registry CLI with `list`, `view`, `diff`, `add`, and `update`.
- Generated gallery docs, element inspector, form derive macro, and a
  generated Button variant matrix.
- Versioned render-patch payload registry behind the `hot-patching` feature
  (`PatchRegistry`); it publishes monotonic revisions for a renderer to poll.
  It does not rebuild GPU pipelines in place.
- Platform abstraction crates (`cvkg-platform-core`, `-native`, `-web`) and
  the `cvkg-hooks`, `cvkg-blocks`, and `cvkg-charts` crates.
- MCP discovery server in `cvkg-cli mcp --stdio` (implements `tools/list`;
  tool calls and resource reads are out of scope).
- Geometry-aware DOM accessibility in the adele-web demo, including caret
  position announcements.

### Changed

- Consolidated semantic tokens to `body=16`, `spacing.m=16`, and
  `radius.m=6` across theme presets.
- DockingWorkspace and VirtualList now have production consumers.
- The Niflheim golden image was regenerated after the token consolidation.

### Verification

- `python3 scripts/check_version_pins.py`: all pins equal `0.4.0`.
- `cargo build --workspace --locked`: success.
- `cargo check --workspace --all-targets`: 0 errors.
- `cargo test --workspace --tests --lib --no-fail-fast`: 0 failures after
  golden regeneration.
- `cargo check --workspace --target wasm32-unknown-unknown`: 0 errors.
- DOM smoke page: `pass: true`, 0 failures.
