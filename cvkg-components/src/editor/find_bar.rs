//! In-document find/replace query model and find bar rendering.
//!
//! The pure query engine mirrors IDE find semantics: literal or regex patterns,
//! case sensitivity, whole-word boundaries, non-overlapping ordered spans with
//! 0-based line numbers, and replacement with either literal or capture-group
//! expansion. Rendering uses theme tokens only and pairs every state with text
//! or a glyph so status is never conveyed by color alone.

use crate::theme;
use cvkg_core::{Rect, Renderer, TextHAlign, TextVAlign, View};
use regex::{NoExpand, Regex, RegexBuilder};

/// Parameters describing an in-document find query.
///
/// `pattern` is always a string; `regex`, `case_sensitive`, and `whole_word`
/// select how [`find_matches`] interprets it. Whole-word wrapping is applied
/// around the (escaped when literal) pattern, so it works in both modes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindQuery {
    /// Text to search for, or a regex source when `regex` is true.
    pub pattern: String,
    /// Interpret `pattern` as a regular expression instead of literal text.
    pub regex: bool,
    /// Match case exactly; when false, a `(?i)` flag is prepended.
    pub case_sensitive: bool,
    /// Require word boundaries (`\b`) around matches.
    pub whole_word: bool,
}

impl Default for FindQuery {
    /// Empty literal, case-insensitive, non-whole-word query.
    fn default() -> Self {
        Self {
            pattern: String::new(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
        }
    }
}

/// One non-overlapping match of a [`FindQuery`] in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindMatch {
    /// Byte offset of the first matched byte.
    pub start: usize,
    /// Byte offset one past the last matched byte.
    pub end: usize,
    /// 0-based line number containing `start`.
    pub line: u32,
}

/// Compile `query` into a `regex::Regex` with the requested flags.
///
/// In literal mode the pattern is escaped with [`regex::escape`] so metacharacters
/// never change matching semantics; in regex mode the pattern is compiled as-is.
fn compile_query(query: &FindQuery) -> Result<Regex, String> {
    let base = if query.regex {
        query.pattern.clone()
    } else {
        regex::escape(&query.pattern)
    };
    let source = if query.whole_word {
        format!(r"\b(?:{base})\b")
    } else {
        base
    };
    RegexBuilder::new(&source)
        .case_insensitive(!query.case_sensitive)
        .build()
        .map_err(|e| format!("Invalid regex: {e}"))
}

/// Find all ordered, non-overlapping matches of `query` in `text`.
///
/// Returns `Ok(vec![])` for an empty pattern so an empty find bar never
/// highlights every inter-character boundary. Returns `Err("Invalid regex: …")`
/// when `query.regex` is true and the pattern fails to compile. `line` counts
/// `\n` bytes preceding each match, so CRLF line endings count correctly.
pub fn find_matches(text: &str, query: &FindQuery) -> Result<Vec<FindMatch>, String> {
    if query.pattern.is_empty() {
        return Ok(Vec::new());
    }
    let re = compile_query(query)?;
    let mut matches = Vec::new();
    let mut line: u32 = 0;
    let mut prev_end = 0;
    for m in re.find_iter(text) {
        line += text[prev_end..m.start()]
            .bytes()
            .filter(|&b| b == b'\n')
            .count() as u32;
        matches.push(FindMatch {
            start: m.start(),
            end: m.end(),
            line,
        });
        prev_end = m.end();
    }
    Ok(matches)
}

/// Replace every match of `query` in `text` with `replacement`.
///
/// In regex mode `$1`-style capture expansion is enabled. In literal mode the
/// pattern is escaped and the replacement is wrapped in [`NoExpand`] so `$`
/// and backslashes stay literal.
pub fn replace_all(text: &str, query: &FindQuery, replacement: &str) -> Result<String, String> {
    if query.pattern.is_empty() {
        return Ok(text.to_owned());
    }
    let re = compile_query(query)?;
    if query.regex {
        Ok(re.replace_all(text, replacement).into_owned())
    } else {
        Ok(re.replace_all(text, NoExpand(replacement)).into_owned())
    }
}

/// Clip `text` to approximately `max_width` pixels using a conservative
/// average glyph width so long patterns never spill out of the query field.
fn clip_to_width(text: &str, max_width: f32, size: f32) -> String {
    let approx_char_w = (size * 0.62).max(1.0);
    let max_chars = ((max_width / approx_char_w).floor() as usize).max(1);
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let clipped: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{clipped}…")
}

/// Text box that vertically centers a single line when paired with
/// `TextVAlign::Top`; `Renderer::draw_text` computes the baseline as
/// `rect.y + 0.8 * size`, so shifting the box up by `1.22 * size` centers the
/// glyph band inside `row` instead of hanging it below the row's bottom edge.
fn centered_text_rect(row: Rect, size: f32) -> Rect {
    Rect::new(
        row.x,
        row.y + row.height * 0.5 - size * 1.22,
        row.width,
        row.height,
    )
}

/// Draw a toggle chip with explicit text and a non-color bracket cue.
fn draw_toggle(renderer: &mut dyn Renderer, rect: Rect, label: &str, enabled: bool, size: f32) {
    if enabled {
        renderer.fill_rounded_rect(rect, 4.0, theme::with_alpha(theme::accent(), 0.18));
        renderer.stroke_rounded_rect(rect, 4.0, theme::accent(), 1.0);
    }
    let color = if enabled {
        theme::text()
    } else {
        theme::text_muted()
    };
    renderer.draw_text(
        label,
        &centered_text_rect(rect, size),
        size,
        color,
        TextHAlign::Center,
        TextVAlign::Top,
    );
}

/// Render the in-document find bar into `rect` (typically 44px tall).
///
/// Shows the query field, match counter (`"2 of 7"`), `[regex]` / `[Aa]` /
/// `[word]` toggles, a close button, and an inline error message when the
/// pattern is an invalid regex. All colors come from [`crate::theme`].
pub fn render_find_bar(
    renderer: &mut dyn Renderer,
    rect: Rect,
    query: &FindQuery,
    matches: &[FindMatch],
    active: usize,
) {
    renderer.push_clip_rect(rect);
    renderer.fill_rect(rect, theme::surface_elevated());
    renderer.fill_rect(
        Rect::new(rect.x, rect.y + rect.height - 1.0, rect.width, 1.0),
        theme::border_strong(),
    );

    let pad = 8.0;
    let size = 12.0;
    let mid_y = rect.y + rect.height * 0.5;
    let font_h = 20.0;

    // Left label with explicit text so the bar's purpose is never icon-only.
    let label_rect = Rect::new(rect.x + pad, rect.y, 40.0, rect.height);
    renderer.draw_text(
        "Find:",
        &centered_text_rect(label_rect, size),
        size,
        theme::text_muted(),
        TextHAlign::Left,
        TextVAlign::Top,
    );

    // Query field takes all remaining width after the visible counter, toggles,
    // and close button. On narrow widths the extras are hidden progressively so
    // the query field can never overlap them.
    let field_x = rect.x + pad + 44.0;
    let close_w = 28.0;
    let chip_widths = [50.0, 38.0, 50.0];
    let chip_gap = 3.0;
    let toggles_w: f32 = chip_widths.iter().sum::<f32>() + chip_gap * 2.0;
    let counter_w = 64.0;
    let close_x = rect.x + rect.width - close_w - pad;
    let show_toggles = rect.width >= 376.0;
    let show_counter = rect.width >= 300.0;
    let toggle_x = close_x - 8.0 - toggles_w;
    let counter_x = if show_toggles {
        toggle_x - counter_w - 4.0
    } else {
        close_x - 8.0 - counter_w
    };
    let field_limit_x = if show_counter {
        counter_x - 8.0
    } else {
        close_x - 8.0
    };
    let field_w = (field_limit_x - field_x).max(20.0);
    let field = Rect::new(field_x, rect.y + 6.0, field_w, rect.height - 12.0);
    renderer.fill_rounded_rect(field, 4.0, theme::surface_elevated());
    renderer.stroke_rounded_rect(field, 4.0, theme::input_border_focus(), 1.0);
    let display = if query.pattern.is_empty() {
        "(pattern)".to_owned()
    } else {
        clip_to_width(&query.pattern, field.width - 12.0, size)
    };
    renderer.draw_text(
        &display,
        &centered_text_rect(
            Rect::new(field.x + 6.0, field.y, field.width - 12.0, field.height),
            size,
        ),
        size,
        if query.pattern.is_empty() {
            theme::text_muted()
        } else {
            theme::text()
        },
        TextHAlign::Left,
        TextVAlign::Top,
    );

    // Match counter or inline regex error. Status always includes text.
    if show_counter {
        let counter = Rect::new(counter_x, rect.y, counter_w, rect.height);
        let regex_error = if query.regex {
            find_matches("", query).err()
        } else {
            None
        };
        let is_regex_error = regex_error.is_some();
        let (counter_text, counter_color) = if let Some(err) = regex_error {
            (
                clip_to_width(&err, counter.width, 10.0),
                theme::error_color(),
            )
        } else if matches.is_empty() {
            ("0 of 0".to_owned(), theme::text_muted())
        } else {
            let idx = active.min(matches.len().saturating_sub(1)) + 1;
            (format!("{idx} of {}", matches.len()), theme::text())
        };
        let counter_size = if is_regex_error { 10.0 } else { size };
        renderer.draw_text(
            &counter_text,
            &centered_text_rect(counter, counter_size),
            counter_size,
            counter_color,
            TextHAlign::Right,
            TextVAlign::Top,
        );
    }

    // Toggle chips with explicit text cues.
    if show_toggles {
        let chip_h = 22.0;
        let chip_y = mid_y - chip_h * 0.5;
        let mut chip_x = toggle_x;
        for ((&w, label), enabled) in chip_widths.iter().zip(["[regex]", "[Aa]", "[word]"]).zip([
            query.regex,
            query.case_sensitive,
            query.whole_word,
        ]) {
            draw_toggle(
                renderer,
                Rect::new(chip_x, chip_y, w, chip_h),
                label,
                enabled,
                size,
            );
            chip_x += w + chip_gap;
        }
    }

    // Close button with both glyph and accessible-style text cue.
    let close = Rect::new(close_x, rect.y + 8.0, close_w - 2.0, font_h + 4.0);
    renderer.fill_rounded_rect(close, 4.0, theme::surface_elevated());
    renderer.stroke_rounded_rect(close, 4.0, theme::border_strong(), 1.0);
    renderer.draw_text(
        "[x]",
        &centered_text_rect(close, size),
        size,
        theme::text_muted(),
        TextHAlign::Center,
        TextVAlign::Top,
    );
    renderer.pop_clip_rect();
}

/// [`View`] adapter for [`render_find_bar`].
pub struct FindBarView<'a> {
    /// Query being edited.
    pub query: &'a FindQuery,
    /// Matches currently highlighted in the document.
    pub matches: &'a [FindMatch],
    /// Index of the active match, clamped during rendering.
    pub active: usize,
}

impl View for FindBarView<'_> {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_find_bar(renderer, rect, self.query, self.matches, self.active);
    }
}
