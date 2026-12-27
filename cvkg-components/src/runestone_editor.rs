//! RunestoneEditor -- language-aware syntax-highlighted code editor.
//!
//! Consolidates the editing model of [`crate::text_editor::TextEditor`]
//! (caret, selection, IME, undo coalescing, auto-indent, closing pairs,
//! find bar, gutter decorations) with language-aware highlighting.
//! The original Norse-named type and its `CodeEditor`/`Editor` aliases remain.

use crate::editor::gutter::{EditorDecoration, GutterConfig};
use crate::highlight::{HighlightProvider, HighlightRole};
use crate::text_editor::TextEditor;
use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex};

/// A lightweight language-aware [`HighlightProvider`] for CVKG's built-in
/// editor. App-layer semantic providers (tree-sitter, LSP) override it via
/// [`RunestoneEditor::highlight`].
#[derive(Debug, Clone)]
pub struct LanguageHighlightProvider {
    language: String,
}

impl LanguageHighlightProvider {
    /// Create a provider for `language` (e.g. `"rust"`, `"runic"`, `"python"`).
    pub fn new(language: impl Into<String>) -> Self {
        Self {
            language: language.into(),
        }
    }

    /// Language tag this provider was configured for.
    pub fn language(&self) -> &str {
        &self.language
    }
}

impl HighlightProvider for LanguageHighlightProvider {
    fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)> {
        let mut spans = Vec::new();
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            // Line comments.
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                let start = i;
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                spans.push((start, i, HighlightRole::Comment));
                continue;
            }
            // String literals.
            if b == b'"' {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' && bytes[i] != b'\n' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                    }
                    i += 1;
                }
                if i < bytes.len() && bytes[i] == b'"' {
                    i += 1;
                }
                spans.push((start, i, HighlightRole::StringLit));
                continue;
            }
            // Numbers.
            if b.is_ascii_digit() {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
                spans.push((start, i, HighlightRole::Number));
                continue;
            }
            // Identifiers and keywords.
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &text[start..i];
                let role = match word {
                    "fn" | "let" | "pub" | "use" | "mod" | "struct" | "enum" | "impl" | "if"
                    | "else" | "for" | "while" | "return" | "match" | "const" | "incantation" => {
                        HighlightRole::Keyword
                    }
                    "String" | "Vec" | "usize" | "i32" | "Option" | "Result" | "bool" | "rune"
                    | "spell" => HighlightRole::Type,
                    _ if bytes.get(i) == Some(&b'(') => HighlightRole::Function,
                    _ => HighlightRole::Variable,
                };
                spans.push((start, i, role));
                continue;
            }
            if b"(){}[]:;,.+-*/=<>".contains(&b) {
                spans.push((i, i + 1, HighlightRole::Punctuation));
            }
            i += 1;
        }
        spans
    }
}

/// Syntax-highlighted code editor with a full text-editing model.
///
/// Delegates rendering and interaction to [`TextEditor`], so caret, selection,
/// IME, undo coalescing, auto-indent, closing pairs, find bar and gutter
/// decorations all work identically. `text` stays synchronized with the
/// live buffer via the shared `on_change` callback.
#[derive(Clone)]
pub struct RunestoneEditor {
    /// Initial text content passed to the constructor. Live edits are tracked
    /// in [`Self::live_text`] and surfaced through [`Self::on_change`].
    pub text: String,
    /// Language tag passed to the default [`LanguageHighlightProvider`].
    pub language: String,
    on_change: Option<Arc<dyn Fn(String) + Send + Sync>>,
    highlight: Option<Arc<dyn HighlightProvider>>,
    gutter_config: GutterConfig,
    decorations: Vec<EditorDecoration>,
    active_line: u32,
    is_focused: bool,
    state_id: u64,
    visible_lines: u32,
    live_text: Arc<Mutex<String>>,
}

/// Standard English alias for RunestoneEditor.
pub use RunestoneEditor as CodeEditor;

impl Default for RunestoneEditor {
    fn default() -> Self {
        Self::new("")
    }
}

impl RunestoneEditor {
    /// Create a code editor with `text` and the default `"runic"` language.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            live_text: Arc::new(Mutex::new(text.clone())),
            text,
            language: "runic".into(),
            on_change: None,
            highlight: None,
            gutter_config: GutterConfig::default(),
            decorations: Vec::new(),
            active_line: 0,
            is_focused: false,
            state_id: 0,
            visible_lines: 10,
        }
    }

    /// Set the language tag for the built-in provider.
    pub fn language(mut self, lang: impl Into<String>) -> Self {
        self.language = lang.into();
        self
    }

    /// Register a callback fired whenever editor text changes.
    pub fn on_change(mut self, cb: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }

    /// Override the syntax highlighting provider (e.g. LSP semantic tokens).
    pub fn highlight(mut self, provider: Arc<dyn HighlightProvider>) -> Self {
        self.highlight = Some(provider);
        self
    }

    /// Configure the gutter.
    pub fn gutter(mut self, config: GutterConfig) -> Self {
        self.gutter_config = config;
        self
    }

    /// Attach gutter decorations.
    pub fn decorations(mut self, decorations: Vec<EditorDecoration>) -> Self {
        self.decorations = decorations;
        self
    }

    /// Set the active line index.
    pub fn active_line(mut self, line: u32) -> Self {
        self.active_line = line;
        self
    }

    /// Focus the editor so keyboard handlers are active.
    pub fn focused(mut self, focused: bool) -> Self {
        self.is_focused = focused;
        self
    }

    /// Set the system-state identifier used for editor state persistence.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Number of visible lines in the viewport.
    pub fn visible_lines(mut self, lines: u32) -> Self {
        self.visible_lines = lines;
        self
    }

    /// Current live buffer text.
    pub fn live_text(&self) -> String {
        self.live_text
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| self.text.clone())
    }

    /// Build the underlying [`TextEditor`] that owns the editing model.
    pub fn text_editor(&self) -> TextEditor {
        let live = self.live_text();
        let shared = self.live_text.clone();
        let external = self.on_change.clone();
        let mut editor = TextEditor::new(move |text| {
            if let Ok(mut slot) = shared.lock() {
                *slot = text.clone();
            }
            if let Some(cb) = &external {
                cb(text);
            }
        })
        .text(live)
        .gutter(self.gutter_config.clone())
        .decorations(self.decorations.clone())
        .active_line(self.active_line)
        .focused(self.is_focused)
        .state_id(self.state_id)
        .visible_lines(self.visible_lines);
        let provider: Arc<dyn HighlightProvider> = self
            .highlight
            .clone()
            .unwrap_or_else(|| Arc::new(LanguageHighlightProvider::new(self.language.clone())));
        editor = editor.with_highlight(provider);
        editor
    }
}

impl View for RunestoneEditor {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "RunestoneEditor");
        // Etched-stone frame around the consolidated editor.
        renderer.fill_rect(rect, theme::surface_elevated());
        renderer.stroke_rect(rect, theme::border_strong(), 1.0);
        let inner = Rect::new(
            rect.x + 1.0,
            rect.y + 1.0,
            (rect.width - 2.0).max(0.0),
            (rect.height - 2.0).max(0.0),
        );
        let editor = self.text_editor();
        editor.render(renderer, inner);
        renderer.pop_vnode();
    }

    fn intrinsic_size(
        &self,
        renderer: &mut dyn Renderer,
        proposal: cvkg_core::layout::SizeProposal,
    ) -> cvkg_core::Size {
        self.text_editor().intrinsic_size(renderer, proposal)
    }
}
