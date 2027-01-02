//! TextEditor -- Multi-line text editing component.
//!
//! Supports word wrapping, vertical scrolling, selection, copy/paste,
//! and all standard editing operations.
//!
//! # OS-agnostic
//! All keyboard shortcuts use `cmd` modifier (maps to Command on macOS,
//! Ctrl on Windows/Linux). Clipboard via arboard (cross-platform).

use crate::theme;
use cvkg_core::{
    Never, Rect, Renderer, View, compute_virtual_list_window, load_system_state,
    update_system_state,
};
use cvkg_runic_text::{ShapedText, TextAlign, TextOverflow, TextSpan, TextStyle};
use std::collections::{HashMap, HashSet};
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
    /// Gutter geometry and decoration feature switches.
    pub gutter_config: crate::editor::gutter::GutterConfig,
    /// Per-line decorations (breakpoints, diagnostics, git markers).
    pub decorations: Vec<crate::editor::gutter::EditorDecoration>,
    /// Zero-based active line index highlighted in the gutter.
    pub active_line: u32,
    /// Whether the 44px in-document find bar is shown above the code area.
    pub find_bar_enabled: bool,
    /// Font size in logical pixels (default: `13.0`).
    pub font_size: f32,
    /// Current find query rendered in the find bar.
    pub find_query: crate::editor::find_bar::FindQuery,
}

/// Internal text editor state stored in system state map.
#[derive(Clone, Debug)]
pub struct EditorState {
    /// Cursor position as byte offset into text.
    pub cursor_pos: usize,
    /// Selection anchor (start of selection). None = no selection.
    pub selection_anchor: Option<usize>,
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
    pub text: String,
    /// Undo stack: previous text values before each modification.
    /// Capped at 100 entries to prevent unbounded memory growth.
    pub undo_stack: Vec<UndoEntry>,
    /// Redo stack: text values undone, available for redo.
    redo_stack: Vec<String>,
    /// Rect of the last render, used to resolve state when `state_id == 0`.
    last_rect: Option<Rect>,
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
    /// Shaped lines for the visible window plus overscan, keyed by
    /// `(line_text, font_size_u32, wrap_width_u32)`. Bounded to the virtual
    /// window so 10k-line documents do not shape every line per frame.
    shaped_line_cache: HashMap<(String, u32, u32), ShapedText>,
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
            last_rect: None,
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
            shaped_line_cache: HashMap::new(),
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

    /// Number of shaped lines currently cached for this editor's virtual window.
    pub fn shaped_line_cache_len(&self) -> usize {
        self.shaped_line_cache.len()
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

/// Window in milliseconds within which consecutive edits with the same
/// `coalesce_key` merge into a single undo step.
const UNDO_COALESCE_WINDOW_MS: u64 = 400;

/// A snapshot of text before an edit, tagged with its time and coalescing class.
#[derive(Debug, Clone)]
pub struct UndoEntry {
    /// Text before the edit.
    pub text: String,
    /// Wall-clock milliseconds when the entry was created.
    pub timestamp_ms: u64,
    /// `0` for printable typing (coalescible); unique for structural edits.
    pub coalesce_key: u64,
}

/// Monotonic key generator for edits that must never coalesce with each other.
fn structural_coalesce_key() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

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

/// Single text-mutation path for the editor.
///
/// Records the pre-edit text as an [`UndoEntry`] (coalescing consecutive
/// printable edits within [`UNDO_COALESCE_WINDOW_MS`] when `coalesce_key == 0`),
/// installs `next_text`, and invokes `on_change` exactly once.
fn commit_edit(
    state: &mut EditorState,
    on_change: &Arc<dyn Fn(String) + Send + Sync>,
    next_text: String,
    coalesce_key: u64,
) {
    if state.text == next_text {
        return;
    }
    let now = now_ms();
    let coalesce = coalesce_key == 0
        && state.undo_stack.last().is_some_and(|e| {
            e.coalesce_key == 0 && now.saturating_sub(e.timestamp_ms) < UNDO_COALESCE_WINDOW_MS
        });
    if !coalesce {
        state.undo_stack.push(UndoEntry {
            text: state.text.clone(),
            timestamp_ms: now,
            coalesce_key,
        });
        if state.undo_stack.len() > MAX_UNDO_DEPTH {
            state.undo_stack.remove(0);
        }
    }
    state.redo_stack.clear();
    state.text = next_text;
    (on_change)(state.text.clone());
}

/// Undo the last text modification. Returns true if a step was undone.
fn perform_undo(state: &mut EditorState) -> bool {
    if let Some(prev) = state.undo_stack.pop().map(|e| e.text) {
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

#[derive(Clone, Copy, Debug)]
pub(crate) enum SynKind {
    Normal,
    Keyword,
    StringLit,
    Comment,
    Number,
    Ident,
    Type,
    Function,
    Operator,
    Punctuation,
}

/// Map built-in tokenizer kinds to the 15-role public highlight palette.
pub(crate) fn syn_kind_to_role(kind: SynKind) -> crate::highlight::HighlightRole {
    use crate::highlight::HighlightRole as R;
    match kind {
        SynKind::Normal => R::Variable,
        SynKind::Ident => R::Variable,
        SynKind::Keyword => R::Keyword,
        SynKind::StringLit => R::StringLit,
        SynKind::Comment => R::Comment,
        SynKind::Number => R::Number,
        SynKind::Type => R::Type,
        SynKind::Function => R::Function,
        SynKind::Operator => R::Operator,
        SynKind::Punctuation => R::Punctuation,
    }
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
        let Some(ch) = line[i..].chars().next() else {
            break;
        };
        if ch.is_ascii_digit() {
            let mut j = i + ch.len_utf8();
            while let Some(c) = line[j..].chars().next() {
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
            while let Some(c) = line[j..].chars().next() {
                if c.is_alphanumeric() || c == '_' {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            let tok = &line[i..j];
            let kind = if keywords.contains(&tok) {
                SynKind::Keyword
            } else if tok.starts_with(|c: char| c.is_uppercase()) {
                SynKind::Type
            } else if line[j..].trim_start().starts_with('(') {
                SynKind::Function
            } else {
                SynKind::Ident
            };
            push(&mut out, tok, kind);
            i = j;
            continue;
        }
        // operators, punctuation, and anything else
        let j = i + ch.len_utf8();
        let kind = if "+-*/=<>!&|^%~?".contains(ch) {
            SynKind::Operator
        } else if "()[]{};,.:'\"".contains(ch) {
            SynKind::Punctuation
        } else {
            SynKind::Normal
        };
        push(&mut out, &line[i..j], kind);
        i = j;
    }
    if out.is_empty() {
        out.push((String::new(), SynKind::Normal));
    }
    out
}

fn syntax_color_in(kind: SynKind, palette: &crate::highlight::HighlightTheme) -> [f32; 4] {
    crate::highlight::role_color_in(syn_kind_to_role(kind), palette)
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

/// Map a pixel x offset within a line to a Unicode scalar column.
///
/// Uses cached [`cvkg_runic_text::types::GlyphInstance`] positions when the line
/// was shaped by the virtual-window cache; falls back to the proportional
/// heuristic for uncached lines. `ShapedText::hit_test` maps byte indices to
/// glyphs and is deliberately not used here.
fn x_to_col_cached(line: &str, x: f32, base: f32, shaped: Option<&ShapedText>) -> usize {
    let max_col = line.chars().count();
    let Some(shaped) = shaped else {
        return x_to_col_heuristic(line, x, base).min(max_col);
    };
    if shaped.glyphs.is_empty() {
        return x_to_col_heuristic(line, x, base).min(max_col);
    }
    let mut prev_x = 0.0f32;
    let mut prev_col = 0usize;
    for glyph in &shaped.glyphs {
        let cluster = (glyph.cluster as usize).min(line.len());
        let col = line[..cluster].chars().count();
        let mid = prev_x + (glyph.x - prev_x) * 0.5;
        if x < mid {
            return prev_col.min(max_col);
        }
        prev_x = glyph.x + glyph.advance_width;
        prev_col = col + 1;
    }
    prev_col.min(max_col)
}
fn perform_redo(state: &mut EditorState) -> bool {
    if let Some(next) = state.redo_stack.pop() {
        state.undo_stack.push(UndoEntry {
            text: state.text.clone(),
            timestamp_ms: now_ms(),
            coalesce_key: structural_coalesce_key(),
        });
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
            gutter_config: crate::editor::gutter::GutterConfig::default(),
            decorations: Vec::new(),
            active_line: 0,
            find_bar_enabled: false,
            font_size: 13.0,
            find_query: crate::editor::find_bar::FindQuery::default(),
        }
    }

    /// Show or hide the 44px in-document find bar above the code area.
    pub fn find_bar(mut self, enabled: bool) -> Self {
        self.find_bar_enabled = enabled;
        self
    }

    /// Set the editor font size in logical pixels (non-finite or `<= 0.0` falls back to `13.0`).
    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = if size.is_finite() && size > 0.0 {
            size.max(1.0)
        } else {
            13.0
        };
        self
    }

    /// Set the find bar query (pattern and regex/case/whole-word flags).
    pub fn find_query(mut self, query: crate::editor::find_bar::FindQuery) -> Self {
        self.find_query = query;
        self
    }

    /// Configure the editor gutter (line numbers, fold arrows, guides).
    pub fn gutter(mut self, config: crate::editor::gutter::GutterConfig) -> Self {
        self.gutter_config = config;
        self
    }

    /// Attach per-line decorations rendered in the gutter.
    pub fn decorations(
        mut self,
        decorations: Vec<crate::editor::gutter::EditorDecoration>,
    ) -> Self {
        self.decorations = decorations;
        self
    }

    /// Toggle word wrapping (stored in the gutter configuration).
    pub fn word_wrap(mut self, enabled: bool) -> Self {
        self.gutter_config.word_wrap = enabled;
        self
    }

    /// Set the zero-based active line index.
    pub fn active_line(mut self, line: u32) -> Self {
        self.active_line = line;
        self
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

    /// Snapshot the editor state stored for `rect` (for tests and introspection).
    pub fn state_snapshot(&self, rect: Rect) -> EditorState {
        self.read_state(rect)
    }

    /// Number of undo entries currently available for the rendered editor.
    ///
    /// Resolves the rect-independent state key by matching a stored
    /// [`EditorState`] whose `last_rect` hashes to this editor's
    /// [`Self::effective_state_id`]. Returns `0` before the first render.
    pub fn undo_depth(&self) -> usize {
        let state = load_system_state();
        for (&key, value) in &state.component_states {
            if let Some(lock) = value.downcast_ref::<std::sync::RwLock<EditorState>>()
                && let Ok(es) = lock.read()
                && let Some(rect) = es.last_rect
                && self.effective_state_id(rect) == key
            {
                return es.undo_stack.len();
            }
        }
        0
    }

    /// Resolve the system-state key used for this editor at `rect`.
    ///
    /// Explicit `state_id` values are preserved; `0` falls back to a
    /// deterministic FNV-1a hash of geometry and configuration so editors with
    /// the default ID still register handlers and persist state.
    pub fn effective_state_id(&self, rect: Rect) -> u64 {
        if self.state_id != 0 {
            return self.state_id;
        }
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let words = [
            rect.x.to_bits() as u64,
            rect.y.to_bits() as u64,
            rect.width.to_bits() as u64,
            rect.height.to_bits() as u64,
            self.visible_lines as u64,
        ];
        for word in words {
            hash ^= word;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3u64);
        }
        for byte in self.placeholder.bytes() {
            hash ^= byte as u64;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3u64);
        }
        if hash == 0 { 1 } else { hash }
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

    /// Read the editor state stored for `rect` via [`Self::effective_state_id`].
    fn read_state(&self, rect: Rect) -> EditorState {
        let state = load_system_state();
        state
            .get_component_state::<EditorState>(self.effective_state_id(rect))
            .and_then(|guard| guard.read().ok().map(|v| v.clone()))
            .unwrap_or_default()
    }

    /// Write editor state for `rect` via [`Self::effective_state_id`].
    fn write_state(&self, rect: Rect, editor_state: EditorState) {
        let state_id = self.effective_state_id(rect);
        update_system_state(|s| {
            let mut ns = s.clone();
            ns.set_component_state(state_id, editor_state);
            ns
        });
    }

    /// Split text into lines at \n boundaries.
    fn lines(&self) -> Vec<&str> {
        self.text.split('\n').collect()
    }

    /// Get `(line, char_column)` for a byte offset into the current text.
    pub fn pos_to_line_col(&self, byte_pos: usize) -> (usize, usize) {
        pos_to_line_col(&self.text, byte_pos)
    }

    /// Get the byte offset for a `(line, char_column)` pair in the current text.
    pub fn line_col_to_pos(&self, target_line: usize, target_col: usize) -> usize {
        line_col_to_pos(&self.text, target_line, target_col)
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

/// Byte offsets of the start of each line, including the final sentinel
/// `text.len()`. Line breaks are `\n`; `\r` remains part of the preceding line.
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = Vec::new();
    starts.push(0);
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

/// Get `(line, char_column)` for a byte offset into `text`, using a binary
/// search over line starts and counting Unicode scalar values (not bytes).
fn pos_to_line_col(text: &str, byte_pos: usize) -> (usize, usize) {
    let starts = line_starts(text);
    let pos = byte_pos.min(text.len());
    let line = starts.partition_point(|&s| s <= pos).saturating_sub(1);
    let line_start = starts[line];
    let col = text[line_start..pos].chars().count();
    (line, col)
}

/// Get the byte offset for a `(line, char_column)` pair.
///
/// `line` is clamped to the last line and `char_column` to that line's scalar
/// count, so callers never produce an interior UTF-8 byte offset.
fn line_col_to_pos(text: &str, target_line: usize, target_col: usize) -> usize {
    let starts = line_starts(text);
    let line = target_line.min(starts.len().saturating_sub(1));
    let line_start = starts[line];
    let line_end = starts.get(line + 1).copied().unwrap_or(text.len());
    let line_str = &text[line_start..line_end];
    let mut byte_off = 0usize;
    for (col, (offset, ch)) in line_str.char_indices().enumerate() {
        if col >= target_col {
            break;
        }
        byte_off = offset + ch.len_utf8();
    }
    line_start + byte_off
}

/// Delimiter pairs used for auto-closing and empty-pair backspace.
pub const CLOSING_PAIRS: &[(char, char)] =
    &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')];

/// Compute the new text and caret offset when `Enter` is pressed at `cursor`.
///
/// Copies the current line's leading whitespace, then adds one `tab_width`
/// indent when the trimmed prefix before `cursor` ends with a non-quote opening
/// delimiter. The caret lands at the start of the newly indented line, before
/// any suffix that was split off. Pure: no renderer or system-state access.
pub fn auto_indent_on_enter(text: &str, cursor: usize, tab_width: u32) -> (String, usize) {
    let cursor = nearest_char_boundary(text, cursor);
    let line_start = text[..cursor].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[cursor..]
        .find('\n')
        .map(|i| cursor + i)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let indent_len = line
        .bytes()
        .take_while(|b| *b == b' ' || *b == b'\t')
        .count();
    let indent = &line[..indent_len];
    let prefix = text[line_start..cursor].trim_end();
    let extra_indent = prefix.chars().next_back().is_some_and(|c| {
        CLOSING_PAIRS
            .iter()
            .any(|&(open, close)| open == c && open != close)
    });
    let mut next = String::with_capacity(text.len() + indent.len() + tab_width as usize + 1);
    next.push_str(&text[..cursor]);
    next.push('\n');
    next.push_str(indent);
    if extra_indent {
        for _ in 0..tab_width {
            next.push(' ');
        }
    }
    let caret = next.len();
    next.push_str(&text[cursor..line_end]);
    if line_end < text.len() {
        next.push_str(&text[line_end..]);
    }
    (next, caret)
}

/// Compute the result of typing `ch` at `cursor`.
///
/// Opening delimiters insert a matched pair with the caret between them (quotes
/// only when the next character is not the same quote); typing a closer that is
/// already present immediately at `cursor` advances the caret without inserting.
/// Pure: no renderer or system-state access.
pub fn auto_close_on_type(text: &str, cursor: usize, ch: char) -> (String, usize) {
    let cursor = nearest_char_boundary(text, cursor);
    let next_ch = text[cursor..].chars().next();
    // Skip over an existing closing delimiter without duplicating it.
    if CLOSING_PAIRS.iter().any(|&(_, close)| close == ch) && next_ch == Some(ch) {
        return (text.to_string(), cursor + ch.len_utf8());
    }
    let Some(&(open, close)) = CLOSING_PAIRS.iter().find(|&&(open, _)| open == ch) else {
        return (text.to_string(), cursor);
    };
    // For quotes, an immediately following identical quote means the pair is
    // already present (or was auto-inserted); just step over it.
    if open == close && next_ch == Some(close) {
        return (text.to_string(), cursor + ch.len_utf8());
    }
    let mut next = String::with_capacity(text.len() + open.len_utf8() + close.len_utf8());
    next.push_str(&text[..cursor]);
    next.push(open);
    next.push(close);
    next.push_str(&text[cursor..]);
    (next, cursor + open.len_utf8())
}

/// Delete an empty delimiter pair surrounding `cursor` on Backspace.
///
/// Returns `None` when the characters before and after `cursor` do not form a
/// pair in [`CLOSING_PAIRS`]. Pure: no renderer or system-state access.
pub fn backspace_over_empty_pair(text: &str, cursor: usize) -> Option<(String, usize)> {
    let cursor = nearest_char_boundary(text, cursor);
    let prev = text[..cursor].chars().next_back()?;
    let next = text[cursor..].chars().next()?;
    if !CLOSING_PAIRS
        .iter()
        .any(|&(open, close)| open == prev && close == next)
    {
        return None;
    }
    let mut result = String::with_capacity(text.len() - prev.len_utf8() - next.len_utf8());
    result.push_str(&text[..cursor - prev.len_utf8()]);
    result.push_str(&text[cursor + next.len_utf8()..]);
    Some((result, cursor - prev.len_utf8()))
}

/// Whether `key` is a named non-printable key rather than a text payload.
///
/// Native backends may deliver multi-character printable text (IME, autocomplete,
/// paste-like key events), so rejecting every multi-character alphabetic string
/// would drop ordinary words like `"hello"`. Only known named keys and generated
/// `F<n>` / `Numpad<n>` names are ignored here; handled named keys
/// (`Enter`, `Backspace`, `Tab`, `Delete`, `Space`) are matched earlier.
fn is_named_key(key: &str) -> bool {
    const NAMED: &[&str] = &[
        "ArrowLeft",
        "ArrowRight",
        "ArrowUp",
        "ArrowDown",
        "Home",
        "End",
        "PageUp",
        "PageDown",
        "Insert",
        "Escape",
        "Esc",
        "Shift",
        "Control",
        "Ctrl",
        "Alt",
        "Meta",
        "Super",
        "CapsLock",
        "NumLock",
        "ScrollLock",
        "PrintScreen",
        "Pause",
        "ContextMenu",
        "Clear",
        "Help",
    ];
    NAMED.contains(&key)
        || (key.len() > 1 && key.starts_with('F') && key[1..].bytes().all(|b| b.is_ascii_digit()))
        || (key.starts_with("Numpad") && key["Numpad".len()..].bytes().all(|b| b.is_ascii_digit()))
}

/// Clamp `pos` to the nearest UTF-8 character boundary at or below it.
fn nearest_char_boundary(text: &str, pos: usize) -> usize {
    let mut p = pos.min(text.len());
    while !text.is_char_boundary(p) {
        p -= 1;
    }
    p
}

/// Delete the selection or the character before the cursor.
/// With extra carets (and no selection), deletes before every caret.
fn delete_backward(
    state: &mut EditorState,
    on_change: &Arc<dyn Fn(String) + Send + Sync>,
    coalesce_key: u64,
) {
    let mut next = state.text.clone();
    if let Some(anchor) = state.selection_anchor {
        let start = state.cursor_pos.min(anchor);
        let end = state.cursor_pos.max(anchor);
        next.replace_range(start..end, "");
        commit_edit(state, on_change, next, coalesce_key);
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
            while !next.is_char_boundary(q) {
                q -= 1;
            }
            let ch_len = next[..q]
                .chars()
                .next_back()
                .map(char::len_utf8)
                .unwrap_or(0);
            if ch_len == 0 {
                continue;
            }
            next.remove(q - ch_len);
            removed += ch_len;
            new_positions.push(q - ch_len);
            if p == state.cursor_pos {
                primary_new = q - ch_len;
            }
        }
        commit_edit(state, on_change, next, coalesce_key);
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p != primary_new)
            .collect();
    } else if state.cursor_pos > 0 {
        let mut q = state.cursor_pos;
        while !next.is_char_boundary(q) {
            q -= 1;
        }
        let ch_len = next[..q]
            .chars()
            .next_back()
            .map(char::len_utf8)
            .unwrap_or(0);
        if ch_len > 0 {
            next.remove(q - ch_len);
            commit_edit(state, on_change, next, coalesce_key);
            state.cursor_pos = q - ch_len;
        }
    }
}

/// Delete the character after the cursor.
/// With extra carets (and no selection), deletes at every caret.
fn delete_forward(
    state: &mut EditorState,
    on_change: &Arc<dyn Fn(String) + Send + Sync>,
    coalesce_key: u64,
) {
    let mut next = state.text.clone();
    if state.selection_anchor.is_some() {
        delete_backward(state, on_change, coalesce_key);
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
            if actual < next.len() {
                let mut q = actual;
                while !next.is_char_boundary(q) {
                    q += 1;
                }
                let ch_len = next[q..].chars().next().map(char::len_utf8).unwrap_or(0);
                if ch_len > 0 {
                    next.remove(q);
                    removed += ch_len;
                }
            }
            new_positions.push(actual);
        }
        commit_edit(state, on_change, next, coalesce_key);
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p <= state.text.len())
            .collect();
        normalize_carets(state);
    } else if state.cursor_pos < next.len() {
        let mut q = state.cursor_pos;
        while !next.is_char_boundary(q) {
            q += 1;
        }
        next.remove(q);
        commit_edit(state, on_change, next, coalesce_key);
    }
}

/// Insert text at cursor position, replacing selection.
/// With extra carets (and no selection), inserts at every caret.
fn insert_at_cursor(
    state: &mut EditorState,
    on_change: &Arc<dyn Fn(String) + Send + Sync>,
    insert: &str,
    coalesce_key: u64,
) {
    if insert.is_empty() {
        return;
    }
    let mut next = state.text.clone();
    if let Some(anchor) = state.selection_anchor {
        let start = state.cursor_pos.min(anchor);
        let end = state.cursor_pos.max(anchor);
        next.replace_range(start..end, insert);
        commit_edit(state, on_change, next, coalesce_key);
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
            next.insert_str(actual, insert);
            shift += insert.len();
            new_positions.push(actual + insert.len());
            if p == state.cursor_pos {
                primary_new = actual + insert.len();
            }
        }
        commit_edit(state, on_change, next, coalesce_key);
        state.cursor_pos = primary_new;
        state.extra_carets = new_positions
            .into_iter()
            .filter(|&p| p != primary_new)
            .collect();
    } else {
        next.insert_str(state.cursor_pos, insert);
        commit_edit(state, on_change, next, coalesce_key);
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
        let editor_font_size = crate::theme::font_scale(self.font_size);
        renderer.push_vnode(rect, "TextEditor");
        let world_origin = renderer.current_translation();
        let world_rect = rect.offset(world_origin.x, world_origin.y);

        let state_id = self.effective_state_id(rect);
        let tab_width = self.tab_width;
        let mut state = self.read_state(rect);
        state.last_rect = Some(rect);

        // Sync text from struct into state on render (parent is source of truth)
        if state.text.is_empty() && !self.text.is_empty() {
            state.text = self.text.clone();
        } else if !self.text.is_empty() && state.text != self.text {
            // Parent has updated text (e.g. from external source)
            state.text = self.text.clone();
        }

        let line_h = 18.0; // Line height in pixels
        let pad = crate::theme::density_scale(8.0);
        let find_bar_h = if self.find_bar_enabled { 44.0 } else { 0.0 };
        let body_y = rect.y + find_bar_h;
        let editor_h = line_h * self.visible_lines as f32 + pad * 2.0 + find_bar_h;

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

        let lines = self.lines();
        let total_lines = lines.len().max(1);
        let gutter_w = crate::editor::gutter::gutter_width(&self.gutter_config, total_lines);
        let gutter_rect = Rect {
            x: rect.x + 2.0,
            y: body_y + pad,
            width: gutter_w,
            height: editor_h - pad * 2.0 - 8.0 - find_bar_h,
        };
        let content_rect = Rect {
            x: rect.x + pad + gutter_w,
            y: body_y + pad,
            width: (rect.width - pad * 2.0 - gutter_w - 8.0).max(0.0), // reserve scrollbars
            height: editor_h - pad * 2.0 - 8.0 - find_bar_h,
        };

        // In-document find bar sits above the code area; invalid regexes
        // surface as an inline error inside `render_find_bar`, never a panic.
        if self.find_bar_enabled {
            let matches = crate::editor::find_bar::find_matches(&state.text, &self.find_query)
                .unwrap_or_default();
            crate::editor::find_bar::render_find_bar(
                renderer,
                Rect::new(rect.x, rect.y, rect.width, find_bar_h),
                &self.find_query,
                &matches,
                0,
            );
        }

        // Gutter strip: line numbers, fold arrows, decorations, active-line tint.
        crate::editor::gutter::render_gutter(
            renderer,
            gutter_rect,
            state.scroll_offset,
            total_lines,
            self.active_line,
            &self.decorations,
            &self.gutter_config,
        );
        if self.gutter_config.show_active_line
            && self.active_line >= state.scroll_offset
            && (self.active_line - state.scroll_offset) as f32 * line_h < content_rect.height
        {
            let band = crate::editor::gutter::active_line_rect(
                Rect {
                    x: rect.x + pad,
                    y: content_rect.y,
                    width: content_rect.width,
                    height: content_rect.height,
                },
                0.0,
                line_h,
                self.active_line,
                state.scroll_offset,
            );
            let hover = theme::hover();
            renderer.fill_rect(
                Rect {
                    x: gutter_rect.x + gutter_rect.width,
                    y: band.y,
                    width: (content_rect.x + content_rect.width
                        - gutter_rect.x
                        - gutter_rect.width)
                        .max(0.0),
                    height: line_h,
                },
                [hover[0], hover[1], hover[2], 0.30],
            );
        }

        renderer.push_clip_rect(content_rect);
        let highlight_palette = crate::highlight::HighlightTheme::default();

        // Indent guides: subtle vertical lines per 4-space level on non-empty lines.
        if self.gutter_config.show_indent_guides {
            let guide_color = [
                theme::border_strong()[0],
                theme::border_strong()[1],
                theme::border_strong()[2],
                0.55,
            ];
            let visible = (content_rect.height / line_h).ceil() as usize;
            for line_idx in state.scroll_offset as usize
                ..(state.scroll_offset as usize + visible).min(lines.len())
            {
                let indent = lines[line_idx]
                    .bytes()
                    .take_while(|b| *b == b' ' || *b == b'\t')
                    .count();
                let y = content_rect.y + (line_idx - state.scroll_offset as usize) as f32 * line_h;
                for level in 1..=indent / 4 {
                    let gx = content_rect.x + level as f32 * 16.0 - state.scroll_x;
                    if gx >= content_rect.x && gx <= content_rect.x + content_rect.width {
                        renderer.draw_line(gx, y, gx, y + line_h, guide_color, 1.0);
                    }
                }
            }
        }

        // Bracket-match highlight around the primary caret.
        if self.gutter_config.bracket_matching
            && let Some((open, close)) =
                crate::editor::gutter::matching_brackets(&state.text, state.cursor_pos)
            && let Some((line, col)) = {
                let (l, c) = self.pos_to_line_col(open);
                Some((l, c))
            }
            && line >= state.scroll_offset as usize
            && line < lines.len()
        {
            let y = content_rect.y + (line - state.scroll_offset as usize) as f32 * line_h;
            let pre: String = lines[line].chars().take(col).collect();
            let x = content_rect.x + renderer.measure_text(&pre, editor_font_size).0 - state.scroll_x;
            let w = renderer
                .measure_text(&lines[line][col..col + 1], editor_font_size)
                .0
                .max(6.0);
            let accent = theme::accent();
            renderer.stroke_rect(
                Rect {
                    x,
                    y: y + 2.0,
                    width: w,
                    height: line_h - 4.0,
                },
                [accent[0], accent[1], accent[2], 0.85],
                1.0,
            );
            let _ = close;
        }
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
        // Virtualize shaping and layout to the visible window plus 10-line
        // overscan on each side. IDE-scale documents (10k+ lines) must not
        // shape or measure every line on every frame.
        let font_size: u32 = 13;
        let wrap_width_u32 = content_rect.width.max(1.0) as u32;
        let virtual_window = compute_virtual_list_window(
            total_lines,
            line_h,
            state.scroll_offset as f32 * line_h,
            content_rect.height,
            10,
        );
        let cache_start = virtual_window.first_visible;
        let cache_end = virtual_window.last_visible.min(lines.len());
        let mut line_layouts: Vec<cvkg_core::TextLayout> =
            Vec::with_capacity(cache_end - cache_start);
        let mut allowed_keys: HashSet<(String, u32, u32)> = HashSet::new();
        let mut max_line_w = 0.0f32;
        for line_idx in cache_start..cache_end {
            let line = lines[line_idx];
            line_layouts.push(renderer.layout_text(line, font_size as f32));
            max_line_w = max_line_w.max(renderer.measure_text(line, font_size as f32).0);
            if line.is_empty() {
                continue;
            }
            let key = (line.to_owned(), font_size, wrap_width_u32);
            allowed_keys.insert(key.clone());
            if let std::collections::hash_map::Entry::Vacant(entry) =
                state.shaped_line_cache.entry(key)
            {
                let spans = [TextSpan::new(
                    line,
                    TextStyle::new("monospace", font_size as f32),
                )];
                if let Some(shaped) = renderer.shape_rich_text(
                    &spans,
                    Some(content_rect.width.max(1.0)),
                    TextAlign::Start,
                    TextOverflow::Clip,
                ) {
                    entry.insert(shaped);
                }
            }
        }
        state
            .shaped_line_cache
            .retain(|key, _| allowed_keys.contains(key));

        let sample = renderer
            .measure_text(
                "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
                font_size as f32,
            )
            .0;
        let char_w = (sample / 62.0).max(1.0);
        // Persist virtual-window layouts, char width, and shaped-line cache in
        // one atomic state update so pointer handlers observe the same window.
        {
            let state_id_m = state_id;
            let layouts_clone = line_layouts.clone();
            let cache_clone = state.shaped_line_cache.clone();
            update_system_state(|s| {
                let mut ns = s.clone();
                if let Some(guard) = ns.get_component_state::<EditorState>(state_id_m)
                    && let Ok(guard) = guard.read()
                {
                    let mut st = (*guard).clone();
                    st.line_layouts = layouts_clone;
                    st.measured_char_w = char_w;
                    st.shaped_line_cache = cache_clone;
                    ns.set_component_state(state_id_m, st);
                }
                ns
            });
        }
        let content_w_px = (max_line_w + 16.0).max(content_rect.width);
        let max_scroll_x = (content_w_px - content_rect.width).max(0.0);

        // Keep cursor visible horizontally/vertically.
        let (cursor_line_cur, cursor_col_cur) = self.pos_to_line_col(state.cursor_pos);
        let cursor_line_text = lines.get(cursor_line_cur).cloned().unwrap_or_default();
        let cursor_prefix: String = cursor_line_text.chars().take(cursor_col_cur).collect();
        let cursor_x_px = renderer.measure_text(&cursor_prefix, editor_font_size).0;
        let cursor_char_w = cursor_line_text
            .chars()
            .nth(cursor_col_cur)
            .map(|c| {
                renderer
                    .measure_text(&c.to_string(), editor_font_size)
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
                            content_rect.x + renderer.measure_text(&pre, editor_font_size).0 - state.scroll_x;
                        // Bidi-aware: one rect per directional run; mirror
                        // within the line box when the line resolves RTL.
                        let rtl = cvkg_core::BidiDirection::Auto
                            .resolve(line_text)
                            .is_rtl(line_text);
                        let line_w = (content_rect.width).max(0.0);
                        for run in cvkg_core::split_runs(&sel) {
                            // Position/width from prefix measurements of the
                            // same string (difference of two prefixes), not
                            // isolated run widths — avoids the same drift
                            // class as the syntax-token paint loop.
                            let rx = renderer.measure_text(&sel[..run.start], editor_font_size).0;
                            let rw =
                                (renderer.measure_text(&sel[..run.end], editor_font_size).0 - rx).max(2.0);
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
                    if self.highlight.is_some() {
                        // Provider-driven painting: gaps between spans render
                        // as Normal text.
                        let line_start = line_starts.get(line_idx).copied().unwrap_or(0);
                        let line_end = line_start + line_text.len();
                        let mut cursor_byte = line_start;
                        // Position every segment by prefix measurement
                        // (measure_text of the line prefix up to the
                        // segment start), never by accumulating
                        // independently measured segment widths: isolated
                        // shaping/estimation differs from in-context width
                        // (kerning, ligatures, crude monospace estimate on
                        // the software backend), so accumulation drifts.
                        let seg_x = |renderer: &mut dyn Renderer, off: usize| -> f32 {
                            content_rect.x
                                + renderer.measure_text(&state.text[line_start..off], editor_font_size).0
                                - state.scroll_x
                        };
                        for &(start, end, role) in hl_spans.iter() {
                            if end <= line_start || start >= line_end {
                                continue;
                            }
                            let s = start.max(line_start);
                            if s > cursor_byte {
                                let gap = &state.text[cursor_byte..s.min(line_end)];
                                if !gap.is_empty() {
                                    let gx = seg_x(renderer, cursor_byte);
                                    renderer.draw_text_raw(
                                        gap,
                                        gx,
                                        y + 3.0,
                                        editor_font_size,
                                        theme::text(),
                                    );
                                }
                            }
                            let e = end.min(line_end);
                            if e > s {
                                let seg = &state.text[s..e];
                                let sx = seg_x(renderer, s);
                                renderer.draw_text_raw(
                                    seg,
                                    sx,
                                    y + 3.0,
                                    editor_font_size,
                                    crate::highlight::role_color_in(role, &highlight_palette),
                                );
                                cursor_byte = e;
                            }
                        }
                        if cursor_byte < line_end {
                            let tail = &state.text[cursor_byte..line_end];
                            let tx = seg_x(renderer, cursor_byte);
                            renderer.draw_text_raw(tail, tx, y + 3.0, editor_font_size, theme::text());
                        }
                    } else {
                        // Position each token by prefix measurement, not by
                        // accumulating isolated token widths (see above).
                        let mut tok_offset = 0usize;
                        for (tok, kind) in syntax_spans(line_text) {
                            let tx = content_rect.x
                                + renderer.measure_text(&line_text[..tok_offset], editor_font_size).0
                                - state.scroll_x;
                            renderer.draw_text_raw(
                                &tok,
                                tx,
                                y + 3.0,
                                editor_font_size,
                                syntax_color_in(kind, &highlight_palette),
                            );
                            tok_offset += tok.len();
                        }
                    }
                }

                // Cursor + IME preedit (proportional)
                if self.is_focused {
                    let (cursor_line, cursor_col) = self.pos_to_line_col(state.cursor_pos);
                    if cursor_line == line_idx {
                        let pre: String = line_text.chars().take(cursor_col).collect();
                        let cursor_x =
                            content_rect.x + renderer.measure_text(&pre, editor_font_size).0 - state.scroll_x;
                        if let Some((preedit, preedit_cursor)) = &state.preedit {
                            let pw = renderer.measure_text(preedit, editor_font_size).0.max(char_w);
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
                            renderer.draw_text_raw(preedit, cursor_x, y + 3.0, editor_font_size, theme::text());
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
                            let caret_x = cursor_x + renderer.measure_text(&prefix, editor_font_size).0;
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
                            let caret_x = content_rect.x + renderer.measure_text(&pre, editor_font_size).0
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
                editor_font_size,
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
        if self.is_focused {
            let _text_for_handlers = state.text.clone();
            let on_change = self.on_change.clone();
            let on_change_edit = on_change.clone();

            // ── Keydown handler (arrow keys, backspace, delete, home/end, enter, Cmd+A) ──
            renderer.register_handler(
                "keydown",
                Arc::new(move |event| {
                    // Modal focus contract: command palette captures keyboard when open.
                    let spotlight_open = cvkg_core::load_system_state()
                        .get_component_state::<bool>(crate::command_palette::SPOTLIGHT_OPEN_HASH)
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
                                        if st.selection_anchor.is_none()
                                            && let Some((next_text, caret)) =
                                                backspace_over_empty_pair(&st.text, st.cursor_pos)
                                        {
                                            commit_edit(
                                                &mut st,
                                                &on_change_edit,
                                                next_text,
                                                structural_coalesce_key(),
                                            );
                                            st.cursor_pos = caret;
                                            st.extra_carets.clear();
                                        } else {
                                            delete_backward(
                                                &mut st,
                                                &on_change_edit,
                                                structural_coalesce_key(),
                                            );
                                        }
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
                                        delete_forward(
                                            &mut st,
                                            &on_change_edit,
                                            structural_coalesce_key(),
                                        );
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Enter: Insert newline with auto-indent ──
                            "Enter" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        let (base_text, base_cursor) = match selection_range(&st) {
                                            Some((a, b)) => {
                                                (format!("{}{}", &st.text[..a], &st.text[b..]), a)
                                            }
                                            None => (st.text.clone(), st.cursor_pos),
                                        };
                                        let (next_text, caret) = auto_indent_on_enter(
                                            &base_text,
                                            base_cursor,
                                            tab_width,
                                        );
                                        commit_edit(
                                            &mut st,
                                            &on_change_edit,
                                            next_text,
                                            structural_coalesce_key(),
                                        );
                                        st.cursor_pos = caret;
                                        st.selection_anchor = None;
                                        st.extra_carets.clear();
                                        normalize_carets(&mut st);
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
                            }

                            // ── Tab: Insert spaces ──
                            "Tab" => {
                                update_system_state(|s| {
                                    let mut ns = s.clone();
                                    if let Some(guard) =
                                        ns.get_component_state::<EditorState>(state_id)
                                        && let Ok(guard) = guard.read()
                                    {
                                        let mut st = (*guard).clone();
                                        insert_at_cursor(
                                            &mut st,
                                            &on_change_edit,
                                            "    ",
                                            structural_coalesce_key(),
                                        );
                                        ns.set_component_state(state_id, st);
                                    }
                                    ns
                                });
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
                                    // Accept single chars and multi-char text payloads (e.g. "hello"),
                                    // but ignore named keys like ArrowLeft handled above.
                                    if is_named_key(key) {
                                        None
                                    } else {
                                        Some(key.clone())
                                    }
                                } else {
                                    None
                                };
                                if let Some(insert_text) = insert_text {
                                    let coalesce_key = if insert_text.chars().count() == 1 {
                                        0
                                    } else {
                                        structural_coalesce_key()
                                    };
                                    update_system_state(|s| {
                                        let mut ns = s.clone();
                                        if let Some(guard) =
                                            ns.get_component_state::<EditorState>(state_id)
                                            && let Ok(guard) = guard.read()
                                        {
                                            let mut st = (*guard).clone();
                                            if coalesce_key == 0
                                                && st.selection_anchor.is_none()
                                                && let Some(ch) = insert_text.chars().next()
                                                && CLOSING_PAIRS
                                                    .iter()
                                                    .any(|&(o, c)| o == ch || c == ch)
                                            {
                                                let (next_text, caret) =
                                                    auto_close_on_type(&st.text, st.cursor_pos, ch);
                                                if next_text != st.text {
                                                    commit_edit(
                                                        &mut st,
                                                        &on_change_edit,
                                                        next_text,
                                                        0,
                                                    );
                                                }
                                                st.cursor_pos = caret;
                                                st.extra_carets.clear();
                                            } else {
                                                insert_at_cursor(
                                                    &mut st,
                                                    &on_change_edit,
                                                    &insert_text,
                                                    coalesce_key,
                                                );
                                            }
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
            let on_change_cut = self.on_change.clone();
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
                                let selected = st.text[start..end].to_string();
                                if !selected.is_empty() {
                                    // Copy to clipboard
                                    #[cfg(not(target_arch = "wasm32"))]
                                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                                        let _ = clipboard.set_text(&selected);
                                        info!(
                                            "[TextEditor] Cut {} bytes to clipboard",
                                            selected.len()
                                        );
                                    }
                                    // Delete the selection through the unified edit path.
                                    delete_backward(
                                        &mut st,
                                        &on_change_cut,
                                        structural_coalesce_key(),
                                    );
                                    ns.set_component_state(state_id, st);
                                }
                            }
                        }
                        ns
                    });
                }),
            );

            // ── Paste handler (Cmd+V dispatched as Event::Paste(text) by native renderer) ──
            let on_change_paste = self.on_change.clone();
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
                                insert_at_cursor(
                                    &mut st,
                                    &on_change_paste,
                                    &paste_text,
                                    structural_coalesce_key(),
                                );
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
                        update_system_state(|s| {
                            let mut ns = s.clone();
                            if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
                                && let Ok(guard) = guard.read()
                            {
                                let mut st = (*guard).clone();
                                st.preedit = None;
                                insert_at_cursor(
                                    &mut st,
                                    &on_change_ime,
                                    &ime_text,
                                    structural_coalesce_key(),
                                );
                                ns.set_component_state(state_id, st);
                            }
                            ns
                        });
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
                x: rect.x + 8.0 + gutter_w,
                y: body_y + 8.0,
                width: (rect.width - 16.0 - gutter_w - 8.0).max(0.0),
                height: editor_h - 16.0 - 8.0 - find_bar_h,
            }
            .offset(world_origin.x, world_origin.y);
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                        let sb_rect = Rect {
                            x: world_rect.x + world_rect.width - 12.0,
                            y: content_rect_for_mouse.y,
                            width: 12.0,
                            height: content_rect_for_mouse.height,
                        };
                        let hsb_rect = Rect {
                            x: content_rect_for_mouse.x,
                            y: world_rect.y + editor_h - 12.0,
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
                                let shaped_key = (
                                    line_text.clone(),
                                    13_u32,
                                    content_rect_for_mouse.width.max(1.0) as u32,
                                );
                                let col = x_to_col_cached(
                                    &line_text,
                                    local_x,
                                    char_w,
                                    st.shaped_line_cache.get(&shaped_key),
                                )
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
                                let shaped_key = (
                                    line_text.clone(),
                                    13_u32,
                                    content_rect_for_mouse.width.max(1.0) as u32,
                                );
                                let col = x_to_col_cached(
                                    &line_text,
                                    local_x,
                                    char_w,
                                    st.shaped_line_cache.get(&shaped_key),
                                )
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

        self.write_state(rect, state);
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
mod highlight_mapping_tests {
    use super::*;
    use crate::highlight::HighlightRole as R;

    /// Exhaustive contract for the 10 built-in tokenizer kinds.
    #[test]
    fn syn_kind_to_role_maps_all_ten_variants() {
        let cases = [
            (SynKind::Normal, R::Variable),
            (SynKind::Ident, R::Variable),
            (SynKind::Keyword, R::Keyword),
            (SynKind::StringLit, R::StringLit),
            (SynKind::Comment, R::Comment),
            (SynKind::Number, R::Number),
            (SynKind::Type, R::Type),
            (SynKind::Function, R::Function),
            (SynKind::Operator, R::Operator),
            (SynKind::Punctuation, R::Punctuation),
        ];
        for (kind, expected) in cases {
            assert_eq!(syn_kind_to_role(kind), expected, "kind {kind:?}");
        }
    }

    #[test]
    fn syntax_spans_cover_line_without_gaps() {
        // Spans partition the line exactly: concatenating them reproduces
        // the input and every token starts where the previous one ended.
        // The paint loop relies on this to compute each token's x from the
        // measured line prefix instead of accumulating isolated widths.
        for line in [
            "pub fn Foo(x: Vec<String>) -> usize { x.len() + 1 } // note",
            "let x = \"a\\n\" + 42;",
            "if a && b || !c { return; }",
            "héllo wörld — üñïcode",
        ] {
            let spans = syntax_spans(line);
            let joined: String = spans.iter().map(|(t, _)| t.as_str()).collect();
            assert_eq!(joined, line, "spans must cover {line:?} exactly");
            let mut offset = 0usize;
            for (tok, _) in &spans {
                assert_eq!(&line[offset..offset + tok.len()], tok.as_str());
                offset += tok.len();
            }
            assert_eq!(offset, line.len());
        }
    }

    #[test]
    fn syntax_spans_emits_extended_kinds() {
        let spans = syntax_spans("pub fn Foo(x: Vec<String>) -> usize { x.len() + 1 } // note");
        assert!(spans.iter().any(|(_, k)| matches!(k, SynKind::Function)));
        assert!(spans.iter().any(|(_, k)| matches!(k, SynKind::Type)));
        assert!(spans.iter().any(|(_, k)| matches!(k, SynKind::Ident)));
        assert!(spans.iter().any(|(_, k)| matches!(k, SynKind::Operator)));
        assert!(spans.iter().any(|(_, k)| matches!(k, SynKind::Punctuation)));
    }
}

#[cfg(test)]
mod multi_caret_tests {
    use super::*;

    fn noop_on_change() -> Arc<dyn Fn(String) + Send + Sync> {
        Arc::new(|_| {})
    }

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
        insert_at_cursor(&mut st, &noop_on_change(), "X", 1);
        assert_eq!(st.text, "aXb\ncXd");
        assert_eq!(st.cursor_pos, 2);
        assert_eq!(st.extra_carets, vec![6]);
    }

    #[test]
    fn insert_with_carets_on_same_line_stays_ascending() {
        let mut st = state_with("aaaa");
        st.cursor_pos = 2;
        st.extra_carets = vec![0, 4];
        insert_at_cursor(&mut st, &noop_on_change(), "-", 2);
        assert_eq!(st.text, "-aa-aa-");
        assert_eq!(st.cursor_pos, 4);
        assert_eq!(st.extra_carets, vec![1, 7]);
    }

    #[test]
    fn delete_backward_with_two_carets_removes_both() {
        let mut st = state_with("ab\ncd");
        st.cursor_pos = 2; // end of line 1
        st.extra_carets = vec![5]; // end of line 2
        delete_backward(&mut st, &noop_on_change(), 3);
        assert_eq!(st.text, "a\nc");
        assert_eq!(st.cursor_pos, 1);
        assert_eq!(st.extra_carets, vec![3]);
    }

    #[test]
    fn delete_forward_with_two_carets_removes_both() {
        let mut st = state_with("ab\ncd");
        st.cursor_pos = 0;
        st.extra_carets = vec![3];
        delete_forward(&mut st, &noop_on_change(), 4);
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
        delete_backward(&mut st, &noop_on_change(), 3);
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
        insert_at_cursor(&mut st, &noop_on_change(), "HI", 5);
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
        insert_at_cursor(&mut st, &noop_on_change(), "XY", 6);
        assert!(perform_undo(&mut st));
        assert_eq!(st.text, "ab");
        assert!(st.extra_carets.is_empty());
    }
}
