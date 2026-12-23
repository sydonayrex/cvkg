# Platform Services (Desktop Harness)

## File dialogs (native)

Use `cvkg::core::FileDialog` (rfd-backed on native):

```rust
use cvkg::core::{FileDialog, FileDialogMode};

let path = FileDialog::new(FileDialogMode::OpenFile)
    .title("Open file")
    .add_filter("Rust", &["rs"])
    .pick_file();
```

See `cvkg/examples/file_dialog_demo.rs`.

## Clipboard

Native clipboard is integrated in the renderer/event loop (`arboard`). Components use `Event::Copy/Cut/Paste` and IME/text events.

## Menus / commands

Current menu strategy is in-app UI (`MimirSpotlight` command palette / chrome components). Native OS menu integration is app-layer work.

## App-layer (not CVKG)

PTY/terminal, LSP, syntax highlighting, diff/git workflow, packaging/signing.
