//! Native linter color scheme with severity roles, non-color indicators, and squiggles.
//!
//! This palette is deliberately separate from `HighlightRole` (which colors
//! syntax tokens): it is the canonical diagnostic palette covering error,
//! warning, info, hint, unused, deprecated, and suppressed diagnostics. Every
//! role is paired with an explicit letter glyph so severity never depends on
//! color perception alone. All colors default to [`crate::theme`] tokens and
//! can be overridden per role via [`LinterColorScheme::with_role`].

use crate::theme;
use cvkg_core::ide::file_model::DiagnosticSeverity;
use cvkg_core::{Never, Rect, Renderer, View};

/// Canonical linter diagnostic role, distinct from syntax highlighting roles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LinterRole {
    /// Compilation or analysis failure.
    Error,
    /// Potentially incorrect construct.
    Warning,
    /// Informational note.
    Info,
    /// Stylistic or non-blocking hint.
    Hint,
    /// Unused symbol or import.
    Unused,
    /// Deprecated API usage.
    Deprecated,
    /// Suppressed diagnostic.
    Suppressed,
}

/// Theme-derived linter palette with squiggle and gutter geometry.
///
/// `Default` resolves every color from the active CVKG theme so light, dark,
/// and custom themes get a coherent scheme automatically. `for_test_dark()`
/// returns fixed opaque colors calibrated for `IDE_BACKGROUND` for deterministic
/// headless contrast assertions.
#[derive(Debug, Clone, PartialEq)]
pub struct LinterColorScheme {
    /// Failure color, paired with `"E"`.
    pub error: [f32; 4],
    /// Warning color, paired with `"W"`.
    pub warning: [f32; 4],
    /// Informational color, paired with `"I"`.
    pub info: [f32; 4],
    /// Hint color, paired with `"H"`.
    pub hint: [f32; 4],
    /// Unused color, paired with `"U"`.
    pub unused: [f32; 4],
    /// Deprecated color, paired with `"D"`.
    pub deprecated: [f32; 4],
    /// Suppressed color, paired with `"S"`.
    pub suppressed: [f32; 4],
    /// Stroke thickness of inline diagnostic squiggles, in logical pixels.
    pub squiggle_thickness: f32,
    /// Width of the gutter severity marker, in logical pixels.
    pub gutter_marker_width: f32,
}

impl Default for LinterColorScheme {
    /// Derive every color from the active CVKG theme.
    fn default() -> Self {
        Self {
            error: theme::error_color(),
            warning: theme::warning(),
            info: theme::info(),
            hint: theme::text_muted(),
            unused: theme::text_muted(),
            deprecated: theme::warning(),
            suppressed: theme::border_strong(),
            squiggle_thickness: 1.5,
            gutter_marker_width: 3.0,
        }
    }
}

impl LinterColorScheme {
    /// Fixed opaque palette calibrated against `IDE_BACKGROUND` for headless tests.
    pub fn for_test_dark() -> Self {
        Self {
            error: [1.0, 0.42, 0.48, 1.0],
            warning: [1.0, 0.78, 0.36, 1.0],
            info: [0.55, 0.85, 1.0, 1.0],
            hint: [0.68, 0.74, 0.82, 1.0],
            unused: [0.75, 0.72, 0.85, 1.0],
            deprecated: [0.95, 0.72, 0.50, 1.0],
            suppressed: [0.60, 0.66, 0.72, 1.0],
            squiggle_thickness: 1.5,
            gutter_marker_width: 3.0,
        }
    }

    /// Override the color assigned to `role`, leaving all other roles intact.
    pub fn with_role(mut self, role: LinterRole, color: [f32; 4]) -> Self {
        match role {
            LinterRole::Error => self.error = color,
            LinterRole::Warning => self.warning = color,
            LinterRole::Info => self.info = color,
            LinterRole::Hint => self.hint = color,
            LinterRole::Unused => self.unused = color,
            LinterRole::Deprecated => self.deprecated = color,
            LinterRole::Suppressed => self.suppressed = color,
        }
        self
    }
}

/// Resolve the palette color for `role`.
pub fn color_for(scheme: &LinterColorScheme, role: LinterRole) -> [f32; 4] {
    match role {
        LinterRole::Error => scheme.error,
        LinterRole::Warning => scheme.warning,
        LinterRole::Info => scheme.info,
        LinterRole::Hint => scheme.hint,
        LinterRole::Unused => scheme.unused,
        LinterRole::Deprecated => scheme.deprecated,
        LinterRole::Suppressed => scheme.suppressed,
    }
}

/// Map an IDE [`DiagnosticSeverity`] to its canonical linter role.
pub fn role_from_severity(severity: DiagnosticSeverity) -> LinterRole {
    match severity {
        DiagnosticSeverity::Error => LinterRole::Error,
        DiagnosticSeverity::Warning => LinterRole::Warning,
        DiagnosticSeverity::Info => LinterRole::Info,
        DiagnosticSeverity::Hint => LinterRole::Hint,
    }
}

/// Non-color severity indicator unique to each [`LinterRole`].
pub fn glyph_for(role: LinterRole) -> &'static str {
    match role {
        LinterRole::Error => "E",
        LinterRole::Warning => "W",
        LinterRole::Info => "I",
        LinterRole::Hint => "H",
        LinterRole::Unused => "U",
        LinterRole::Deprecated => "D",
        LinterRole::Suppressed => "S",
    }
}

/// Draw a zigzag underline inside `rect` (≤ 3px tall) for an inline diagnostic.
///
/// The squiggle stays strictly inside `rect` so it never paints over baseline
/// text; the caller passes the 2–3px strip directly beneath the annotated span.
pub fn draw_squiggle(
    renderer: &mut dyn Renderer,
    rect: Rect,
    role: LinterRole,
    scheme: &LinterColorScheme,
) {
    let color = color_for(scheme, role);
    let thickness = scheme.squiggle_thickness.max(1.0).min(rect.height.max(1.0));
    // Use half-thickness margins so a 3px band yields two distinct y levels
    // (a flat line would appear when `thickness == rect.height / 2`).
    let y_low = rect.y + (thickness * 0.5).min(rect.height * 0.25);
    let y_high = rect.y + rect.height - (thickness * 0.5).min(rect.height * 0.25);
    let step = 8.0_f32;
    let mut x = rect.x;
    let mut up = true;
    while x < rect.x + rect.width - 1.0 {
        let next = (x + step).min(rect.x + rect.width);
        let (y1, y2) = if up { (y_low, y_high) } else { (y_high, y_low) };
        renderer.draw_line(x, y1, next, y2, color, thickness);
        x = next;
        up = !up;
    }
}

/// Draw the horizontal swatch + glyph legend for all seven linter roles.
pub fn render_linter_legend(renderer: &mut dyn Renderer, rect: Rect, scheme: &LinterColorScheme) {
    let roles = [
        LinterRole::Error,
        LinterRole::Warning,
        LinterRole::Info,
        LinterRole::Hint,
        LinterRole::Unused,
        LinterRole::Deprecated,
        LinterRole::Suppressed,
    ];
    let col_w = rect.width / roles.len() as f32;
    let label_color = theme::text();
    for (i, role) in roles.iter().enumerate() {
        let cx = rect.x + i as f32 * col_w;
        let swatch = Rect::new(cx + 6.0, rect.y + 10.0, 14.0, 14.0);
        renderer.fill_rect(swatch, color_for(scheme, *role));
        renderer.draw_text_raw(
            glyph_for(*role),
            cx + 25.0,
            rect.y + 10.0,
            12.0,
            color_for(scheme, *role),
        );
        renderer.draw_text_raw(
            &format!("{role:?}"),
            cx + 6.0,
            rect.y + 32.0,
            10.0,
            label_color,
        );
    }
}

/// Display-only [`View`] rendering a linter color scheme legend and sample squiggle.
#[derive(Debug, Clone, Copy)]
pub struct LinterPalette<'a> {
    /// Color scheme to preview.
    pub scheme: &'a LinterColorScheme,
    /// Whether to draw the seven-role swatch legend.
    pub show_legend: bool,
}

impl View for LinterPalette<'_> {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_clip_rect(rect);
        if self.show_legend {
            render_linter_legend(renderer, rect, self.scheme);
        }
        let squiggle_rect = Rect::new(
            rect.x + 8.0,
            rect.y + rect.height - 12.0,
            (rect.width - 16.0).max(0.0),
            3.0,
        );
        draw_squiggle(renderer, squiggle_rect, LinterRole::Error, self.scheme);
        renderer.pop_clip_rect();
    }
}
