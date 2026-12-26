//! Action and ability slots: hotbar, ability slot, skill card, charge counter and cooldown scrim.
//!
//! All activation flows through host-provided callbacks; device transport and
//! cooldown clocks live in the host. Every state pairs its color with a distinct
//! glyph, sweep shape or numeric timer so no distinction relies on hue alone.

use crate::{
    game::{GameInputMode, GamePalette, hud_text_size},
    spring_hook::motion_reduced,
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
    ///
    /// Every variant has a unique glyph so colorblind players can distinguish
    /// states even when the cooldown sweep is near zero.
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
///
/// `cvkg_runic_text` adds a small half-leading baseline offset to the supplied
/// y when shaping text, so subtracting it aligns glyphs to layout rows.
fn text_baseline(desired_top: f32, size: f32) -> f32 {
    desired_top - size * 0.25
}

/// Draw a cooldown sweep over `rect` using either radial rays or a vertical bar.
///
/// The sweep fraction is `ratio` (remaining / total). Reduced motion removes the
/// continuous pulse and uses a deterministic coarse ray step for radial mode.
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
        let steps = if reduce_motion || motion_reduced() { 12 } else { 40 };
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
        renderer.fill_rounded_rect(rect, 4.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(rect, 4.0, self.palette.border, 1.0);

        let text = format!("{}/{}", self.current, self.max);
        let (tw, _) = renderer.measure_text(&text, 12.0);
        renderer.draw_text_raw(
            &text,
            rect.x + rect.width - tw - 8.0,
            text_baseline(rect.y + 7.0, 12.0),
            12.0,
            self.palette.text,
        );
        let pip = 8.0;
        let pips = self.max.min(8);
        for i in 0..pips {
            let r = Rect {
                x: rect.x + 8.0 + i as f32 * (pip + 4.0),
                y: rect.y + (rect.height - pip) * 0.5,
                width: pip,
                height: pip,
            };
            let filled = i < self.current;
            renderer.fill_ellipse(
                r,
                if filled {
                    self.palette.xp
                } else {
                    self.palette.track
                },
            );
            renderer.stroke_ellipse(r, self.palette.border, 1.0);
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
        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, self.palette.text_muted, 1.5);
        draw_cooldown_sweep(
            renderer,
            rect,
            self.ratio(),
            self.radial,
            self.palette.danger,
            self.reduce_motion,
        );
        let timer = self.timer_text();
        let (tw, _) = renderer.measure_text(&timer, 12.0);
        let tx = if self.radial {
            rect.x + 6.0
        } else {
            rect.x + (rect.width - tw) * 0.5
        };
        renderer.draw_text_raw(
            &timer,
            tx,
            text_baseline(rect.y + rect.height - 20.0, 12.0),
            12.0,
            self.palette.text,
        );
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
    pub fn on_activate(
        mut self,
        callback: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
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
            let hit = rect;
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

        let border = match self.state {
            AbilityState::Ready | AbilityState::Triggered => self.palette.focus,
            AbilityState::OnCooldown => self.palette.text_muted,
            AbilityState::Channeled => self.palette.mana,
            AbilityState::InsufficientResource => self.palette.warning,
            AbilityState::Locked => crate::theme::with_alpha(self.palette.text_muted, 0.6),
        };
        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(
            rect,
            6.0,
            border,
            if self.state == AbilityState::Ready { 2.0 } else { 1.0 },
        );

        if self.state == AbilityState::OnCooldown && self.cooldown_remaining > 0.0 {
            draw_cooldown_sweep(
                renderer,
                rect,
                self.cooldown_ratio(),
                self.radial,
                theme_dim_overlay(self.palette.danger),
                self.reduce_motion,
            );
        }

        // Key/face-button badge in the top-left corner.
        let badge = Rect {
            x: rect.x + 4.0,
            y: rect.y + 4.0,
            width: 20.0,
            height: 16.0,
        };
        renderer.fill_rounded_rect(badge, 3.0, self.palette.track);
        let (kw, _) = renderer.measure_text(key, 10.0);
        renderer.draw_text_raw(
            key,
            badge.x + (badge.width - kw) * 0.5,
            text_baseline(badge.y + 3.0, 10.0),
            10.0,
            self.palette.text,
        );

        // Center ability glyph.
        let (gw, _) = renderer.measure_text(&self.glyph, hud_text_size() + 2.0);
        renderer.draw_text_raw(
            &self.glyph,
            rect.x + (rect.width - gw) * 0.5,
            text_baseline(rect.y + rect.height * 0.38, hud_text_size() + 2.0),
            hud_text_size() + 2.0,
            if self.state == AbilityState::Locked {
                self.palette.text_muted
            } else {
                self.palette.text
            },
        );

        // State glyph + short text cue in the bottom-left corner.
        let cue = format!("{} {}", self.state_glyph(), self.state.state_tag());
        renderer.draw_text_raw(
            &cue,
            rect.x + 5.0,
            text_baseline(rect.y + rect.height - 17.0, 10.0),
            10.0,
            if self.state == AbilityState::InsufficientResource {
                self.palette.warning
            } else {
                self.palette.text_muted
            },
        );

        // Numeric cooldown timer or charge count in the bottom-right corner.
        let counter = if self.state == AbilityState::OnCooldown && self.cooldown_remaining > 0.0 {
            format!("{:.1}s", self.cooldown_remaining)
        } else if self.max_charges > 0 {
            format!("{}", self.charges)
        } else {
            String::new()
        };
        if !counter.is_empty() {
            let (cw, _) = renderer.measure_text(&counter, 10.0);
            renderer.draw_text_raw(
                &counter,
                rect.x + rect.width - cw - 5.0,
                text_baseline(rect.y + rect.height - 17.0, 10.0),
                10.0,
                self.palette.text,
            );
        }
    }
}

/// Soften the cooldown sweep so overlaid numeric timers stay readable.
fn theme_dim_overlay(color: [f32; 4]) -> [f32; 4] {
    crate::theme::with_alpha(color, 0.55)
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
    pub fn on_activate(
        mut self,
        callback: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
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
        renderer.register_a11y("toolbar", "Ability hotbar");
        let count = self.slots.len().max(1) as f32;
        let gap = 6.0;
        let cell_w = (rect.width - gap * (count - 1.0)) / count;
        let mut cells = Vec::with_capacity(self.slots.len());
        for (i, slot) in self.slots.iter().enumerate() {
            let cell = Rect {
                x: rect.x + i as f32 * (cell_w + gap),
                y: rect.y,
                width: cell_w.max(16.0),
                height: rect.height,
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

        // Hotbar owns a single keydown and a single pointerclick handler so a
        // key/pointer event invokes the host callback exactly once.
        if let Some(cb) = &self.on_activate {
            let cb = cb.clone();
            let cb2 = cb.clone();
            let mode = self.input_mode;
            let count = self.slots.len();
            let cells2 = cells.clone();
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
    pub fn on_activate(
        mut self,
        callback: impl Fn(usize) + Send + Sync + 'static,
    ) -> Self {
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
        let key = self.input_mode.slot_glyph(self.slot_index);
        renderer.register_a11y("group", &format!("{} ({})", self.name, key));
        if let Some(cb) = &self.on_activate
            && self.state.activatable()
        {
            let cb = cb.clone();
            let hit = rect;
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

        renderer.fill_rounded_rect(rect, 8.0, self.palette.surface_elevated);
        renderer.stroke_rounded_rect(rect, 8.0, self.palette.border, 1.5);

        let badge = Rect {
            x: rect.x + 8.0,
            y: rect.y + 8.0,
            width: 26.0,
            height: 22.0,
        };
        renderer.fill_rounded_rect(badge, 4.0, self.palette.track);
        let (kw, _) = renderer.measure_text(key, 12.0);
        renderer.draw_text_raw(
            key,
            badge.x + (badge.width - kw) * 0.5,
            text_baseline(badge.y + 4.0, 12.0),
            12.0,
            self.palette.text,
        );

        renderer.draw_text_raw(
            &self.name,
            badge.x + badge.width + 8.0,
            text_baseline(rect.y + 10.0, hud_text_size()),
            hud_text_size(),
            self.palette.text,
        );
        renderer.draw_text_raw(
            &self.description,
            rect.x + 10.0,
            text_baseline(rect.y + 34.0, 12.0),
            12.0,
            self.palette.text_muted,
        );

        let cue = format!("{} {}", self.state.cue_glyph(), self.state.state_tag());
        renderer.draw_text_raw(
            &cue,
            rect.x + 10.0,
            text_baseline(rect.y + rect.height - 18.0, 12.0),
            12.0,
            self.palette.prompt,
        );
        let meta = if self.cooldown_remaining > 0.0 {
            format!("{:.1}s / {:.1}s", self.cooldown_remaining, self.cooldown_total)
        } else if self.max_charges > 0 {
            format!("{} / {} charges", self.charges, self.max_charges)
        } else {
            "Ready".to_string()
        };
        let (mw, _) = renderer.measure_text(&meta, 12.0);
        renderer.draw_text_raw(
            &meta,
            rect.x + rect.width - mw - 10.0,
            text_baseline(rect.y + rect.height - 18.0, 12.0),
            12.0,
            self.palette.text,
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
                self.palette.danger,
                self.reduce_motion,
            );
        }
    }
}
