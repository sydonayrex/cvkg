//! Formatted-display and diagnostic-annotation surface for rich spans.
//!
//! `RichTextEditor` intentionally does **not** mutate text: editing, selection,
//! and caret movement live in `TextEditor`. This view renders inline plain,
//! bold, italic, code, and link spans, and annotates matching lines with
//! squiggles from [`crate::ide_extras::linter_palette`] using an injectable
//! [`LinterColorScheme`], so hosts can display rich prose alongside canonical
//! linter diagnostics without coupling the two palettes.

use crate::ide_extras::linter_palette::{self, LinterColorScheme, role_from_severity};
use crate::theme;
use cvkg_core::ide::file_model::Diagnostic;
use cvkg_core::{Never, Rect, Renderer, View};

/// Formatting applied to a [`RichSpan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RichSpanKind {
    /// Unstyled body text.
    Plain,
    /// Heavier weight.
    Bold,
    /// Slanted emphasis.
    Italic,
    /// Inline code with themed background.
    Code,
    /// Hyperlink with underlined text and target.
    Link(String),
}

/// One formatted inline segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichSpan {
    /// Text content of the span.
    pub text: String,
    /// Formatting kind.
    pub kind: RichSpanKind,
}

/// Concatenate every span's text in order, returning the plain-text view.
pub fn spans_to_plain(spans: &[RichSpan]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

/// Approximate advance width of one character at `font` px.
#[inline]
fn char_advance(font: f32) -> f32 {
    font * 0.60
}

/// Render one span at `(x, y)` baseline, returning its advance width.
///
/// Bold uses a 0.6px overdraw to thicken strokes without a second font family;
/// italic shifts successive glyphs upward to suggest slant; code paints a
/// themed backing; links paint an underline. All colors come from [`crate::theme`].
fn draw_span(renderer: &mut dyn Renderer, span: &RichSpan, x: f32, y: f32, font: f32) -> f32 {
    let advance = char_advance(font);
    let width = span.text.chars().count() as f32 * advance;
    let text = theme::text();
    match &span.kind {
        RichSpanKind::Plain => {
            renderer.draw_text_raw(&span.text, x, y, font, text);
        }
        RichSpanKind::Bold => {
            renderer.draw_text_raw(&span.text, x, y, font, text);
            renderer.draw_text_raw(&span.text, x + 0.6, y, font, text);
        }
        RichSpanKind::Italic => {
            let mut cx = x;
            for (i, ch) in span.text.chars().enumerate() {
                renderer.draw_text_raw(
                    &ch.to_string(),
                    cx,
                    y - (i as f32 * 0.08).min(1.2),
                    font,
                    text,
                );
                cx += (renderer.measure_text(&ch.to_string(), font).0 * 0.9).max(advance * 0.35);
            }
        }
        RichSpanKind::Code => {
            renderer.fill_rect(
                Rect::new(x - 2.0, y - font, width + 4.0, font + 4.0),
                theme::code_bg(),
            );
            renderer.draw_text_raw(&span.text, x, y, font, theme::accent());
        }
        RichSpanKind::Link(_) => {
            renderer.draw_text_raw(&span.text, x, y, font, theme::accent());
            renderer.draw_line(x, y + 2.0, x + width, y + 2.0, theme::accent(), 1.0);
        }
    }
    width
}

/// Draw one wrapped chunk and its diagnostic squiggles, returning chunk width.
///
/// `Diagnostic.line` is 1-based while `line` is a 0-based display line, so the
/// conversion happens here; squiggles occupy a 3px strip below the glyphs and
/// match the chunk width exactly.
fn draw_chunk_and_diagnostics(
    renderer: &mut dyn Renderer,
    x: f32,
    y: f32,
    font: f32,
    line: usize,
    piece: &RichSpan,
    diagnostics: &[Diagnostic],
    scheme: &LinterColorScheme,
) -> f32 {
    let width = draw_span(renderer, piece, x, y, font);
    for d in diagnostics {
        if d.line.saturating_sub(1) as usize == line {
            let role = role_from_severity(d.severity.clone());
            let squiggle = Rect::new(x, y + font + 1.0, width, 3.0);
            linter_palette::draw_squiggle(renderer, squiggle, role, scheme);
        }
    }
    width
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Rich formatted prose with diagnostic squiggle annotations.
#[derive(Debug, Clone)]
pub struct RichTextEditor {
    /// Ordered inline spans.
    pub spans: Vec<RichSpan>,
    /// Diagnostics whose `line` selects the annotated display line.
    pub diagnostics: Vec<Diagnostic>,
    /// Injectable linter palette used for squiggle colors.
    pub scheme: LinterColorScheme,
    /// Draw a themed focus border when active.
    pub is_focused: bool,
}

impl View for RichTextEditor {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_clip_rect(rect);
        if self.is_focused {
            renderer.draw_line(
                rect.x,
                rect.y,
                rect.x + rect.width,
                rect.y,
                theme::focus_ring(),
                1.0,
            );
        }
        let font = 13.0;
        let line_height = 22.0;
        let pad_x = 8.0;
        let pad_y = 18.0;
        let mut x = rect.x + pad_x;
        let mut y = rect.y + pad_y;
        let max_x = rect.x + rect.width - pad_x;
        let mut line = 0usize;

        for span in &self.spans {
            let mut remaining = span.text.as_str();
            while !remaining.is_empty() {
                if let Some(pos) = remaining.find('\n') {
                    if pos > 0 {
                        let piece = RichSpan {
                            text: remaining[..pos].to_string(),
                            kind: span.kind.clone(),
                        };
                        draw_chunk_and_diagnostics(
                            renderer,
                            x,
                            y,
                            font,
                            line,
                            &piece,
                            &self.diagnostics,
                            &self.scheme,
                        );
                    }
                    x = rect.x + pad_x;
                    y += line_height;
                    line += 1;
                    remaining = &remaining[pos + 1..];
                    continue;
                }
                let fits = (max_x - x) / char_advance(font);
                let budget = ((fits.floor() as usize).max(1)).min(remaining.chars().count());
                let (chunk, rest) = remaining.split_at(
                    remaining
                        .char_indices()
                        .nth(budget)
                        .map(|(i, _)| i)
                        .unwrap_or(remaining.len()),
                );
                let piece = RichSpan {
                    text: chunk.to_string(),
                    kind: span.kind.clone(),
                };
                let width = draw_chunk_and_diagnostics(
                    renderer,
                    x,
                    y,
                    font,
                    line,
                    &piece,
                    &self.diagnostics,
                    &self.scheme,
                );
                x += width;
                remaining = rest;
                if !remaining.is_empty() {
                    x = rect.x + pad_x;
                    y += line_height;
                    line += 1;
                }
            }
        }
        renderer.pop_clip_rect();
    }
}
