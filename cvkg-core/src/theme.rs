// =============================================================================
// THEME CONTEXT -- Thread-local theme access for components
// =============================================================================
//
// Components call `use_theme()` to get the current SemanticColors.
// The native renderer sets this via `set_current_theme()` before each frame.
// Falls back to dark theme defaults if no theme has been set.
//
// We store SemanticColors directly (not the full Theme) to avoid depending
// on cvkg-themes from cvkg-core. The colors are cloned into thread-local storage.

use crate::SemanticColors;
use std::cell::{Cell, RefCell};

/// Layout density for spacing and radius resolution.
///
/// This is the core-side counterpart of `cvkg_themes::Density`. It lives in
/// `cvkg-core` so components can read it without depending on the theme
/// generation crate; `cvkg_themes` provides a `From` conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Density {
    /// Compact: 0.75x spacing/radius.
    Compact,
    /// Default: 1.0x spacing/radius (safe fallback).
    #[default]
    Default,
    /// Spacious: 1.25x spacing/radius.
    Spacious,
}

impl Density {
    /// Return the multiplier applied to spacing and radius values.
    pub fn multiplier(self) -> f32 {
        match self {
            Density::Compact => 0.75,
            Density::Default => 1.0,
            Density::Spacious => 1.25,
        }
    }
}

thread_local! {
    /// Thread-local theme context for the current frame.
    static THEME_CONTEXT: RefCell<Option<ThemeContext>> = const { RefCell::new(None) };
    /// Thread-local layout density for the current frame. Kept alongside the
    /// context so adding it does not break downstream `ThemeContext` literals.
    static THEME_DENSITY: Cell<Density> = const { Cell::new(Density::Default) };
    /// Whether `THEME_DENSITY` was explicitly set via `set_current_density`.
    /// When false, viewport-derived density from `set_density_from_viewport` applies.
    static THEME_DENSITY_EXPLICIT: Cell<bool> = const { Cell::new(false) };
    /// Global typography scale multiplier (`0.5..=3.0`, default `1.0`).
    static THEME_FONT_SCALE: Cell<f32> = const { Cell::new(1.0) };
}

/// Theme context available to components during render.
///
/// Includes both semantic colors and visual effect flags. Layout density is
/// tracked alongside this context in the thread-local theme slot (see
/// [`use_density`]) so that adding density never breaks downstream struct
/// literals that construct `ThemeContext` directly.
#[derive(Debug, Clone)]
pub struct ThemeContext {
    /// Semantic colors for the current theme.
    pub colors: SemanticColors,
    /// If true, components may use glassmorphic effects (frosted glass, blur).
    /// If false, components should render with solid backgrounds.
    pub glassmorphism_enabled: bool,
}

impl ThemeContext {
    /// Create a dark theme context with glassmorphism enabled.
    pub fn dark() -> Self {
        Self {
            colors: SemanticColors::dark(),
            glassmorphism_enabled: true,
        }
    }

    /// Create a light theme context with glassmorphism disabled.
    pub fn light() -> Self {
        Self {
            colors: SemanticColors::light(),
            glassmorphism_enabled: false,
        }
    }

    /// Build a `ThemeContext` from a GPU `ColorTheme`, mapping its WGSL-uniform
    /// fields to the closest semantic equivalents for CPU-side `theme::*()` helpers.
    ///
    /// # State-color fallback
    ///
    /// The 176-byte GPU uniform has no error/warning/success slots (adding any
    /// would break its WGSL layout). This constructor therefore reads those
    /// three roles from the canonical dark palette in [`SemanticColors::dark`]
    /// instead of embedding literal RGBA values. Callers that have a resolved
    /// theme palette should prefer [`Self::from_color_theme_with_palette`] so
    /// state colors match the actual palette in use.
    pub fn from_color_theme(ct: &crate::ColorTheme) -> Self {
        Self::from_color_theme_with_palette(ct, &SemanticColors::dark())
    }

    /// Build a `ThemeContext` from a GPU `ColorTheme` with an explicit palette
    /// supplying the semantic roles the uniform cannot carry.
    ///
    /// Primary, secondary, accent, background, surface, text and text_dim are
    /// still read from the GPU palette, which remains authoritative for the
    /// shader. `error`, `warning` and `success` are copied from `palette`, so
    /// they come from a real theme palette (for example
    /// `cvkg_themes::Theme::colors` converted into `SemanticColors`) rather
    /// than hardcoded literals.
    pub fn from_color_theme_with_palette(ct: &crate::ColorTheme, palette: &SemanticColors) -> Self {
        fn to_color(a: [f32; 4]) -> crate::Color {
            crate::Color::new(a[0], a[1], a[2], a[3])
        }
        Self {
            glassmorphism_enabled: ct.glass_blur_strength > 0.0,
            colors: SemanticColors {
                primary: to_color(ct.primary_neon),
                secondary: to_color(ct.ember_core),
                accent: to_color(ct.shatter_neon),
                background: to_color(ct.background_deep),
                surface: to_color(ct.glass_base),
                error: palette.error,
                warning: palette.warning,
                success: palette.success,
                text: to_color(ct.rune_glow),
                text_dim: {
                    let c = to_color(ct.rune_glow);
                    crate::Color::new(c.r * 0.6, c.g * 0.6, c.b * 0.6, c.a)
                },
            },
        }
    }
}

/// Set the current theme context for this thread.
/// Called by the native renderer before each frame.
pub fn set_current_theme(colors: SemanticColors) {
    THEME_CONTEXT.with(|cell| {
        let is_light =
            (colors.background.r + colors.background.g + colors.background.b) / 3.0 > 0.5;
        let glassmorphism = !is_light; // light themes default to no glassmorphism
        *cell.borrow_mut() = Some(ThemeContext {
            colors,
            glassmorphism_enabled: glassmorphism,
        });
    });
}

/// Set the full theme context (including glassmorphism flag).
pub fn set_theme_context(ctx: ThemeContext) {
    THEME_CONTEXT.with(|cell| {
        *cell.borrow_mut() = Some(ctx);
    });
}

/// Clear the current theme. Called after each frame.
///
/// Density is reset to [`Density::Default`] as well, so a compact frame can
/// never leak into the next one when no explicit density is installed.
pub fn clear_current_theme() {
    THEME_CONTEXT.with(|cell| {
        *cell.borrow_mut() = None;
    });
    THEME_DENSITY.with(|cell| cell.set(Density::Default));
    THEME_DENSITY_EXPLICIT.with(|cell| cell.set(false));
    THEME_FONT_SCALE.with(|cell| cell.set(1.0));
}

/// Access the current semantic colors from within a component's `render()` method.
///
/// Returns the colors set by the most recent `set_current_theme()` call.
/// Falls back to dark theme defaults if no theme has been set.
///
/// # Example
/// ```no_run
/// use cvkg_core::{use_theme, Renderer, Rect};
///
/// fn render_button(renderer: &mut dyn Renderer, rect: Rect) {
///     let colors = use_theme();
///     renderer.fill_rounded_rect(rect, 8.0, [colors.accent.r, colors.accent.g, colors.accent.b, colors.accent.a]);
/// }
/// ```
pub fn use_theme() -> SemanticColors {
    THEME_CONTEXT.with(|cell| {
        cell.borrow()
            .clone()
            .map(|ctx| ctx.colors)
            .unwrap_or_else(SemanticColors::dark)
    })
}

/// Access the full theme context from within a component's `render()` method.
///
/// Returns the current `ThemeContext` including both colors and effect flags.
/// Falls back to dark theme defaults if no theme has been set.
pub fn use_theme_context() -> ThemeContext {
    THEME_CONTEXT.with(|cell| cell.borrow().clone().unwrap_or_else(ThemeContext::dark))
}

/// Returns true if glassmorphic effects are enabled in the current theme.
/// Components should check this before calling `renderer.bifrost()`.
pub fn glassmorphism_enabled() -> bool {
    THEME_CONTEXT.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|ctx| ctx.glassmorphism_enabled)
            .unwrap_or(true) // default: glassmorphism on (dark theme)
    })
}

/// Install a layout density for the current thread alongside the theme.
///
/// Use this when the source `cvkg_themes::Theme` has a non-default density.
/// The density is independent of colors and glassmorphism, so existing
/// `set_current_theme` / `set_theme_context` callers keep a safe
/// [`Density::Default`] behavior without any signature change.
pub fn set_current_density(density: Density) {
    THEME_DENSITY.with(|cell| cell.set(density));
    THEME_DENSITY_EXPLICIT.with(|cell| cell.set(true));
}

/// Auto-install layout density from the viewport logical width unless an
/// explicit density override was installed via [`set_current_density`].
///
/// Frame loops call this each frame so resizing a window automatically shifts
/// components between compact/default/spacious sizing while respecting manual
/// overrides.
pub fn set_density_from_viewport(logical_width: f32) {
    let explicit = THEME_DENSITY_EXPLICIT.with(|cell| cell.get());
    if !explicit {
        let width = if logical_width.is_finite() {
            logical_width.max(0.0)
        } else {
            0.0
        };
        let density = crate::responsive::Breakpoint::from_width(width).default_density();
        THEME_DENSITY.with(|cell| cell.set(density));
    }
}

/// Set the global typography scale multiplier (`0.5..=3.0`, default `1.0`).
///
/// Non-finite or non-positive values fall back to `1.0`.
pub fn set_font_scale(scale: f32) {
    let cleaned = if scale.is_finite() && scale > 0.0 {
        scale.clamp(0.5, 3.0)
    } else {
        1.0
    };
    THEME_FONT_SCALE.with(|cell| cell.set(cleaned));
}

/// Return the active global typography scale multiplier (default `1.0`).
pub fn use_font_scale() -> f32 {
    THEME_FONT_SCALE.with(|cell| cell.get())
}

/// Install both a theme context and its layout density in one call.
///
/// Components can then read colors with [`use_theme_context`] and density with
/// [`use_density`] for the same frame.
pub fn set_theme_context_with_density(ctx: ThemeContext, density: Density) {
    set_theme_context(ctx);
    set_current_density(density);
}

/// Return the layout density active on the current thread.
///
/// Falls back to [`Density::Default`] when no density was installed. This is
/// the read-side helper for components that need to scale spacing/radius.
pub fn use_density() -> Density {
    THEME_DENSITY.with(|cell| cell.get())
}

/// Return the numeric multiplier for the active layout density.
///
/// Equivalent to `use_density().multiplier()`; provided as a convenience for
/// spacing and radius calculations in render paths.
pub fn use_density_multiplier() -> f32 {
    use_density().multiplier()
}

#[cfg(test)]
mod theme_context_tests {
    use super::*;

    #[test]
    fn color_theme_fallback_uses_canonical_dark_state_palette() {
        let ctx = ThemeContext::from_color_theme(&crate::ColorTheme::asgard());
        let dark = SemanticColors::dark();
        assert_eq!(ctx.colors.error, dark.error);
        assert_eq!(ctx.colors.warning, dark.warning);
        assert_eq!(ctx.colors.success, dark.success);
    }

    #[test]
    fn color_theme_palette_override_supplies_state_colors() {
        let uniform = crate::ColorTheme::asgard();
        let mut palette = SemanticColors::light();
        palette.error = crate::Color::new(0.11, 0.22, 0.33, 1.0);
        palette.warning = crate::Color::new(0.44, 0.55, 0.66, 1.0);
        palette.success = crate::Color::new(0.77, 0.88, 0.99, 1.0);

        let ctx = ThemeContext::from_color_theme_with_palette(&uniform, &palette);
        assert_eq!(ctx.colors.error, palette.error);
        assert_eq!(ctx.colors.warning, palette.warning);
        assert_eq!(ctx.colors.success, palette.success);
        // GPU roles remain authoritative for the shader-facing colors.
        assert_eq!(
            ctx.colors.primary,
            crate::Color::new(
                uniform.primary_neon[0],
                uniform.primary_neon[1],
                uniform.primary_neon[2],
                uniform.primary_neon[3],
            )
        );
    }

    #[test]
    fn density_defaults_to_default_and_is_scoped_per_thread() {
        clear_current_theme();
        assert_eq!(use_density(), Density::Default);
        assert_eq!(use_density_multiplier(), 1.0);

        set_theme_context_with_density(ThemeContext::dark(), Density::Compact);
        assert_eq!(use_density(), Density::Compact);
        assert_eq!(use_density_multiplier(), 0.75);
        assert_eq!(
            use_theme_context().colors.primary,
            SemanticColors::dark().primary
        );

        clear_current_theme();
        assert_eq!(use_density(), Density::Default);
    }

    #[test]
    fn density_from_viewport_respects_explicit_override() {
        clear_current_theme();
        set_density_from_viewport(500.0);
        assert_eq!(use_density(), Density::Compact);
        set_density_from_viewport(1100.0);
        assert_eq!(use_density(), Density::Default);
        set_density_from_viewport(1600.0);
        assert_eq!(use_density(), Density::Spacious);

        set_current_density(Density::Compact);
        set_density_from_viewport(1600.0);
        assert_eq!(use_density(), Density::Compact);

        clear_current_theme();
        assert_eq!(use_density(), Density::Default);
    }

    #[test]
    fn font_scale_clamps_and_resets() {
        clear_current_theme();
        assert_eq!(use_font_scale(), 1.0);

        set_font_scale(1.5);
        assert!((use_font_scale() - 1.5).abs() < 1e-6);

        set_font_scale(0.1);
        assert!((use_font_scale() - 0.5).abs() < 1e-6);

        set_font_scale(10.0);
        assert!((use_font_scale() - 3.0).abs() < 1e-6);

        set_font_scale(f32::NAN);
        assert_eq!(use_font_scale(), 1.0);

        set_font_scale(-2.0);
        assert_eq!(use_font_scale(), 1.0);

        set_font_scale(1.3);
        clear_current_theme();
        assert_eq!(use_font_scale(), 1.0);
    }
}
