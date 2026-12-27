//! Virtualized workspace search results model and panel.
//!
//! Search results are grouped by file in first-seen order and rendered through a
//! flattened virtual row sequence (file headers plus match rows). Only rows in
//! the computed visible window are pushed as VDOM nodes and drawn, keeping node
//! count bounded even for thousands of matches.

use crate::theme;
use cvkg_core::ide::file_model::SearchMatch;
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{Rect, Renderer, TextHAlign, TextVAlign, View};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Query and raw matches backing a [`SearchResultsPanel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResultsModel {
    /// Text of the workspace search query, shown in the results header.
    pub query: String,
    /// Ordered matches returned by the host's search backend.
    pub matches: Vec<SearchMatch>,
}

/// Group `matches` by file path while preserving first-seen file order and the
/// order of matches within each file.
pub fn group_by_file(matches: &[SearchMatch]) -> Vec<(PathBuf, Vec<SearchMatch>)> {
    let mut groups: Vec<(PathBuf, Vec<SearchMatch>)> = Vec::new();
    let mut index: HashMap<PathBuf, usize> = HashMap::new();
    for m in matches {
        let group_idx = match index.get(&m.path) {
            Some(&i) => i,
            None => {
                let i = groups.len();
                index.insert(m.path.clone(), i);
                groups.push((m.path.clone(), Vec::new()));
                i
            }
        };
        groups[group_idx].1.push(m.clone());
    }
    groups
}

/// A flattened row in the virtual list: either a file header or a match line.
#[derive(Debug, Clone)]
enum Row<'a> {
    FileHeader {
        path: &'a Path,
        count: usize,
    },
    Match {
        path: &'a Path,
        line: u32,
        column: u32,
        text: &'a str,
        selected: bool,
    },
}

/// Text box that vertically centers a single line when paired with
/// `TextVAlign::Top`; shifting up by `1.22 * size` offsets the default
/// `rect.y + 0.8 * size` baseline so glyphs straddle the row's center.
fn centered_text_rect(row: Rect, size: f32) -> Rect {
    Rect::new(
        row.x,
        row.y + row.height * 0.5 - size * 1.22,
        row.width,
        row.height,
    )
}

/// Clip `text` to at most `max_chars` Unicode scalar values, appending `"…"`.
fn clip_chars(text: &str, max_chars: usize) -> String {
    let max_chars = max_chars.max(1);
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let prefix: String = text.chars().take(max_chars - 1).collect();
    format!("{prefix}…")
}

/// Clip `text` to approximately `max_width` pixels using a conservative glyph
/// width so path labels and snippets never spill past their column.
fn clip_to_width(text: &str, max_width: f32, size: f32) -> String {
    let approx_char_w = (size * 0.62).max(1.0);
    let max_chars = ((max_width / approx_char_w).floor() as usize).max(1);
    clip_chars(text, max_chars)
}

/// Find the first case-insensitive occurrence of `query` in `text`, returning
/// byte offsets into the **original** `text`.
///
/// Comparing per-character lowercased forms avoids the byte-offset mismatch
/// (and resulting UTF-8 slice panics) that occurs when `str::to_lowercase()`
/// expands a character such as `İ` into multiple bytes.
fn case_insensitive_span(text: &str, query: &str) -> Option<(usize, usize)> {
    let needle: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    if needle.is_empty() {
        return None;
    }
    let haystack: Vec<(usize, char)> = text.char_indices().collect();
    for start in 0..haystack.len() {
        if haystack.len() - start < needle.len() {
            break;
        }
        let matched = needle.iter().enumerate().all(|(k, qc)| {
            haystack[start + k]
                .1
                .to_lowercase()
                .eq(std::iter::once(*qc))
        });
        if matched {
            let end = haystack
                .get(start + needle.len())
                .map(|(byte, _)| *byte)
                .unwrap_or(text.len());
            return Some((haystack[start].0, end));
        }
    }
    None
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Virtualized workspace search results view.
///
/// `row_height` is the uniform height of match rows; file header rows use
/// `row_height` as well so the flattened list has uniform geometry and can use
/// [`compute_virtual_list_window`]. `selected` is the index of the highlighted
/// match row in flattened row order (headers are skipped in selection).
pub struct SearchResultsPanel {
    /// Query and matches displayed by this panel.
    pub model: SearchResultsModel,
    /// Uniform height of every flattened row in logical pixels.
    pub row_height: f32,
    /// Index of the selected flattened row.
    pub selected: usize,
}

impl View for SearchResultsPanel {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions_untranslated(rect, "SearchResultsPanel", Vec::new());
        renderer.push_clip_rect(rect);
        renderer.fill_rect(rect, theme::surface());

        let size = 12.0;
        let header_h = 26.0;
        let header = Rect::new(rect.x, rect.y, rect.width, header_h);
        renderer.fill_rect(header, theme::surface_elevated());
        renderer.fill_rect(
            Rect::new(rect.x, rect.y + header_h - 1.0, rect.width, 1.0),
            theme::border_strong(),
        );
        let file_count = group_by_file(&self.model.matches).len();
        let header_text = if self.model.matches.is_empty() {
            format!("Search: {} — No results", self.model.query)
        } else {
            format!(
                "Search: {} — {} matches in {} files",
                clip_chars(&self.model.query, 32),
                self.model.matches.len(),
                file_count
            )
        };
        renderer.draw_text(
            &clip_to_width(&header_text, rect.width - 16.0, 12.0),
            &centered_text_rect(
                Rect::new(rect.x + 8.0, rect.y, rect.width - 16.0, header_h),
                12.0,
            ),
            12.0,
            theme::text(),
            TextHAlign::Left,
            TextVAlign::Top,
        );

        let body = Rect::new(
            rect.x,
            rect.y + header_h,
            rect.width,
            (rect.height - header_h).max(0.0),
        );
        renderer.push_clip_rect(body);

        let groups = group_by_file(&self.model.matches);
        let mut rows: Vec<Row<'_>> = Vec::with_capacity(self.model.matches.len() + groups.len());
        for (path, file_matches) in &groups {
            rows.push(Row::FileHeader {
                path,
                count: file_matches.len(),
            });
            for m in file_matches {
                rows.push(Row::Match {
                    path,
                    line: m.line,
                    column: m.column,
                    text: &m.text,
                    selected: false,
                });
            }
        }
        if let Some(Row::Match { selected, .. }) = rows.get_mut(self.selected) {
            *selected = true;
        }

        let row_height = self.row_height.max(12.0);
        let window = compute_virtual_list_window(rows.len(), row_height, 0.0, body.height, 2);

        for row_idx in window.first_visible..window.last_visible {
            let y = body.y + row_idx as f32 * row_height;
            // Skip a partially scrolled-in row that would leave only a sliver
            // of background with no legible text at the viewport edge.
            if y + row_height * 0.75 > body.y + body.height {
                break;
            }
            let row_rect = Rect::new(body.x, y, body.width, row_height);
            match &rows[row_idx] {
                Row::FileHeader { path, count } => {
                    renderer.push_vnode_with_companions_untranslated(
                        Rect::new(
                            row_rect.x - rect.x,
                            row_rect.y - rect.y,
                            row_rect.width,
                            row_rect.height,
                        ),
                        "SearchFileHeader",
                        Vec::new(),
                    );
                    renderer.fill_rect(row_rect, theme::with_alpha(theme::accent(), 0.16));
                    renderer.fill_rect(
                        Rect::new(row_rect.x, row_rect.y, row_rect.width, 1.0),
                        theme::border_strong(),
                    );
                    renderer.draw_text(
                        &clip_to_width(
                            &format!("[F] {} ({count})", path.display()),
                            row_rect.width - 16.0,
                            12.0,
                        ),
                        &centered_text_rect(
                            Rect::new(
                                row_rect.x + 8.0,
                                row_rect.y,
                                row_rect.width - 16.0,
                                row_rect.height,
                            ),
                            12.0,
                        ),
                        12.0,
                        theme::text(),
                        TextHAlign::Left,
                        TextVAlign::Top,
                    );
                    renderer.pop_vnode();
                }
                Row::Match {
                    path,
                    line,
                    column,
                    text,
                    selected,
                } => {
                    renderer.push_vnode_with_companions_untranslated(
                        Rect::new(
                            row_rect.x - rect.x,
                            row_rect.y - rect.y,
                            row_rect.width,
                            row_rect.height,
                        ),
                        "SearchResultRow",
                        Vec::new(),
                    );
                    if *selected {
                        renderer.fill_rect(row_rect, theme::with_alpha(theme::accent(), 0.12));
                        renderer.fill_rect(
                            Rect::new(row_rect.x, row_rect.y, 2.0, row_rect.height),
                            theme::accent(),
                        );
                    }
                    let gutter_w = 74.0;
                    let loc = format!("{}:{}  ", line, column);
                    renderer.draw_text(
                        &loc,
                        &centered_text_rect(
                            Rect::new(
                                row_rect.x + 8.0,
                                row_rect.y,
                                gutter_w - 12.0,
                                row_rect.height,
                            ),
                            12.0,
                        ),
                        12.0,
                        theme::text_muted(),
                        TextHAlign::Right,
                        TextVAlign::Top,
                    );
                    let snippet_x = row_rect.x + gutter_w;
                    let snippet_w = (row_rect.width - gutter_w - 12.0).max(20.0);
                    // Highlight the matching query span with a colored background
                    // plus the surrounding text so status is not color-only.
                    let query = &self.model.query;
                    if !query.is_empty()
                        && let Some((start_byte, end_byte)) = case_insensitive_span(text, query)
                    {
                        let before_len = text[..start_byte].chars().count() as f32 * 7.2;
                        let match_len = text[start_byte..end_byte].chars().count() as f32 * 7.2;
                        let mark_x = snippet_x + before_len;
                        let mark = Rect::new(
                            mark_x,
                            row_rect.y + row_rect.height * 0.5 - size * 0.55,
                            match_len.min((snippet_x + snippet_w - mark_x).max(0.0)),
                            (size * 1.1).max(1.0),
                        );
                        renderer.fill_rect(mark, theme::with_alpha(theme::accent(), 0.24));
                    }
                    renderer.push_clip_rect(Rect::new(
                        snippet_x,
                        row_rect.y,
                        snippet_w,
                        row_rect.height,
                    ));
                    renderer.draw_text(
                        &clip_to_width(text, snippet_w, 12.0),
                        &centered_text_rect(
                            Rect::new(snippet_x, row_rect.y, snippet_w, row_rect.height),
                            12.0,
                        ),
                        12.0,
                        theme::text(),
                        TextHAlign::Left,
                        TextVAlign::Top,
                    );
                    renderer.pop_clip_rect();
                    let _ = path;
                    renderer.pop_vnode();
                }
            }
        }

        renderer.pop_clip_rect();
        renderer.pop_clip_rect();
        renderer.pop_vnode();
    }
}
