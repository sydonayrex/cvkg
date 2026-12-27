//! Action and ability slots: hotbar, ability slot, skill card, charge counter and cooldown scrim.
//!
//! All activation flows through host-provided callbacks; device transport and
//! cooldown clocks live in the host. Every state pairs its color with a distinct
//! glyph, sweep shape or numeric timer so no distinction relies on hue alone.
//!
//! Visual language: chamfered/ornate/neon-styled frames, radial cooldown sweeps,
//! charge pips, binding crests and status halos aligned on the [`hud_layout`] grid.

use crate::{
    game::{GameInputMode, GamePalette, hud_layout, hud_text_size},
    spring_hook::motion_reduced,
    theme,
};
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Visual/interaction state of an ability slot or skill card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AbilityState {
    /// Ability can be activated now.
    #[default]
    Ready,
    /// Ability is recovering; the remaining fraction is shown by a sweep and timer.
    OnCooldown,
    /// Ability is being channeled.
    Channeled,
    /// Activation blocked because resource cost cannot be paid.
    InsufficientResource,
    /// Ability is not yet unlocked.
    Locked,
    /// Ability was just triggered and is in its confirmation flash.
    Triggered,
}

impl AbilityState {
    /// Non-color glyph cue paired with this state.
    pub fn cue_glyph(self) -> &'static str {
        match self {
            Self::Ready => "+",
            Self::OnCooldown => "~",
            Self::Channeled => "=",
            Self::InsufficientResource => "!",
            Self::Locked => "X",
            Self::Triggered => "*",
        }
    }

    /// Short uppercase 10-foot-readable label paired with the state glyph.
    pub fn state_tag(self) -> &'static str {
        match self {
            Self::Ready => "RDY",
            Self::OnCooldown => "CD",
            Self::Channeled => "CHN",
            Self::InsufficientResource => "RES",
            Self::Locked => "LCK",
            Self::Triggered => "TRG",
        }
    }

    /// True when a host activation callback should fire for this state.
    pub fn activatable(self) -> bool {
        matches!(self, Self::Ready | Self::Triggered)
    }
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn text_baseline(desired_top: f32, size: f32) -> f32 {
    hud_layout::baseline(desired_top, size)
}

/// Truncate `text` to fit `max_w` at `size`, appending `"…"` when clipped.
fn truncate(renderer: &mut dyn Renderer, text: &str, size: f32, max_w: f32) -> String {
    let measured = renderer.measure_text(text, size).0;
    if measured <= f32::EPSILON || measured <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if renderer.measure_text(&format!("{ch}…"), size).0 > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".into()
    } else {
        out.push('…');
        out
    }
}

/// Draw chamfered corner brackets around `rect`.
fn chamfer_brackets(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.2).min(rect.height * 0.25);
    for (ax, ay, bx, by) in [
        (x0 + c, y0, x1 - c, y0),
        (x0 + c, y1, x1 - c, y1),
        (x0, y0 + c, x0, y1 - c),
        (x1, y0 + c, x1, y1 - c),
        (x0, y0 + c, x0 + c, y0),
        (x1 - c, y0, x1, y0 + c),
        (x0, y1 - c, x0 + c, y1),
        (x1 - c, y1, x1, y1 - c),
    ] {
        renderer.draw_line(ax, ay, bx, by, color, w);
    }
}

/// Draw a cooldown sweep over `rect` using either radial rays or a vertical bar.
fn draw_cooldown_sweep(
    renderer: &mut dyn Renderer,
    rect: Rect,
    ratio: f32,
    radial: bool,
    color: [f32; 4],
    reduce_motion: bool,
) {
    let r = ratio.clamp(0.0, 1.0);
    if r <= 0.0 {
        return;
    }
    if radial {
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let radius = rect.width.min(rect.height) * 0.5 - 8.0;
        let steps = if reduce_motion || motion_reduced() {
            12
        } else {
            40
        };
        let span = std::f32::consts::TAU * r;
        for i in 0..steps {
            let a0 = -std::f32::consts::FRAC_PI_2 + span * (i as f32 / steps as f32);
            let a1 = -std::f32::consts::FRAC_PI_2 + span * ((i + 1) as f32 / steps as f32);
            renderer.draw_line(
                cx + a0.cos() * radius,
                cy + a0.sin() * radius,
                cx + a1.cos() * radius,
                cy + a1.sin() * radius,
                color,
                3.0,
            );
            if !reduce_motion && !motion_reduced() {
                renderer.draw_line(
                    cx + a0.cos() * radius * 0.78,
                    cy + a0.sin() * radius * 0.78,
                    cx + a1.cos() * radius * 0.78,
                    cy + a1.sin() * radius * 0.78,
                    color,
                    2.0,
                );
            }
        }
    } else {
        let h = (rect.height - 4.0) * r;
        renderer.fill_rect(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + rect.height - 2.0 - h,
                width: rect.width - 4.0,
                height: h,
            },
            color,
        );
    }
}

/// Display-only [`View`] showing charge/stack pips and `"current/max"` count.
#[derive(Clone)]
pub struct ChargeCounter {
    /// Available charges or stacks.
    pub current: usize,
    /// Maximum charges or stacks.
    pub max: usize,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl ChargeCounter {
    /// Create a charge counter for `current`/`max`.
    pub fn new(current: usize, max: usize) -> Self {
        Self {
            current,
            max,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Available charges exposed as `aria-valuenow`.
    pub fn aria_value_now(&self) -> f32 {
        self.current as f32
    }
}

impl View for ChargeCounter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("group", "Ability charges");
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.max as f32);
        renderer.set_aria_valuenow(self.current as f32);
        let p = &self.palette;
        renderer.fill_rounded_rect(rect, 4.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        chamfer_brackets(renderer, rect, p.xp, 7.0, 1.0);
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: 10.0,
            },
            theme::with_alpha(p.xp, 0.14),
            theme::with_alpha(p.xp, 0.0),
            0.0,
        );

        let text = format!("{}/{}", self.current, self.max);
        let counter = Rect {
            x: rect.x + rect.width - 42.0,
            y: rect.y + 4.0,
            width: 36.0,
            height: (rect.height - 8.0).max(12.0),
        };
        renderer.fill_rounded_rect(counter, 3.0, theme::with_alpha(p.track, 0.9));
        let tx = hud_layout::center_x(renderer, counter, &text, 12.0);
        renderer.draw_text_raw(&text, tx, hud_layout::center_y(counter, 12.0), 12.0, p.text);

        let pips = self.max.min(5);
        let pip_space = (counter.x - rect.x - 16.0).max(8.0);
        let pip = (pip_space / pips.max(1) as f32 - 4.0).clamp(5.0, 9.0);
        for i in 0..pips {
            let r = Rect {
                x: rect.x + 8.0 + i as f32 * (pip + 4.0),
                y: rect.y + (rect.height - pip) * 0.5,
                width: pip,
                height: pip,
            };
            let filled = i < self.current;
            renderer.fill_ellipse(r, if filled { p.xp } else { p.track });
            renderer.stroke_ellipse(r, theme::with_alpha(p.border, 0.8), 1.0);
            if filled {
                renderer.stroke_ellipse(
                    Rect {
                        x: r.x - 2.0,
                        y: r.y - 2.0,
                        width: r.width + 4.0,
                        height: r.height + 4.0,
                    },
                    theme::with_alpha(p.xp, 0.35),
                    1.0,
                );
            }
        }
    }
}

/// Display-only [`View`] overlay drawing a radial or vertical cooldown sweep with timer.
#[derive(Clone)]
pub struct CooldownScrim {
    /// Remaining cooldown seconds.
    pub remaining: f32,
    /// Total cooldown seconds.
    pub total: f32,
    /// Draw a radial fan sweep instead of a vertical bar.
    pub radial: bool,
    /// Force reduced-motion snapping.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl CooldownScrim {
    /// Create a scrim with `remaining` out of `total` seconds left.
    pub fn new(remaining: f32, total: f32) -> Self {
        Self {
            remaining,
            total: total.max(0.001),
            radial: false,
            reduce_motion: false,
            palette: GamePalette::default(),
        }
    }

    /// Choose a radial fan sweep.
    pub fn radial(mut self, radial: bool) -> Self {
        self.radial = radial;
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Remaining fraction of the cooldown in `[0, 1]`.
    pub fn ratio(&self) -> f32 {
        (self.remaining / self.total).clamp(0.0, 1.0)
    }

    /// Format the numeric countdown shown alongside the sweep.
    pub fn timer_text(&self) -> String {
        format!("{:.1}s", self.remaining.max(0.0))
    }
}

impl View for CooldownScrim {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("progressbar", "Ability cooldown");
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.total);
        renderer.set_aria_valuenow(self.remaining);
        let p = &self.palette;
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, p.text_muted, 1.5);
        chamfer_brackets(renderer, rect, p.danger, 10.0, 1.5);
        draw_cooldown_sweep(
            renderer,
            rect,
            self.ratio(),
            self.radial,
            theme::with_alpha(p.danger, 0.65),
            self.reduce_motion,
        );
        let timer = self.timer_text();
        let chip = if self.radial {
            Rect {
                x: rect.x + 6.0,
                y: rect.y + rect.height - 22.0,
                width: (rect.width - 12.0).min(46.0),
                height: 16.0,
            }
        } else {
            Rect {
                x: rect.x + (rect.width - 46.0) * 0.5,
                y: rect.y + rect.height - 22.0,
                width: 46.0,
                height: 16.0,
            }
        };
        renderer.fill_rounded_rect(chip, 3.0, theme::with_alpha(p.surface, 0.92));
        renderer.stroke_rounded_rect(chip, 3.0, theme::with_alpha(p.danger, 0.7), 1.0);
        let tx = hud_layout::center_x(renderer, chip, &timer, 12.0);
        renderer.draw_text_raw(&timer, tx, hud_layout::center_y(chip, 12.0), 12.0, p.text);
    }
}

/// Interactive [`View`] for a single hotbar ability with real pointer/key activation.
#[derive(Clone)]
pub struct AbilitySlot {
    /// Zero-based hotbar slot index reported to the activation callback.
    pub slot_index: usize,
    /// Ability display name announced to assistive tech.
    pub name: String,
    /// Center icon glyph (short text or symbol).
    pub glyph: String,
    /// Current interaction/readiness state.
    pub state: AbilityState,
    /// Remaining cooldown seconds.
    pub cooldown_remaining: f32,
    /// Total cooldown seconds.
    pub cooldown_total: f32,
    /// Available charges or stacks.
    pub charges: usize,
    /// Maximum charges or stacks.
    pub max_charges: usize,
    /// Draw cooldown as a radial fan rather than a vertical sweep.
    pub radial: bool,
    /// Input device whose glyphs are shown and accepted.
    pub input_mode: GameInputMode,
    /// Force reduced-motion snapping.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Host callback invoked with `slot_index` on valid activation.
    pub on_activate: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

impl AbilitySlot {
    /// Create an ability slot at `slot_index` with `name` and center `glyph`.
    pub fn new(slot_index: usize, name: impl Into<String>, glyph: impl Into<String>) -> Self {
        Self {
            slot_index,
            name: name.into(),
            glyph: glyph.into(),
            state: AbilityState::Ready,
            cooldown_remaining: 0.0,
            cooldown_total: 1.0,
            charges: 0,
            max_charges: 0,
            radial: false,
            input_mode: GameInputMode::default(),
            reduce_motion: false,
            palette: GamePalette::default(),
            on_activate: None,
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the readiness/interaction state.
    pub fn state(mut self, state: AbilityState) -> Self {
        self.state = state;
        self
    }

    /// Set remaining and total cooldown seconds; sets `OnCooldown` when remaining > 0.
    pub fn cooldown(mut self, remaining: f32, total: f32) -> Self {
        self.cooldown_remaining = remaining.max(0.0);
        self.cooldown_total = total.max(0.001);
        self
    }

    /// Set current and maximum charges/stacks (0 max hides the counter).
    pub fn charges(mut self, current: usize, max: usize) -> Self {
        self.charges = current.min(max);
        self.max_charges = max;
        self
    }

    /// Choose a radial cooldown sweep.
    pub fn radial(mut self, radial: bool) -> Self {
        self.radial = radial;
        self
    }

    /// Swap keyboard/mouse and gamepad glyphs and accepted keys.
    pub fn input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Wire a host activation callback.
    pub fn on_activate(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_activate = Some(Arc::new(callback));
        self
    }

    /// Current readiness/interaction state.
    pub fn ability_state(&self) -> AbilityState {
        self.state
    }

    /// Key/face-button glyph bound to this slot.
    pub fn key_glyph(&self) -> &'static str {
        self.input_mode.slot_glyph(self.slot_index)
    }

    /// Non-color state glyph cue.
    pub fn state_glyph(&self) -> &'static str {
        self.state.cue_glyph()
    }

    /// Remaining cooldown fraction in `[0, 1]`.
    pub fn cooldown_ratio(&self) -> f32 {
        (self.cooldown_remaining / self.cooldown_total).clamp(0.0, 1.0)
    }

    /// True when `key` is the bound activation key for the active input mode.
    pub fn matches_key(&self, key: &str) -> bool {
        key.eq_ignore_ascii_case(self.key_glyph())
            || (self.input_mode == GameInputMode::KeyboardMouse
                && key.eq_ignore_ascii_case(&self.slot_index.to_string()))
    }
}

impl View for AbilitySlot {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let key = self.key_glyph();
        let label = format!("{} ({}): {}", self.name, key, self.state.cue_glyph());
        renderer.register_a11y("button", &label);
        renderer.set_aria_valuemin(0.0);
        renderer.set_aria_valuemax(self.cooldown_total);
        renderer.set_aria_valuenow(self.cooldown_remaining);

        if let Some(callback) = &self.on_activate
            && self.state.activatable()
        {
            let cb = callback.clone();
            let hit = rect.offset(world_origin.x, world_origin.y);
            let mode = self.input_mode;
            let bound = key;
            let index = self.slot_index;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && x >= hit.x
                        && x <= hit.x + hit.width
                        && y >= hit.y
                        && y <= hit.y + hit.height
                    {
                        (cb)(index);
                    }
                }),
            );
            let cb = callback.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if let Event::KeyDown { key, .. } = event
                        && (key.eq_ignore_ascii_case(bound)
                            || (mode == GameInputMode::KeyboardMouse
                                && key.eq_ignore_ascii_case(&index.to_string())))
                    {
                        (cb)(index);
                    }
                }),
            );
        }

        let p = &self.palette;
        let accent = match self.state {
            AbilityState::Ready | AbilityState::Triggered => p.focus,
            AbilityState::OnCooldown => p.text_muted,
            AbilityState::Channeled => p.mana,
            AbilityState::InsufficientResource => p.warning,
            AbilityState::Locked => theme::with_alpha(p.text_muted, 0.6),
        };
        // Layered slot shell: dark well + top sheen + chamfer brackets + status halo.
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: 14.0,
            },
            theme::with_alpha(accent, 0.16),
            theme::with_alpha(accent, 0.0),
            0.0,
        );
        renderer.stroke_rounded_rect(
            rect,
            6.0,
            accent,
            if self.state == AbilityState::Ready {
                2.0
            } else {
                1.0
            },
        );
        chamfer_brackets(renderer, rect, accent, 9.0, 1.0);
        if matches!(
            self.state,
            AbilityState::Ready | AbilityState::Triggered | AbilityState::Channeled
        ) {
            let halo = Rect {
                x: rect.x - 2.0,
                y: rect.y - 2.0,
                width: rect.width + 4.0,
                height: rect.height + 4.0,
            };
            renderer.stroke_rounded_rect(halo, 8.0, theme::with_alpha(accent, 0.35), 1.0);
        }

        if self.state == AbilityState::OnCooldown && self.cooldown_remaining > 0.0 {
            draw_cooldown_sweep(
                renderer,
                rect,
                self.cooldown_ratio(),
                self.radial,
                theme_dim_overlay(p.danger),
                self.reduce_motion,
            );
        }

        // Binding crest top-left, inside the slot bounds.
        let badge = Rect {
            x: rect.x + 5.0,
            y: rect.y + 3.0,
            width: 18.0,
            height: 13.0,
        };
        renderer.fill_rounded_rect(badge, 3.0, theme::with_alpha(p.track, 0.95));
        renderer.stroke_rounded_rect(badge, 3.0, theme::with_alpha(accent, 0.7), 1.0);
        let kx = hud_layout::center_x(renderer, badge, key, hud_layout::MIN_GLYPH);
        renderer.draw_text_raw(
            key,
            kx,
            hud_layout::center_y(badge, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text,
        );

        // Tall slots get a centered medallion; compact hotbar slots center the
        // glyph in the area to the right of the binding crest on the top row.
        let tall = rect.height >= 56.0;
        let glyph_area = if tall {
            Rect {
                x: rect.x + (rect.width - 34.0) * 0.5,
                y: rect.y + 24.0,
                width: 34.0,
                height: 28.0,
            }
        } else {
            Rect {
                x: badge.x + badge.width + hud_layout::GAP,
                y: rect.y + 3.0,
                width: (rect.x + rect.width - 6.0 - badge.x - badge.width - hud_layout::GAP)
                    .max(8.0),
                height: 16.0,
            }
        };
        renderer.fill_rounded_rect(glyph_area, 4.0, theme::with_alpha(accent, 0.12));
        renderer.stroke_rounded_rect(glyph_area, 4.0, theme::with_alpha(accent, 0.45), 1.0);
        let glyph_size = if tall { hud_text_size() } else { 13.0 };
        let glyph = truncate(renderer, &self.glyph, glyph_size, glyph_area.width - 4.0);
        let gx = hud_layout::center_x(renderer, glyph_area, &glyph, glyph_size);
        renderer.draw_text_raw(
            &glyph,
            gx,
            hud_layout::center_y(glyph_area, glyph_size),
            glyph_size,
            if self.state == AbilityState::Locked {
                p.text_muted
            } else {
                p.text
            },
        );

        // Status row: state glyph + tag on the left, timer or charge count right-aligned.
        let counter = if self.state == AbilityState::OnCooldown && self.cooldown_remaining > 0.0 {
            format!("{:.1}s", self.cooldown_remaining)
        } else if self.max_charges > 0 {
            format!("{}", self.charges)
        } else {
            String::new()
        };
        let cue_size = if tall { hud_layout::MIN_GLYPH } else { 9.0 };
        let full_cue = format!("{} {}", self.state_glyph(), self.state.state_tag());
        let cue = if tall || counter.is_empty() {
            full_cue
        } else {
            self.state.cue_glyph().to_string()
        };
        renderer.draw_text_raw(
            &cue,
            rect.x + 5.0,
            text_baseline(rect.y + rect.height - 12.0, cue_size),
            cue_size,
            if self.state == AbilityState::InsufficientResource {
                p.warning
            } else {
                p.text_muted
            },
        );
        if !counter.is_empty() {
            let counter_x = hud_layout::right_x(renderer, rect, &counter, cue_size, 5.0);
            renderer.draw_text_raw(
                &counter,
                counter_x,
                text_baseline(rect.y + rect.height - 12.0, cue_size),
                cue_size,
                p.text,
            );
        }
    }
}

/// Soften the cooldown sweep so overlaid numeric timers stay readable.
fn theme_dim_overlay(color: [f32; 4]) -> [f32; 4] {
    theme::with_alpha(color, 0.55)
}

/// Interactive [`View`] laying out a row of [`AbilitySlot`]s with digit/button bindings.
#[derive(Clone)]
pub struct Hotbar {
    /// Ordered ability slots.
    pub slots: Vec<AbilitySlot>,
    /// Host activation callback receiving the zero-based slot index.
    pub on_activate: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Input device used for glyph swap and key bindings.
    pub input_mode: GameInputMode,
    /// Force reduced-motion snapping on child slots.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl Hotbar {
    /// Create a hotbar from `slots`.
    pub fn new(slots: Vec<AbilitySlot>) -> Self {
        Self {
            slots,
            on_activate: None,
            input_mode: GameInputMode::default(),
            reduce_motion: false,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette (also propagated to slots during render).
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Swap KBM ↔ gamepad glyphs across the whole hotbar.
    pub fn input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Force reduced-motion snapping across the whole hotbar.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Wire a single host callback receiving the activated slot index.
    pub fn on_activate(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_activate = Some(Arc::new(callback));
        self
    }
}

impl View for Hotbar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        renderer.register_a11y("toolbar", "Ability hotbar");
        let p = &self.palette;
        // Layered hotbar chassis: recessed base, header legend and chamfered frame.
        renderer.fill_rounded_rect(rect, 8.0, p.surface);
        renderer.stroke_rounded_rect(rect, 8.0, p.border, 1.5);
        chamfer_brackets(renderer, rect, p.prompt, 10.0, 1.5);
        let pad = 6.0;
        let label_h = 16.0;
        let caption_h = 12.0;
        let legend = if self.input_mode == GameInputMode::Gamepad {
            "HARDPOINTS // PAD"
        } else {
            "ABILITY MATRIX // KEYS"
        };
        renderer.draw_text_raw(
            legend,
            rect.x + pad + 2.0,
            text_baseline(rect.y + 3.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );
        renderer.draw_line(
            rect.x + pad,
            rect.y + label_h + 2.0,
            rect.x + rect.width - pad,
            rect.y + label_h + 2.0,
            theme::with_alpha(p.border, 0.7),
            1.0,
        );

        let slot_area = Rect {
            x: rect.x + pad,
            y: rect.y + label_h + hud_layout::GAP,
            width: (rect.width - pad * 2.0).max(20.0),
            height: (rect.height - label_h - caption_h - pad * 2.0 - hud_layout::GAP * 2.0)
                .max(24.0),
        };
        let count = self.slots.len().max(1) as f32;
        let gap = hud_layout::GAP;
        let cell_w = (slot_area.width - gap * (count - 1.0)) / count;
        let mut cells = Vec::with_capacity(self.slots.len());
        for (i, slot) in self.slots.iter().enumerate() {
            let cell = Rect {
                x: slot_area.x + i as f32 * (cell_w + gap),
                y: slot_area.y,
                width: cell_w.max(16.0),
                height: slot_area.height,
            };
            cells.push((cell, slot.state.activatable()));
            let mut s = slot.clone();
            s.slot_index = i;
            s.input_mode = self.input_mode;
            s.palette = self.palette.clone();
            s.reduce_motion = self.reduce_motion;
            s.on_activate = None;
            s.render(renderer, cell);
        }

        // Caption row centered beneath each slot's icon.
        for (i, slot) in self.slots.iter().enumerate() {
            let cell = cells[i].0;
            let cap = truncate(
                renderer,
                &slot.name,
                hud_layout::MIN_GLYPH,
                cell.width - 2.0,
            );
            let cx = hud_layout::center_x(renderer, cell, &cap, hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                &cap,
                cx,
                text_baseline(cell.y + cell.height + 3.0, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.text,
            );
        }

        if let Some(cb) = &self.on_activate {
            let cb = cb.clone();
            let cb2 = cb.clone();
            let mode = self.input_mode;
            let count = self.slots.len();
            let cells2: Vec<(Rect, bool)> = cells
                .iter()
                .map(|(c, a)| (c.offset(world_origin.x, world_origin.y), *a))
                .collect();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if let Event::KeyDown { key, .. } = event {
                        for i in 0..count {
                            let glyph = mode.slot_glyph(i);
                            if key.eq_ignore_ascii_case(glyph)
                                || (mode == GameInputMode::KeyboardMouse
                                    && key.eq_ignore_ascii_case(&i.to_string()))
                            {
                                (cb)(i);
                                break;
                            }
                        }
                    }
                }),
            );
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event {
                        for (i, (cell, activatable)) in cells2.iter().enumerate() {
                            if *activatable
                                && x >= cell.x
                                && x <= cell.x + cell.width
                                && y >= cell.y
                                && y <= cell.y + cell.height
                            {
                                (cb2)(i);
                                break;
                            }
                        }
                    }
                }),
            );
        }
    }
}

/// Display-only or interactive [`View`] describing an ability in detail.
#[derive(Clone)]
pub struct SkillCard {
    /// Ability title.
    pub name: String,
    /// Short description of the ability effect.
    pub description: String,
    /// Readiness state.
    pub state: AbilityState,
    /// Remaining cooldown seconds.
    pub cooldown_remaining: f32,
    /// Total cooldown seconds.
    pub cooldown_total: f32,
    /// Available charges.
    pub charges: usize,
    /// Maximum charges.
    pub max_charges: usize,
    /// Input device whose glyph is displayed.
    pub input_mode: GameInputMode,
    /// Slot index used for the displayed key/face-button glyph.
    pub slot_index: usize,
    /// Force reduced-motion snapping.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Optional host activation callback.
    pub on_activate: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

impl SkillCard {
    /// Create a skill card with `name` and `description`.
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            state: AbilityState::Ready,
            cooldown_remaining: 0.0,
            cooldown_total: 1.0,
            charges: 0,
            max_charges: 0,
            input_mode: GameInputMode::default(),
            slot_index: 0,
            reduce_motion: false,
            palette: GamePalette::default(),
            on_activate: None,
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the readiness state.
    pub fn state(mut self, state: AbilityState) -> Self {
        self.state = state;
        self
    }

    /// Set remaining and total cooldown seconds.
    pub fn cooldown(mut self, remaining: f32, total: f32) -> Self {
        self.cooldown_remaining = remaining.max(0.0);
        self.cooldown_total = total.max(0.001);
        self
    }

    /// Set current and maximum charges.
    pub fn charges(mut self, current: usize, max: usize) -> Self {
        self.charges = current.min(max);
        self.max_charges = max;
        self
    }

    /// Swap KBM ↔ gamepad glyphs.
    pub fn input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Wire a host activation callback.
    pub fn on_activate(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_activate = Some(Arc::new(callback));
        self
    }
}

impl View for SkillCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let key = self.input_mode.slot_glyph(self.slot_index);
        renderer.register_a11y("group", &format!("{} ({})", self.name, key));
        if let Some(cb) = &self.on_activate
            && self.state.activatable()
        {
            let cb = cb.clone();
            let hit = rect.offset(world_origin.x, world_origin.y);
            let index = self.slot_index;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && x >= hit.x
                        && x <= hit.x + hit.width
                        && y >= hit.y
                        && y <= hit.y + hit.height
                    {
                        (cb)(index);
                    }
                }),
            );
        }

        let p = &self.palette;
        let accent = match self.state {
            AbilityState::Ready | AbilityState::Triggered => p.focus,
            AbilityState::OnCooldown => p.danger,
            AbilityState::Channeled => p.mana,
            AbilityState::InsufficientResource => p.warning,
            AbilityState::Locked => p.text_muted,
        };
        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: hud_layout::HEADER_H,
            },
            theme::with_alpha(accent, 0.16),
            theme::with_alpha(accent, 0.0),
            0.0,
        );
        renderer.stroke_rounded_rect(rect, 8.0, theme::with_alpha(accent, 0.85), 1.5);
        chamfer_brackets(renderer, rect, accent, 10.0, 1.5);

        let badge = Rect {
            x: rect.x + hud_layout::PAD,
            y: rect.y + 8.0,
            width: 26.0,
            height: 22.0,
        };
        renderer.fill_rounded_rect(badge, 4.0, theme::with_alpha(p.track, 0.95));
        renderer.stroke_rounded_rect(badge, 4.0, theme::with_alpha(accent, 0.7), 1.0);
        let kx = hud_layout::center_x(renderer, badge, key, 12.0);
        renderer.draw_text_raw(key, kx, hud_layout::center_y(badge, 12.0), 12.0, p.text);

        let title_x = badge.x + badge.width + hud_layout::GAP;
        let title_w = (rect.x + rect.width - hud_layout::PAD - title_x).max(10.0);
        let title = truncate(renderer, &self.name, hud_text_size(), title_w);
        renderer.draw_text_raw(
            &title,
            title_x,
            text_baseline(rect.y + 11.0, hud_text_size()),
            hud_text_size(),
            p.text,
        );
        renderer.draw_line(
            rect.x + hud_layout::PAD,
            rect.y + 34.0,
            rect.x + rect.width - hud_layout::PAD,
            rect.y + 34.0,
            theme::with_alpha(p.border, 0.7),
            1.0,
        );

        let desc_w = rect.width - hud_layout::PAD * 2.0;
        let desc = truncate(renderer, &self.description, 12.0, desc_w);
        renderer.draw_text_raw(
            &desc,
            rect.x + hud_layout::PAD,
            text_baseline(rect.y + 40.0, 12.0),
            12.0,
            p.text_muted,
        );

        let cue = format!("{} {}", self.state.cue_glyph(), self.state.state_tag());
        renderer.draw_text_raw(
            &cue,
            rect.x + hud_layout::PAD,
            text_baseline(rect.y + rect.height - 18.0, 12.0),
            12.0,
            p.prompt,
        );
        let meta = if self.cooldown_remaining > 0.0 {
            format!(
                "{:.1}s / {:.1}s",
                self.cooldown_remaining, self.cooldown_total
            )
        } else if self.max_charges > 0 {
            format!("{} / {} charges", self.charges, self.max_charges)
        } else {
            "Ready".to_string()
        };
        let meta_x = hud_layout::right_x(renderer, rect, &meta, 12.0, hud_layout::PAD);
        renderer.draw_text_raw(
            &meta,
            meta_x,
            text_baseline(rect.y + rect.height - 18.0, 12.0),
            12.0,
            p.text,
        );
        if self.cooldown_remaining > 0.0 {
            draw_cooldown_sweep(
                renderer,
                Rect {
                    x: rect.x + 6.0,
                    y: rect.y + rect.height - 6.0,
                    width: rect.width - 12.0,
                    height: 3.0,
                },
                (self.cooldown_remaining / self.cooldown_total).clamp(0.0, 1.0),
                false,
                p.danger,
                self.reduce_motion,
            );
        }
    }
}
