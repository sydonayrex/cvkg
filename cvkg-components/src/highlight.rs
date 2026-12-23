//! App-layer seam for syntax highlighting.
//!
//! CVKG ships a small built-in highlighter for demonstration, but real
//! highlighting engines (tree-sitter, LSP semantic tokens, etc.) live at the
//! app layer. [`HighlightProvider`] is the contract between them: the editor
//! asks for byte-range spans + roles and paints them; the provider owns all
//! parsing decisions.
//!
//! # Example
//!
//! ```
//! use cvkg_components::highlight::{HighlightProvider, HighlightRole, NoopHighlightProvider};
//! use std::sync::Arc;
//!
//! struct Keywordish;
//! impl HighlightProvider for Keywordish {
//!     fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)> {
//!         text.match_indices("let")
//!             .map(|(i, _)| (i, i + 3, HighlightRole::Keyword))
//!             .collect()
//!     }
//! }
//!
//! // The no-op provider keeps everything monochrome — useful as a default
//! // and as proof the seam composes:
//! let p: Arc<dyn HighlightProvider> = Arc::new(NoopHighlightProvider);
//! assert_eq!(p.spans("ab").len(), 1);
//! ```

/// Semantic role of a highlighted span; the editor maps roles to theme colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HighlightRole {
    /// Default text color.
    #[default]
    Normal,
    /// Language keywords.
    Keyword,
    /// String literals.
    StringLit,
    /// Comments.
    Comment,
    /// Numeric literals.
    Number,
}

/// A syntax-highlighting backend.
///
/// Implementations return **byte-offset spans** (start inclusive, end
/// exclusive) into the full text. Spans must not overlap and may be sparse;
/// text not covered by any span renders as [`HighlightRole::Normal`].
///
/// This is the app-layer hook from
/// `plans/remaining-open-items-plan-2026-12-22.md` (WS-A1): a real
/// highlighting engine (e.g. tree-sitter) plugs in here without CVKG needing
/// to know about it.
pub trait HighlightProvider: Send + Sync {
    /// Return highlighted spans for `text` (byte offsets).
    fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)>;
}

/// Monochrome provider: marks the whole text as [`HighlightRole::Normal`].
///
/// Useful as an explicit default and in tests that need the seam present but
/// inactive.
#[derive(Debug, Clone, Default)]
pub struct NoopHighlightProvider;

impl HighlightProvider for NoopHighlightProvider {
    fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)> {
        if text.is_empty() {
            Vec::new()
        } else {
            vec![(0, text.len(), HighlightRole::Normal)]
        }
    }
}

/// Map a role to its theme color (matches the built-in highlighter palette).
pub fn role_color(role: HighlightRole) -> [f32; 4] {
    match role {
        HighlightRole::Normal => crate::theme::text(),
        HighlightRole::Keyword => [0.95, 0.62, 0.28, 1.0],
        HighlightRole::StringLit => [0.62, 0.86, 0.56, 1.0],
        HighlightRole::Comment => [0.52, 0.58, 0.66, 1.0],
        HighlightRole::Number => [0.72, 0.78, 1.0, 1.0],
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_provider_marks_whole_text_normal() {
        let p = NoopHighlightProvider;
        let spans = p.spans("hello");
        assert_eq!(spans, vec![(0, 5, HighlightRole::Normal)]);
        assert!(p.spans("").is_empty());
    }

    #[test]
    fn custom_provider_spans_are_byte_offsets() {
        struct Let;
        impl HighlightProvider for Let {
            fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)> {
                text.match_indices("let")
                    .map(|(i, _)| (i, i + 3, HighlightRole::Keyword))
                    .collect()
            }
        }
        let spans = Let.spans("let x = 1");
        assert_eq!(spans, vec![(0, 3, HighlightRole::Keyword)]);
    }

    #[test]
    fn all_roles_have_colors() {
        for role in [
            HighlightRole::Normal,
            HighlightRole::Keyword,
            HighlightRole::StringLit,
            HighlightRole::Comment,
            HighlightRole::Number,
        ] {
            let c = role_color(role);
            assert_eq!(c.len(), 4);
            assert!(c[3] > 0.0);
        }
    }

    #[test]
    fn provider_is_object_safe_and_shared() {
        let p: std::sync::Arc<dyn HighlightProvider> = std::sync::Arc::new(NoopHighlightProvider);
        let p2 = p.clone();
        assert_eq!(p.spans("ab"), p2.spans("ab"));
    }
}
