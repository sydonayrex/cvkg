use crate::Color;

/// A complete set of semantic colors for UI components.
///
/// Each color serves a specific role in the UI. Components should reference
/// these semantic roles rather than hardcoding RGBA values.
///
/// # Example
/// ```no_run
/// use cvkg_core::{use_theme, Renderer, Rect};
///
/// fn render_button(renderer: &mut dyn Renderer, rect: Rect) {
///     let colors = use_theme();
///     // Use accent color for the button background
///     renderer.fill_rounded_rect(rect, 8.0,
///         [colors.accent.r, colors.accent.g, colors.accent.b, colors.accent.a]);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct SemanticColors {
    /// Primary brand color -- used for key interactive elements.
    pub primary: Color,
    /// Secondary color -- used for less prominent interactive elements.
    pub secondary: Color,
    /// Accent color -- used for highlights, focus rings, CTAs.
    pub accent: Color,
    /// Page/window background color.
    pub background: Color,
    /// Surface color -- used for cards, panels, sheets.
    pub surface: Color,
    /// Error color -- used for destructive actions, error messages.
    pub error: Color,
    /// Warning color -- used for caution indicators.
    pub warning: Color,
    /// Success color -- used for positive feedback.
    pub success: Color,
    /// Primary text color.
    pub text: Color,
    /// Dimmed/disabled text color.
    pub text_dim: Color,
}

impl SemanticColors {
    /// Dark theme semantic colors (default fallback).
    pub fn dark() -> Self {
        Self {
            primary: Color::new(1.0, 0.84, 0.0, 1.0),      // Viking Gold
            secondary: Color::new(1.0, 0.0, 1.0, 1.0),     // Magenta Liquid
            accent: Color::new(1.0, 0.0, 0.4, 1.0),        // Crimson Flash
            background: Color::new(0.02, 0.02, 0.05, 1.0), // Deep Void
            surface: Color::new(0.05, 0.05, 0.07, 1.0),    // Tactical Obsidian
            error: Color::new(1.0, 0.2, 0.2, 1.0),         // Red
            warning: Color::new(1.0, 0.8, 0.0, 1.0),       // Yellow
            success: Color::new(0.0, 1.0, 0.5, 1.0),       // Green
            text: Color::new(0.95, 0.95, 1.0, 1.0),        // Near-white
            text_dim: Color::new(0.6, 0.6, 0.7, 1.0),      // Gray
        }
    }

    /// Light theme semantic colors.
    pub fn light() -> Self {
        Self {
            primary: Color::new(0.35, 0.30, 0.70, 1.0),
            secondary: Color::new(0.30, 0.50, 0.30, 1.0),
            accent: Color::new(0.30, 0.35, 0.75, 1.0),
            background: Color::new(0.97, 0.97, 0.98, 1.0),
            surface: Color::new(0.93, 0.93, 0.95, 1.0),
            error: Color::new(0.75, 0.15, 0.15, 1.0),
            warning: Color::new(0.80, 0.60, 0.0, 1.0),
            success: Color::new(0.15, 0.65, 0.30, 1.0),
            text: Color::new(0.08, 0.08, 0.10, 1.0),
            text_dim: Color::new(0.40, 0.40, 0.45, 1.0),
        }
    }

    /// Convert the accent color semantic color into interactive state colors.
    ///
    /// This provides hover/active/focus/disabled variants derived from the
    /// accent color using the canonical shared derivation in
    /// [`derive_interactive_states`], which is also used by
    /// `cvkg_themes::StateColors`.
    pub fn accent_states(&self) -> InteractiveColorStates {
        InteractiveColorStates::from_color(self.accent)
    }

    /// Convert the primary color into interactive state colors.
    pub fn primary_states(&self) -> InteractiveColorStates {
        InteractiveColorStates::from_color(self.primary)
    }

    /// Convert the error color into interactive state colors.
    pub fn error_states(&self) -> InteractiveColorStates {
        InteractiveColorStates::from_color(self.error)
    }

    /// Convert the success color into interactive state colors.
    pub fn success_states(&self) -> InteractiveColorStates {
        InteractiveColorStates::from_color(self.success)
    }
}

/// Alpha applied to the disabled interactive state by the shared derivation.
pub const DISABLED_STATE_ALPHA: f32 = 0.38;
/// Alpha applied to the focus ring by the shared derivation.
pub const FOCUS_RING_ALPHA: f32 = 0.7;

/// Canonical interactive-state derivation, shared with `cvkg_themes::StateColors`.
///
/// This is the single source of truth for the six states both crates expose.
/// It works in perceptually uniform OKLCH space (converted from the supplied
/// sRGB `Color`) so that state colors are consistent across hues:
/// - Hover: lightness +0.08, chroma +0.02
/// - Active: lightness -0.10, chroma +0.04
/// - Focus: same as default (the focus ring carries the visual cue)
/// - Disabled: lightness pushed toward mid-gray, chroma *0.1, alpha
///   [`DISABLED_STATE_ALPHA`]
/// - Focus ring: lightness +0.15, chroma +0.05, alpha [`FOCUS_RING_ALPHA`]
///
/// The function only manipulates numeric color values, never reads global
/// state and never panics, so it is safe to call from a render path.
pub fn derive_interactive_states(base: Color) -> InteractiveColorStates {
    let oklch = CanonicalOklch::from_color(base);

    let hover = oklch.lighten(0.08).saturate(0.02).to_color();
    let active = oklch.darken(0.10).saturate(0.04).to_color();

    // Disabled shifts toward mid-gray and loses nearly all chroma.
    let disabled = CanonicalOklch::new(
        oklch.l * 0.3 + 0.35,
        oklch.c * 0.1,
        oklch.h,
        DISABLED_STATE_ALPHA,
    )
    .to_color();

    // Focus ring is a lighter, more saturated, semi-transparent variant.
    let ring_base = oklch.lighten(0.15).saturate(0.05);
    let focus_ring = CanonicalOklch::new(
        ring_base.l,
        ring_base.c,
        ring_base.h,
        FOCUS_RING_ALPHA,
    )
    .to_color();

    InteractiveColorStates {
        default: base,
        hover,
        active,
        focus: base,
        disabled,
        focus_ring,
    }
}

/// Minimal OKLCH representation used by the canonical state derivation.
///
/// Kept private to `cvkg-core` so the crate stays independent of
/// `cvkg-themes`; the conversion math mirrors `cvkg_themes::OklchColor`
/// exactly, which is what makes state derivation agree across both crates.
#[derive(Debug, Clone, Copy)]
struct CanonicalOklch {
    l: f32,
    c: f32,
    h: f32,
    a: f32,
}

impl CanonicalOklch {
    /// Build an OKLCH value from explicit components.
    fn new(l: f32, c: f32, h: f32, a: f32) -> Self {
        Self { l, c, h, a }
    }

    /// Convert an sRGB color to OKLCH via linear RGB and OKLab.
    fn from_color(color: Color) -> Self {
        let to_linear = |c: f32| -> f32 {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let r = to_linear(color.r.clamp(0.0, 1.0));
        let g = to_linear(color.g.clamp(0.0, 1.0));
        let b = to_linear(color.b.clamp(0.0, 1.0));

        let l_ = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
        let m_ = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
        let s_ = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;

        let l_cbrt = l_.cbrt();
        let m_cbrt = m_.cbrt();
        let s_cbrt = s_.cbrt();

        let l = 0.210_454_26 * l_cbrt + 0.793_617_8 * m_cbrt - 0.004_072_047 * s_cbrt;
        let a = 1.977_998_5 * l_cbrt - 2.428_592_2 * m_cbrt + 0.450_593_7 * s_cbrt;
        let b = 0.025_904_037 * l_cbrt + 0.782_771_77 * m_cbrt - 0.808_675_77 * s_cbrt;

        let c = (a * a + b * b).sqrt();
        let mut h = b.atan2(a).to_degrees();
        if h < 0.0 {
            h += 360.0;
        }

        Self {
            l: l.clamp(0.0, 1.0),
            c: c.clamp(0.0, 0.4),
            h,
            a: color.a.clamp(0.0, 1.0),
        }
    }

    /// Convert back to sRGB with the same clamping as the themes path.
    fn to_color(self) -> Color {
        let h_rad = self.h.to_radians();
        let a = self.c * h_rad.cos();
        let b = self.c * h_rad.sin();

        let l = self.l + 0.396_337_78 * a + 0.215_803_76 * b;
        let m = self.l - 0.105_561_346 * a - 0.063_854_17 * b;
        let s = self.l - 0.089_484_18 * a - 1.291_485_5 * b;

        let l_cubed = l * l * l;
        let m_cubed = m * m * m;
        let s_cubed = s * s * s;

        let r_lin = 4.076_741_7 * l_cubed - 3.307_711_6 * m_cubed + 0.230_969_94 * s_cubed;
        let g_lin = -1.268_438 * l_cubed + 2.609_757_4 * m_cubed - 0.341_319_38 * s_cubed;
        let b_lin = -0.004_196_086_3 * l_cubed - 0.703_418_6 * m_cubed + 1.707_614_7 * s_cubed;

        let to_srgb = |c: f32| -> f32 {
            let c = c.clamp(0.0, 1.0);
            if c <= 0.0031308 {
                12.92 * c
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            }
        };

        Color::new(
            to_srgb(r_lin),
            to_srgb(g_lin),
            to_srgb(b_lin),
            self.a.clamp(0.0, 1.0),
        )
    }

    /// Return a copy with lightness increased by `amount`, clamped to [0, 1].
    fn lighten(self, amount: f32) -> Self {
        Self {
            l: (self.l + amount).clamp(0.0, 1.0),
            ..self
        }
    }

    /// Return a copy with lightness decreased by `amount`, clamped to [0, 1].
    fn darken(self, amount: f32) -> Self {
        Self {
            l: (self.l - amount).clamp(0.0, 1.0),
            ..self
        }
    }

    /// Return a copy with chroma increased by `amount`, clamped to [0, 0.4].
    fn saturate(self, amount: f32) -> Self {
        Self {
            c: (self.c + amount).clamp(0.0, 0.4),
            ..self
        }
    }
}

/// Interactive state colors derived from a single base color.
///
/// Provides hover/active/focus/disabled/focus-ring variants for any color.
/// Values come from the shared canonical derivation
/// [`derive_interactive_states`], so they match `cvkg_themes::StateColors`.
#[derive(Debug, Clone)]
pub struct InteractiveColorStates {
    pub default: Color,
    pub hover: Color,
    pub active: Color,
    pub focus: Color,
    pub disabled: Color,
    pub focus_ring: Color,
}

impl InteractiveColorStates {
    /// Derive interactive state colors from a base sRGB color.
    ///
    /// Delegates to [`derive_interactive_states`], the same OKLCH-based
    /// derivation used by `cvkg_themes::StateColors::from_base`.
    pub fn from_color(base: Color) -> Self {
        derive_interactive_states(base)
    }

    /// Get the color for a specific interactive state.
    pub fn color_for(&self, state: InteractiveState) -> Color {
        match state {
            InteractiveState::Default => self.default,
            InteractiveState::Hover => self.hover,
            InteractiveState::Active => self.active,
            InteractiveState::Focus => self.focus,
            InteractiveState::Disabled => self.disabled,
        }
    }
}

/// Interactive state for a component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InteractiveState {
    Default,
    Hover,
    Active,
    Focus,
    Disabled,
}

#[cfg(test)]
mod canonical_state_tests {
    use super::*;

    #[test]
    fn canonical_derivation_uses_shared_alpha_constants() {
        let states = derive_interactive_states(Color::new(0.2, 0.4, 0.8, 1.0));
        assert_eq!(states.disabled.a, DISABLED_STATE_ALPHA);
        assert_eq!(states.focus_ring.a, FOCUS_RING_ALPHA);
        assert_eq!(states.default, states.focus);
    }

    #[test]
    fn canonical_derivation_is_perceptually_ordered() {
        let states = derive_interactive_states(Color::new(0.2, 0.4, 0.8, 1.0));
        assert!(
            states.hover.relative_luminance() > states.default.relative_luminance(),
            "hover must be lighter than default"
        );
        assert!(
            states.active.relative_luminance() < states.default.relative_luminance(),
            "active must be darker than default"
        );
        assert!(states.disabled.a < states.default.a);
    }

    #[test]
    fn from_color_delegates_to_canonical_derivation() {
        let base = Color::new(0.6, 0.3, 0.1, 0.9);
        let via_api = InteractiveColorStates::from_color(base);
        let canonical = derive_interactive_states(base);
        assert_eq!(via_api.hover, canonical.hover);
        assert_eq!(via_api.active, canonical.active);
        assert_eq!(via_api.disabled, canonical.disabled);
        assert_eq!(via_api.focus_ring, canonical.focus_ring);
        // The base alpha is retained on default/hover/active/focus.
        assert_eq!(via_api.default.a, 0.9);
        assert_eq!(via_api.hover.a, 0.9);
    }
}
