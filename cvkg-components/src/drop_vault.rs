//! DropVault -- File Upload Component with drag-and-drop support.
//!
//! Provides a file upload zone that accepts files via drag-and-drop from
//! the OS file manager or via a click-to-browse file picker. Shows file
//! names, sizes, and upload progress.

use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex};

/// A file upload zone with drag-and-drop support.
///
/// # Features:
/// - Drag files from the OS file manager onto the drop zone.
/// - Click to open the native file picker.
/// - Shows file name, size, and upload progress.
/// - Supports multiple files.
///
/// # Architecture:
/// The component does NOT implement file reading or network upload -- it exposes
/// events (`on_files_selected`, `on_upload_progress`) that the APP handles.
/// The component is purely visual + interaction.
#[derive(Clone)]
pub struct DropVault {
    /// Accepted MIME types. Empty = accept all.
    pub accepted_types: Vec<String>,
    /// Max file count. Default = 1.
    pub max_files: usize,
    /// Max file size in bytes. Default = 10MB.
    pub max_file_size: u64,
    /// Callback when files are selected (via picker or drop).
    pub on_files_selected: Option<Arc<dyn Fn(Vec<VaultFile>) + Send + Sync>>,
    /// Current upload state.
    pub uploads: Arc<Mutex<Vec<VaultEntry>>>,
    /// Whether the drag is currently over this zone.
    pub is_drag_over: Arc<Mutex<bool>>,
}

/// Information about a selected file.
#[derive(Debug, Clone)]
pub struct VaultFile {
    /// File name only (NO path -- security).
    pub name: String,
    /// File size in bytes.
    pub size: u64,
    /// MIME type (inferred from extension if OS doesn't provide it).
    pub mime_type: String,
}

/// Upload state for a single file.
#[derive(Debug, Clone)]
pub struct VaultEntry {
    pub file_info: VaultFile,
    pub progress: f32,
    pub status: VaultStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultStatus {
    Pending,
    Uploading,
    Complete,
    Failed(String),
}

impl Default for DropVault {
    fn default() -> Self {
        Self::new()
    }
}

impl DropVault {
    pub fn new() -> Self {
        Self {
            accepted_types: Vec::new(),
            max_files: 1,
            max_file_size: 10 * 1024 * 1024,
            on_files_selected: None,
            uploads: Arc::new(Mutex::new(Vec::new())),
            is_drag_over: Arc::new(Mutex::new(false)),
        }
    }

    pub fn accepted_types(mut self, types: Vec<String>) -> Self {
        self.accepted_types = types;
        self
    }

    pub fn max_files(mut self, max: usize) -> Self {
        self.max_files = max.max(1);
        self
    }

    pub fn max_size(mut self, bytes: u64) -> Self {
        self.max_file_size = bytes;
        self
    }

    pub fn on_files_selected<F: Fn(Vec<VaultFile>) + Send + Sync + 'static>(
        mut self,
        f: F,
    ) -> Self {
        self.on_files_selected = Some(Arc::new(f));
        self
    }

    /// Add a file to the upload queue.
    pub fn add_file(&self, file: VaultFile) {
        if let Ok(mut uploads) = self.uploads.lock() {
            uploads.push(VaultEntry {
                file_info: file,
                progress: 0.0,
                status: VaultStatus::Pending,
            });
        }
    }

    /// Update upload progress for a file by index.
    pub fn set_progress(&self, idx: usize, progress: f32) {
        if let Ok(mut uploads) = self.uploads.lock()
            && let Some(entry) = uploads.get_mut(idx)
        {
            entry.progress = progress.clamp(0.0, 1.0);
            if entry.status == VaultStatus::Pending {
                entry.status = VaultStatus::Uploading;
            }
        }
    }

    /// Mark a file upload as complete.
    pub fn set_complete(&self, idx: usize) {
        if let Ok(mut uploads) = self.uploads.lock()
            && let Some(entry) = uploads.get_mut(idx)
        {
            entry.progress = 1.0;
            entry.status = VaultStatus::Complete;
        }
    }

    /// Mark a file upload as failed.
    pub fn set_failed(&self, idx: usize, error: impl Into<String>) {
        if let Ok(mut uploads) = self.uploads.lock()
            && let Some(entry) = uploads.get_mut(idx)
        {
            entry.status = VaultStatus::Failed(error.into());
        }
    }

    /// Sets the drag-over highlight state used by OS file-drag feedback.
    pub fn set_drag_over(&self, over: bool) {
        if let Ok(mut flag) = self.is_drag_over.lock() {
            *flag = over;
        }
    }

    /// Validates a dropped/selected file against `accepted_types`, `max_files`
    /// and `max_file_size`; on success queues an entry and fires `on_files_selected`.
    ///
    /// Returns `true` when the file was accepted. The app owns the actual
    /// upload transport; this seam merely validates and queues the entry.
    pub fn accept_file(&self, file: VaultFile) -> bool {
        if file.size > self.max_file_size {
            return false;
        }
        if !self.accepted_types.is_empty()
            && !self
                .accepted_types
                .iter()
                .any(|t| mime_matches(t, &file.mime_type, &file.name))
        {
            return false;
        }
        let count = self.uploads.lock().map(|u| u.len()).unwrap_or(0);
        if count >= self.max_files {
            return false;
        }
        self.add_file(file.clone());
        if let Some(cb) = &self.on_files_selected {
            (cb)(vec![file]);
        }
        true
    }
}

/// Returns true when an accepted type filter matches a file's MIME or extension.
fn mime_matches(accepted: &str, mime: &str, name: &str) -> bool {
    if accepted == mime
        || accepted == "*/*"
        || accepted.starts_with("image/") && mime.starts_with("image/")
    {
        return true;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    let map = [
        ("text/plain", "txt"),
        ("image/png", "png"),
        ("image/jpeg", "jpg"),
        ("image/jpeg", "jpeg"),
        ("application/pdf", "pdf"),
        ("application/json", "json"),
    ];
    map.iter().any(|(t, e)| *t == accepted && ext == *e)
}

impl View for DropVault {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DropVault");
        let world_rect = crate::to_world(renderer, rect);
        let is_drag = self.is_drag_over.lock().map(|g| *g).unwrap_or(false);

        // Drop zone background
        let bg = if is_drag {
            theme::active_color()
        } else {
            theme::surface()
        };
        let border_color = if is_drag {
            theme::accent()
        } else {
            theme::border()
        };

        renderer.fill_rounded_rect(rect, 8.0, bg);
        renderer.stroke_rounded_rect(rect, 8.0, border_color, 2.0);

        // Prompt text
        let prompt = if is_drag {
            "Drop files here"
        } else {
            "+ Click to browse or drop files"
        };
        let (tw, _th) = renderer.measure_text(prompt, 14.0);
        renderer.draw_text_raw(
            prompt,
            rect.x + (rect.width - tw) / 2.0,
            rect.y + 20.0,
            14.0,
            theme::text(),
        );

        // ── Interaction Handlers ──
        let prompt_rect = world_rect;
        let on_select = self.on_files_selected.clone();

        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event| {
                if let cvkg_core::Event::PointerClick { x, y, .. } = event
                    && prompt_rect.contains(x, y)
                    && let Some(ref cb) = on_select
                {
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let cb = cb.clone();
                        std::thread::spawn(move || {
                            if let Some(files) = rfd::FileDialog::new().pick_files() {
                                let vault_files: Vec<VaultFile> = files
                                    .into_iter()
                                    .map(|path| {
                                        let meta = std::fs::metadata(&path).ok();
                                        VaultFile {
                                            name: path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .to_string(),
                                            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                                            mime_type: "application/octet-stream".to_string(),
                                        }
                                    })
                                    .collect();
                                cb(vault_files);
                            }
                        });
                    }
                    #[cfg(target_arch = "wasm32")]
                    {
                        tracing::warn!("rfd::FileDialog is not supported on WebAssembly target.");
                    }
                }
            }),
        );

        let vault = self.clone();
        renderer.register_handler(
            "filedrop",
            Arc::new(move |event| {
                if let cvkg_core::Event::FileDrop { path, .. } = event {
                    vault.set_drag_over(false);
                    let path_buf = std::path::PathBuf::from(path);
                    let meta = std::fs::metadata(&path_buf).ok();
                    let name = path_buf
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();
                    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
                    let mime_type = match ext.as_str() {
                        "txt" | "md" => "text/plain",
                        "png" => "image/png",
                        "jpg" | "jpeg" => "image/jpeg",
                        "pdf" => "application/pdf",
                        "json" => "application/json",
                        _ => "application/octet-stream",
                    };
                    let vf = VaultFile {
                        name,
                        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                        mime_type: mime_type.to_string(),
                    };
                    vault.accept_file(vf);
                }
            }),
        );

        // Render upload entries
        let uploads = match self.uploads.lock() {
            Ok(g) => g.clone(),
            Err(_) => {
                renderer.pop_vnode();
                return;
            }
        };

        let mut y = rect.y + 50.0;
        for entry in &uploads {
            let entry_rect = Rect::new(rect.x + 8.0, y, rect.width - 16.0, 50.0);
            render_upload_entry(renderer, entry, entry_rect);
            y += 58.0;
        }
        renderer.pop_vnode();
    }
}

fn render_upload_entry(renderer: &mut dyn Renderer, entry: &VaultEntry, rect: Rect) {
    // File name + size
    let size_str = format_file_size(entry.file_info.size);
    let label = format!("{} ({})", entry.file_info.name, size_str);
    renderer.draw_text_raw(&label, rect.x + 4.0, rect.y + 4.0, 12.0, theme::text());

    // Progress bar
    let bar_y = rect.y + 22.0;
    let bar_h = 8.0;
    let bar_rect = Rect::new(rect.x + 4.0, bar_y, rect.width - 8.0, bar_h);

    // Background
    renderer.fill_rounded_rect(bar_rect, 4.0, theme::surface_elevated());

    // Fill
    let fill_width = (bar_rect.width * entry.progress).max(0.0);
    if fill_width > 0.0 {
        let fill_rect = Rect::new(bar_rect.x, bar_y, fill_width, bar_h);
        let color = match &entry.status {
            VaultStatus::Complete => theme::success(),
            VaultStatus::Failed(_) => theme::error_color(),
            _ => theme::accent(),
        };
        renderer.fill_rounded_rect(fill_rect, 4.0, color);
    }

    // Status text
    let status_text = match &entry.status {
        VaultStatus::Pending => "Waiting".to_string(),
        VaultStatus::Uploading => format!("{}%", (entry.progress * 100.0) as u32),
        VaultStatus::Complete => "Done".to_string(),
        VaultStatus::Failed(msg) => {
            let mut msg = msg.clone();
            if msg.len() > 30 {
                msg.truncate(30);
                msg.push_str("...");
            }
            format!("Error: {}", msg)
        }
    };
    renderer.draw_text_raw(
        &status_text,
        rect.x + 4.0,
        rect.y + 38.0,
        10.0,
        theme::text_muted(),
    );
}

fn format_file_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit_idx = 0;
    while size >= 1024.0 && unit_idx < UNITS.len() - 1 {
        size /= 1024.0;
        unit_idx += 1;
    }
    format!("{:.1} {}", size, UNITS[unit_idx])
}
