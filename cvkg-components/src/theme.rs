//! Theme helpers for CVKG components.
//!
//! Provides convenient access to themed colors via thread-local `THEME_CONTEXT`.
//! Every color used by a component should be resolved through this module,
//! never hardcoded as raw `[f32; 4]` arrays.
//!
//! Token keys map to `SemanticColors` fields:
//!   - "background" → colors.background
//!   - "surface" → colors.surface
//!   - "surface_elevated"/"surface_overlay"/"code_bg" → derived from surface
//!   - "primary", "secondary", "accent" → respective fields
//!   - "text", "text_dim" → respective fields
//!   - "error", "warning", "success" → respective fields
//!   - "accent_hover", "hover", "active", "disabled", etc. → derived from base

use cvkg_core::{Color, use_theme};

/// Semantic color palette used by theme-aware rendering (re-export for presets).
pub use cvkg_core::SemanticColors;

/// Layout density types and thread-local accessors (re-exported from `cvkg_core::theme`).
pub use cvkg_core::theme::{
    Density, set_current_density, set_density_from_viewport, set_font_scale, use_density,
    use_density_multiplier, use_font_scale,
};

/// Scale a logical pixel metric (height, padding, spacing, radius) by the
/// active thread-local layout [`Density`] multiplier (`0.75` compact,
/// `1.0` default, `1.25` spacious).
#[inline]
pub fn density_scale(base: f32) -> f32 {
    if !base.is_finite() {
        return 0.0;
    }
    base * use_density_multiplier()
}

/// Scale a font size in logical pixels by the active global font scale
/// (`set_font_scale`), floored at `1.0`.
#[inline]
pub fn font_scale(base: f32) -> f32 {
    if !base.is_finite() {
        return 1.0;
    }
    (base * use_font_scale()).max(1.0)
}

/// Scale RGB channels with clamping, preserving alpha.
#[inline]
fn scale(c: &Color, factor: f32) -> Color {
    Color::new(
        (c.r * factor).min(1.0),
        (c.g * factor).min(1.0),
        (c.b * factor).min(1.0),
        c.a,
    )
}

/// Blend two colors: `a * (1 - t) + b * t`, preserving `a`'s alpha.
#[inline]
fn mix(a: &Color, b: &Color, t: f32) -> Color {
    Color::new(
        a.r * (1.0 - t) + b.r * t,
        a.g * (1.0 - t) + b.g * t,
        a.b * (1.0 - t) + b.b * t,
        a.a,
    )
}

#[inline]
fn color_from_theme(key: &str) -> [f32; 4] {
    let colors = use_theme();
    let c = match key {
        "background" => colors.background,
        "surface" => colors.surface,
        // D7: these roles used to collapse onto plain `surface`, making
        // elevation indistinguishable from base surfaces. Derive them with
        // stable multipliers so each role has its own value.
        "surface_elevated" => scale(&colors.surface, 1.15),
        "surface_overlay" => scale(&colors.surface, 1.28),
        "primary" => colors.primary,
        "secondary" => colors.secondary,
        "accent" => colors.accent,
        "text" => colors.text,
        "text_muted" => {
            let t = colors.text;
            Color::new(t.r * 0.6, t.g * 0.6, t.b * 0.6, t.a)
        }
        "text_dim" => colors.text_dim,
        "error" => colors.error,
        "warning" => colors.warning,
        "success" => colors.success,
        "info" => mix(&colors.accent, &colors.text, 0.15),
        "border" => {
            let s = colors.surface;
            Color::new(s.r * 0.6, s.g * 0.6, s.b * 0.6, s.a)
        }
        "border_strong" => {
            let s = colors.surface;
            Color::new(s.r * 0.8, s.g * 0.8, s.b * 0.8, s.a)
        }
        "accent_hover" => {
            let a = colors.accent;
            Color::new(
                (a.r * 1.2).min(1.0),
                (a.g * 1.2).min(1.0),
                (a.b * 1.2).min(1.0),
                a.a,
            )
        }
        "hover" => {
            let a = colors.accent;
            Color::new(a.r * 0.5, a.g * 0.5, a.b * 0.5, a.a)
        }
        "active" => scale(&colors.accent, 1.1),
        "disabled" => {
            let s = colors.surface;
            Color::new(s.r * 0.3, s.g * 0.3, s.b * 0.3, s.a)
        }
        "disabled_text" => {
            let t = colors.text;
            Color::new(t.r * 0.4, t.g * 0.4, t.b * 0.4, t.a)
        }
        "focus_ring" => scale(&colors.accent, 1.25),
        "shadow" => {
            let b = colors.background;
            Color::new(b.r * 0.0, b.g * 0.0, b.b * 0.0, 0.3)
        }
        "code_bg" => scale(&colors.surface, 0.82),
        _ => colors.surface,
    };
    [c.r, c.g, c.b, c.a]
}

/// Resolve a themed color by token key. Returns `[f32; 4]` RGBA.
#[inline]
pub fn color(key: &str) -> [f32; 4] {
    color_from_theme(key)
}

// === Convenience wrappers for hot-path code ===

/// Background color (root canvas). Adaptive: black in dark, white in light.
#[inline]
pub fn bg() -> [f32; 4] {
    color("background")
}

/// Surface color (cards, panels). Adaptive.
#[inline]
pub fn surface() -> [f32; 4] {
    color("surface")
}

/// Elevated surface (dialogs, popovers). Adaptive.
#[inline]
pub fn surface_elevated() -> [f32; 4] {
    color("surface_elevated")
}

/// Overlay surface (modals, sheets). Adaptive.
#[inline]
pub fn surface_overlay() -> [f32; 4] {
    color("surface_overlay")
}

/// Primary text color. Adaptive.
#[inline]
pub fn text() -> [f32; 4] {
    color("text")
}

/// Muted text color (secondary text, placeholders). Adaptive.
#[inline]
pub fn text_muted() -> [f32; 4] {
    color("text_muted")
}

/// Dim text color (tertiary text, disabled hints). Adaptive.
#[inline]
pub fn text_dim() -> [f32; 4] {
    color("text_dim")
}

/// Border color. Adaptive.
#[inline]
pub fn border() -> [f32; 4] {
    color("border")
}

/// Strong border color (dividers, separators). Adaptive.
#[inline]
pub fn border_strong() -> [f32; 4] {
    color("border_strong")
}

/// Primary accent color (NiflCyan #00FFFF).
#[inline]
pub fn accent() -> [f32; 4] {
    color("accent")
}

/// Accent hover color (#33FFFF).
#[inline]
pub fn accent_hover() -> [f32; 4] {
    color("accent_hover")
}

/// Hover state background. Adaptive.
#[inline]
pub fn hover() -> [f32; 4] {
    color("hover")
}

/// Active/pressed state background. Adaptive.
#[inline]
pub fn active_color() -> [f32; 4] {
    color("active")
}

/// Disabled state background. Adaptive.
#[inline]
pub fn disabled() -> [f32; 4] {
    color("disabled")
}

/// Disabled text color. Adaptive.
#[inline]
pub fn disabled_text() -> [f32; 4] {
    color("disabled_text")
}

/// Success color (#00E676).
#[inline]
pub fn success() -> [f32; 4] {
    color("success")
}

/// Warning color (#FFB300).
#[inline]
pub fn warning() -> [f32; 4] {
    color("warning")
}

/// Error color (#FF5252).
#[inline]
pub fn error_color() -> [f32; 4] {
    color("error")
}

/// Info color (#448AFF).
#[inline]
pub fn info() -> [f32; 4] {
    color("info")
}

/// Focus ring color (NiflCyan #00FFFF).
#[inline]
pub fn focus_ring() -> [f32; 4] {
    color("focus_ring")
}

/// Override the alpha channel of any color.
#[inline]
pub fn with_alpha(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

/// Shadow color. Adaptive.
#[inline]
pub fn shadow() -> [f32; 4] {
    color("shadow")
}

/// Code block background. Adaptive.
#[inline]
pub fn code_bg() -> [f32; 4] {
    color("code_bg")
}

// === Derived helpers ===

/// Primary brand color (NiflCyan #00FFFF).
#[inline]
pub fn primary() -> [f32; 4] {
    color("primary")
}

/// Secondary brand color (MuspelMagenta #FF00FF).
#[inline]
pub fn secondary() -> [f32; 4] {
    color("secondary")
}

/// Button background for the "primary" variant (uses accent color).
#[inline]
pub fn button_primary_bg() -> [f32; 4] {
    accent()
}

/// Button background for the "secondary" variant.
#[inline]
pub fn button_secondary_bg() -> [f32; 4] {
    surface_overlay()
}

/// Button background for the "danger" variant.
#[inline]
pub fn button_danger_bg() -> [f32; 4] {
    error_color()
}

/// Button background for the "ghost" variant (transparent).
#[inline]
pub fn button_ghost_bg() -> [f32; 4] {
    [0.0, 0.0, 0.0, 0.0]
}

/// Input field background.
#[inline]
pub fn input_bg() -> [f32; 4] {
    surface()
}

/// Input field border (focused state).
#[inline]
pub fn input_border_focus() -> [f32; 4] {
    accent()
}

/// Input field border (error state).
#[inline]
pub fn input_border_error() -> [f32; 4] {
    error_color()
}

/// Input field border (success state).
#[inline]
pub fn input_border_success() -> [f32; 4] {
    success()
}

/// Toggle/switch active (on) background.
#[inline]
pub fn toggle_active() -> [f32; 4] {
    accent()
}

/// Toggle/switch inactive (off) background. Adaptive.
#[inline]
pub fn toggle_inactive() -> [f32; 4] {
    surface_elevated()
}

/// Slider track filled portion.
#[inline]
pub fn slider_track_filled() -> [f32; 4] {
    accent()
}

/// Slider track unfilled portion. Adaptive.
#[inline]
pub fn slider_track_unfilled() -> [f32; 4] {
    surface_elevated()
}

/// Checkbox/radio checked background.
#[inline]
pub fn checkbox_checked() -> [f32; 4] {
    accent()
}

/// Checkbox/radio unchecked background.
#[inline]
pub fn checkbox_unchecked() -> [f32; 4] {
    surface()
}

/// SkollProgress bar fill color.
#[inline]
pub fn progress_fill() -> [f32; 4] {
    accent()
}

/// SkollProgress bar track color.
#[inline]
pub fn progress_track() -> [f32; 4] {
    surface_elevated()
}

/// HatiSpinner color.
#[inline]
pub fn spinner_color() -> [f32; 4] {
    accent()
}

/// Skeleton shimmer base color. Adaptive.
#[inline]
pub fn skeleton_base() -> [f32; 4] {
    color("hover")
}

/// Skeleton shimmer highlight color. Adaptive.
#[inline]
pub fn skeleton_highlight() -> [f32; 4] {
    surface_elevated()
}

/// High-contrast surface for components that must clearly stand out from
/// the background (tabs, dropdowns, tooltips).
#[inline]
pub fn surface_high_contrast() -> [f32; 4] {
    [0.45, 0.20, 0.55, 0.95] // Vibrant purple — clearly distinct from dark bg
}

/// Tab active background. Adaptive.
#[inline]
pub fn tab_active_bg() -> [f32; 4] {
    surface_elevated()
}

/// Tab inactive background.
#[inline]
pub fn tab_inactive_bg() -> [f32; 4] {
    [0.0, 0.0, 0.0, 0.0]
}

/// Tab hover background.
#[inline]
pub fn tab_hover_bg() -> [f32; 4] {
    hover()
}

/// Table row selected background.
#[inline]
pub fn table_row_selected() -> [f32; 4] {
    hover()
}

/// Table row hover background.
#[inline]
pub fn table_row_hover() -> [f32; 4] {
    hover()
}

/// Table header background.
#[inline]
pub fn table_header_bg() -> [f32; 4] {
    surface_elevated()
}

/// List item hover background.
#[inline]
pub fn list_item_hover() -> [f32; 4] {
    hover()
}

/// List item selected background.
#[inline]
pub fn list_item_selected() -> [f32; 4] {
    hover()
}

/// Chat bubble background (user).
#[inline]
pub fn chat_bubble_user() -> [f32; 4] {
    accent()
}

/// Chat bubble background (assistant).
#[inline]
pub fn chat_bubble_assistant() -> [f32; 4] {
    surface_elevated()
}

/// Chat bubble text color (user).
#[inline]
pub fn chat_text_user() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

/// Chat bubble text color (assistant).
#[inline]
pub fn chat_text_assistant() -> [f32; 4] {
    text()
}

/// Tooltip background.
#[inline]
pub fn tooltip_bg() -> [f32; 4] {
    surface_overlay()
}

/// Toast success accent.
#[inline]
pub fn toast_success() -> [f32; 4] {
    success()
}

/// Toast error accent.
#[inline]
pub fn toast_error() -> [f32; 4] {
    error_color()
}

/// Toast warning accent.
#[inline]
pub fn toast_warning() -> [f32; 4] {
    warning()
}

/// Toast info accent.
#[inline]
pub fn toast_info() -> [f32; 4] {
    info()
}

// =============================================================================
// TYPOGRAPHY SCALE
// =============================================================================

/// Hero font size (48.0)
#[inline]
pub fn font_hero() -> f32 {
    48.0
}

/// Heading 1 font size (32.0)
#[inline]
pub fn font_h1() -> f32 {
    32.0
}

/// Heading 2 font size (24.0)
#[inline]
pub fn font_h2() -> f32 {
    24.0
}

/// Heading 3 font size (20.0)
#[inline]
pub fn font_h3() -> f32 {
    20.0
}

/// Standard body font size (16.0)
#[inline]
pub fn font_body() -> f32 {
    crate::FONT_BASE
}

/// Caption/small font size (12.0)
#[inline]
pub fn font_caption() -> f32 {
    12.0
}

/// Monospaced/code font size (14.0)
#[inline]
pub fn font_code() -> f32 {
    14.0
}

// === Additional color helpers for components ===

/// Viking Gold accent color (#FFD700 / [1.0, 0.84, 0.0, 1.0])
#[inline]
pub fn viking_gold() -> [f32; 4] {
    [1.0, 0.84, 0.0, 1.0]
}

/// Magenta Liquid accent color (#FF00FF / [1.0, 0.0, 1.0, 1.0])
#[inline]
pub fn magenta_liquid() -> [f32; 4] {
    [1.0, 0.0, 1.0, 1.0]
}

/// Critical red color for error/danger states ([1.0, 0.2, 0.2, 1.0])
#[inline]
pub fn critical_red() -> [f32; 4] {
    [1.0, 0.2, 0.2, 1.0]
}

/// Warning orange color ([1.0, 0.5, 0.0, 1.0])
#[inline]
pub fn warning_orange() -> [f32; 4] {
    [1.0, 0.5, 0.0, 1.0]
}

/// Hazard/danger border color (orange-red [1.0, 0.2, 0.0, 1.0])
#[inline]
pub fn hazard_orange() -> [f32; 4] {
    [1.0, 0.2, 0.0, 1.0]
}

// =============================================================================
// CYBERPUNK VIKING STYLISTIC TOKENS (D9)
// =============================================================================
//
// The default CVKG look deliberately uses forged-iron surfaces and neon
// magenta/cyan accents. These are *stylistic* defaults rather than semantic
// roles: every number below is pinned to the literal that existed before
// token consolidation, so replacing a component's inline array with one of
// these helpers leaves rendering byte-for-byte unchanged.
//
// They live in this module so a component never hardcodes a raw `[f32; 4]`
// (see the module contract at the top of this file). Themes should still be
// able to override them: `color(&str)` currently falls back to `surface` for
// unknown keys, so routing these through that resolver would change the
// picture. Giving each role one named helper instead creates a single seam
// that can later read a typed override from `ThemeContext` without touching
// any component render path.

/// Muted forged iron — disabled button surfaces and the semantic-muted
/// fallback. Pinned literal: `[0.05, 0.045, 0.05, 1.0]`.
#[inline]
pub fn surface_iron_muted() -> [f32; 4] {
    [0.05, 0.045, 0.05, 1.0]
}

/// Heated iron — pressed button surface. Pinned literal: `[0.20, 0.17, 0.13, 1.0]`.
#[inline]
pub fn surface_iron_pressed() -> [f32; 4] {
    [0.20, 0.17, 0.13, 1.0]
}

/// Warm iron — hovered button surface. Pinned literal: `[0.14, 0.12, 0.10, 1.0]`.
#[inline]
pub fn surface_iron_hovered() -> [f32; 4] {
    [0.14, 0.12, 0.10, 1.0]
}

/// Cold dark iron — resting default button surface.
/// Pinned literal: `[0.08, 0.07, 0.06, 1.0]`.
#[inline]
pub fn surface_iron_resting() -> [f32; 4] {
    [0.08, 0.07, 0.06, 1.0]
}

/// Slightly cooler iron — resting secondary button surface.
/// Pinned literal: `[0.07, 0.06, 0.06, 1.0]`.
#[inline]
pub fn surface_iron_resting_cool() -> [f32; 4] {
    [0.07, 0.06, 0.06, 1.0]
}

/// Bright forged steel — pressed button border and top bevel catch-light.
/// Pinned literal: `[0.80, 0.72, 0.55, 1.0]`; call sites needing a
/// translucent bevel override only the alpha via [`with_alpha`].
#[inline]
pub fn steel_highlight() -> [f32; 4] {
    [0.80, 0.72, 0.55, 1.0]
}

/// Mid steel — hovered button border. Pinned literal: `[0.68, 0.60, 0.46, 1.0]`.
#[inline]
pub fn border_steel_hovered() -> [f32; 4] {
    [0.68, 0.60, 0.46, 1.0]
}

/// Warm iron rim — resting default button border.
/// Pinned literal: `[0.45, 0.40, 0.32, 1.0]`.
#[inline]
pub fn border_iron_rim() -> [f32; 4] {
    [0.45, 0.40, 0.32, 1.0]
}

/// Neon magenta — disabled button label ("disabled" signal).
/// Pinned literal: `[1.0, 0.0, 0.85, 1.0]`.
#[inline]
pub fn text_neon_disabled() -> [f32; 4] {
    [1.0, 0.0, 0.85, 1.0]
}

/// Neon cyan — label on dark iron and the focus accent.
/// Pinned literal: `[0.0, 1.0, 0.95, 1.0]`.
#[inline]
pub fn focus_neon() -> [f32; 4] {
    [0.0, 1.0, 0.95, 1.0]
}

/// Dimmer cyan — secondary button label.
/// Pinned literal: `[0.0, 0.90, 0.88, 0.90]`.
#[inline]
pub fn text_neon_dim() -> [f32; 4] {
    [0.0, 0.90, 0.88, 0.90]
}

/// Near-black anvil shadow under beveled buttons.
/// Pinned literal: `[0.01, 0.01, 0.02, 0.60]`.
#[inline]
pub fn bevel_anvil_shadow() -> [f32; 4] {
    [0.01, 0.01, 0.02, 0.60]
}

/// Ceramic-black / dark-metal tab strip surface.
/// Pinned literal: `[0.10, 0.05, 0.15, 0.95]`.
#[inline]
pub fn surface_ceramic_black() -> [f32; 4] {
    [0.10, 0.05, 0.15, 0.95]
}

/// Bright purple border around the tab strip.
/// Pinned literal: `[0.70, 0.50, 0.90, 0.60]`.
#[inline]
pub fn border_bifrost_purple() -> [f32; 4] {
    [0.70, 0.50, 0.90, 0.60]
}

/// Bifrost glass glow tint. Pinned literal: `[0.8, 0.4, 1.0, 0.9]`.
#[inline]
pub fn glass_bifrost_glow() -> [f32; 4] {
    [0.8, 0.4, 1.0, 0.9]
}

/// Black tab label on the bloom-lit selected tab (alpha supplied by caller).
/// Pinned base: `[0.0, 0.0, 0.0, 1.0]`.
#[inline]
pub fn tab_label_selected() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

/// White tab label on an unselected tab (alpha supplied by caller).
/// Pinned base: `[1.0, 1.0, 1.0, 1.0]`.
#[inline]
pub fn tab_label_unselected() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

/// Muted red close glyph on a tab (alpha supplied by caller).
/// Pinned base: `[0.8, 0.4, 0.4, 1.0]`.
#[inline]
pub fn tab_close_glyph() -> [f32; 4] {
    [0.8, 0.4, 0.4, 1.0]
}

/// Teal bulk-selection tint for table rows.
/// Pinned literal: `[0.0, 0.6, 0.6, 0.2]`.
#[inline]
pub fn table_row_bulk_selected() -> [f32; 4] {
    [0.0, 0.6, 0.6, 0.2]
}

/// White label on the destructive confirmation button.
/// Pinned literal: `[1.0, 1.0, 1.0, 1.0]`.
#[inline]
pub fn dialog_confirm_text() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

/// Slate divider in a dropdown menu. Pinned literal: `[0.2, 0.2, 0.25, 0.6]`.
#[inline]
pub fn menu_divider() -> [f32; 4] {
    [0.2, 0.2, 0.25, 0.6]
}

// === Workflow / Agent status tokens ===

/// Running/active status color (uses accent).
#[inline]
pub fn status_running() -> [f32; 4] {
    accent()
}

/// Completed/success status color.
#[inline]
pub fn status_completed() -> [f32; 4] {
    success()
}

/// Failed/error status color.
#[inline]
pub fn status_failed() -> [f32; 4] {
    error_color()
}

/// Waiting/idle status color.
#[inline]
pub fn status_waiting() -> [f32; 4] {
    text_muted()
}

// === Inspector / debug panel tokens ===

/// Inspector panel background.
#[inline]
pub fn inspector_bg() -> [f32; 4] {
    surface()
}

/// Inspector panel border.
#[inline]
pub fn inspector_border() -> [f32; 4] {
    border()
}

/// Inspector accent highlight.
#[inline]
pub fn inspector_accent() -> [f32; 4] {
    accent()
}

/// Inspector warning highlight.
#[inline]
pub fn inspector_warning() -> [f32; 4] {
    warning()
}

// === Collaboration status tokens ===

/// Online indicator color.
#[inline]
pub fn collab_online() -> [f32; 4] {
    success()
}

/// Away indicator color.
#[inline]
pub fn collab_away() -> [f32; 4] {
    warning()
}

/// Offline indicator color.
#[inline]
pub fn collab_offline() -> [f32; 4] {
    text_muted()
}

// === Node type tokens (for workflow / graph nodes) ===

/// Concept node color (blue).
#[inline]
pub fn node_concept() -> [f32; 4] {
    [0.2, 0.6, 0.9, 1.0]
}

/// Entity node color (green).
#[inline]
pub fn node_entity() -> [f32; 4] {
    [0.4, 0.8, 0.4, 1.0]
}

/// Relation node color (orange).
#[inline]
pub fn node_relation() -> [f32; 4] {
    [0.9, 0.6, 0.2, 1.0]
}

/// Context node color (purple).
#[inline]
pub fn node_context() -> [f32; 4] {
    [0.8, 0.4, 0.8, 1.0]
}

// === Editor / canvas tokens ===

/// Editor/drawing canvas background.
#[inline]
pub fn editor_bg() -> [f32; 4] {
    surface()
}

/// Editor grid/axis line color.
#[inline]
pub fn editor_grid() -> [f32; 4] {
    border()
}

// === QR code tokens ===

/// QR code dark module color (adaptive).
#[inline]
pub fn qr_dark() -> [f32; 4] {
    text()
}

/// QR code light module color (adaptive).
#[inline]
pub fn qr_light() -> [f32; 4] {
    bg()
}

// =============================================================================
// GLASSMORPHISM CONTROL
// =============================================================================

/// Returns true if glassmorphic effects (frosted glass, blur) are enabled
/// in the current theme. Components should check this before calling
/// `renderer.bifrost()`.
///
/// Default: true for dark themes, false for light themes.
#[inline]
pub fn glassmorphism_enabled() -> bool {
    cvkg_core::glassmorphism_enabled()
}

// =============================================================================
// THEMED<V> WRAPPER COMPONENT
// =============================================================================

/// A wrapper component that applies a theme override to its child content.
///
/// When rendered, this pushes the theme onto the renderer's theme stack,
/// renders the child content, then pops the theme. This allows for
/// per-subtree theming within a larger application.
///
/// # Example
/// ```ignore
/// Themed::new(
///     ColorTheme::berserker(),
///     VStack::new()
///         .child(Text::new("Blood-red neon theme"))
/// )
/// ```
pub struct Themed<V: cvkg_core::View> {
    theme: cvkg_core::ColorTheme,
    content: V,
}

impl<V: cvkg_core::View> Themed<V> {
    /// Create a new themed wrapper with the given theme and content.
    pub fn new(theme: cvkg_core::ColorTheme, content: V) -> Self {
        Self { theme, content }
    }
}

impl<V: cvkg_core::View> cvkg_core::View for Themed<V> {
    type Body = V::Body;

    fn body(self) -> Self::Body {
        self.content.body()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: cvkg_core::Rect) {
        renderer.push_theme(self.theme);
        self.content.render(renderer, rect);
        renderer.pop_theme();
    }
}

#[cfg(test)]
mod token_tests {
    use super::*;
    use cvkg_core::{SemanticColors, ThemeContext, set_theme_context};

    #[test]
    fn semantic_surface_roles_are_distinct() {
        let colors = SemanticColors {
            surface: Color::new(0.2, 0.2, 0.2, 1.0),
            accent: Color::new(0.4, 0.2, 0.8, 1.0),
            text: Color::new(0.9, 0.9, 0.9, 1.0),
            ..SemanticColors::dark()
        };
        set_theme_context(ThemeContext {
            colors,
            glassmorphism_enabled: false,
        });
        assert_ne!(color("surface_elevated"), color("surface"));
        assert_ne!(color("surface_overlay"), color("surface_elevated"));
        assert_ne!(color("code_bg"), color("surface"));
        assert_ne!(color("info"), color("accent"));
        assert_ne!(color("focus_ring"), color("active"));
    }

    /// D9: the Cyberpunk Viking stylistic tokens replace literals that were
    /// inline in themed components. Pin every value so a future refactor
    /// cannot silently change the forged-iron / neon rendering.
    #[test]
    fn cyberpunk_viking_stylistic_tokens_are_pinned() {
        assert_eq!(surface_iron_muted(), [0.05, 0.045, 0.05, 1.0]);
        assert_eq!(surface_iron_pressed(), [0.20, 0.17, 0.13, 1.0]);
        assert_eq!(surface_iron_hovered(), [0.14, 0.12, 0.10, 1.0]);
        assert_eq!(surface_iron_resting(), [0.08, 0.07, 0.06, 1.0]);
        assert_eq!(surface_iron_resting_cool(), [0.07, 0.06, 0.06, 1.0]);
        assert_eq!(steel_highlight(), [0.80, 0.72, 0.55, 1.0]);
        assert_eq!(border_steel_hovered(), [0.68, 0.60, 0.46, 1.0]);
        assert_eq!(border_iron_rim(), [0.45, 0.40, 0.32, 1.0]);
        assert_eq!(text_neon_disabled(), [1.0, 0.0, 0.85, 1.0]);
        assert_eq!(focus_neon(), [0.0, 1.0, 0.95, 1.0]);
        assert_eq!(text_neon_dim(), [0.0, 0.90, 0.88, 0.90]);
        assert_eq!(bevel_anvil_shadow(), [0.01, 0.01, 0.02, 0.60]);
        assert_eq!(surface_ceramic_black(), [0.10, 0.05, 0.15, 0.95]);
        assert_eq!(border_bifrost_purple(), [0.70, 0.50, 0.90, 0.60]);
        assert_eq!(glass_bifrost_glow(), [0.8, 0.4, 1.0, 0.9]);
        assert_eq!(tab_label_selected(), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(tab_label_unselected(), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(tab_close_glyph(), [0.8, 0.4, 0.4, 1.0]);
        assert_eq!(table_row_bulk_selected(), [0.0, 0.6, 0.6, 0.2]);
        assert_eq!(dialog_confirm_text(), [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(menu_divider(), [0.2, 0.2, 0.25, 0.6]);
    }
}
