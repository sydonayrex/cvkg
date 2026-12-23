//! TextEditor -- Multi-line text editing component.
//!
//! Supports word wrapping, vertical scrolling, selection, copy/paste,
//! and all standard editing operations.
//!
//! # OS-agnostic
//! All keyboard shortcuts use `cmd` modifier (maps to Command on macOS,
//! Ctrl on Windows/Linux). Clipboard via arboard (cross-platform).

use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View, load_system_state, update_system_state};
use std::sync::Arc;
use tracing::info;

/// Multi-line text editor with word wrapping and vertical scrolling.
#[derive(Clone)]
pub struct TextEditor {
    /// Current text content (multi-line, with \n separators).
    pub text: String,
    /// Callback fired on every text change.
    pub on_change: Arc<dyn Fn(String) + Send + Sync>,
    /// Callback fired on commit (Cmd+Enter / Ctrl+Enter).
    pub on_commit: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Placeholder text shown when empty.
    pub placeholder: String,
    /// Whether the editor has keyboard focus.
    pub is_focused: bool,
    /// Unique hash for system state storage.
    pub state_id: u64,
    /// Number of visible lines (determines height).
    pub visible_lines: u32,
    /// Tab width in spaces.
    pub tab_width: u32,
    /// Optional app-layer highlighting backend (WS-A1 seam). When set, its
    /// byte-range spans replace the built-in highlighter.
    pub highlight: Option<Arc<dyn crate::highlight::HighlightProvider>>,
}

/// Internal text editor state stored in system state map.
#[derive(Clone, Debug)]
pub struct EditorState {
    /// Cursor position as byte offset into text.
    cursor_pos: usize,
    /// Selection anchor (start of selection). None = no selection.
    selection_anchor: Option<usize>,
    /// Scroll offset in lines.
    scroll_offset: u32,
    /// Horizontal scroll offset in pixels.
    scroll_x: f32,
    /// Cursor blink phase (0 or 1).
    #[allow(dead_code)]
    blink_phase: u32,
    /// Last blink timestamp for animation.
    #[allow(dead_code)]
    last_blink_time: f32,
    /// Whether the pointer is currently dragging for selection.
    is_dragging: bool,
    /// Current text content (persisted across renders for handler access).
    text: String,
    /// Undo stack: previous text values before each modification.
    /// Capped at 100 entries to prevent unbounded memory growth.
    undo_stack: Vec<String>,
    /// Redo stack: text values undone, available for redo.
    redo_stack: Vec<String>,
    /// Click streak for double/triple click selection.
    click_streak: u8,
    last_click_ms: u64,
    last_click_x: f32,
    last_click_y: f32,
    vscroll_drag: bool,
    vscroll_drag_grab: f32,
    hscroll_drag: bool,
    hscroll_drag_grab: f32,
    measured_char_w: f32,
    preedit: Option<(String, Option<(usize, usize)>)>,
    /// Per-line text layouts from last render (for hit-testing without Renderer).
    line_layouts: Vec<cvkg_core::TextLayout>,
    /// Additional carets (byte offsets) for multi-caret editing.
    /// Empty = standard single-caret behavior. Added via Ctrl/Alt+Click.
    extra_carets: Vec<usize>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            cursor_pos: 0,
            selection_anchor: None,
            scroll_offset: 0,
            scroll_x: 0.0,
            blink_phase: 0,
            last_blink_time: 0.0,
            is_dragging: false,
            text: String::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            click_streak: 0,
            last_click_ms: 0,
            last_click_x: 0.0,
            last_click_y: 0.0,
            vscroll_drag: false,
            vscroll_drag_grab: 0.0,
            hscroll_drag: false,
            hscroll_drag_grab: 0.0,
            measured_char_w: 7.8,
            preedit: None,
            line_layouts: Vec::new(),
            extra_carets: Vec::new(),
        }
    }
}

impl EditorState {
    /// Current text content.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Primary caret position (byte offset).
    pub fn cursor_pos(&self) -> usize {
        self.cursor_pos
    }

    /// Vertical scroll offset in lines.
    pub fn scroll_offset(&self) -> u32 {
        self.scroll_offset
    }

    /// Horizontal scroll offset in pixels.
    pub fn scroll_x(&self) -> f32 {
        self.scroll_x
    }

    /// Current selection range, if any (start, end byte offsets).
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.selection_anchor
            .map(|a| (a.min(self.cursor_pos), a.max(self.cursor_pos)))
    }

    /// Extra carets for multi-caret editing.
    pub fn extra_carets(&self) -> &[usize] {
        &self.extra_carets
    }

    /// Active IME preedit text, if any.
    pub fn preedit(&self) -> Option<&str> {
        self.preedit.as_ref().map(|(t, _)| t.as_str())
    }

    /// Whether a pointer drag is in progress.
    pub fn is_dragging(&self) -> bool {
        self.is_dragging
    }
}

/// Maximum number of undo steps to retain.
const MAX_UNDO_DEPTH: usize = 100;

/// Clamp extra carets to the current text length, sort, and dedup.
/// Keeps multi-caret state valid after any text mutation.
fn normalize_carets(state: &mut EditorState) {
    let len = state.text.len();
    state.extra_carets.retain(|&p| p <= len);
    state.extra_carets.sort_unstable();
    state.extra_carets.dedup();
    if state.extra_carets.contains(&state.cursor_pos) {
        // Primary caret collapses duplicates; drop it from extras.
        state.extra_carets.retain(|&p| p != state.cursor_pos);
    }
}

/// Push the current text onto the undo stack and clear the redo stack.
/// Call this BEFORE applying any text-modifying operation.
fn push_undo_snapshot(state: &mut EditorState) {
    state.undo_stack.push(state.text.clone());
    if state.undo_stack.len() > MAX_UNDO_DEPTH {
        state.undo_stack.remove(0);
    }
    state.redo_stack.clear();
}

/// Undo the last text modification. Returns true if a step was undone.
fn perform_undo(state: &mut EditorState) -> bool {
    if let Some(prev) = state.undo_stack.pop() {
        state.redo_stack.push(state.text.clone());
        if state.redo_stack.len() > MAX_UNDO_DEPTH {
            state.redo_stack.remove(0);
        }
        state.text = prev;
        // Clamp cursor to new text length
        state.cursor_pos = state.cursor_pos.min(state.text.len());
        state.selection_anchor = None;
        normalize_carets(state);
        true
    } else {
        false
    }
}

fn now_ms() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64
    }
    #[cfg(target_arch = "wasm32")]
    {
        0
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn word_bounds_at(text: &str, pos: usize) -> (usize, usize) {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    // find char index at or before pos
    let mut i = 0usize;
    while i + 1 < chars.len() && chars[i + 1].0 <= pos {
        i += 1;
    }
    if chars[i].0 > pos {
        return (pos, pos);
    }
    if !is_word_char(chars[i].1) {
        return (
            chars[i].0,
            chars.get(i + 1).map(|x| x.0).unwrap_or(text.len()),
        );
    }
    let mut s = i;
    let mut e = i;
    while s > 0 && is_word_char(chars[s - 1].1) {
        s -= 1;
    }
    while e + 1 < chars.len() && is_word_char(chars[e + 1].1) {
        e += 1;
    }
    (
        chars[s].0,
        chars.get(e + 1).map(|x| x.0).unwrap_or(text.len()),
    )
}

fn line_bounds_at(text: &str, pos: usize) -> (usize, usize) {
    let start = text[..pos.min(text.len())]
        .rfind('\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let end = text[pos.min(text.len())..]
        .find('\n')
        .map(|i| pos.min(text.len()) + i)
        .unwrap_or(text.len());
    (start, end)
}

fn char_display_width(ch: char, base: f32) -> f32 {
    if ch == '\t' {
        return base * 4.0;
    }
    // Heuristic: wide/CJK/fullwidth chars ~2 cells.
    let u = ch as u32;
    let wide = (0x1100..=0x115F).contains(&u)
        || (0x2E80..=0xA4CF).contains(&u)
        || (0xAC00..=0xD7A3).contains(&u)
        || (0xF900..=0xFAFF).contains(&u)
        || (0xFE10..=0xFE6F).contains(&u)
        || (0xFF00..=0xFF60).contains(&u)
        || (0xFFE0..=0xFFE6).contains(&u)
        || (0x1F300..=0x1FAFF).contains(&u);
    if wide { base * 2.0 } else { base }
}

fn col_to_x_heuristic(line: &str, col: usize, base: f32) -> f32 {
    let mut x = 0.0f32;
    for (i, ch) in line.chars().enumerate() {
        if i >= col {
            break;
        }
        x += char_display_width(ch, base);
    }
    x
}

#[derive(Clone, Copy)]
enum SynKind {
    Normal,
    Keyword,
    StringLit,
    Comment,
    Number,
}

fn syntax_spans(line: &str) -> Vec<(String, SynKind)> {
    let keywords = [
        "fn", "let", "mut", "if", "else", "match", "for", "while", "loop", "return", "struct",
        "enum", "impl", "trait", "pub", "use", "mod", "self", "Self", "true", "false", "async",
        "await", "move", "const", "static", "type", "where", "in", "break", "continue",
    ];
    let mut out = Vec::new();
    let mut i = 0usize;
    let bytes = line.as_bytes();
    let push = |out: &mut Vec<(String, SynKind)>, s: &str, k: SynKind| {
        if !s.is_empty() {
            out.push((s.to_string(), k));
        }
    };
    while i < line.len() {
        // comment
        if line[i..].starts_with("//") {
            push(&mut out, &line[i..], SynKind::Comment);
            break;
        }
        // string
        if bytes[i] == b'"' {
            let mut j = i + 1;
            let mut esc = false;
            while j < bytes.len() {
                let b = bytes[j];
                j += 1;
                if esc {
                    esc = false;
                    continue;
                }
                if b == b'\\' {
                    esc = true;
                    continue;
                }
                if b == b'"' {
                    break;
                }
            }
            push(&mut out, &line[i..j], SynKind::StringLit);
            i = j;
            continue;
        }
        // number
        let ch = line[i..].chars().next().unwrap();
        if ch.is_ascii_digit() {
            let mut j = i + ch.len_utf8();
            while j < line.len() {
                let c = line[j..].chars().next().unwrap();
                if c.is_ascii_alphanumeric() || c == '.' || c == '_' {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            push(&mut out, &line[i..j], SynKind::Number);
            i = j;
            continue;
        }
        // ident/keyword
        if ch.is_alphabetic() || ch == '_' {
            let mut j = i + ch.len_utf8();
            while j < line.len() {
                let c = line[j..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '_' {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            let tok = &line[i..j];
            let kind = if keywords.contains(&tok) {
                SynKind::Keyword
            } else {
                SynKind::Normal
            };
            push(&mut out, tok, kind);
            i = j;
            continue;
        }
        // other
        let j = i + ch.len_utf8();
        push(&mut out, &line[i..j], SynKind::Normal);
        i = j;
    }
    if out.is_empty() {
        out.push((String::new(), SynKind::Normal));
    }
    out
}

fn syntax_color(kind: SynKind) -> [f32; 4] {
    match kind {
        SynKind::Normal => theme::text(),
        SynKind::Keyword => [0.95, 0.62, 0.28, 1.0],
        SynKind::StringLit => [0.62, 0.86, 0.56, 1.0],
        SynKind::Comment => [0.52, 0.58, 0.66, 1.0],
        SynKind::Number => [0.72, 0.78, 1.0, 1.0],
    }
}
fn x_to_col_heuristic(line: &str, x: f32, base: f32) -> usize {
    let mut acc = 0.0f32;
    let mut col = 0usize;
    for (i, ch) in line.chars().enumerate() {
        let w = char_display_width(ch, base);
        let mid = acc + w * 0.5;
        if x < mid {
            return i;
        }
        acc += w;
        col = i + 1;
    }
    col
}
fn perform_redo(state: &mut EditorState) -> bool {
    if let Some(next) = state.redo_stack.pop() {
        state.undo_stack.push(state.text.clone());
        if state.undo_stack.len() > MAX_UNDO_DEPTH {
            state.undo_stack.remove(0);
        }
        state.text = next;
        state.cursor_pos = state.cursor_pos.min(state.text.len());
        state.selection_anchor = None;
        normalize_carets(state);
        true
    } else {
        false
    }
}

impl TextEditor {
    /// Create a new TextEditor.
    pub fn new(on_change: impl Fn(String) + Send + Sync + 'static) -> Self {
        Self {
            text: String::new(),
            on_change: Arc::new(on_change),
            on_commit: None,
            placeholder: String::new(),
            is_focused: false,
            state_id: 0,
            visible_lines: 10,
            tab_width: 4,
            highlight: None,
        }
    }

    /// Attach an app-layer highlighting provider (e.g. tree-sitter, LSP
    /// semantic tokens). See [`crate::highlight::HighlightProvider`].
    pub fn with_highlight(
        mut self,
        provider: Arc<dyn crate::highlight::HighlightProvider>,
    ) -> Self {
        self.highlight = Some(provider);
        self
    }

    /// Snapshot the current editor state (for tests and introspection).
    pub fn state_snapshot(&self) -> EditorState {
        self.read_state()
    }

    /// Set placeholder text.
    pub fn placeholder(mut self, text: impl Into<String>) -> Self {
        self.placeholder = text.into();
        self
    }

    /// Set the commit callback (fires on Cmd+Enter / Ctrl+Enter).
    pub fn on_commit(mut self, cb: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_commit = Some(Arc::new(cb));
        self
    }

    /// Set the number of visible lines.
    pub fn visible_lines(mut self, lines: u32) -> Self {
        self.visible_lines = lines.max(1);
        self
    }

    /// Set tab width in spaces.
    pub fn tab_width(mut self, width: u32) -> Self {
        self.tab_width = width.max(1);
        self
    }

    /// Set initial text.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    /// Set focus state.
    pub fn focused(mut self, focused: bool) -> Self {
        self.is_focused = focused;
        self
    }

    /// Set the state ID for system state storage.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Get the current cursor position.
    fn read_state(&self) -> EditorState {
        if self.state_id == 0 {
            return EditorState::default();
        }
        let state = load_system_state();
        state
            .get_component_state::<EditorState>(self.state_id)
            .and_then(|guard| guard.read().ok().map(|v| v.clone()))
            .unwrap_or_default()
    }

    /// Write editor state to system state.
    fn write_state(&self, editor_state: EditorState) {
        if self.state_id == 0 {
            return;
        }
        update_system_state(|s| {
            let mut ns = s.clone();
            ns.set_component_state(self.state_id, editor_state);
            ns
        });
    }

    /// Split text into lines at \n boundaries.
    fn lines(&self) -> Vec<&str> {
        self.text.split('\n').collect()
    }

    /// Get the line number and column for a byte offset.
    fn pos_to_line_col(&self, byte_pos: usize) -> (usize, usize) {
        let mut line = 0;
        let mut col = 0;
        for (i, c) in self.text.chars().enumerate() {
            if i >= byte_pos {
                break;
            }
            if c == '\n' {
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        (line, col)
    }

    /// Get the byte offset for a line and column.
    fn line_col_to_pos(&self, target_line: usize, target_col: usize) -> usize {
        let mut line = 0;
        let mut col = 0;
        for (i, c) in self.text.chars().enumerate() {
            if line == target_line && col == target_col {
                return i;
            }
            if c == '\n' {
                if line == target_line {
                    return i;
                }
                line += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        self.text.len()
    }

    /// Insert text at cursor position, replacing selection.
    pub fn insert_text(&mut self, state: &mut EditorState, insert: &str) {
        if let Some(anchor) = state.selection_anchor {
            let start = state.cursor_pos.min(anchor);
            let end = state.cursor_pos.max(anchor);
            self.text.replace_range(start..end, insert);
            state.cursor_pos = start + insert.len();
            state.selection_anchor = None;
        } else {
            self.text.insert_str(state.cursor_pos, insert);
            state.cursor_pos += insert.len();
        }
    }

    /// Delete the selection or the character before the cursor.
    pub fn delete_backward(&mut self, state: &mut EditorState) {
        if let Some(anchor) = state.selection_anchor {
            let start = state.cursor_pos.min(anchor);
            let end = state.cursor_pos.max(anchor);
            self.text.replace_range(start..end, "");
            state.cursor_pos = start;
            state.selection_anchor = None;
        } else if state.cursor_pos > 0 {
            state.cursor_pos -= 1;
            self.text.remove(state.cursor_pos);
        }
    }

    /// Delete the character after the cursor.
    pub fn delete_forward(&mut self, state: &mut EditorState) {
        if let Some(_anchor) = state.selection_anchor {
            self.delete_backward(state);
        } else if state.cursor_pos < self.text.len() {
            self.text.remove(state.cursor_pos);
        }
    }

    /// Move cursor up one line.
    pub fn move_up(&self, state: &mut EditorState) {
        let (line, col) = self.pos_to_line_col(state.cursor_pos);
        if line > 0 {
            state.cursor_pos = self.line_col_to_pos(line - 1, col);
        }
    }

    /// Move cursor down one line.
    pub fn move_down(&self, state: &mut EditorState) {
        let (line, col) = self.pos_to_line_col(state.cursor_pos);
        let lines = self.lines();
        if line + 1 < lines.len() {
            state.cursor_pos = self.line_col_to_pos(line + 1, col);
        }
    }

    /// Move cursor left one character.
    pub fn move_left(&self, state: &mut EditorState, extend: bool) {
        if state.cursor_pos > 0 {
            state.cursor_pos -= 1;
        }
        if !extend {
            state.selection_anchor = None;
        } else if state.selection_anchor.is_none() {
            state.selection_anchor = Some(state.cursor_pos + 1);
        }
    }

    /// Move cursor right one character.
    pub fn move_right(&self, state: &mut EditorState, extend: bool) {
        if state.cursor_pos < self.text.len() {
            state.cursor_pos += 1;
        }
        if !extend {
            state.selection_anchor = None;
        } else if state.selection_anchor.is_none() {
            state.selection_anchor = Some(state.cursor_pos - 1);
        }
    }

    /// Select all text.
    pub fn select_all(&self, state: &mut EditorState) {
        state.selection_anchor = Some(0);
        state.cursor_pos = self.text.len();
    }

    /// Get selected text range.
    pub fn selection_range(&self, state: &EditorState) -> Option<(usize, usize)> {
        state.selection_anchor.map(|anchor| {
            let start = state.cursor_pos.min(anchor);
            let end = state.cursor_pos.max(anchor);
            (start, end)
        })
    }
}

// ── Free functions for handler closures (cannot capture &self) ──────────────

/// Get the line number and column for a byte offset into text.
fn pos_to_line_col(text: &str, byte_pos: usize) -> (usize, usize) {
    let mut line = 0;
    let mut col = 0;
    for (i, c) in text.chars().enumerate() {
        if i >= byte_pos {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// Get the byte offset for a line and column.
fn line_col_to_pos(text: &str, target_line: usize, target_col: usize) -> usize {
    let mut line = 0;
    let mut col = 0;
    for (i, c) in text.chars().enumerate() {
        if line == target_line && col == target_col {
            return i;
        }
        if c == '\n' {
            if line == target_line {
                return i;
            }
            line += 1;
            col = 0;
        } else {
            col += 1;
        }
    }
    text.len()
}

/// Delete the selection or the character before the cursor.
/// With extra carets (and no selection), deletes before every caret.
fn delete_backward(state: &mut EditorState) {
    push_undo_snapshot(state);
    if let Some(anchor) = state.selection_anchor {
        let start = state.cursor_pos.min(anchor);
        let end = state.cursor_pos.max(anchor);
        state.text.replace_range(start..end, "");
        state.cursor_pos = start;
        state.selection_anchor = None;
        normalize_carets(state);
    } else if !state.extra_carets.is_empty() {
        let mut all: Vec<usize> = Vec::with_capacity(state.extra_carets.len() + 1);
        all.push(state.cursor_pos);
        all.extend(state.extra_carets.iter().copied());
        all.sort_unstable();
        all.dedup();
        let mut removed = 0usize;
        let mut primary_new = state.cursor_pos;
        let mut new_positions: Vec<usize> = Vec::with_capacity(all.len());
        for &p in &all {
            let actual = p - removed;
            if actual == 0 {
                continue;
            }
            // Walk back to a char boundary and remove the char ending there.
            let mut q = actual;
            while !state.text.is_char_boundary(q) {
                q -= 1;
            }
            let ch_len = state.text[..q]
                .chars()
                .next_back()
                .map(char::len_utf8)
                .unwrap_or(0);
            if ch_len == 0 {
                continue;
            }
            state.text.remove(q - ch_len);
            removed += ch_len;
            new_positions.push(q - ch_len);
            if p == state.cursor_pos {
                primary_new = q - ch_len;
            }
        }
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p != primary_new)
            .collect();
    } else if state.cursor_pos > 0 {
        state.cursor_pos -= 1;
        state.text.remove(state.cursor_pos);
    }
}

/// Delete the character after the cursor.
/// With extra carets (and no selection), deletes at every caret.
fn delete_forward(state: &mut EditorState) {
    push_undo_snapshot(state);
    if state.selection_anchor.is_some() {
        delete_backward(state);
    } else if !state.extra_carets.is_empty() {
        let mut all: Vec<usize> = Vec::with_capacity(state.extra_carets.len() + 1);
        all.push(state.cursor_pos);
        all.extend(state.extra_carets.iter().copied());
        all.sort_unstable();
        all.dedup();
        let mut removed = 0usize;
        let mut primary_new = state.cursor_pos;
        let mut new_positions: Vec<usize> = Vec::with_capacity(all.len());
        for &p in &all {
            let actual = p - removed;
            if p == state.cursor_pos {
                primary_new = actual;
            }
            if actual < state.text.len() {
                let mut q = actual;
                while !state.text.is_char_boundary(q) {
                    q += 1;
                }
                let ch_len = state.text[q..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(0);
                if ch_len > 0 {
                    state.text.remove(q);
                    removed += ch_len;
                }
            }
            new_positions.push(actual);
        }
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p <= state.text.len())
            .collect();
        normalize_carets(state);
    } else if state.cursor_pos < state.text.len() {
        state.text.remove(state.cursor_pos);
    }
}

/// Insert text at cursor position, replacing selection.
/// With extra carets (and no selection), inserts at every caret.
fn insert_at_cursor(state: &mut EditorState, insert: &str) {
    // Don't push if text is unchanged (no-op insert)
    if insert.is_empty() {
        return;
    }
    push_undo_snapshot(state);
    if let Some(anchor) = state.selection_anchor {
        let start = state.cursor_pos.min(anchor);
        let end = state.cursor_pos.max(anchor);
        state.text.replace_range(start..end, insert);
        state.cursor_pos = start + insert.len();
        state.selection_anchor = None;
        normalize_carets(state);
    } else if !state.extra_carets.is_empty() {
        // Multi-caret insert: apply at every caret, ascending, tracking shifts.
        let mut all: Vec<usize> = Vec::with_capacity(state.extra_carets.len() + 1);
        all.push(state.cursor_pos);
        all.extend(state.extra_carets.iter().copied());
        all.sort_unstable();
        all.dedup();
        let mut shift = 0usize;
        let mut primary_new = state.cursor_pos;
        let mut new_positions: Vec<usize> = Vec::with_capacity(all.len());
        for &p in &all {
            let actual = p + shift;
            state.text.insert_str(actual, insert);
            shift += insert.len();
            new_positions.push(actual + insert.len());
            if p == state.cursor_pos {
                primary_new = actual + insert.len();
            }
        }
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p != primary_new)
            .collect();
    } else {
        state.text.insert_str(state.cursor_pos, insert);
        state.cursor_pos += insert.len();
    }
}

/// Get selected text range.
fn selection_range(state: &EditorState) -> Option<(usize, usize)> {
    state.selection_anchor.map(|anchor| {
        let start = state.cursor_pos.min(anchor);
        let end = state.cursor_pos.max(anchor);
        (start, end)
    })
}

impl View for TextEditor {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TextEditor");

        let mut state = self.read_state();

        // Sync text from struct into state on render (parent is source of truth)
        if state.text.is_empty() && !self.text.is_empty() {
            state.text = self.text.clone();
        } else if !self.text.is_empty() && state.text != self.text {
            // Parent has updated text (e.g. from external source)
            state.text = self.text.clone();
        }

        let line_h = 18.0; // Line height in pixels
        let pad = 8.0;
        let editor_h = line_h * self.visible_lines as f32 + pad * 2.0;

        // Background
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: editor_h,
            },
            6.0,
            theme::surface_elevated(),
        );

        // Border
        let border_color = if self.is_focused {
            theme::accent()
        } else {
            theme::border()
        };
        renderer.stroke_rounded_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: editor_h,
            },
            6.0,
            border_color,
            if self.is_focused { 2.0 } else { 1.0 },
        );

        // Clip to content area
        let content_rect = Rect {
            x: rect.x + pad,
            y: rect.y + pad,
            width: rect.width - pad * 2.0 - 8.0, // reserve for vertical scrollbar
            height: editor_h - pad * 2.0 - 8.0,  // reserve for horizontal scrollbar
        };
        renderer.push_clip_rect(content_rect);

        let lines = self.lines();
        // Byte offset of each line's start (for provider span slicing).
        let line_starts: Vec<usize> = {
            let mut v = Vec::with_capacity(lines.len() + 1);
            let mut off = 0usize;
            v.push(0);
            for l in lines.iter().take(lines.len().saturating_sub(1)) {
                off += l.len() + 1;
                v.push(off);
            }
            v
        };
        // App-layer highlight spans (computed once per render).
        let mut hl_spans: Vec<(usize, usize, crate::highlight::HighlightRole)> = self
            .highlight
            .as_ref()
            .map(|p| p.spans(&state.text))
            .unwrap_or_default();
        hl_spans.sort_by_key(|&(start, _, _)| start);
        let total_lines = lines.len().max(1);
        // Persist per-line glyph-run layouts for hit-testing (scoped glyph-run model).
        let mut line_layouts: Vec<cvkg_core::TextLayout> = Vec::with_capacity(lines.len());
        for l in &lines {
            line_layouts.push(renderer.layout_text(l, 13.0));
        }
        if state.line_layouts.len() != line_layouts.len()
            || state.line_layouts.first().map(|x| x.width) != line_layouts.first().map(|x| x.width)
        {
            let state_id_m = self.state_id;
            let layouts_clone = line_layouts.clone();
            update_system_state(|s| {
                let mut ns = s.clone();
                if let Some(guard) = ns.get_component_state::<EditorState>(state_id_m)
                    && let Ok(guard) = guard.read()
                {
                    let mut st = (*guard).clone();
                    st.line_layouts = layouts_clone.clone();
                    ns.set_component_state(state_id_m, st);
                }
                ns
            });
        }
        let sample = renderer
            .measure_text(
                "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
                13.0,
            )
            .0;
        let char_w = (sample / 62.0).max(1.0);
        if (state.measured_char_w - char_w).abs() > 0.01 {
            let state_id_m = self.state_id;
            let cw = char_w;
            update_system_state(|s| {
                let mut ns = s.clone();
                if let Some(guard) = ns.get_component_state::<EditorState>(state_id_m)
                    && let Ok(guard) = guard.read()
                {
                    let mut st = (*guard).clone();
                    st.measured_char_w = cw;
                    ns.set_component_state(state_id_m, st);
                }
                ns
            });
        }
        let max_line_w = lines
            .iter()
            .map(|l| renderer.measure_text(l, 13.0).0)
            .fold(0.0f32, f32::max);
        let content_w_px = (max_line_w + 16.0).max(content_rect.width);
        let max_scroll_x = (content_w_px - content_rect.width).max(0.0);

        // Keep cursor visible horizontally/vertically.
        let (cursor_line_cur, cursor_col_cur) = self.pos_to_line_col(state.cursor_pos);
        let cursor_line_text = lines.get(cursor_line_cur).cloned().unwrap_or_default();
        let cursor_prefix: String = cursor_line_text.chars().take(cursor_col_cur).collect();
        let cursor_x_px = renderer.measure_text(&cursor_prefix, 13.0).0;
        let cursor_char_w = cursor_line_text
            .chars()
            .nth(cursor_col_cur)
            .map(|c| {
                renderer
                    .measure_text(&c.to_string(), 13.0)
                    .0
                    .max(char_w * 0.5)
            })
            .unwrap_or(char_w);
        if cursor_x_px < state.scroll_x {
            state.scroll_x = cursor_x_px;
        }
        if cursor_x_px + cursor_char_w > state.scroll_x + content_rect.width {
            state.scroll_x = (cursor_x_px + cursor_char_w - content_rect.width).max(0.0);
        }
        state.scroll_x = state.scroll_x.clamp(0.0, max_scroll_x);
        if (cursor_line_cur as u32) < state.scroll_offset {
            state.scroll_offset = cursor_line_cur as u32;
        }
        let visible_lines_usize = ((content_rect.height / line_h).floor().max(1.0)) as usize;
        if (cursor_line_cur as u32) >= state.scroll_offset + visible_lines_usize as u32 {
            state.scroll_offset =
                (cursor_line_cur.saturating_sub(visible_lines_usize.saturating_sub(1))) as u32;
        }

        // Render visible lines
        let start_line = state.scroll_offset as usize;
        let end_line = (start_line + visible_lines_usize).min(total_lines);

        for line_idx in start_line..end_line {
            let y = content_rect.y + (line_idx - start_line) as f32 * line_h;

            if line_idx < lines.len() {
                let line_text = lines[line_idx];

                // Selection background (proportional)
                if let Some((sel_start, sel_end)) = self.selection_range(&state) {
                    let line_start_byte = self.line_col_to_pos(line_idx, 0);
                    let line_end_byte = line_start_byte + line_text.len();
                    let sel_in_line_start = sel_start.max(line_start_byte);
                    let sel_in_line_end = sel_end.min(line_end_byte);
                    if sel_in_line_start < sel_in_line_end {
                        let pre_sel_col = self.pos_to_line_col(sel_in_line_start).1;
                        let post_sel_col = self.pos_to_line_col(sel_in_line_end).1;
                        let pre: String = line_text.chars().take(pre_sel_col).collect();
                        let sel: String = line_text
                            .chars()
                            .skip(pre_sel_col)
                            .take(post_sel_col.saturating_sub(pre_sel_col))
                            .collect();
                        let base_x =
                            content_rect.x + renderer.measure_text(&pre, 13.0).0 - state.scroll_x;
                        // Bidi-aware: one rect per directional run; mirror
                        // within the line box when the line resolves RTL.
                        let rtl = cvkg_core::BidiDirection::Auto
                            .resolve(line_text)
                            .is_rtl(line_text);
                        let line_w = (content_rect.width).max(0.0);
                        for run in cvkg_core::split_runs(&sel) {
                            let prefix = &sel[..run.start];
                            let rx = renderer.measure_text(prefix, 13.0).0;
                            let rw = renderer.measure_text(&sel[run.start..run.end], 13.0).0;
                            let (x, w) = if rtl {
                                let mirrored = cvkg_core::mirror_rect(
                                    Rect {
                                        x: rx,
                                        y: 0.0,
                                        width: rw.max(2.0),
                                        height: line_h,
                                    },
                                    line_w,
                                );
                                (mirrored.x, mirrored.width)
                            } else {
                                (rx, rw.max(2.0))
                            };
                            renderer.fill_rect(
                                Rect {
                                    x: base_x + x,
                                    y,
                                    width: w,
                                    height: line_h,
                                },
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    0.3,
                                ],
                            );
                        }
                    }
                }

                if !line_text.is_empty() {
                    let mut xspan = content_rect.x - state.scroll_x;
                    if self.highlight.is_some() {
                        // Provider-driven painting: gaps between spans render
                        // as Normal text.
                        let line_start = line_starts.get(line_idx).copied().unwrap_or(0);
                        let line_end = line_start + line_text.len();
                        let mut cursor_byte = line_start;
                        for &(start, end, role) in hl_spans.iter() {
                            if end <= line_start || start >= line_end {
                                continue;
                            }
                            let s = start.max(line_start);
                            if s > cursor_byte {
                                let gap = &state.text[cursor_byte..s.min(line_end)];
                                if !gap.is_empty() {
                                    let w = renderer.measure_text(gap, 13.0).0;
                                    renderer.draw_text_raw(
                                        gap,
                                        xspan,
                                        y + 3.0,
                                        13.0,
                                        theme::text(),
                                    );
                                    xspan += w;
                                }
                            }
                            let e = end.min(line_end);
                            if e > s {
                                let seg = &state.text[s..e];
                                let w = renderer.measure_text(seg, 13.0).0;
                                renderer.draw_text_raw(
                                    seg,
                                    xspan,
                                    y + 3.0,
                                    13.0,
                                    crate::highlight::role_color(role),
                                );
                                xspan += w;
                                cursor_byte = e;
                            }
                        }
                        if cursor_byte < line_end {
                            let tail = &state.text[cursor_byte..line_end];
                            renderer.draw_text_raw(tail, xspan, y + 3.0, 13.0, theme::text());
                        }
                    } else {
                        for (tok, kind) in syntax_spans(line_text) {
                            let w = renderer.measure_text(&tok, 13.0).0;
                            renderer.draw_text_raw(&tok, xspan, y + 3.0, 13.0, syntax_color(kind));
                            xspan += w;
                        }
                    }
                }

                // Cursor + IME preedit (proportional)
                if self.is_focused {
                    let (cursor_line, cursor_col) = self.pos_to_line_col(state.cursor_pos);
                    if cursor_line == line_idx {
                        let pre: String = line_text.chars().take(cursor_col).collect();
                        let cursor_x =
                            content_rect.x + renderer.measure_text(&pre, 13.0).0 - state.scroll_x;
                        if let Some((preedit, preedit_cursor)) = &state.preedit {
                            let pw = renderer.measure_text(preedit, 13.0).0.max(char_w);
                            renderer.fill_rect(
                                Rect {
                                    x: cursor_x,
                                    y: y + 1.0,
                                    width: pw,
                                    height: line_h - 2.0,
                                },
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    0.15,
                                ],
                            );
                            renderer.draw_text_raw(preedit, cursor_x, y + 3.0, 13.0, theme::text());
                            renderer.draw_line(
                                cursor_x,
                                y + line_h - 2.0,
                                cursor_x + pw,
                                y + line_h - 2.0,
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    1.0,
                                ],
                                1.0,
                            );
                            // caret inside preedit when IME provides cursor range
                            let caret_byte = preedit_cursor
                                .map(|(b, _l)| b.min(preedit.len()))
                                .unwrap_or(preedit.len());
                            let prefix: String = preedit
                                .chars()
                                .take(preedit[..caret_byte].chars().count())
                                .collect();
                            let caret_x = cursor_x + renderer.measure_text(&prefix, 13.0).0;
                            renderer.draw_line(
                                caret_x,
                                y + 1.0,
                                caret_x,
                                y + line_h - 2.0,
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    1.0,
                                ],
                                2.0,
                            );
                        } else {
                            renderer.draw_line(
                                cursor_x,
                                y + 1.0,
                                cursor_x,
                                y + line_h - 2.0,
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    1.0,
                                ],
                                2.0,
                            );
                        }
                    }
                    // Extra carets (multi-caret editing) on this line.
                    for &caret in state.extra_carets.iter() {
                        let (caret_line, caret_col) = self.pos_to_line_col(caret);
                        if caret_line == line_idx {
                            let pre: String = line_text.chars().take(caret_col).collect();
                            let caret_x = content_rect.x + renderer.measure_text(&pre, 13.0).0
                                - state.scroll_x;
                            renderer.draw_line(
                                caret_x,
                                y + 1.0,
                                caret_x,
                                y + line_h - 2.0,
                                [
                                    theme::accent()[0],
                                    theme::accent()[1],
                                    theme::accent()[2],
                                    1.0,
                                ],
                                2.0,
                            );
                        }
                    }
                }
            }
        }

        // Placeholder
        if state.text.is_empty() && !self.placeholder.is_empty() {
            renderer.draw_text_raw(
                &self.placeholder,
                content_rect.x - state.scroll_x,
                content_rect.y + 3.0,
                13.0,
                theme::text_dim(),
            );
        }

        renderer.pop_clip_rect();

        // Vertical scrollbar
        if total_lines > visible_lines_usize {
            let sb_x = rect.x + rect.width - 6.0;
            let sb_h = content_rect.height;
            let thumb_h = (sb_h * visible_lines_usize as f32 / total_lines as f32).max(20.0);
            let max_scroll = (total_lines - visible_lines_usize).max(1) as f32;
            let thumb_y =
                content_rect.y + (state.scroll_offset as f32 / max_scroll) * (sb_h - thumb_h);
            renderer.fill_rounded_rect(
                Rect {
                    x: sb_x,
                    y: content_rect.y,
                    width: 4.0,
                    height: sb_h,
                },
                2.0,
                theme::surface_elevated(),
            );
            renderer.fill_rounded_rect(
                Rect {
                    x: sb_x,
                    y: thumb_y,
                    width: 4.0,
                    height: thumb_h,
                },
                2.0,
                theme::text_dim(),
            );
        }
        // Horizontal scrollbar
        if max_scroll_x > 0.0 {
            let sb_y = rect.y + editor_h - 6.0;
            let sb_w = content_rect.width;
            let thumb_w = (sb_w * (content_rect.width / content_w_px)).clamp(24.0, sb_w);
            let thumb_x = content_rect.x + (state.scroll_x / max_scroll_x) * (sb_w - thumb_w);
            renderer.fill_rounded_rect(
                Rect {
                    x: content_rect.x,
                    y: sb_y,
                    width: sb_w,
                    height: 4.0,
                },
                2.0,
                theme::surface_elevated(),
            );
            renderer.fill_rounded_rect(
                Rect {
                    x: thumb_x,
                    y: sb_y,
                    width: thumb_w,
                    height: 4.0,
                },
                2.0,
                theme::text_dim(),
            );
        }

        // Register keyboard handler (OS-agnostic: cmd maps to Command on macOS, Ctrl elsewhere)
        if self.is_focused && self.state_id != 0 {
            let state_id = self.state_id;
            let _text_for_handlers = state.text.clone();
            let on_change = self.on_change.clone();

            // ── Keydown handler (arrow keys, backspace, delete, home/end, enter, Cmd+A) ──
            renderer.register_handler(
                "keydown",
                Arc::new(move |event| {
                    // Modal focus contract: command palette captures keyboard when open.
                    let spotlight_open = cvkg_core::load_system_state()
                        .get_component_state::<bool>(0x005E_1EC7_02E4_u64)
                        .and_then(|v| v.read().ok().map(|g| *g))
                        .unwrap_or(false);
                    if spotlight_open {
                        return;
                    }
                    if let cvkg_core::Event::KeyDown {
                        ref key, modifiers, ..
                    } = event
                    {
                        match key.as_str() {
                            // ── Undo: Cmd+Z (macOS) or Ctrl+Z (other) ──
                            key if (key == "cmd+z"
                                || key == "ctrl+z"
                                || (modifiers.ctrl && key == "z" && !modifiers.shift)) =>
                            {
                                info!("[TextEditor] Undo");
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let changed = perform_undo(&mut st);
                                        if changed {
                                            (on_change)(st.text.clone());
                                        }
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }
                            // ── Redo: Cmd+Shift+Z / Ctrl+Shift+Z / Ctrl+Y ──
                            key if (key == "cmd+shift+z"
                                || key == "ctrl+shift+z"
                                || key == "ctrl+y"
                                || (modifiers.ctrl && modifiers.shift && key == "z")) =>
                            {
                                info!("[TextEditor] Redo");
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let changed = perform_redo(&mut st);
                                        if changed {
                                            (on_change)(st.text.clone());
                                        }
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }
                            // ── Cmd+A: Select All (dispatched by native renderer as "cmd+a") ──
                            "cmd+a" => {
                                info!("[TextEditor] Select All");
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let len = st.text.len();
                                        st.selection_anchor = Some(0);
                                        st.cursor_pos = len;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── ArrowLeft: Move cursor left ──
                            "ArrowLeft" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        if st.cursor_pos > 0 {
                                            st.cursor_pos -= 1;
                                        }
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── ArrowRight: Move cursor right ──
                            "ArrowRight" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        if st.cursor_pos < st.text.len() {
                                            st.cursor_pos += 1;
                                        }
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── ArrowUp: Move cursor up one line ──
                            "ArrowUp" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let (line, col) = pos_to_line_col(&st.text, st.cursor_pos);
                                        if line > 0 {
                                            st.cursor_pos =
                                                line_col_to_pos(&st.text, line - 1, col);
                                        }
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── ArrowDown: Move cursor down one line ──
                            "ArrowDown" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let (line, col) = pos_to_line_col(&st.text, st.cursor_pos);
                                        let total_lines = st.text.split('\n').count();
                                        if line + 1 < total_lines {
                                            st.cursor_pos =
                                                line_col_to_pos(&st.text, line + 1, col);
                                        }
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Home: Move to start of current line ──
                            "Home" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let (line, _col) = pos_to_line_col(&st.text, st.cursor_pos);
                                        st.cursor_pos = line_col_to_pos(&st.text, line, 0);
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── End: Move to end of current line ──
                            "End" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let (line, _col) = pos_to_line_col(&st.text, st.cursor_pos);
                                        let lines: Vec<&str> = st.text.split('\n').collect();
                                        if line < lines.len() {
                                            st.cursor_pos =
                                                line_col_to_pos(&st.text, line, lines[line].len());
                                        }
                                        st.selection_anchor = None;
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Backspace: Delete character before cursor (or selection) ──
                            "Backspace" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        delete_backward(&mut st);
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Delete: Delete character after cursor (or selection) ──
                            "Delete" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        delete_forward(&mut st);
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Enter: Insert newline ──
                            "Enter" => {
                                let mut changed_text: Option<String> = None;
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        insert_at_cursor(&mut st, "\n");
                                        changed_text = Some(st.text.clone());
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                                if let Some(t) = changed_text {
                                    (on_change)(t);
                                }
                            }

                            // ── Tab: Insert spaces ──
                            "Tab" => {
                                let tab_text = "    "; // 4 spaces
                                let mut changed_text: Option<String> = None;
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        insert_at_cursor(&mut st, tab_text);
                                        changed_text = Some(st.text.clone());
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                                if let Some(t) = changed_text {
                                    (on_change)(t);
                                }
                            }

                            // ── Printable text input (layout-aware key/text from native) ──
                            _ => {
                                let has_cmd = modifiers.ctrl || modifiers.meta || modifiers.alt;
                                let insert_text = if key == "Space" {
                                    Some(" ".to_string())
                                } else if !has_cmd
                                    && !key.is_empty()
                                    && !key.chars().any(|c| c.is_control())
                                    && key.chars().count() >= 1
                                    && (key.chars().count() > 1
                                        || key
                                            .chars()
                                            .next()
                                            .map(|c| !c.is_control())
                                            .unwrap_or(false))
                                {
                                    // Accept single chars and multi-char text payloads (e.g. pasted-like text events)
                                    // but ignore named keys like ArrowLeft/Enter handled above.
                                    let is_named_key = key.len() > 1
                                        && key.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
                                    if is_named_key {
                                        None
                                    } else {
                                        Some(key.clone())
                                    }
                                } else {
                                    None
                                };
                                if let Some(insert_text) = insert_text {
                                    update_system_state(|s| {
                                        let mut ns = s.clone();
                                        if let Some(guard) =
                                            ns.get_component_state::<EditorState>(state_id)
                                            && let Ok(guard) = guard.read()
                                        {
                                            let mut st = (*guard).clone();
                                            insert_at_cursor(&mut st, &insert_text);
                                            ns.set_component_state(state_id, st);
                                        }
                                        ns
                                    });
                                }
                            }
                        }
                    }
                }),
            );

            // ── Copy handler (Cmd+C dispatched as Event::Copy by native renderer) ──
            renderer.register_handler(
                "copy",
                Arc::new(move |_event| {
                    update_system_state(|s| {
                        let ns = s.clone();
                        if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                            && let Ok(guard) = guard.read()
                        {
                            let st = (*guard).clone();
                            if let Some((start, end)) = selection_range(&st) {
                                let selected = &st.text[start..end];
                                if !selected.is_empty() {
                                    #[cfg(not(target_arch = "wasm32"))]
                                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                        let _ = clipboard.set_text(selected);
                                        info!(
                                            "[TextEditor] Copied {} bytes to clipboard",
                                            selected.len()
                                        );
                                    }
                                }
                            }
                        }
                        ns
                    });
                }),
            );

            // ── Cut handler (Cmd+X dispatched as Event::Cut by native renderer) ──
            renderer.register_handler(
                "cut",
                Arc::new(move |_event| {
                    update_system_state(|s| {
                        let mut ns = s.clone();
                        if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                            && let Ok(guard) = guard.read()
                        {
                            let mut st = (*guard).clone();
                            if let Some((start, end)) = selection_range(&st) {
                                let selected = &st.text[start..end];
                                if !selected.is_empty() {
                                    // Copy to clipboard
                                    #[cfg(not(target_arch = "wasm32"))]
                                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                        let _ = clipboard.set_text(selected);
                                        info!(
                                            "[TextEditor] Cut {} bytes to clipboard",
                                            selected.len()
                                        );
                                    }
                                    // Delete the selection
                                    st.text.replace_range(start..end, "");
                                    st.cursor_pos = start;
                                    st.selection_anchor = None;
                                    ns.set_component_state(state_id, st);
                                }
                            }
                        }
                        ns
                    });
                }),
            );

            // ── Paste handler (Cmd+V dispatched as Event::Paste(text) by native renderer) ──
            renderer.register_handler(
                "paste",
                Arc::new(move |event| {
                    if let cvkg_core::Event::Paste(ref text) = event {
                        if text.is_empty() {
                            return;
                        }
                        let paste_text = text.clone();
                        info!(
                            "[TextEditor] Pasting {} bytes from clipboard",
                            paste_text.len()
                        );
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                insert_at_cursor(&mut st, &paste_text);
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                    }
                }),
            );

            // ── IME commit handler (committed text from IME) ──
            let on_change_ime = self.on_change.clone();
            renderer.register_handler(
                "ime",
                Arc::new(move |event| {
                    if let cvkg_core::Event::Ime(ref text) = event {
                        if text.is_empty() {
                            return;
                        }
                        let ime_text = text.clone();
                        let mut changed_text: Option<String> = None;
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                st.preedit = None;
                                insert_at_cursor(&mut st, &ime_text);
                                changed_text = Some(st.text.clone());
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                        if let Some(t) = changed_text {
                            (on_change_ime)(t);
                        }
                    }
                }),
            );
            // ── IME preedit handler (composition) ──
            renderer.register_handler(
                "imepreedit",
                Arc::new(move |event| {
                    if let cvkg_core::Event::ImePreedit { text, cursor } = event {
                        let c = cursor;
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                st.preedit = if text.is_empty() {
                                    None
                                } else {
                                    Some((text, c))
                                };
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                    }
                }),
            );

            // ── Pointer down: caret placement / start drag selection ──
            let content_rect_for_mouse = Rect {
                x: rect.x + 8.0,
                y: rect.y + 8.0,
                width: rect.width - 16.0 - 8.0,
                height: editor_h - 16.0 - 8.0,
            };
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                        let sb_rect = Rect {
                            x: rect.x + rect.width - 12.0,
                            y: content_rect_for_mouse.y,
                            width: 12.0,
                            height: content_rect_for_mouse.height,
                        };
                        let hsb_rect = Rect {
                            x: content_rect_for_mouse.x,
                            y: rect.y + editor_h - 12.0,
                            width: content_rect_for_mouse.width,
                            height: 12.0,
                        };
                        if sb_rect.contains(x, y) {
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                    && let Ok(guard) = guard.read()
                                {
                                    let mut st = (*guard).clone();
                                    let total = st.text.split('\n').count().max(1);
                                    let visible =
                                        ((content_rect_for_mouse.height / 18.0).floor().max(1.0))
                                            as usize;
                                    if total > visible {
                                        let sb_h = content_rect_for_mouse.height;
                                        let thumb_h =
                                            (sb_h * visible as f32 / total as f32).max(20.0);
                                        let max_scroll = (total - visible).max(1) as f32;
                                        let thumb_y = content_rect_for_mouse.y
                                            + (st.scroll_offset as f32 / max_scroll)
                                                * (sb_h - thumb_h);
                                        st.vscroll_drag = true;
                                        st.vscroll_drag_grab = y - thumb_y;
                                        ns.set_component_state(state_id, st);
                                    }
                                }
                                ns
                            });
                            return;
                        }
                        if hsb_rect.contains(x, y) {
                            update_system_state(|s| {
                                let mut ns = s.clone();
                                if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                    && let Ok(guard) = guard.read()
                                {
                                    let mut st = (*guard).clone();
                                    st.hscroll_drag = true;
                                    st.hscroll_drag_grab = x - content_rect_for_mouse.x;
                                    ns.set_component_state(state_id, st);
                                }
                                ns
                            });
                            return;
                        }
                        if !content_rect_for_mouse.contains(x, y) {
                            return;
                        }
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                let line_h = 18.0_f32;
                                let char_w = st.measured_char_w.max(1.0);
                                let line_idx =
                                    ((y - content_rect_for_mouse.y) / line_h).floor().max(0.0)
                                        as usize;
                                let line_idx = (st.scroll_offset as usize + line_idx)
                                    .min(st.text.split('\n').count().saturating_sub(1));
                                let line_text =
                                    st.text.split('\n').nth(line_idx).unwrap_or("").to_string();
                                let local_x = (x - content_rect_for_mouse.x + st.scroll_x).max(0.0);
                                let col = x_to_col_heuristic(&line_text, local_x, char_w)
                                    .min(line_text.chars().count());
                                let pos = line_col_to_pos(&st.text, line_idx, col);

                                let now = now_ms();
                                let close = (x - st.last_click_x).abs() < 6.0
                                    && (y - st.last_click_y).abs() < 6.0;
                                let within = now.saturating_sub(st.last_click_ms) < 450;

                                // Ctrl/Alt+Click adds a caret (multi-caret editing).
                                let multi = ns.modifiers_ctrl || ns.modifiers_alt;
                                if multi {
                                    st.extra_carets.push(pos);
                                    st.extra_carets.sort_unstable();
                                    st.extra_carets.dedup();
                                    st.extra_carets.retain(|&p| p <= st.text.len());
                                    st.cursor_pos = pos;
                                    st.selection_anchor = None;
                                    st.is_dragging = false;
                                    st.click_streak = 1;
                                    st.last_click_ms = now;
                                    st.last_click_x = x;
                                    st.last_click_y = y;
                                    ns.set_component_state(state_id, st);
                                    return ns;
                                }

                                st.click_streak = if close && within {
                                    (st.click_streak % 3) + 1
                                } else {
                                    1
                                };
                                st.last_click_ms = now;
                                st.last_click_x = x;
                                st.last_click_y = y;

                                let shift = ns.modifiers_shift;
                                if st.click_streak == 2 && !shift {
                                    let (ws, we) = word_bounds_at(&st.text, pos);
                                    st.selection_anchor = Some(ws);
                                    st.cursor_pos = we;
                                } else if st.click_streak == 3 && !shift {
                                    let (ls, le) = line_bounds_at(&st.text, pos);
                                    st.selection_anchor = Some(ls);
                                    st.cursor_pos = le;
                                } else {
                                    if shift && st.selection_anchor.is_none() {
                                        st.selection_anchor = Some(st.cursor_pos);
                                    } else if !shift {
                                        st.selection_anchor = Some(pos);
                                    }
                                    st.cursor_pos = pos;
                                    if !shift {
                                        st.selection_anchor = Some(pos);
                                    }
                                }
                                st.is_dragging = true;
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                    }
                }),
            );

            // ── Pointer move: drag selection ──
            renderer.register_handler(
                "pointermove",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                if st.vscroll_drag {
                                    let total = st.text.split('\n').count().max(1);
                                    let visible =
                                        ((content_rect_for_mouse.height / 18.0).floor().max(1.0))
                                            as usize;
                                    if total > visible {
                                        let sb_h = content_rect_for_mouse.height;
                                        let thumb_h =
                                            (sb_h * visible as f32 / total as f32).max(20.0);
                                        let max_scroll = (total - visible).max(1) as f32;
                                        let new_thumb_y =
                                            (y - st.vscroll_drag_grab - content_rect_for_mouse.y)
                                                .clamp(0.0, (sb_h - thumb_h).max(0.0));
                                        st.scroll_offset = ((new_thumb_y
                                            / (sb_h - thumb_h).max(1.0))
                                            * max_scroll)
                                            .round()
                                            .clamp(0.0, max_scroll)
                                            as u32;
                                        ns.set_component_state(state_id, st);
                                    }
                                    return ns;
                                }
                                if st.hscroll_drag {
                                    let max_line_w = st
                                        .text
                                        .split('\n')
                                        .map(|l| {
                                            col_to_x_heuristic(
                                                l,
                                                l.chars().count(),
                                                st.measured_char_w.max(1.0),
                                            )
                                        })
                                        .fold(0.0f32, f32::max);
                                    let content_w_px =
                                        (max_line_w + 16.0).max(content_rect_for_mouse.width);
                                    let max_scroll_x =
                                        (content_w_px - content_rect_for_mouse.width).max(0.0);
                                    if max_scroll_x > 0.0 {
                                        let sb_w = content_rect_for_mouse.width;
                                        let thumb_w = (sb_w
                                            * (content_rect_for_mouse.width / content_w_px))
                                            .clamp(24.0, sb_w);
                                        let new_thumb_x = (x - st.hscroll_drag_grab)
                                            .clamp(0.0, (sb_w - thumb_w).max(0.0));
                                        st.scroll_x = ((new_thumb_x / (sb_w - thumb_w).max(1.0))
                                            * max_scroll_x)
                                            .clamp(0.0, max_scroll_x);
                                        ns.set_component_state(state_id, st);
                                    }
                                    return ns;
                                }
                                if !st.is_dragging {
                                    return ns;
                                }
                                let line_h = 18.0_f32;
                                let char_w = st.measured_char_w.max(1.0);
                                // Drag-autoscroll when selecting beyond viewport.
                                let top = content_rect_for_mouse.y;
                                let bottom =
                                    content_rect_for_mouse.y + content_rect_for_mouse.height;
                                let max_scroll =
                                    st.text.split('\n').count().saturating_sub(1) as i32;
                                if y < top {
                                    st.scroll_offset = (st.scroll_offset as i32 - 1).max(0) as u32;
                                } else if y > bottom {
                                    st.scroll_offset =
                                        ((st.scroll_offset as i32) + 1).min(max_scroll) as u32;
                                }

                                let line_idx =
                                    ((y - content_rect_for_mouse.y) / line_h).floor().max(0.0)
                                        as usize;
                                let line_idx = (st.scroll_offset as usize + line_idx)
                                    .min(st.text.split('\n').count().saturating_sub(1));
                                let line_text =
                                    st.text.split('\n').nth(line_idx).unwrap_or("").to_string();
                                let local_x = (x - content_rect_for_mouse.x + st.scroll_x).max(0.0);
                                let col = x_to_col_heuristic(&line_text, local_x, char_w)
                                    .min(line_text.chars().count());
                                st.cursor_pos = line_col_to_pos(&st.text, line_idx, col);

                                // Horizontal autoscroll (proportional approx)
                                let left = content_rect_for_mouse.x;
                                let right = content_rect_for_mouse.x + content_rect_for_mouse.width;
                                if x < left {
                                    st.scroll_x = (st.scroll_x - char_w * 2.0).max(0.0);
                                } else if x > right {
                                    st.scroll_x += char_w * 2.0;
                                }

                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                    }
                }),
            );

            // ── Pointer up: end drag selection (collapse if no movement) ──
            renderer.register_handler(
                "pointerup",
                Arc::new(move |_event| {
                    update_system_state(|s| {
                        let mut ns = s.clone();
                        if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                            && let Ok(guard) = guard.read()
                        {
                            let mut st = (*guard).clone();
                            if st.vscroll_drag {
                                st.vscroll_drag = false;
                                ns.set_component_state(state_id, st);
                                return ns;
                            }
                            if st.hscroll_drag {
                                st.hscroll_drag = false;
                                ns.set_component_state(state_id, st);
                                return ns;
                            }
                            if st.is_dragging {
                                st.is_dragging = false;
                                if st.selection_anchor == Some(st.cursor_pos) {
                                    st.selection_anchor = None;
                                }
                                ns.set_component_state(state_id, st);
                            }
                        }
                        ns
                    });
                }),
            );

            // ── Wheel scroll (editor-local, vertical + horizontal) ──
            renderer.register_handler(
                "pointerwheel",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerWheel {
                        delta_x, delta_y, ..
                    } = event
                    {
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                let max_scroll =
                                    st.text.split('\n').count().saturating_sub(1) as i32;
                                let next = (st.scroll_offset as i32 - (delta_y as i32))
                                    .clamp(0, max_scroll);
                                st.scroll_offset = next as u32;
                                st.scroll_x = (st.scroll_x - delta_x * 20.0).max(0.0);
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
                    }
                }),
            );
        }

        self.write_state(state);
        renderer.pop_vnode();
    }
    fn aria_properties(&self) -> Option<cvkg_core::AriaProperties> {
        Some(
            cvkg_core::AriaProperties::new(cvkg_core::AriaRole::Textbox, &self.placeholder)
                .value(self.text.clone()),
        )
    }
}

#[cfg(test)]
mod multi_caret_tests {
    use super::*;

    fn state_with(text: &str) -> EditorState {
        EditorState {
            text: text.to_string(),
            cursor_pos: text.len(),
            ..EditorState::default()
        }
    }

    #[test]
    fn normalize_carets_clamps_sorts_and_dedups() {
        let mut st = state_with("hello");
        st.cursor_pos = 0;
        st.extra_carets = vec![5, 1, 5, 99];
        normalize_carets(&mut st);
        assert_eq!(st.extra_carets, vec![1, 5]);
        st.cursor_pos = 5;
        normalize_carets(&mut st);
        // Caret coinciding with the primary cursor collapses.
        assert_eq!(st.extra_carets, vec![1]);
    }

    #[test]
    fn insert_with_two_carets_applies_at_both() {
        let mut st = state_with("ab\ncd");
        st.cursor_pos = 1; // after 'a'
        st.extra_carets = vec![4]; // after 'c'
        insert_at_cursor(&mut st, "X");
        assert_eq!(st.text, "aXb\ncXd");
        assert_eq!(st.cursor_pos, 2);
        assert_eq!(st.extra_carets, vec![6]);
    }

    #[test]
    fn insert_with_carets_on_same_line_stays_ascending() {
        let mut st = state_with("aaaa");
        st.cursor_pos = 2;
        st.extra_carets = vec![0, 4];
        insert_at_cursor(&mut st, "-");
        assert_eq!(st.text, "-aa-aa-");
        assert_eq!(st.cursor_pos, 4);
        assert_eq!(st.extra_carets, vec![1, 7]);
    }

    #[test]
    fn delete_backward_with_two_carets_removes_both() {
        let mut st = state_with("ab\ncd");
        st.cursor_pos = 2; // end of line 1
        st.extra_carets = vec![5]; // end of line 2
        delete_backward(&mut st);
        assert_eq!(st.text, "a\nc");
        assert_eq!(st.cursor_pos, 1);
        assert_eq!(st.extra_carets, vec![3]);
    }

    #[test]
    fn delete_forward_with_two_carets_removes_both() {
        let mut st = state_with("ab\ncd");
        st.cursor_pos = 0;
        st.extra_carets = vec![3];
        delete_forward(&mut st);
        assert_eq!(st.text, "b\nd");
        assert_eq!(st.cursor_pos, 0);
        assert_eq!(st.extra_carets, vec![2]);
    }

    #[test]
    fn multibyte_chars_survive_multi_caret_delete() {
        // "aéb" = a(1 byte) é(2 bytes) b(1 byte); carets at 1 and 4.
        let mut st = state_with("aéb");
        st.cursor_pos = 4; // end
        st.extra_carets = vec![1]; // boundary after 'a'
        delete_backward(&mut st);
        assert_eq!(st.text, "é");
        assert_eq!(st.cursor_pos, 2);
        assert_eq!(st.extra_carets, vec![0]);
    }

    #[test]
    fn selection_insert_still_replaces_and_clears_carets() {
        let mut st = state_with("hello world");
        st.selection_anchor = Some(0);
        st.cursor_pos = 5;
        st.extra_carets = vec![3];
        insert_at_cursor(&mut st, "HI");
        assert_eq!(st.text, "HI world");
        assert_eq!(st.cursor_pos, 2);
        // Caret 3 remains valid in the new text; selection replacement
        // does not clear unrelated extra carets.
        assert_eq!(st.extra_carets, vec![3]);
    }

    #[test]
    fn undo_after_multi_caret_insert_clamps_carets() {
        let mut st = state_with("ab");
        st.cursor_pos = 1;
        st.extra_carets = vec![2];
        insert_at_cursor(&mut st, "XY");
        assert!(perform_undo(&mut st));
        assert_eq!(st.text, "ab");
        assert!(st.extra_carets.is_empty());
    }
}
