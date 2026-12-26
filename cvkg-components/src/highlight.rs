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
    /// Function names / calls.
    Function,
    /// Type names.
    Type,
    /// Identifiers and variables.
    Variable,
    /// Operators.
    Operator,
    /// Punctuation and delimiters.
    Punctuation,
    /// Attributes and annotations.
    Attribute,
    /// Macro invocations.
    Macro,
    /// Lifetime parameters.
    Lifetime,
    /// Error diagnostic underline / tint.
    DiagnosticError,
    /// Warning diagnostic underline / tint.
    DiagnosticWarning,
}

/// Themeable palette for all 15 [`HighlightRole`]s.
///
/// `roles` is indexed by `role as usize` (declaration order matches the enum).
/// [`HighlightTheme::default`] derives every role from the current
/// [`crate::theme`] tokens so light, dark, and custom themes get coherent
/// highlighting automatically. Use [`Self::with_role`] for per-role overrides.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighlightTheme {
    /// Color per role, in [`HighlightRole`] declaration order.
    pub roles: [[f32; 4]; 15],
}

impl HighlightTheme {
    /// Override a single role's color, returning the modified theme.
    pub fn with_role(mut self, role: HighlightRole, color: [f32; 4]) -> Self {
        self.roles[role as usize] = color;
        self
    }

    /// Fixed opaque dark palette calibrated for `IDE_BACKGROUND = [0.05, 0.07, 0.10, 1.0]`.
    ///
    /// Every role meets WCAG contrast >= 3.0 (typically >= 6.0) against that
    /// background, making headless contrast tests deterministic.
    pub fn for_test_dark() -> Self {
        Self {
            roles: [
                [0.90, 0.92, 0.96, 1.0], // Normal
                [0.95, 0.62, 0.28, 1.0], // Keyword
                [0.62, 0.86, 0.56, 1.0], // StringLit
                [0.62, 0.68, 0.76, 1.0], // Comment
                [0.72, 0.78, 1.0, 1.0],  // Number
                [0.55, 0.85, 1.0, 1.0],  // Function
                [0.85, 0.70, 1.0, 1.0],  // Type
                [0.90, 0.92, 0.96, 1.0], // Variable
                [0.95, 0.75, 0.55, 1.0], // Operator
                [0.72, 0.76, 0.82, 1.0], // Punctuation
                [0.95, 0.80, 0.45, 1.0], // Attribute
                [1.0, 0.60, 0.75, 1.0],  // Macro
                [0.60, 0.95, 0.80, 1.0], // Lifetime
                [1.0, 0.42, 0.48, 1.0],  // DiagnosticError
                [1.0, 0.78, 0.36, 1.0],  // DiagnosticWarning
            ],
        }
    }
}

impl Default for HighlightTheme {
    fn default() -> Self {
        let text = crate::theme::text();
        let accent = crate::theme::accent();
        let success = crate::theme::success();
        let warning = crate::theme::warning();
        let error = crate::theme::error_color();
        let info = crate::theme::info();
        let muted = crate::theme::text_muted();
        let strong = crate::theme::border_strong();
        Self {
            roles: [
                text,                    // Normal
                warning,                 // Keyword
                success,                 // StringLit
                muted,                   // Comment
                info,                    // Number
                accent,                  // Function
                crate::theme::primary(), // Type
                text,                    // Variable
                warning,                 // Operator
                strong,                  // Punctuation
                warning,                 // Attribute
                accent,                  // Macro
                success,                 // Lifetime
                error,                   // DiagnosticError
                warning,                 // DiagnosticWarning
            ],
        }
    }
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

/// Map a role to its color in `theme` (returns `[f32; 4]` RGBA).
pub fn role_color_in(role: HighlightRole, theme: &HighlightTheme) -> [f32; 4] {
    theme.roles[role as usize]
}

/// Map a role to the current theme's color.
///
/// Backward-compatible 1-argument signature; reads
/// [`HighlightTheme::default()`] so existing callers need no changes.
pub fn role_color(role: HighlightRole) -> [f32; 4] {
    role_color_in(role, &HighlightTheme::default())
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
            HighlightRole::Function,
            HighlightRole::Type,
            HighlightRole::Variable,
            HighlightRole::Operator,
            HighlightRole::Punctuation,
            HighlightRole::Attribute,
            HighlightRole::Macro,
            HighlightRole::Lifetime,
            HighlightRole::DiagnosticError,
            HighlightRole::DiagnosticWarning,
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
