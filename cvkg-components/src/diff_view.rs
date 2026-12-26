//! Unified diff view component.
//!
//! Renders a [`DiffDocument`] as a stacked, read-only diff view with file
//! headers, hunk headers, and per-line add/remove/context styling.

use cvkg_core::{Never, Rect, Renderer, Size, SizeProposal, View};

use crate::diff::{DiffDocument, DiffLine, DiffLineKind, FileStatus};
use crate::theme;

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A design-system component that renders a unified diff document.
///
/// The view is intentionally simple: files and hunks are laid out vertically
/// with line numbers, change markers, and theme-driven colors.
#[derive(Debug, Clone)]
pub struct DiffView {
    doc: DiffDocument,
}

impl DiffView {
    /// Create a diff view from a parsed diff document.
    pub fn new(doc: DiffDocument) -> Self {
        Self { doc }
    }

    /// Number of files in the rendered document.
    pub fn file_count(&self) -> usize {
        self.doc.files.len()
    }

    /// Borrow the underlying diff document.
    pub fn document(&self) -> &DiffDocument {
        &self.doc
    }

    fn line_count(&self) -> usize {
        let mut total: usize = 0;
        for file in &self.doc.files {
            // file header
            total = total.saturating_add(1);
            for hunk in &file.hunks {
                // hunk header
                total = total.saturating_add(1);
                total = total.saturating_add(hunk.lines.len());
            }
            // spacer line between files
            total = total.saturating_add(1);
        }
        if total == 0 { 1 } else { total }
    }
}

/// Apply an alpha value to a theme color, preserving its RGB channels.
fn with_alpha(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], alpha]
}

fn file_status_label(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Added => "added",
        FileStatus::Modified => "modified",
        FileStatus::Deleted => "deleted",
        FileStatus::Renamed => "renamed",
        FileStatus::Copied => "copied",
    }
}

fn line_marker(kind: DiffLineKind) -> &'static str {
    match kind {
        DiffLineKind::Context => " ",
        DiffLineKind::Add => "+",
        DiffLineKind::Remove => "-",
    }
}

fn line_text_color(kind: DiffLineKind) -> [f32; 4] {
    match kind {
        DiffLineKind::Context => theme::text(),
        DiffLineKind::Add => theme::success(),
        DiffLineKind::Remove => theme::error_color(),
    }
}

fn line_bg(kind: DiffLineKind) -> Option<[f32; 4]> {
    match kind {
        DiffLineKind::Context => None,
        DiffLineKind::Add => Some(with_alpha(theme::success(), 0.12)),
        DiffLineKind::Remove => Some(with_alpha(theme::error_color(), 0.12)),
    }
}

fn format_line_no(value: Option<u32>) -> String {
    match value {
        Some(n) => n.to_string(),
        None => String::new(),
    }
}

fn format_line_prefix(line: &DiffLine) -> String {
    let old = format_line_no(line.old_no);
    let new = format_line_no(line.new_no);
    // Fixed-width-ish columns: old (4) + space + new (4) + space + marker
    format!("{old:>4} {new:>4} {}", line_marker(line.kind))
}

impl View for DiffView {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DiffView");

        // Outer container.
        renderer.fill_rounded_rect(rect, 8.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let padding_x = 12.0;
        let padding_y = 10.0;
        let line_h = 18.0;
        let font_size = 13.0;
        let mut y = rect.y + padding_y;

        if self.doc.files.is_empty() {
            renderer.draw_text_raw(
                "No changes",
                rect.x + padding_x,
                y + 13.0,
                font_size,
                theme::text_muted(),
            );
            renderer.pop_vnode();
            return;
        }

        let content_x = rect.x + padding_x;
        let content_w = if rect.width > padding_x * 2.0 {
            rect.width - padding_x * 2.0
        } else {
            rect.width
        };

        for file in &self.doc.files {
            // File header.
            let header_rect = Rect {
                x: rect.x + 1.0,
                y,
                width: if rect.width > 2.0 {
                    rect.width - 2.0
                } else {
                    rect.width
                },
                height: line_h,
            };
            renderer.fill_rounded_rect(header_rect, 4.0, theme::surface());

            let file_label = if !file.new_path.is_empty() && file.new_path != "/dev/null" {
                file.new_path.as_str()
            } else {
                file.old_path.as_str()
            };
            let header = format!("{} ({})", file_label, file_status_label(file.status));
            renderer.draw_text_raw(
                &header,
                content_x,
                y + (line_h - font_size * 1.2).max(0.0) * 0.5,
                font_size,
                theme::accent(),
            );
            y += line_h;

            for hunk in &file.hunks {
                // Hunk header.
                let hunk_rect = Rect {
                    x: rect.x + 1.0,
                    y,
                    width: if rect.width > 2.0 {
                        rect.width - 2.0
                    } else {
                        rect.width
                    },
                    height: line_h,
                };
                renderer.fill_rounded_rect(hunk_rect, 0.0, with_alpha(theme::accent(), 0.08));
                renderer.draw_text_raw(
                    &hunk.header,
                    content_x,
                    y + (line_h - 12.0 * 1.2).max(0.0) * 0.5,
                    12.0,
                    theme::text_muted(),
                );
                y += line_h;

                for line in &hunk.lines {
                    if let Some(bg) = line_bg(line.kind) {
                        let row_rect = Rect {
                            x: rect.x + 1.0,
                            y,
                            width: if rect.width > 2.0 {
                                rect.width - 2.0
                            } else {
                                rect.width
                            },
                            height: line_h,
                        };
                        renderer.fill_rounded_rect(row_rect, 0.0, bg);
                    }

                    let prefix = format_line_prefix(line);
                    let text_color = line_text_color(line.kind);
                    // Draw prefix (line numbers + marker) in muted color.
                    let row_text_y = y + (line_h - font_size * 1.2).max(0.0) * 0.5;
                    renderer.draw_text_raw(
                        &prefix,
                        content_x,
                        row_text_y,
                        font_size,
                        theme::text_muted(),
                    );

                    // Draw content after prefix. Approximate prefix width by char count.
                    let prefix_chars = prefix.chars().count() as f32;
                    let approx_char_w = font_size * 0.6;
                    let text_x = content_x + prefix_chars * approx_char_w + 8.0;
                    renderer.draw_text_raw(&line.text, text_x, row_text_y, font_size, text_color);

                    // Keep a small right margin guard; content is clipped by renderer if needed.
                    let _ = content_w;
                    y += line_h;

                    // Stop rendering if we run past the allotted rect.
                    if y > rect.y + rect.height - padding_y {
                        renderer.pop_vnode();
                        return;
                    }
                }
            }

            // Spacer between files.
            y += line_h * 0.5;
            if y > rect.y + rect.height - padding_y {
                break;
            }
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let line_h = 18.0;
        let padding_y = 10.0;
        let rows = self.line_count() as f32;
        let desired_h = padding_y * 2.0 + rows * line_h;
        let w = proposal.width.unwrap_or(640.0);
        let h = proposal.height.unwrap_or(desired_h);
        Size {
            width: w,
            height: h,
        }
    }
}
