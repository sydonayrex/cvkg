# Agentic Harness GUI Status (current)

## Implemented

- **Native bootstrap config:** `cvkg::native::NativeRenderer::run_with_config(view, NativeRunConfig)` supports custom window metadata; `run(...)` remains compatible.
- **Keyboard text input fidelity:** native key events prefer layout-aware `KeyEvent.text` for printable input when no Ctrl/Alt/Meta command modifiers (`cvkg-render-native/src/events.rs`).
- **Shortcut handling:** handled Cmd/Ctrl shortcuts are not re-dispatched as text; `NativeRunConfig` exposes `shortcut_handler` and `enable_default_shortcuts` (wired in `cvkg-render-native/src/main_loop.rs`).
- **Text editor typing:** `TextEditor` accepts printable key input and IME commit text (`cvkg-components/src/text_editor.rs`).
- **Textarea basic typing:** accepts layout-aware printable text, Space/Tab/Enter/Backspace (`cvkg-components/src/interactive/textarea.rs`).
- **Agent chat wiring:** `AgentChat`/`InputBar` have controlled callbacks (`on_input_change`, `on_submit`, `on_stop`); `SuggestionChips` are clickable; `MessageList` supports wheel-scroll offset state.
- **Command palette:** single keydown handler for typing/backspace/space/nav/enter/escape + paste handler (`cvkg-components/src/command_palette.rs`).
- **Harness example:** `cvkg/examples/agentic_harness_shell.rs` composes docked panels (file tree + editor + chat + command palette) with mock state wiring (file selection updates editor/context, chat submit appends mock response, suggestion click fills input, palette commands mutate state).
- **Editor gestures:** double-click word select, triple-click line select, drag selection with viewport-edge autoscroll, and scrollbar-thumb dragging in `TextEditor`/`Textarea` (tested in `cvkg-components/tests/editor_interaction.rs`).
- **Proportional text layout:** glyph-run boundary tables replace fixed-width hit-testing in `Input`/`Textarea`/`TextEditor` (`cvkg_core::TextLayout` + `layout_text`), with caret/selection placement at measured widths.
- **IME:** preedit storage/rendering and commit-to-text in `Input`/`Textarea`/`TextEditor` (`Event::Ime`/`Event::ImePreedit`).
- **Bidi runs:** `cvkg_core::split_runs` splits text into directional runs; editor selection rects are emitted per run and mirrored for RTL lines.
- **Multi-caret:** Ctrl/Alt+Click adds carets in `TextEditor`; edits apply at all carets (additive `extra_carets` state).
- **Focus graph:** `cvkg_core::FocusManager` gained `save_focus`/`restore_focus` cookies; VDOM gained `push_focus_trap`/`pop_focus_trap` (Tab confined to traps). Harness popups now use the manager instead of ad-hoc focus strings.
- **Streaming SDK:** `cvkg_components::streaming` — auth headers, bounded reconnect with backoff, structured JSON events (`Delta`/`ToolCall`/`Done`/`Error`/`Unknown`), cooperative cancellation, typed error taxonomy, bounded-channel backpressure. The harness example consumes it (no raw `TcpStream`).
- **Transcript virtualization:** `MessageList` measures message heights via `renderer.measure_text` with a system-state cache; `cvkg_core::compute_virtual_list_window_variable` windows by prefix sums.
- **Highlighting seam:** `cvkg_components::highlight::HighlightProvider` trait lets app-layer engines (tree-sitter, LSP semantic tokens) plug into `TextEditor`; built-in highlighter remains as default.
- **Wheel-event fix:** component wheel handlers now register the canonical `"pointerwheel"` event name (previously `"wheel"`, which never matched dispatch).
- **Generative-UI program layer:** new dependency-light `cvkg-genui` crate (`serde`, `serde_json`, `cvkg-core` only) with the generative UI language parser (fenced extraction, comment stripping, streaming with implicit closing), schema-aware materialization and structured error recovery, expression evaluator and built-ins, synchronous `$state` store, action plans (`@Set`/`@Reset`/`@Run`/`@ToAssistant`/`@OpenUrl` and custom actions), form validation rules, `Query`/`Mutation` lifecycle with a host tool registry, statement merge/GC, source serialization, the `]]>openui:` response envelope codec and the generative UI protocol projection core (createSurface/updateComponents/updateDataModel/deleteSurface plus renderer action envelopes). `GenUiComponentRegistry` is the host rendering seam; `cvkg-cli`'s DevTools gained a generative-UI panel backed by a published snapshot.

## Still limited

- **Bidi:** `split_runs` covers common cases (Hebrew/Arabic/Latin/digits + neutrals); full UAX#9 embedding levels and mirrored-pair shaping remain out of scope.
- **Multi-caret:** minimal (add caret, apply edits); no caret-column tracking or find-all semantics.
- **Model picker:** not interactive in the harness example.

## Integration (app-layer — per DoD, not CVKG-core blockers)

CVKG exposes hooks; the app owns the heavy integrations (see
`plans/remaining-open-items-plan-2026-12-22.md` WS-A1):

| Item | CVKG provides | App provides |
|---|---|---|
| Real PTY terminal | `PtyTerminal` component slot + resize/scroll events | PTY spawn, escape-sequence parsing |
| LSP integration | document-change hooks from editors (range info) | LSP client, diagnostics rendering |
| Syntax highlighting | `highlight::HighlightProvider` seam on `TextEditor` | tree-sitter / semantic-token engine |
| Diff/git workflow | layout primitives for two-pane views | git plumbing, hunk navigation |
| Packaging/signing | — | release engineering |

- **Platform services:** file dialogs available via `cvkg::core::FileDialog` but no dedicated example; native OS menus not provided.

## Verification

- `cargo check --workspace` passes.
- `cargo check -p cvkg --features native --example agentic_harness_shell` passes.
- `cargo test -p cvkg-genui` passes: the ported generative UI 1.0 conformance fixtures (grammar, entry, errors, evaluation, state, actions, editing, streaming), the interactions runner, streaming-equals-batch equivalence for every fixture program, protocol projection tests, message codec, library/prompt and validation-rule tests.
- Test suites added/extended (all green):
  - `cargo test -p cvkg-core --test focus_graph` (focus cookies, traps, registration order).
  - `cargo test -p cvkg-core --test bidi_tests` (incl. `split_runs`).
  - `cargo test -p cvkg-vdom --test focus_trap_tests` (trap-confined cycling).
  - `cargo test -p cvkg-components --test streaming_tests` (mock SSE server: deltas, tool calls, errors, cancel, retry exhaustion, backpressure, auth).
  - `cargo test -p cvkg-components --test editor_interaction` (word/line select, drag selection + autoscroll, scrollbar thumbs, IME preedit/commit, Ctrl+Click carets, wheel).
  - `cargo test -p cvkg-components --lib multi_caret highlight` (state-level caret/edit logic, highlight seam).
