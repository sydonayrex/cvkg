//! Meters and gauges: stamina, shield, mana, XP, segmented and damage-trail meters.
//!
//! Every meter resolves its fill, track and warning roles from a theme-derived
//! [`GamePalette`] and pairs low/critical states with `"!"` / `"!!"` glyphs plus
//! a striped pattern so colorblind players never rely on hue alone.

use crate::{
    game::{GamePalette, hud_text_size},
    spring_hook::{motion_reduced, use_spring},
    theme,
};
use cvkg_anim::SpringParams;
use cvkg_core::{Never, Rect, Renderer, View};

/// Visual language of a game HUD meter; alias of the shared [`HudVisualStyle`].
pub type MeterStyle = crate::game::HudVisualStyle;

/// Lifecycle phase of a resource meter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MeterState {
    /// Steady value with no transition.
    #[default]
    Normal,
    /// Resource is being spent (downward chevron cue).
    Draining,
    /// Resource is recovering (upward chevron cue).
    Regenerating,
    /// Resource exceeds its nominal maximum (striped cap cue).
    Overcharged,
}

/// Thresholds at which a meter switches to caution/danger cues.
const LOW_THRESHOLD: f32 = 0.25;
const CRITICAL_THRESHOLD: f32 = 0.10;

/// Return the non-color warning glyph for a ratio: `"!!"` critical, `"!"` low.
fn warning_glyph_for(ratio: f32, palette: &GamePalette) -> &'static str {
    if ratio <= CRITICAL_THRESHOLD {
        palette.critical_glyph()
    } else if ratio <= LOW_THRESHOLD {
        palette.low_glyph()
    } else {
        ""
    }
}

/// Return the fill role for a ratio, escalating to warning/critical at low values.
fn fill_color_for(ratio: f32, base: [f32; 4], palette: &GamePalette) -> [f32; 4] {
    if ratio <= CRITICAL_THRESHOLD {
        palette.critical
    } else if ratio <= LOW_THRESHOLD {
        palette.warning
    } else {
        base
    }
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
///
/// `cvkg_runic_text` shapes text with a half-leading baseline offset that
/// `SoftwareRenderer::draw_shaped_text` adds to the supplied y, so positioning
/// by top edge requires subtracting that small offset first.
fn text_baseline(desired_top: f32, size: f32) -> f32 {
    desired_top - size * 0.25
}

/// Draw a colorblind-safe stripe/dot pattern over a low or overcharged meter.
///
/// The pattern adds a shape cue independent of hue so critical states survive
/// every [`crate::ColorblindMode`].
fn draw_meter_pattern(
    renderer: &mut dyn Renderer,
    fill: Rect,
    color: [f32; 4],
    dense: bool,
) {
    let step = if dense { 14.0 } else { 22.0 };
    let mut x = fill.x + step * 0.5;
    while x < fill.x + fill.width - 2.0 {
        renderer.draw_line(
            x,
            fill.y + 2.0,
            (x - 8.0).max(fill.x + 1.0),
            fill.y + fill.height - 2.0,
            color,
            2.0,
        );
        x += step;
    }
}

/// Draw the shared meter shell: surface, border, track, fill, label, value, glyphs.
///
/// Contract: all rects are clamped inside `rect` so narrow HUD slots never clip
/// neighboring widgets; text is at least 10px for 10-foot readability.
fn draw_meter(
    renderer: &mut dyn Renderer,
    rect: Rect,
    ratio: f32,
    role_color: [f32; 4],
    role_glyph: &str,
    label: &str,
    value_text: &str,
    state: MeterState,
    state_tag: &str,
    palette: &GamePalette,
) {
    renderer.register_a11y("progressbar", label);

    let radius = 6.0;
    renderer.fill_rounded_rect(rect, radius, palette.surface_elevated);
    let border_color = if ratio <= CRITICAL_THRESHOLD {
        palette.critical
    } else {
        palette.border
    };
    renderer.stroke_rounded_rect(rect, radius, border_color, 2.0);

    // Left glyph badge serves as the non-color role identifier.
    let badge_size = 30.0;
    let badge = Rect {
        x: rect.x + 6.0,
        y: rect.y + (rect.height - badge_size) * 0.5,
        width: badge_size,
        height: badge_size,
    };
    renderer.fill_rounded_rect(badge, 4.0, theme::with_alpha(role_color, 0.22));
    renderer.stroke_rounded_rect(badge, 4.0, role_color, 1.5);
    let (gw, _) = renderer.measure_text(role_glyph, hud_text_size());
    renderer.draw_text_raw(
        role_glyph,
        badge.x + (badge.width - gw) * 0.5,
        text_baseline(badge.y + 7.0, hud_text_size()),
        hud_text_size(),
        palette.text,
    );

    let text_x = badge.x + badge.width + 8.0;
    let value_w = renderer.measure_text(value_text, 12.0).0;
    let tag_w = if state_tag.is_empty() {
        0.0
    } else {
        renderer.measure_text(state_tag, 10.0).0 + 10.0
    };
    let warn = warning_glyph_for(ratio, palette);
    let warn_w = if warn.is_empty() {
        0.0
    } else {
        renderer.measure_text(warn, 14.0).0 + 6.0
    };
    renderer.draw_text_raw(
        label,
        text_x,
        text_baseline(rect.y + 6.0, hud_text_size()),
        hud_text_size(),
        palette.text,
    );

    // Track and fill sit in the lower half of the card, clear of the text row.
    let track = Rect {
        x: text_x,
        y: rect.y + rect.height - 14.0,
        width: (rect.x + rect.width - 10.0 - text_x).max(8.0),
        height: 8.0,
    };
    renderer.fill_rounded_rect(track, 3.0, palette.track);
    let fill_width = track.width * ratio.clamp(0.0, 1.0);
    if fill_width > 0.5 {
        let fill = Rect {
            x: track.x,
            y: track.y,
            width: fill_width,
            height: track.height,
        };
        let fill_color = fill_color_for(ratio, role_color, palette);
        renderer.fill_rounded_rect(fill, 3.0, fill_color);
        if ratio <= LOW_THRESHOLD {
            draw_meter_pattern(renderer, fill, theme::with_alpha(palette.text, 0.55), false);
        }
    }
    if state == MeterState::Overcharged {
        draw_meter_pattern(renderer, track, theme::with_alpha(palette.text, 0.45), true);
    }

    // Right-aligned numeric value, state tag and low/critical glyph.
    renderer.draw_text_raw(
        value_text,
        rect.x + rect.width - 8.0 - value_w - tag_w - warn_w,
        text_baseline(rect.y + 7.0, 12.0),
        12.0,
        palette.text,
    );
    if !state_tag.is_empty() {
        renderer.draw_text_raw(
            state_tag,
            rect.x + rect.width - 8.0 - warn_w - tag_w + 5.0,
            text_baseline(rect.y + 8.0, 10.0),
            10.0,
            if state == MeterState::Overcharged {
                palette.xp
            } else {
                palette.text_muted
            },
        );
    }
    if !warn.is_empty() {
        renderer.draw_text_raw(
            warn,
            rect.x + rect.width - 8.0 - warn_w + 3.0,
            text_baseline(rect.y + 4.0, 14.0),
            14.0,
            palette.critical,
        );
    }

}

/// Shared builder for themed resource bars (stamina, shield, mana, XP).
#[derive(Clone)]
pub struct Meter {
    /// Current resource value.
    pub current: f32,
    /// Nominal maximum resource value.
    pub max: f32,
    /// Semantic label announced to assistive tech.
    pub label: String,
    /// Role color resolved from the palette.
    pub role: [f32; 4],
    /// Non-color glyph for the resource role.
    pub glyph: &'static str,
    /// Resource transition phase.
    pub state: MeterState,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Force reduced-motion snap regardless of system preference.
    pub reduce_motion: bool,
    /// Visual language of this meter (holographic, runic, neon, biometric, diegetic, competitive).
    pub style: MeterStyle,
}

impl Meter {
    /// Create a themed meter for `current`/`max` with an explicit role color and glyph.
    pub fn new(
        current: f32,
        max: f32,
        label: impl Into<String>,
        role: [f32; 4],
        glyph: &'static str,
    ) -> Self {
        Self {
            current,
            max: max.max(0.001),
            label: label.into(),
            role,
            glyph,
            state: MeterState::Normal,
            palette: GamePalette::default(),
            reduce_motion: false,
            style: MeterStyle::default(),
        }
    }

    /// Select one of the six HUD visual languages (see [`MeterStyle`]).
    pub fn style(mut self, style: MeterStyle) -> Self {
        self.style = style;
        self
    }

    /// Attach a palette; use this to override theme roles or colorblind cues.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the resource transition phase.
    pub fn state(mut self, state: MeterState) -> Self {
        self.state = state;
        self
    }

    /// Force reduced-motion behavior for this meter.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Current normalized fill ratio in `[0, 1]`.
    pub fn ratio(&self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }

    /// Value exposed as `aria-valuenow` for assistive technology.
    pub fn aria_value_now(&self) -> f32 {
        self.current
    }

    /// Non-color glyph identifying the resource role.
    pub fn role_glyph(&self) -> &'static str {
        self.glyph
    }

    /// Non-color `"!"` / `"!!"` warning glyph for low/critical fill; empty otherwise.
    pub fn warning_glyph(&self) -> &'static str {
        warning_glyph_for(self.ratio(), &self.palette)
    }

    /// Current transition phase.
    pub fn meter_state(&self) -> MeterState {
        self.state
    }

    /// Colorblind-mode string cue for the current state; empty when nominal.
    pub fn state_tag(&self) -> &'static str {
        let warn = self.warning_glyph();
        if !warn.is_empty() {
            return warn;
        }
        match self.state {
            MeterState::Normal => "",
            MeterState::Draining => "DRAIN",
            MeterState::Regenerating => "REGEN",
            MeterState::Overcharged => "OVR",
        }
    }

    /// Render this meter into `rect`, setting `aria-valuemin`/`max`/`now`.
    pub fn render_meter(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let ratio = self.ratio();
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.max);
        renderer.set_aria_valuenow(self.current);
        let value_text = format!("{:.0}/{:.0}", self.current, self.max);
        let warn = warning_glyph_for(ratio, &self.palette);
        if self.style != MeterStyle::default() {
            crate::game::meter_styles::draw_styled_meter(
                renderer,
                self.style,
                &crate::game::meter_styles::MeterDraw {
                    rect,
                    ratio,
                    role_color: self.role,
                    role_glyph: self.glyph,
                    label: &self.label,
                    value_text: &value_text,
                    state_tag: self.state_tag(),
                    warn_glyph: warn,
                    palette: &self.palette,
                },
            );
            return;
        }
        draw_meter(
            renderer,
            rect,
            ratio,
            self.role,
            self.glyph,
            &self.label,
            &value_text,
            self.state,
            self.state_tag(),
            &self.palette,
        );
    }
}

impl View for Meter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        self.render_meter(renderer, rect);
    }
}

macro_rules! define_resource_bar {
    ($name:ident, $label:literal, $role:ident, $glyph_method:ident) => {
        /// Display-only [`View`] for a themed game resource bar.
        #[derive(Clone)]
        pub struct $name(Meter);

        impl $name {
            /// Create a resource bar for `current`/`max`.
            pub fn new(current: f32, max: f32) -> Self {
                let p = GamePalette::default();
                Self(Meter::new(
                    current,
                    max,
                    $label,
                    p.$role,
                    p.$glyph_method(),
                ))
            }

            /// Attach a palette so role colors and colorblind cues follow the theme.
            pub fn palette(mut self, palette: GamePalette) -> Self {
                self.0.role = palette.$role;
                self.0.glyph = palette.$glyph_method();
                self.0.palette = palette;
                self
            }

            /// Set the resource transition phase.
            pub fn state(mut self, state: MeterState) -> Self {
                self.0.state = state;
                self
            }

            /// Force reduced-motion snapping for this bar.
            pub fn reduce_motion(mut self, reduced: bool) -> Self {
                self.0.reduce_motion = reduced;
                self
            }

            /// Value exposed as `aria-valuenow`.
            pub fn aria_value_now(&self) -> f32 {
                self.0.aria_value_now()
            }

            /// Non-color role glyph.
            pub fn role_glyph(&self) -> &'static str {
                self.0.role_glyph()
            }

            /// Non-color low/critical warning glyph; empty when nominal.
            pub fn warning_glyph(&self) -> &'static str {
                self.0.warning_glyph()
            }

            /// Current transition phase.
            pub fn meter_state(&self) -> MeterState {
                self.0.meter_state()
            }
        }

        impl View for $name {
            type Body = Never;

            fn body(self) -> Self::Body {
                unreachable!()
            }

            fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
                self.0.render_meter(renderer, rect);
            }
        }
    };
}

define_resource_bar!(StaminaBar, "Stamina", stamina, stamina_glyph);
define_resource_bar!(ShieldBar, "Shield", shield, shield_glyph);
define_resource_bar!(ManaBar, "Mana", mana, mana_glyph);
define_resource_bar!(XpBar, "XP", xp, xp_glyph);

/// Display-only [`View`] rendering discrete filled/empty meter cells.
#[derive(Clone)]
pub struct SegmentedMeter {
    /// Total number of segments.
    pub segments: usize,
    /// Number of filled segments.
    pub filled: usize,
    /// Semantic label announced to assistive tech.
    pub label: String,
    /// Fill role color for filled segments.
    pub role: [f32; 4],
    /// Resource transition phase.
    pub state: MeterState,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Force reduced-motion snap.
    pub reduce_motion: bool,
}

impl SegmentedMeter {
    /// Create a segmented meter with `segments` total and `filled` active cells.
    pub fn new(segments: usize, filled: usize) -> Self {
        let p = GamePalette::default();
        Self {
            segments: segments.max(1),
            filled: filled.min(segments),
            label: "Segments".into(),
            role: p.health,
            state: MeterState::Normal,
            palette: p,
            reduce_motion: false,
        }
    }

    /// Set the accessible label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the resource transition phase.
    pub fn state(mut self, state: MeterState) -> Self {
        self.state = state;
        self
    }

    /// Force reduced-motion snap.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Filled segment count exposed as `aria-valuenow`.
    pub fn aria_value_now(&self) -> f32 {
        self.filled as f32
    }

    /// Normalized filled ratio in `[0, 1]`.
    pub fn ratio(&self) -> f32 {
        self.filled as f32 / self.segments as f32
    }

    /// Non-color low/critical warning glyph; empty when nominal.
    pub fn warning_glyph(&self) -> &'static str {
        warning_glyph_for(self.ratio(), &self.palette)
    }
}

impl View for SegmentedMeter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("progressbar", &self.label);
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.segments as f32);
        renderer.set_aria_valuenow(self.filled as f32);

        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, self.palette.border, 2.0);

        renderer.draw_text_raw(
            &self.label,
            rect.x + 8.0,
            text_baseline(rect.y + 6.0, hud_text_size()),
            hud_text_size(),
            self.palette.text,
        );
        let value = format!("{}/{}", self.filled, self.segments);
        let warn = self.warning_glyph();
        let (vw, _) = renderer.measure_text(&value, 12.0);
        let (ww, _) = renderer.measure_text(warn, 14.0);
        renderer.draw_text_raw(
            &value,
            rect.x + rect.width - 10.0 - vw - ww,
            text_baseline(rect.y + 7.0, 12.0),
            12.0,
            self.palette.text,
        );
        if !warn.is_empty() {
            renderer.draw_text_raw(
                warn,
                rect.x + rect.width - 10.0 - ww + 2.0,
                text_baseline(rect.y + 4.0, 14.0),
                14.0,
                self.palette.critical,
            );
        }

        let gap = 4.0;
        let cells_w = rect.width - 16.0;
        let cell_w = (cells_w - gap * (self.segments as f32 - 1.0)) / self.segments as f32;
        let cell_rect = Rect {
            x: rect.x + 8.0,
            y: rect.y + rect.height - 14.0,
            width: cell_w.max(2.0),
            height: 8.0,
        };
        let ratio = self.ratio();
        for i in 0..self.segments {
            let r = Rect {
                x: cell_rect.x + i as f32 * (cell_rect.width + gap),
                ..cell_rect
            };
            let active = i < self.filled;
            let color = if !active {
                self.palette.track
            } else {
                fill_color_for(ratio, self.role, &self.palette)
            };
            renderer.fill_rounded_rect(r, 2.0, color);
            if active && ratio <= LOW_THRESHOLD {
                draw_meter_pattern(renderer, r, theme::with_alpha(self.palette.text, 0.55), false);
            }
        }
    }
}

/// Display-only [`View`] with a spring-driven lagging damage trail behind the fill.
#[derive(Clone)]
pub struct DamageTrailMeter {
    /// Current (post-heal or post-hit) value.
    pub current: f32,
    /// Nominal maximum value.
    pub max: f32,
    /// Stale value that the lagging damage trail springs toward.
    pub trail_target: f32,
    /// Semantic label announced to assistive tech.
    pub label: String,
    /// Resource role color (typically health).
    pub role: [f32; 4],
    /// Stable spring solver ID so the trail persists across frames.
    pub spring_id: u64,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Force reduced-motion snap.
    pub reduce_motion: bool,
}

impl DamageTrailMeter {
    /// Create a meter whose damage trail targets `trail_target` while `current` is the live value.
    pub fn new(current: f32, max: f32, trail_target: f32) -> Self {
        let p = GamePalette::default();
        Self {
            current,
            max: max.max(0.001),
            trail_target,
            label: "Integrity".into(),
            role: p.health,
            spring_id: 77_001,
            palette: p,
            reduce_motion: false,
        }
    }

    /// Set the accessible label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.role = palette.health;
        self.palette = palette;
        self
    }

    /// Set the persistent spring solver ID (distinct IDs prevent shared trails).
    pub fn spring_id(mut self, id: u64) -> Self {
        self.spring_id = id;
        self
    }

    /// Force reduced-motion snap.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Live value exposed as `aria-valuenow`.
    pub fn aria_value_now(&self) -> f32 {
        self.current
    }

    /// Normalized live fill ratio in `[0, 1]`.
    pub fn current_ratio(&self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }

    /// Normalized damage-trail target; snaps to `current_ratio()` under reduced motion.
    pub fn trail_ratio(&self) -> f32 {
        if self.reduce_motion || motion_reduced() {
            self.current_ratio()
        } else {
            (self.trail_target / self.max).clamp(0.0, 1.0)
        }
    }
}

impl View for DamageTrailMeter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("progressbar", &self.label);
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.max);
        renderer.set_aria_valuenow(self.current);

        let target = self.trail_ratio();
        let trail_value = if self.reduce_motion || motion_reduced() {
            target
        } else {
            use_spring(
                self.spring_id,
                SpringParams::heavy(),
                target * self.max,
                renderer.delta_time(),
                renderer,
            )
            .value
                / self.max
        };
        let ratio = self.current_ratio();
        let warn = warning_glyph_for(ratio, &self.palette);

        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, self.palette.border, 2.0);

        let badge = Rect {
            x: rect.x + 6.0,
            y: rect.y + (rect.height - 30.0) * 0.5,
            width: 30.0,
            height: 30.0,
        };
        renderer.fill_rounded_rect(badge, 4.0, theme::with_alpha(self.role, 0.22));
        renderer.stroke_rounded_rect(badge, 4.0, self.role, 1.5);
        let badge_glyph = badge_label(self.palette.health_glyph());
        let (gw, _) = renderer.measure_text(badge_glyph, hud_text_size());
        renderer.draw_text_raw(
            badge_glyph,
            badge.x + (badge.width - gw) * 0.5,
            text_baseline(badge.y + 7.0, hud_text_size()),
            hud_text_size(),
            self.palette.text,
        );

        let text_x = badge.x + badge.width + 8.0;
        let value = format!("{:.0}/{:.0}", self.current, self.max);
        let (vw, _) = renderer.measure_text(&value, 12.0);
        let (ww, _) = renderer.measure_text(warn, 14.0);
        renderer.draw_text_raw(
            &self.label,
            text_x,
            text_baseline(rect.y + 6.0, hud_text_size()),
            hud_text_size(),
            self.palette.text,
        );
        renderer.draw_text_raw(
            &value,
            rect.x + rect.width - 10.0 - vw - ww,
            text_baseline(rect.y + 7.0, 12.0),
            12.0,
            self.palette.text,
        );
        if !warn.is_empty() {
            renderer.draw_text_raw(
                warn,
                rect.x + rect.width - 10.0 - ww + 2.0,
                text_baseline(rect.y + 4.0, 14.0),
                14.0,
                self.palette.critical,
            );
        }

        let track = Rect {
            x: text_x,
            y: rect.y + rect.height - 14.0,
            width: (rect.x + rect.width - 10.0 - text_x).max(8.0),
            height: 8.0,
        };
        renderer.fill_rounded_rect(track, 3.0, self.palette.track);
        let trail_w = track.width * trail_value.clamp(0.0, 1.0);
        if trail_w > 0.5 {
            renderer.fill_rounded_rect(
                Rect {
                    x: track.x,
                    y: track.y,
                    width: trail_w,
                    height: track.height,
                },
                3.0,
                self.palette.danger,
            );
        }
        let fill_w = track.width * ratio;
        if fill_w > 0.5 {
            let fill = Rect {
                x: track.x,
                y: track.y,
                width: fill_w,
                height: track.height,
            };
            renderer.fill_rounded_rect(fill, 3.0, fill_color_for(ratio, self.role, &self.palette));
            if ratio <= LOW_THRESHOLD {
                draw_meter_pattern(renderer, fill, theme::with_alpha(self.palette.text, 0.55), false);
            }
        }
    }
}

/// Map a role glyph to the health/critical badge label used by the damage trail.
fn badge_label(health_glyph: &'static str) -> &'static str {
    if health_glyph.is_empty() {
        "+"
    } else {
        health_glyph
    }
}
