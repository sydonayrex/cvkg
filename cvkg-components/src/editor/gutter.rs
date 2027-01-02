//! Gutter geometry and pure editor decoration model for line numbers, markers,
//! and fold arrows.
//!
//! All colors are resolved through [`crate::theme`] so the decoration layer
//! adapts to light, dark, and custom themes without hardcoded palettes.

use crate::theme;
use cvkg_core::ide::file_model::{Breakpoint, Diagnostic, DiagnosticSeverity};
use cvkg_core::{Rect, Renderer};

/// Category of a per-line editor decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecorationKind {
    /// Enabled breakpoint on this line.
    Breakpoint,
    /// Error diagnostic marker.
    Error,
    /// Warning diagnostic marker.
    Warning,
    /// Information / hint diagnostic marker.
    Info,
    /// Modified file marker (git).
    GitModified,
    /// Added file marker (git).
    GitAdded,
    /// Folded region indicator.
    FoldClosed,
    /// Expandable fold indicator.
    FoldOpen,
}

/// A decoration attached to a 1-based or 0-based line index (caller convention:
/// 0-based to match editor line indices).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorDecoration {
    /// Zero-based line index.
    pub line: u32,
    /// Decoration category.
    pub kind: DecorationKind,
}

/// Convert a diagnostic into a gutter decoration.
///
/// [`Diagnostic::line`] is 1-based while [`EditorDecoration::line`] is 0-based,
/// so subtract one (saturating at zero for a missing/invalid line). `Error` and
/// `Warning` keep their severity; `Info` and `Hint` both map to
/// [`DecorationKind::Info`].
pub fn decoration_from_diagnostic(d: &Diagnostic) -> EditorDecoration {
    let kind = match d.severity {
        DiagnosticSeverity::Error => DecorationKind::Error,
        DiagnosticSeverity::Warning => DecorationKind::Warning,
        DiagnosticSeverity::Info | DiagnosticSeverity::Hint => DecorationKind::Info,
    };
    EditorDecoration {
        line: d.line.saturating_sub(1),
        kind,
    }
}

/// Convert a breakpoint into a gutter decoration. Callers filter `enabled`.
///
/// [`Breakpoint::line`] is 1-based; convert to the 0-based gutter row index.
pub fn decoration_from_breakpoint(b: &Breakpoint) -> EditorDecoration {
    EditorDecoration {
        line: b.line.saturating_sub(1),
        kind: DecorationKind::Breakpoint,
    }
}

/// Layout and feature switches for the editor gutter.
///
/// `width` is a **minimum** width: [`gutter_width`] grows it so line numbers
/// at high line counts never clip.
#[derive(Debug, Clone, PartialEq)]
pub struct GutterConfig {
    /// Minimum gutter width in pixels.
    pub width: f32,
    /// Draw right-aligned line numbers.
    pub show_line_numbers: bool,
    /// Draw fold triangles.
    pub show_fold_arrows: bool,
    /// Draw vertical indent guides in the code area.
    pub show_indent_guides: bool,
    /// Tint the active line band.
    pub show_active_line: bool,
    /// Highlight the matching bracket pair around the caret.
    pub bracket_matching: bool,
    /// Wrap long lines instead of clipping horizontally.
    pub word_wrap: bool,
}

impl Default for GutterConfig {
    fn default() -> Self {
        Self {
            width: 56.0,
            show_line_numbers: true,
            show_fold_arrows: true,
            show_indent_guides: true,
            show_active_line: true,
            bracket_matching: true,
            word_wrap: false,
        }
    }
}

impl GutterConfig {
    /// Override the minimum gutter width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Toggle line numbers.
    pub fn line_numbers(mut self, enabled: bool) -> Self {
        self.show_line_numbers = enabled;
        self
    }

    /// Toggle fold arrows.
    pub fn fold_arrows(mut self, enabled: bool) -> Self {
        self.show_fold_arrows = enabled;
        self
    }

    /// Toggle indent guides.
    pub fn indent_guides(mut self, enabled: bool) -> Self {
        self.show_indent_guides = enabled;
        self
    }

    /// Toggle the active-line band.
    pub fn active_line(mut self, enabled: bool) -> Self {
        self.show_active_line = enabled;
        self
    }

    /// Toggle bracket matching.
    pub fn bracket_matching(mut self, enabled: bool) -> Self {
        self.bracket_matching = enabled;
        self
    }

    /// Toggle word wrap.
    pub fn word_wrap(mut self, enabled: bool) -> Self {
        self.word_wrap = enabled;
        self
    }
}

/// Effective gutter width for `line_count` lines.
///
/// Contract: at least `config.width`, and wide enough for the decimal digit
/// count of `line_count.max(1)` plus fold arrow and right padding.
pub fn gutter_width(config: &GutterConfig, line_count: usize) -> f32 {
    let digits = line_count.max(1).to_string().len();
    config.width.max(24.0 + digits as f32 * 9.0 + 16.0)
}

/// Bounding rect of the highlighted active line inside the code area.
pub fn active_line_rect(
    rect: Rect,
    gutter: f32,
    line_height: f32,
    active_line: u32,
    scroll_offset: u32,
) -> Rect {
    let row = active_line.saturating_sub(scroll_offset) as f32;
    Rect {
        x: rect.x + gutter,
        y: rect.y + row * line_height,
        width: (rect.width - gutter).max(0.0),
        height: line_height,
    }
}

/// Find the matching bracket pair adjacent to `cursor` (byte offset).
///
/// Scans `text` with a stack over `'('`, `'['`, `'{'` and their closers while
/// skipping double-quoted strings, single-quoted char literals, `//...\n` line
/// comments, and `/*...*/` block comments. Returns the byte offsets of the
/// outer `(open, close)` pair when `cursor` sits directly before or after
/// either bracket; otherwise `None`.
pub fn matching_brackets(text: &str, cursor: usize) -> Option<(usize, usize)> {
    let cursor = cursor.min(text.len());
    let bytes = text.as_bytes();
    let mut stack: Vec<(u8, usize)> = Vec::new();
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            quote @ (b'"' | b'\'') => {
                i += 1;
                while i < bytes.len() {
                    if bytes[i] == b'\\' {
                        i += 2;
                        continue;
                    }
                    if bytes[i] == quote {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(bytes.len());
                continue;
            }
            b'(' | b'[' | b'{' => stack.push((bytes[i], i)),
            b')' | b']' | b'}' => {
                let expected = match bytes[i] {
                    b')' => b'(',
                    b']' => b'[',
                    _ => b'{',
                };
                if stack.last().is_some_and(|&(open, _)| open == expected)
                    && let Some((_, open_idx)) = stack.pop()
                {
                    pairs.push((open_idx, i));
                } else {
                    stack.clear();
                }
            }
            _ => {}
        }
        i += 1;
    }
    pairs.into_iter().find(|&(open, close)| {
        cursor == open || cursor == open + 1 || cursor == close || cursor == close + 1
    })
}

fn marker_color(kind: DecorationKind) -> [f32; 4] {
    match kind {
        DecorationKind::Breakpoint => theme::error_color(),
        DecorationKind::Error => theme::error_color(),
        DecorationKind::Warning => theme::warning(),
        DecorationKind::Info => theme::info(),
        DecorationKind::GitModified => theme::warning(),
        DecorationKind::GitAdded => theme::success(),
        DecorationKind::FoldClosed | DecorationKind::FoldOpen => theme::text_muted(),
    }
}

fn marker_glyph(kind: DecorationKind) -> &'static str {
    match kind {
        DecorationKind::Breakpoint => "●",
        DecorationKind::Error => "E",
        DecorationKind::Warning => "W",
        DecorationKind::Info => "I",
        DecorationKind::GitModified => "M",
        DecorationKind::GitAdded => "A",
        DecorationKind::FoldClosed => ">",
        DecorationKind::FoldOpen => "v",
    }
}

/// Render the gutter strip: background, active-line band, fold arrows,
/// right-aligned line numbers, and per-line decoration glyphs.
///
/// All drawing is clipped to `rect` by the caller; row height is 18.0 to match
/// `TextEditor`.
pub fn render_gutter(
    renderer: &mut dyn Renderer,
    rect: Rect,
    scroll_offset: u32,
    line_count: usize,
    active_line: u32,
    decorations: &[EditorDecoration],
    config: &GutterConfig,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let line_h = 18.0f32;
    let bg = theme::code_bg();
    renderer.fill_rect(rect, [bg[0], bg[1], bg[2], 1.0]);

    if config.show_active_line && active_line >= scroll_offset {
        let row = (active_line - scroll_offset) as f32;
        let y = rect.y + row * line_h;
        if y + line_h > rect.y && y < rect.y + rect.height {
            let hover = theme::hover();
            renderer.fill_rect(
                Rect {
                    x: rect.x,
                    y: y.max(rect.y),
                    width: rect.width,
                    height: (y + line_h).min(rect.y + rect.height) - y.max(rect.y),
                },
                [hover[0], hover[1], hover[2], 0.55],
            );
        }
    }

    let visible = (rect.height / line_h).ceil() as usize;
    let start = scroll_offset as usize;
    let end = (start + visible).min(line_count);
    let gutter_font_size = crate::theme::font_scale(11.0);
    let code_font_size = crate::theme::font_scale(13.0);
    // Align 11px gutter glyphs vertically with 13px code drawn at `y + 3.0`.
    let text_y_off = 3.0 + (code_font_size - gutter_font_size) * 0.5;
    let num_w = renderer
        .measure_text(&line_count.to_string(), gutter_font_size)
        .0;
    let muted = theme::text_muted();
    let accent = theme::accent();

    for line_idx in start..end {
        let y = rect.y + (line_idx - start) as f32 * line_h;
        let row_rect = Rect {
            x: rect.x,
            y,
            width: rect.width,
            height: line_h,
        };

        if config.show_fold_arrows {
            let tri_color = if line_idx == active_line as usize {
                accent
            } else {
                muted
            };
            renderer.draw_text_raw(
                ">",
                rect.x + 4.0,
                y + text_y_off,
                gutter_font_size,
                tri_color,
            );
        }

        for (marker_slot, dec) in decorations
            .iter()
            .filter(|d| d.line as usize == line_idx && d.kind != DecorationKind::FoldOpen)
            .enumerate()
        {
            // Multiple markers on one line are laid out left-to-right in 11px
            // slots so they never paint over one another; stop before the
            // right-aligned line number column.
            let marker_x = rect.x + 16.0 + marker_slot as f32 * 11.0;
            if marker_x + 10.0 > rect.x + rect.width - 14.0 {
                break;
            }
            let color = marker_color(dec.kind);
            if dec.kind == DecorationKind::Breakpoint {
                renderer.fill_ellipse(
                    Rect {
                        x: marker_x,
                        y: y + 6.0,
                        width: 6.0,
                        height: 6.0,
                    },
                    color,
                );
            } else {
                renderer.draw_text_raw(
                    marker_glyph(dec.kind),
                    marker_x,
                    y + text_y_off,
                    gutter_font_size,
                    color,
                );
            }
        }

        if config.show_line_numbers {
            let num = (line_idx + 1).to_string();
            let w = renderer.measure_text(&num, gutter_font_size).0.max(num_w);
            let text_color = if line_idx == active_line as usize {
                theme::text()
            } else {
                muted
            };
            renderer.draw_text_raw(
                &num,
                rect.x + rect.width - 8.0 - w,
                y + text_y_off,
                gutter_font_size,
                text_color,
            );
        }
        let _ = row_rect;
    }
}
