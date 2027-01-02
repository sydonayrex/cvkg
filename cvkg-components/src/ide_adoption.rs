//! Adoption surface for implemented-but-unwired design-system primitives.
//!
//! Bridges [`crate::display::{BgPattern, TypographyVariant}`],
//! [`crate::hover_card::HoverCardPosition`],
//! [`crate::feedback::alert::AlertVariant`], [`crate::phasegate::GateTier`],
//! and [`crate::highlight::NoopHighlightProvider`] into a single themeable
//! token bundle with an injectable palette and preview view.

use crate::display::{BgPattern, TypographyVariant};
use crate::feedback::alert::AlertVariant;
use crate::highlight::NoopHighlightProvider;
use crate::hover_card::HoverCardPosition;
use crate::phasegate::GateTier;
use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};

/// Injectable token bundle for IDE chrome, derived from [`crate::theme`].
///
/// Apps can override individual roles with `.with_*` builders; every role has
/// a `Default` computed from the active theme so light/dark/custom themes work
/// without hardcoded colors.
#[derive(Debug, Clone)]
pub struct DesignTokens {
    pub surface: [f32; 4],
    pub surface_elevated: [f32; 4],
    pub border: [f32; 4],
    pub text: [f32; 4],
    pub muted: [f32; 4],
    pub accent: [f32; 4],
    pub info: [f32; 4],
    pub success: [f32; 4],
    pub warning: [f32; 4],
    pub error: [f32; 4],
    pub background_pattern: BgPattern,
    pub typography_scale: TypographyVariant,
    pub hover_card_position: HoverCardPosition,
    pub alert_variant: AlertVariant,
    pub portal_tier: GateTier,
}

impl Default for DesignTokens {
    fn default() -> Self {
        Self {
            surface: theme::surface(),
            surface_elevated: theme::surface_elevated(),
            border: theme::border_strong(),
            text: theme::text(),
            muted: theme::text_muted(),
            accent: theme::accent(),
            info: theme::info(),
            success: theme::success(),
            warning: theme::warning(),
            error: theme::error_color(),
            background_pattern: BgPattern::Grid,
            typography_scale: TypographyVariant::H2,
            hover_card_position: HoverCardPosition::Bottom,
            alert_variant: AlertVariant::Info,
            portal_tier: GateTier::Dropdown,
        }
    }
}

impl DesignTokens {
    /// Override the base surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the elevated surface color.
    pub fn with_surface_elevated(mut self, c: [f32; 4]) -> Self {
        self.surface_elevated = c;
        self
    }
    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the primary text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the muted text color.
    pub fn with_muted(mut self, c: [f32; 4]) -> Self {
        self.muted = c;
        self
    }
    /// Override the accent color.
    pub fn with_accent(mut self, c: [f32; 4]) -> Self {
        self.accent = c;
        self
    }
    /// Select the background pattern token.
    pub fn with_background_pattern(mut self, p: BgPattern) -> Self {
        self.background_pattern = p;
        self
    }
    /// Select the typography scale token.
    pub fn with_typography_scale(mut self, v: TypographyVariant) -> Self {
        self.typography_scale = v;
        self
    }
    /// Select the hover card placement token.
    pub fn with_hover_card_position(mut self, p: HoverCardPosition) -> Self {
        self.hover_card_position = p;
        self
    }
    /// Select the alert variant token.
    pub fn with_alert_variant(mut self, v: AlertVariant) -> Self {
        self.alert_variant = v;
        self
    }
    /// Select the portal z-layer token.
    pub fn with_portal_tier(mut self, t: GateTier) -> Self {
        self.portal_tier = t;
        self
    }

    /// Resolve the semantic color for the selected alert variant.
    pub fn alert_color(&self) -> [f32; 4] {
        match self.alert_variant {
            AlertVariant::Info => self.info,
            AlertVariant::Success => self.success,
            AlertVariant::Warning => self.warning,
            AlertVariant::Error => self.error,
        }
    }

    /// Resolve the font size for the selected typography variant.
    pub fn font_size(&self) -> f32 {
        match self.typography_scale {
            TypographyVariant::H1 => 32.0,
            TypographyVariant::H2 => 24.0,
            TypographyVariant::H3 => 18.0,
            TypographyVariant::H4 => 15.0,
            TypographyVariant::Body => 13.0,
            TypographyVariant::Caption => 11.0,
            TypographyVariant::Overline => 10.0,
        }
    }

    /// Name of the selected hover-card placement (used as a non-color cue).
    pub fn hover_position_label(&self) -> &'static str {
        match self.hover_card_position {
            HoverCardPosition::Top => "top",
            HoverCardPosition::Bottom => "bottom",
            HoverCardPosition::Left => "left",
            HoverCardPosition::Right => "right",
        }
    }

    /// Explicit monochrome highlight provider, adopting [`NoopHighlightProvider`].
    pub fn monochrome_highlighter(&self) -> NoopHighlightProvider {
        NoopHighlightProvider
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Visual preview of the adopted design tokens.
///
/// Displays the selected pattern, typography role, alert variant (with glyph),
/// hover-card placement, and portal z-layer so tokens can be verified in a
/// headless render before shipping a theme.
#[derive(Clone)]
pub struct DesignTokenPreview {
    pub tokens: DesignTokens,
    pub title: String,
}

impl DesignTokenPreview {
    /// Create a preview for `tokens` with a title.
    pub fn new(tokens: DesignTokens, title: impl Into<String>) -> Self {
        Self {
            tokens,
            title: title.into(),
        }
    }
}

impl View for DesignTokenPreview {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DesignTokenPreview");
        let t = &self.tokens;
        renderer.fill_rounded_rect(rect, 8.0, t.surface);
        renderer.stroke_rounded_rect(rect, 8.0, t.border, 1.0);

        // Background pattern swatch.
        let swatch = Rect::new(
            rect.x + 12.0,
            rect.y + 12.0,
            rect.width * 0.42,
            rect.height - 24.0,
        );
        renderer.fill_rounded_rect(swatch, 4.0, t.surface_elevated);
        let spacing = crate::theme::density_scale(16.0);
        match t.background_pattern {
            BgPattern::Grid | BgPattern::Hexagons => {
                let mut x = swatch.x + spacing;
                while x < swatch.x + swatch.width {
                    renderer.draw_line(x, swatch.y, x, swatch.y + swatch.height, t.accent, 0.5);
                    x += spacing;
                }
                let mut y = swatch.y + spacing;
                while y < swatch.y + swatch.height {
                    renderer.draw_line(swatch.x, y, swatch.x + swatch.width, y, t.accent, 0.5);
                    y += spacing;
                }
            }
            BgPattern::Dots | BgPattern::Lines => {
                let mut y = swatch.y + spacing;
                while y < swatch.y + swatch.height {
                    let mut x = swatch.x + spacing;
                    while x < swatch.x + swatch.width {
                        renderer.fill_ellipse(Rect::new(x, y, 2.0, 2.0), t.accent);
                        x += spacing;
                    }
                    y += spacing;
                }
            }
        }

        // Typography + token summary column.
        let col_x = swatch.x + swatch.width + 16.0;
        renderer.draw_text_raw(&self.title, col_x, rect.y + 16.0, t.font_size(), t.text);
        renderer.draw_text_raw(
            &format!(
                "Z-layer {} ({})",
                t.portal_tier.z_index(),
                t.hover_position_label()
            ),
            col_x,
            rect.y + 52.0,
            12.0,
            t.muted,
        );
        renderer.draw_text_raw(
            &format!("! Alert: {:?}", t.alert_variant),
            col_x,
            rect.y + 72.0,
            12.0,
            t.alert_color(),
        );
        renderer.draw_text_raw(
            &format!("Pattern: {:?}", t.background_pattern),
            col_x,
            rect.y + 92.0,
            11.0,
            t.muted,
        );
        renderer.pop_vnode();
    }
}
