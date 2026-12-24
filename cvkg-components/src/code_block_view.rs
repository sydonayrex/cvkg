//! Code block view with syntax highlighting.
//!
//! Renders a fenced-code style block with a language header, line numbers,
//! and per-span highlight colors provided by a [`HighlightProvider`].

use std::sync::Arc;

use cvkg_core::{Never, Rect, Renderer, Size, SizeProposal, View};

use crate::highlight::{self, HighlightProvider, HighlightRole, NoopHighlightProvider};
use crate::theme;

/// A read-only code block view with optional syntax highlighting.
#[derive(Clone)]
pub struct CodeBlockView {
    code: String,
    lang: String,
    provider: Arc<dyn HighlightProvider>,
}

impl CodeBlockView {
    /// Create a new code block view.
    ///
    /// `lang` is the language label shown in the header (for example `"rs"`).
    /// When absent, the label defaults to `"text"`.
    pub fn new(code: impl Into<String>, lang: Option<&str>) -> Self {
        let label = match lang {
            Some(value) if !value.trim().is_empty() => value.trim().to_string(),
            _ => "text".to_string(),
        };
        Self {
            code: code.into(),
            lang: label,
            provider: Arc::new(NoopHighlightProvider),
        }
    }

    /// Attach a syntax highlight provider.
    pub fn with_provider(mut self, provider: Arc<dyn HighlightProvider>) -> Self {
        self.provider = provider;
        self
    }

    /// Return the language label shown in the header.
    pub fn language_label(&self) -> &str {
        &self.lang
    }

    /// Return the raw code content.
    pub fn code(&self) -> &str {
        &self.code
    }

    fn line_count(&self) -> usize {
        if self.code.is_empty() {
            1
        } else {
            self.code.as_bytes().iter().filter(|&&b| b == b'\n').count() + 1
        }
    }
}

impl View for CodeBlockView {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "CodeBlockView");

        // Outer container.
        renderer.fill_rounded_rect(rect, 8.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let header_h = 28.0;
        let padding_x = 12.0;
        let padding_y = 10.0;
        let line_h = 18.0;
        let font_size = 13.0;

        // Header background strip.
        let header_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: header_h,
        };
        renderer.fill_rounded_rect(header_rect, 8.0, theme::surface());
        // Cover bottom corners of header so it looks like a top strip.
        let header_patch = Rect {
            x: rect.x,
            y: rect.y + header_h - 6.0,
            width: rect.width,
            height: 6.0,
        };
        renderer.fill_rounded_rect(header_patch, 0.0, theme::surface());

        // Language label.
        renderer.draw_text_raw(
            &self.lang,
            rect.x + padding_x,
            rect.y + (header_h - 12.0 * 1.2) * 0.5,
            12.0,
            theme::text_muted(),
        );

        // Divider line under header.
        let divider_y = rect.y + header_h;
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x,
                y: divider_y,
                width: rect.width,
                height: 1.0,
            },
            0.0,
            theme::border(),
        );

        // Prepare highlight spans.
        let spans = self.provider.spans(&self.code);

        // Line numbers gutter sizing.
        let line_count = self.line_count();
        let gutter_chars = digits(line_count);
        let gutter_w = (gutter_chars as f32 * 8.0) + 16.0;
        let code_x = rect.x + padding_x + gutter_w;
        let gutter_x = rect.x + padding_x;

        // Render lines.
        let mut line_index: usize = 0;
        let mut line_start: usize = 0;
        let bytes = self.code.as_bytes();
        let mut i: usize = 0;
        loop {
            let at_end = i >= bytes.len();
            let is_newline = !at_end && bytes[i] == b'\n';
            if is_newline || at_end {
                let line_end = i;
                let y = rect.y
                    + header_h
                    + padding_y
                    + (line_index as f32 * line_h)
                    + (line_h - font_size * 1.2).max(0.0) * 0.5;

                // Line number.
                let line_no = (line_index + 1).to_string();
                let line_no_x =
                    gutter_x + ((gutter_chars.saturating_sub(line_no.len())) as f32 * 8.0);
                renderer.draw_text_raw(&line_no, line_no_x, y, font_size, theme::text_muted());

                // Code segments with highlight colors.
                render_line_segments(
                    renderer, &self.code, line_start, line_end, code_x, y, font_size, &spans,
                );

                line_index += 1;
                if at_end {
                    break;
                }
                // Move past '\n'.
                i += 1;
                line_start = i;
                continue;
            }
            i += 1;
        }

        // Handle the case of an empty code string (render a single empty line number).
        if self.code.is_empty() {
            // already handled by loop (at_end on first iteration)
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let line_count = self.line_count();
        let header_h = 28.0;
        let padding_y = 10.0;
        let line_h = 18.0;
        let height = header_h + padding_y + (line_count as f32 * line_h) + padding_y;

        let max_line_chars = self
            .code
            .lines()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0);
        let gutter_w = (digits(line_count) as f32 * 8.0) + 16.0;
        let content_w = 12.0 + gutter_w + (max_line_chars as f32 * 8.0) + 12.0;
        let width = proposal.width.unwrap_or(content_w.max(160.0));

        Size { width, height }
    }
}

fn digits(mut n: usize) -> usize {
    if n == 0 {
        return 1;
    }
    let mut d = 0;
    while n > 0 {
        d += 1;
        n /= 10;
    }
    d
}

fn render_line_segments(
    renderer: &mut dyn Renderer,
    code: &str,
    line_start: usize,
    line_end: usize,
    x: f32,
    y: f32,
    font_size: f32,
    spans: &[(usize, usize, HighlightRole)],
) {
    if line_start >= line_end {
        return;
    }

    // Collect segments for this line: (byte_start, byte_end, role)
    let mut segments: Vec<(usize, usize, HighlightRole)> = Vec::new();
    for &(s, e, role) in spans.iter() {
        if e <= line_start || s >= line_end {
            continue;
        }
        let seg_start = s.max(line_start);
        let seg_end = e.min(line_end);
        if seg_start < seg_end {
            segments.push((seg_start, seg_end, role));
        }
    }
    segments.sort_by_key(|(s, _, _)| *s);

    let mut cursor = line_start;
    let mut pen_x = x;
    let char_w = 7.8_f32;

    for (seg_start, seg_end, role) in segments {
        if seg_start > cursor {
            // Gap before this segment: render as normal.
            pen_x = draw_text_span(
                renderer,
                code,
                cursor,
                seg_start,
                pen_x,
                y,
                font_size,
                highlight::role_color(HighlightRole::Normal),
                char_w,
            );
        }
        if seg_end > cursor {
            let draw_start = seg_start.max(cursor);
            pen_x = draw_text_span(
                renderer,
                code,
                draw_start,
                seg_end,
                pen_x,
                y,
                font_size,
                highlight::role_color(role),
                char_w,
            );
            cursor = seg_end;
        }
    }

    // Trailing gap.
    if cursor < line_end {
        let _ = draw_text_span(
            renderer,
            code,
            cursor,
            line_end,
            pen_x,
            y,
            font_size,
            highlight::role_color(HighlightRole::Normal),
            char_w,
        );
    }
}

fn span_width(code: &str, start: usize, end: usize, char_w: f32) -> f32 {
    let Some(segment) = code.get(start..end) else {
        return (end.saturating_sub(start) as f32) * char_w;
    };
    if segment.contains('\t') {
        segment.replace('\t', "    ").chars().count() as f32 * char_w
    } else {
        segment.chars().count() as f32 * char_w
    }
}

fn draw_text_span(
    renderer: &mut dyn Renderer,
    code: &str,
    start: usize,
    end: usize,
    x: f32,
    y: f32,
    font_size: f32,
    color: [f32; 4],
    char_w: f32,
) -> f32 {
    if start >= end || end > code.len() {
        return x + span_width(code, start, end.min(code.len()), char_w);
    }
    let Some(segment) = code.get(start..end) else {
        // Invalid UTF-8 boundary from provider: keep layout in sync.
        return x + span_width(code, start, end, char_w);
    };
    if segment.is_empty() {
        return x;
    }
    // Avoid rendering tab control issues by expanding tabs.
    if segment.contains('\t') {
        let expanded = segment.replace('\t', "    ");
        let width = expanded.chars().count() as f32 * char_w;
        renderer.draw_text_raw(&expanded, x, y, font_size, color);
        return x + width;
    }
    let width = segment.chars().count() as f32 * char_w;
    renderer.draw_text_raw(segment, x, y, font_size, color);
    x + width
}
