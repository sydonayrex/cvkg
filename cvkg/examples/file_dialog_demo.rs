use cvkg::core::{FileDialog, FileDialogMode};

fn main() {
    // App-layer convenience: native file dialogs (rfd-backed).
    // In a real app, call `.pick_file()` / `.pick_files()` / `.save_file()` from an event handler.
    let _open = FileDialog::new(FileDialogMode::OpenFile)
        .title("Open file")
        .add_filter("Rust", &["rs"]);
    let _save = FileDialog::new(FileDialogMode::SaveFile).title("Save file");
    println!("FileDialog builders constructed (no UI opened).");
}
