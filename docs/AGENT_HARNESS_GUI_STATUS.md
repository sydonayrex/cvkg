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

## Still limited / app-layer

- **Text editing completeness:** no full mouse caret placement/drag selection, Shift-selection model across all editors, horizontal scroll/scrollbars, or complete undo/selection semantics for `Textarea`/`Input`/`TextEditor`. (Typing/IME/paste basics work.)
- **Focus contract:** no unified VDOM/component focus capture-restore; Tab handling is window-focus-manager based.
- **Chat:** no true streaming transport/token append model (mock append only), no virtualized transcript measurement, model picker not interactive.
- **Platform services:** file dialogs available via `cvkg::core::FileDialog` but no dedicated example; native OS menus not provided.
- **Not provided by CVKG (app-layer):** PTY/terminal, LSP, syntax highlighting, diff/git workflow, packaging/signing.

## Verification

- `cargo check -p cvkg-render-native` passes.
- `cargo check -p cvkg-components` passes.
- `cargo check -p cvkg --features native --example counter` passes.
- `cargo check -p cvkg --features native --example agentic_harness_shell` passes.
- Native tests: `native_run_config_defaults_are_sane`, `shortcut_decision_values_exist`.
