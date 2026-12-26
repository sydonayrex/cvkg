# Stub Component Inventory

> **FINAL STATUS (Task 40, 2026-12-26): COMPLETE.** All 21 unique DELETE components (22 triage rows) were removed in Task 39 (`6d54d89`), and all 99 DEVELOP items from `STUB_TRIAGE.md` were completed in Waves 5–8. The tables below are preserved as the historical point-in-time audit that scoped the work.
>
> Final source-grep audit of `/D/rex/projects/cvkg/cvkg-components/src`:
> - **0** empty `render` stubs (`fn render(...) {}` or bare `return;`)
> - **0** dead `on_*` callback fields (126 `Option<Arc<dyn Fn...>>` fields checked; every one invoked)
> - **0** undocumented display-only `View`s (80 pure display-only `View` structs now carry an explicit `/// Display-only [`View`]` doc comment; container/adapter `View`s delegate to child views or `View::body`)
> - **0** remaining DELETE names in live Rust exports or source (all 13 textual hits are unrelated ARIA roles, `ContentSegment::CodeBlock` enum variants, or prose)
>
> Final verification: `cargo test -p cvkg-components --test stub_remediation` (64 passed), `cargo test -p cvkg-components --test ide_docking` (19 passed), `cargo check --workspace --all-targets` (clean), `cargo test --no-fail-fast -p cvkg-core -p cvkg-components -p cvkg-render-software -p cvkg-test` (all passed), `cargo test -p cvkg-components --doc` (45 passed, 8 ignored).

Point-in-time audit of `/D/rex/projects/cvkg/cvkg-components/src` (213 `.rs` files, 356 `impl View` blocks), `/D/rex/projects/cvkg/cvkg-game-hud/src/lib.rs`, and `lib.rs`/`prelude.rs` exports. Only 56 of 213 files register any event handler.

A component is listed as a stub when its `render` is empty or purely decorative, its documented callbacks/fields are never read, or it registers no handler despite an interactive API. `body(self) -> unreachable!()` alone is normal for CVKG primitive views and is not a stub criterion.

## Tier 1: Dead stubs (empty `render`, gated or unwired)

| Component | Location | Evidence |
|---|---|---|
| `GullinStat<V>` | `cvkg-components/src/advanced.rs:605` | `#[cfg(feature = "experimental-stubs")]`, empty `render`, `0×0` intrinsic size, dead `_content` |
| `RatatoKey<V>` | `cvkg-components/src/advanced.rs:625` | same |
| `HuginContextMenu<V>` | `cvkg-components/src/advanced.rs:870` | same; IDE context menu that draws nothing |
| `SkollTime<V>` (`Time`) | `cvkg-components/src/advanced.rs:1102`, `lib.rs:707` | same |
| `HatiSwipe<V>` (`Swipe`) | `cvkg-components/src/advanced.rs:1122`, `lib.rs:703` | same; zero gesture handling |
| `Minimap` (game HUD) | `cvkg-game-hud/src/lib.rs:362` | `/// Minimap placeholder.`; draws one empty rounded rect |
| `Hero` | `cvkg-components/src/landing/hero.rs:15` | `cta_text` and `on_cta` never read; no CTA button drawn |
| `RunestoneEditor`, `TimelineEditor`, `SyncEditor`, `VTree`, `MenuList`, `ComputedSignal`, `OracleOrb`, `WyrdHUD`, `PromptForge`, `RunestoneDecoder`, `HiminnModal` | `cvkg-components/src/*` | 0 handlers, 0 real `.rs` references outside `cvkg-components/src` (gallery catalog only) |

## Tier 2: Interactive APIs with dead callbacks / zero handlers

| Component | Location | Evidence |
|---|---|---|
| `HringrPagination` (`Pagination`) | `cvkg-components/src/interactive/hringrpagination.rs:8` | `on_change` never invoked; 0 handlers; `// 2. Page Numbers (Simplified)` |
| `FontAxisPanel` | `cvkg-components/src/font_axis_panel.rs:59` | `on_axis_change`, `on_colr_toggle`, `font_size` never read; 0 handlers |
| `RadialMenu` | `cvkg-components/src/radial_menu.rs:22` | `on_select`, `on_dismiss` never invoked; 0 handlers |
| `DPadControl` | `cvkg-components/src/game/dpad.rs:30` | `on_direction` never invoked; keyboard claim unimplemented |
| `Badge` | `cvkg-components/src/primitive.rs:603` | `on_click` never invoked |
| `Sonner` (`ToastHost`) | `cvkg-components/src/sonner.rs:131` | `on_dismiss` stored but never invoked |
| `DataTable` | `cvkg-components/src/virtual_table.rs:125` | `on_sort` stored but never invoked |
| `ButtonGroup` | `cvkg-components/src/button_group.rs:7` | 0 handlers; child `Button` callbacks not wired |
| `StatefulButton`, `RippleButton`, `ShimmerButton`, `ExpandableCard`, `DraggableCard`, `CardHoverEffect` | `cvkg-components/src/text_anim.rs` | 0 handlers; visual state only |
| `WorkspaceTabs` | `cvkg-components/src/docking_workspace.rs:440` | immutable `active_tab`; no click handler |

## Tier 3: Static prototypes and visual-only views

- `m3_components.rs`: `FAB`, `ExtendedFAB`, `TimePicker`, `DateRangePicker`, `Kanban`, `Codeblock`, `LogoCarousel` (0 handlers in file).
- `ai_workflow_builder.rs`: `MultiAgentPanel`, `PromptChainVisualizer`, `MemoryGraphViewer`, `TokenStreamViewer`, `ReasoningTraceInspector`, `ToolInvocationInspector`, `AIWorkflowBuilder`, `AIExecutionDebugger` (0 handlers).
- `ai_components.rs`: `GeriPrompt`, `HuginChat`, `HatiStream`, `FenrirCode`, and 13 siblings (1 handler in 1200 lines; `"Send a message..."` placeholder input).
- `multimedia.rs`: `Audio` (`// Draw dummy flat waveform`), `Video` (decorative frame only), `Map` (radar grid).
- `chrome/`: `RuneInspector`, `ValkyrieToolbar` (`ToolbarSearchField` = "placeholder"), `NiflheimSidebar` (unused `source_list_style`), `ConstraintOverlay` (unused `show_margins`, `show_padding`).
- `form_controls.rs`: `SearchField`, `DateTimePicker`, `SearchSuggestions`, `Tag`; `input_group.rs`: `InputGroup`.
- `visual/`: `analytics.rs` (`ValkyrieAnalytics`, "Simplified chart rendering"), `well.rs` (`MimirsWell`), `status_bar.rs` (`StatusBar`), `progress.rs` (`SkollProgress` unused `animated`), `cooldown.rs` (`CooldownOverlay`), `empty_state.rs` (`EmptyState`), `spinner.rs` (`HatiSpinner`).
- `gpu_charts/pie.rs`: `PieChart` ("Render mock pie slices").
- `multi_agent_orchestrator/mod.rs`: dead drag/edge state fields.
- `calendar.rs:19`, `datepicker.rs:99`: mocked today's date / hardcoded default.
- `image.rs:35`: `AsyncImage` draws a red border on error; no async decode.
- `outline_view.rs:294`: placeholder label comment.

## Tier 4: Never-used exports (47 of 259)

Notable: `OracleOrb`, `WyrdHUD`, `PromptForge`, `RunestoneDecoder`, `RunestoneEditor`, `RavenMessenger`, `Sonner*` , `HolographicRunestone`, `HatiSpinner`, `MenuList*`, `Vault*`, `ComputedSignal`, `InputRef`, `YggdrasilWindow`, `EikonaForm`, `ScribingNote`, `SyncWeave`, `OutlineNode`, `VTreeNode`, `TreeViewNode`, `GanttTask`, `SchedulerEvent`, `PaletteCommand`, `PeerCursor`, `ContainerLayout`, `FluxState`, `MorphState`, `StreamHandle`, `WeaveOp`, `NoopHighlightProvider`, `A11yBeaconExt`, `AlertVariant`, `BgPattern`, `TypographyVariant`, `HoverCardPosition`, `ScopeThreshold`, `GateTier`, `ForgeSegment`, `FormBinding`, `TrailKind`, `ViewMorphExt`, `A11yNode`.
Caveat: most are referenced in `cvkg-gallery/src/generated_docs.rs` / `generated_registry.rs`; that is catalog presence, not real usage.

## Prior audits

`docs/audits/gallery-audit.md`, `docs/audits/GALLERY_REDESIGN.md`, `docs/audits/PRODUCT_GAP_ANALYSIS.md`, `docs/quality/fix-plan-status-2026-11-21.md`, `docs/quality/api-stability.md`, `docs/audits/README.md`.
