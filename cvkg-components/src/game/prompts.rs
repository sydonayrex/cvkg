//! Prompt and interaction callouts: hold prompts, diegetic tags and interaction wheels.
//!
//! All geometry uses `SoftwareRenderer`-safe primitives (`draw_line`,
//! `fill_rounded_rect`, `draw_linear_gradient`, `stroke_ellipse`) and a
//! theme-derived [`GamePalette`]. Every state carries a non-color glyph cue, and
//! hold progress is driven by [`crate::spring_hook::use_spring`] with
//! `cvkg_anim::SpringParams` so reduced motion snaps instead of animating.

use crate::{
    game::{GameInputMode, GamePalette, HudVisualStyle, hud_layout, hud_text_size},
    spring_hook::{motion_reduced, use_spring},
    theme,
};
use cvkg_anim::SpringParams;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Lifecycle of an interactable prompt, each with a distinct non-color cue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptState {
    /// Player is within range and can begin the interaction.
    #[default]
    InRange,
    /// Player is actively holding the interact input.
    Holding,
    /// Interaction finished successfully.
    Completed,
    /// Interaction is blocked (locked, out of resources, etc.).
    Unavailable,
}

impl PromptState {
    /// Non-color glyph cue paired with the state color.
    pub fn cue_glyph(self) -> &'static str {
        match self {
            Self::InRange => ">",
            Self::Holding => "~",
            Self::Completed => "✓",
            Self::Unavailable => "X",
        }
    }

    /// State color role resolved from a [`GamePalette`].
    pub fn color(self, p: &GamePalette) -> [f32; 4] {
        match self {
            Self::InRange => p.prompt,
            Self::Holding => p.focus,
            Self::Completed => p.health,
            Self::Unavailable => p.danger,
        }
    }

    /// Short uppercase state tag shown in the prompt footer.
    pub fn tag(self) -> &'static str {
        match self {
            Self::InRange => "READY",
            Self::Holding => "HOLD",
            Self::Completed => "DONE",
            Self::Unavailable => "LOCKED",
        }
    }
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn baseline(top: f32, size: f32) -> f32 {
    hud_layout::baseline(top, size)
}

/// Vertically center uppercase HUD glyph ink on `anchor_y`.
///
/// `hud_layout::center_y` centers the full em box, whose descender half is
/// empty for uppercase labels and digits, leaving the ink slightly high. The
/// correction is derived from the `hud_layout` grid constants so every centered
/// rail shares one optical center without magic pixel offsets.
fn optical_center_y(anchor_y: f32, size: f32) -> f32 {
    let cap_deficit = size * hud_layout::GAP / (hud_layout::HEADER_H + hud_layout::PAD);
    hud_layout::center_y(
        Rect {
            x: 0.0,
            y: anchor_y - size * 0.5 + cap_deficit,
            width: 1.0,
            height: size,
        },
        size,
    )
}

/// Draw the four chamfered corner brackets of a HUD frame.
fn chamfer_frame(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.22).min(rect.height * 0.45);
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

/// Draw a segmented arc of radial tick marks at radius `r` around `(cx, cy)`.
///
/// Uses `draw_line` because `fill_polygon` is a no-op in `SoftwareRenderer`.
/// Progress runs clockwise from 12 o'clock over `fraction` of the full circle.
/// Filled ticks are drawn last so the active progress always sits above the
/// dim track ticks and is never occluded by neighboring geometry.
fn draw_arc_ticks(
    renderer: &mut dyn Renderer,
    cx: f32,
    cy: f32,
    r: f32,
    fraction: f32,
    color: [f32; 4],
    width: f32,
    steps: usize,
) {
    let total = steps.max(8);
    let filled = (fraction.clamp(0.0, 1.0) * total as f32).round() as usize;
    let seg = std::f32::consts::TAU / total as f32;
    for i in filled..total {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * seg;
        let a2 = a + seg * 0.86;
        renderer.draw_line(
            cx + a.cos() * r,
            cy + a.sin() * r,
            cx + a2.cos() * r,
            cy + a2.sin() * r,
            theme::with_alpha(color, 0.28),
            width * 0.8,
        );
    }
    for i in 0..filled {
        let a = -std::f32::consts::FRAC_PI_2 + i as f32 * seg;
        let a2 = a + seg * 0.94;
        renderer.draw_line(
            cx + a.cos() * r,
            cy + a.sin() * r,
            cx + a2.cos() * r,
            cy + a2.sin() * r,
            color,
            width,
        );
    }
}

/// Apply a style-specific decorative motif to a HUD frame.
fn draw_style_motif(
    renderer: &mut dyn Renderer,
    rect: Rect,
    style: HudVisualStyle,
    p: &GamePalette,
    accent: [f32; 4],
) {
    match style {
        HudVisualStyle::Runic => {
            // Double inner frame plus runic diamond crest on the left edge.
            let inset = Rect {
                x: rect.x + 5.0,
                y: rect.y + 5.0,
                width: (rect.width - 10.0).max(1.0),
                height: (rect.height - 10.0).max(1.0),
            };
            chamfer_frame(renderer, inset, theme::with_alpha(p.xp, 0.55), 5.0, 1.0);
            let cx = rect.x + 14.0;
            let cy = rect.y + rect.height * 0.5;
            renderer.draw_line(cx, cy - 5.0, cx + 5.0, cy, p.xp, 1.5);
            renderer.draw_line(cx + 5.0, cy, cx, cy + 5.0, p.xp, 1.5);
            renderer.draw_line(cx, cy + 5.0, cx - 5.0, cy, p.xp, 1.5);
            renderer.draw_line(cx - 5.0, cy, cx, cy - 5.0, p.xp, 1.5);
        }
        HudVisualStyle::ModularNeon => {
            // Dense diagonal vent stripes along the right band.
            let mut x = rect.x + rect.width - 42.0;
            while x < rect.x + rect.width - 6.0 {
                renderer.draw_line(
                    x,
                    rect.y + 6.0,
                    (x - 12.0).max(rect.x + 4.0),
                    rect.y + rect.height - 6.0,
                    theme::with_alpha(accent, 0.45),
                    1.5,
                );
                x += 9.0;
            }
        }
        HudVisualStyle::Biometric => {
            // Diagnostic ECG trace across the lower quarter.
            let mid = rect.y + rect.height * 0.76;
            let x0 = rect.x + 10.0;
            let span = (rect.width - 20.0).max(1.0);
            let steps = 24;
            let dx = span / steps as f32;
            for i in 0..steps {
                let t = i as f32 / steps as f32;
                let t1 = (i + 1) as f32 / steps as f32;
                let amp = rect.height * 0.12;
                let y0 = mid
                    - if (0.42..0.50).contains(&t) {
                        amp
                    } else if (0.50..0.58).contains(&t) {
                        -amp
                    } else {
                        (t * 32.0).sin() * amp * 0.15
                    };
                let y1 = mid
                    - if (0.42..0.50).contains(&t1) {
                        amp
                    } else if (0.50..0.58).contains(&t1) {
                        -amp
                    } else {
                        (t1 * 32.0).sin() * amp * 0.15
                    };
                renderer.draw_line(
                    x0 + i as f32 * dx,
                    y0,
                    x0 + (i + 1) as f32 * dx,
                    y1,
                    accent,
                    1.2,
                );
            }
        }
        HudVisualStyle::Diegetic => {
            // Twin curved arc bands on the right of the prompt.
            let cx = rect.x + rect.width - 16.0;
            let cy = rect.y + rect.height * 0.5;
            draw_arc_ticks(renderer, cx, cy, 10.0, 0.75, p.xp, 1.5, 12);
            draw_arc_ticks(
                renderer,
                cx,
                cy,
                16.0,
                0.5,
                theme::with_alpha(accent, 0.7),
                1.0,
                12,
            );
        }
        HudVisualStyle::Competitive => {
            // Slanted parallelogram accent stripes at the left edge.
            for i in 0..3 {
                let x = rect.x + 6.0 + i as f32 * 7.0;
                renderer.draw_line(
                    x,
                    rect.y + rect.height - 8.0,
                    x + 8.0,
                    rect.y + 8.0,
                    accent,
                    2.0,
                );
            }
        }
        HudVisualStyle::Holographic => {
            // Horizontal scanline band across the header.
            let mut y = rect.y + 10.0;
            while y < rect.y + rect.height - 8.0 {
                renderer.draw_line(
                    rect.x + 8.0,
                    y,
                    rect.x + rect.width - 8.0,
                    y,
                    theme::with_alpha(accent, 0.16),
                    1.0,
                );
                y += 9.0;
            }
        }
    }
}

/// Interactable prompt supporting timed radial hold progress and an accessibility
/// toggle-instead-of-hold mode.
///
/// Contract: `hold_elapsed / hold_duration` clamped to `[0, 1]` is the host-driven
/// target; `use_spring` smooths the displayed radial ring and snaps under reduced
/// motion. In `toggle_mode`, a single press fires `on_complete` instead of
/// requiring a sustained hold.
#[derive(Clone)]
pub struct HoldPrompt {
    /// Action description drawn in the prompt body.
    pub label: String,
    /// Active lifecycle state.
    pub state: PromptState,
    /// Seconds required to complete a hold.
    pub hold_duration: f32,
    /// Seconds the player has held so far.
    pub hold_elapsed: f32,
    /// Accessibility option: complete with a single toggle press.
    pub toggle: bool,
    /// Input device whose glyph is displayed.
    pub input_mode: GameInputMode,
    /// HUD visual language applied to the frame.
    pub style: HudVisualStyle,
    /// Stable spring key for the radial hold ring.
    pub spring_id: u64,
    /// Force reduced-motion snapping on the hold ring.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Callback fired when the interaction completes.
    pub on_complete: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl HoldPrompt {
    /// Create a prompt for `label` using the primary interact glyph.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            state: PromptState::InRange,
            hold_duration: 1.5,
            hold_elapsed: 0.0,
            toggle: false,
            input_mode: GameInputMode::KeyboardMouse,
            style: HudVisualStyle::Holographic,
            spring_id: 93_001,
            reduce_motion: false,
            palette: GamePalette::default(),
            on_complete: None,
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.input_mode = palette.input_mode;
        self.palette = palette;
        self
    }

    /// Set the lifecycle state.
    pub fn state(mut self, state: PromptState) -> Self {
        self.state = state;
        self
    }

    /// Set total hold duration in seconds.
    pub fn hold_duration(mut self, seconds: f32) -> Self {
        self.hold_duration = seconds.max(0.05);
        self
    }

    /// Set elapsed hold time in seconds.
    pub fn hold_elapsed(mut self, seconds: f32) -> Self {
        self.hold_elapsed = seconds.max(0.0);
        self
    }

    /// Enable single-press toggle accessibility instead of a timed hold.
    pub fn toggle_mode(mut self, enabled: bool) -> Self {
        self.toggle = enabled;
        self
    }

    /// Override the displayed input device glyph set.
    pub fn input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Choose the HUD visual language for the frame.
    pub fn style(mut self, style: HudVisualStyle) -> Self {
        self.style = style;
        self
    }

    /// Set the stable spring solver key.
    pub fn spring_id(mut self, id: u64) -> Self {
        self.spring_id = id;
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Register a completion callback.
    pub fn on_complete(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_complete = Some(Arc::new(cb));
        self
    }

    /// Current lifecycle state.
    pub fn prompt_state(&self) -> PromptState {
        self.state
    }

    /// Whether single-press toggle mode is enabled.
    pub fn is_toggle_mode(&self) -> bool {
        self.toggle
    }

    /// Host-driven hold ratio in `[0, 1]`.
    pub fn hold_ratio(&self) -> f32 {
        match self.state {
            PromptState::InRange | PromptState::Unavailable => 0.0,
            PromptState::Completed => 1.0,
            PromptState::Holding => (self.hold_elapsed / self.hold_duration).clamp(0.0, 1.0),
        }
    }

    /// Activate glyph for the current input mode.
    pub fn key_glyph(&self) -> &'static str {
        self.input_mode.activate_glyph()
    }

    /// Mode glyph distinguishing toggle accessibility from a timed hold.
    pub fn mode_glyph(&self) -> &'static str {
        if self.toggle { "T" } else { "H" }
    }

    /// Spring-smoothed radial progress at the current frame.
    pub fn hold_progress(&self, renderer: &mut dyn Renderer) -> f32 {
        let target = self.hold_ratio();
        if self.reduce_motion || motion_reduced() {
            return target;
        }
        use_spring(
            self.spring_id,
            SpringParams::fluid(),
            target,
            renderer.delta_time(),
            renderer,
        )
        .value
        .clamp(0.0, 1.0)
    }
}

impl View for HoldPrompt {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        renderer.register_a11y(
            "button",
            &format!("{} {} {}", self.key_glyph(), self.label, self.state.tag()),
        );
        let p = &self.palette;
        let accent = self.state.color(p);

        // Layered shell: gradient band, chamfered frame, style-specific motif.
        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: (rect.height * 0.32).max(1.0),
            },
            theme::with_alpha(accent, 0.28),
            theme::with_alpha(p.surface, 0.95),
            0.0,
        );
        chamfer_frame(renderer, rect, accent, 12.0, 2.0);
        draw_style_motif(renderer, rect, self.style, p, accent);

        let size = hud_text_size(); // 14px, exceeds the 10px HUD floor.
        let cx = rect.x + 42.0;
        let cy = rect.y + rect.height * 0.5;
        let ring_r = (rect.height * 0.34).min(26.0).max(14.0);

        // Key badge with chamfered plate and spring-driven radial hold ring.
        let badge = Rect {
            x: cx - ring_r - 5.0,
            y: cy - ring_r - 5.0,
            width: (ring_r + 5.0) * 2.0,
            height: (ring_r + 5.0) * 2.0,
        };
        renderer.fill_rounded_rect(badge, 6.0, p.surface);
        chamfer_frame(renderer, badge, p.border, 5.0, 1.2);
        let progress = self.hold_progress(renderer);
        let ring_fraction = if self.toggle || self.state == PromptState::Completed {
            1.0
        } else {
            progress
        };
        draw_arc_ticks(
            renderer,
            cx,
            cy,
            ring_r + 1.0,
            ring_fraction,
            accent,
            3.5,
            28,
        );
        renderer.stroke_ellipse(
            Rect {
                x: cx - ring_r + 6.0,
                y: cy - ring_r + 6.0,
                width: (ring_r - 6.0) * 2.0,
                height: (ring_r - 6.0) * 2.0,
            },
            theme::with_alpha(p.border, 0.6),
            1.0,
        );
        let glyph = self.key_glyph();
        let glyph_size = hud_text_size() + 4.0;
        let glyph_box = Rect {
            x: cx - ring_r,
            y: cy - glyph_size * 0.5,
            width: ring_r * 2.0,
            height: glyph_size,
        };
        let gx = hud_layout::center_x(renderer, glyph_box, glyph, glyph_size);
        renderer.draw_text_raw(
            glyph,
            gx,
            hud_layout::center_y(glyph_box, glyph_size),
            glyph_size,
            p.text,
        );

        // Primary label, state tag, mode cue and non-color state glyph.
        let text_x = rect.x + 42.0 + ring_r + 16.0;
        let cue = self.state.cue_glyph();
        renderer.draw_text_raw(cue, text_x, baseline(rect.y + 10.0, size), size, accent);
        renderer.draw_text_raw(
            &self.label,
            text_x + 22.0,
            baseline(rect.y + 10.0, size),
            size,
            p.text,
        );

        let meta = format!("{} {}", self.mode_glyph(), self.state.tag());
        renderer.draw_text_raw(
            &meta,
            text_x,
            baseline(rect.y + rect.height - size - 8.0, 10.0),
            10.0,
            accent,
        );
        if self.state == PromptState::Holding {
            let pct = format!("{:.0}%", progress * 100.0);
            let px = hud_layout::right_x(renderer, rect, &pct, hud_layout::MIN_GLYPH, 14.0);
            renderer.draw_text_raw(
                &pct,
                px,
                baseline(rect.y + rect.height - 18.0, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.text,
            );
            let bar = Rect {
                x: text_x + 58.0,
                y: rect.y + rect.height - 15.0,
                width: (rect.width - (text_x + 58.0 - rect.x) - 74.0).max(8.0),
                height: 6.0,
            };
            renderer.fill_rounded_rect(bar, 2.0, p.track);
            renderer.fill_rounded_rect(
                Rect {
                    x: bar.x,
                    y: bar.y,
                    width: bar.width * progress,
                    height: bar.height,
                },
                2.0,
                accent,
            );
        }

        // Interaction wiring: activate glyph or pointer press completes the prompt.
        if let Some(cb) = &self.on_complete {
            let cb = cb.clone();
            let glyph = self.key_glyph().to_string();
            let available = self.state != PromptState::Unavailable;
            let key_cb = cb.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if available && matches!(&event, Event::KeyDown { key, .. } if key == &glyph) {
                        (key_cb)();
                    }
                }),
            );
            let cb2 = cb.clone();
            let bounds = rect.offset(world_origin.x, world_origin.y);
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if !available {
                        return;
                    }
                    if let Event::PointerClick { x, y, .. } = event
                        && x >= bounds.x
                        && x <= bounds.x + bounds.width
                        && y >= bounds.y
                        && y <= bounds.y + bounds.height
                    {
                        (cb2)();
                    }
                }),
            );
        }
    }
}

/// World-space interaction label whose size shrinks with inverse distance.
///
/// Contract: `scale_for_distance(distance, reference_distance)` returns
/// `reference_distance / distance` clamped to `[0.6, 1.8]`, so nearby tags grow
/// and distant tags recede without ever becoming illegible.
#[derive(Clone)]
pub struct DiegeticTag {
    /// In-world label shown beside the marker.
    pub label: String,
    /// Distance from the player in world meters.
    pub distance: f32,
    /// Distance at which the tag renders at scale 1.0.
    pub reference_distance: f32,
    /// Minimum scale clamp.
    pub min_scale: f32,
    /// Maximum scale clamp.
    pub max_scale: f32,
    /// HUD visual language for the tag frame.
    pub style: HudVisualStyle,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl DiegeticTag {
    /// Create a diegetic tag for `label` at `distance` meters.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            distance: 10.0,
            reference_distance: 10.0,
            min_scale: 0.6,
            max_scale: 1.8,
            style: HudVisualStyle::Diegetic,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set distance in world meters.
    pub fn distance(mut self, distance: f32) -> Self {
        self.distance = distance.max(0.05);
        self
    }

    /// Set the reference distance where scale equals 1.0.
    pub fn reference_distance(mut self, distance: f32) -> Self {
        self.reference_distance = distance.max(0.05);
        self
    }

    /// Choose the HUD visual language for the frame.
    pub fn style(mut self, style: HudVisualStyle) -> Self {
        self.style = style;
        self
    }

    /// Inverse-distance scale clamped to `[min_scale, max_scale]`.
    pub fn scale_for_distance(distance: f32, reference_distance: f32) -> f32 {
        let d = distance.max(0.05);
        let r = reference_distance.max(0.05);
        (r / d).clamp(0.6, 1.8)
    }

    /// Current scale for this tag's distance.
    pub fn scale(&self) -> f32 {
        Self::scale_for_distance(self.distance, self.reference_distance)
            .clamp(self.min_scale, self.max_scale)
    }

    /// Tag text.
    pub fn label(&self) -> &str {
        &self.label
    }
}

impl View for DiegeticTag {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("img", &format!("{} {:.0}m", self.label, self.distance));
        let p = &self.palette;
        let scale = self.scale();
        let accent = p.xp;

        // Shrunken tags float inside their allocation; larger anchors stay centered.
        let w = rect.width * (0.62 + 0.38 * scale / 1.8).min(1.0);
        let h = rect.height * (0.68 + 0.32 * scale / 1.8).min(1.0);
        let frame = Rect {
            x: rect.x + (rect.width - w) * 0.5,
            y: rect.y + (rect.height - h) * 0.5,
            width: w,
            height: h,
        };
        renderer.fill_rounded_rect(frame, 6.0, theme::with_alpha(p.surface_elevated, 0.92));
        renderer.draw_linear_gradient(
            Rect {
                x: frame.x + 2.0,
                y: frame.y + 2.0,
                width: (frame.width - 4.0).max(1.0),
                height: (frame.height * 0.30).max(1.0),
            },
            theme::with_alpha(accent, 0.32),
            theme::with_alpha(p.surface, 0.9),
            0.0,
        );
        chamfer_frame(renderer, frame, accent, 8.0, 1.5);

        // One vertical center rail for the anchor diamond, label and distance.
        let ay = frame.y + frame.height * 0.5;
        let r = 5.0 * scale.clamp(0.8, 1.2);
        let ax = frame.x + hud_layout::PAD + r;
        for (x1, y1, x2, y2) in [
            (ax, ay - r, ax + r, ay),
            (ax + r, ay, ax, ay + r),
            (ax, ay + r, ax - r, ay),
            (ax - r, ay, ax, ay - r),
        ] {
            renderer.draw_line(x1, y1, x2, y2, accent, 1.5);
        }

        // Glyph size scales with distance but never drops below the 10px HUD floor.
        // The label shares the diamond's `ay` rail via a box centered on `ay`.
        let size = (11.0 * scale).clamp(10.0, 18.0);
        let label = self.label.trim();
        let label_x = ax + r + hud_layout::GAP;
        renderer.draw_text_raw(label, label_x, optical_center_y(ay, size), size, p.text);

        // Distance readout shares the PAD right rail with the frame and arc ticks,
        // and the `ay` center rail with the diamond and label.
        let dist = format!("{:.0}m", self.distance);
        let dist_box = Rect {
            x: frame.x,
            y: ay - hud_layout::MIN_GLYPH * 0.5,
            width: frame.width,
            height: hud_layout::MIN_GLYPH,
        };
        let dx = hud_layout::right_x(
            renderer,
            dist_box,
            &dist,
            hud_layout::MIN_GLYPH,
            hud_layout::PAD,
        );
        renderer.draw_text_raw(
            &dist,
            dx,
            optical_center_y(ay, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            accent,
        );

        match self.style {
            HudVisualStyle::Diegetic | HudVisualStyle::Runic => {
                // Arc band anchored to the PAD inset rails, clear of the distance rail.
                draw_arc_ticks(
                    renderer,
                    frame.x + frame.width - hud_layout::PAD - hud_layout::GAP,
                    frame.y + hud_layout::PAD + hud_layout::GAP,
                    hud_layout::GAP * 0.5,
                    scale / 1.8,
                    theme::with_alpha(p.prompt, 0.8),
                    1.2,
                    12,
                );
            }
            _ => {
                for i in 0..3 {
                    let x = frame.x + frame.width
                        - hud_layout::PAD
                        - (3 - i) as f32 * hud_layout::GAP * 2.0;
                    renderer.draw_line(
                        x,
                        frame.y + frame.height - hud_layout::PAD,
                        x + hud_layout::GAP,
                        frame.y + frame.height - hud_layout::PAD - hud_layout::GAP,
                        theme::with_alpha(p.border, 0.8),
                        1.2,
                    );
                }
            }
        }
    }
}

/// A single labeled sector in a [`GameRadialWheel`].
#[derive(Debug, Clone)]
pub struct GameRadialItem {
    /// Action name drawn in the sector.
    pub label: String,
    /// Face-button or keyboard glyph; falls back to the input-mode slot glyph.
    pub glyph: Option<String>,
}

impl GameRadialItem {
    /// Create a sector with an automatic input-mode glyph.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            glyph: None,
        }
    }

    /// Override the displayed glyph for this sector.
    pub fn glyph(mut self, glyph: impl Into<String>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }
}

/// Radial interaction wheel extending `RadialMenu`/`Vegvísir` with a hold-ring
/// hub, gamepad face-button glyphs, sector callbacks and Escape/dismiss.
///
/// Contract: sectors are laid out clockwise from 12 o'clock with equal angular
/// width. Pointer position inside the annulus selects a sector; holding inside
/// the center hub advances the radial spring ring until completion.
#[derive(Clone)]
pub struct GameRadialWheel {
    /// Ordered wheel sectors.
    pub items: Vec<GameRadialItem>,
    /// Wheel center in screen coordinates.
    pub center: [f32; 2],
    /// Inner (hub) radius in pixels.
    pub inner_radius: f32,
    /// Outer wheel radius in pixels.
    pub outer_radius: f32,
    /// Currently highlighted sector.
    pub selected: Option<usize>,
    /// Host-driven hold progress in `[0, 1]` for the center ring.
    pub hold_progress: f32,
    /// Stable spring key for the hold ring.
    pub spring_id: u64,
    /// Force reduced-motion snapping on the hold ring.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Callback fired with the selected sector index.
    pub on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Callback fired on Escape / back glyph dismissal.
    pub on_dismiss: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl GameRadialWheel {
    /// Create a wheel from sector labels.
    pub fn new(labels: Vec<impl Into<String>>) -> Self {
        Self {
            items: labels.into_iter().map(|l| GameRadialItem::new(l)).collect(),
            center: [160.0, 160.0],
            inner_radius: 38.0,
            outer_radius: 112.0,
            selected: None,
            hold_progress: 0.0,
            spring_id: 93_101,
            reduce_motion: false,
            palette: GamePalette::default(),
            on_select: None,
            on_dismiss: None,
        }
    }

    /// Attach a palette (also sets the glyph set).
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Place the wheel center at `(x, y)` in screen coordinates.
    pub fn at(mut self, x: f32, y: f32) -> Self {
        self.center = [x, y];
        self
    }

    /// Set hub and outer radii.
    pub fn with_radius(mut self, inner: f32, outer: f32) -> Self {
        self.inner_radius = inner.max(12.0);
        self.outer_radius = outer.max(inner + 20.0);
        self
    }

    /// Highlight a sector by index.
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    /// Set host-driven hold progress in `[0, 1]`.
    pub fn hold_progress(mut self, progress: f32) -> Self {
        self.hold_progress = progress.clamp(0.0, 1.0);
        self
    }

    /// Set the stable spring solver key.
    pub fn spring_id(mut self, id: u64) -> Self {
        self.spring_id = id;
        self
    }

    /// Force reduced-motion snapping on the hold ring.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Register a sector selection callback.
    pub fn on_select(mut self, cb: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(cb));
        self
    }

    /// Register a dismissal callback (Escape / back glyph).
    pub fn on_dismiss(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_dismiss = Some(Arc::new(cb));
        self
    }

    /// Number of sectors.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// True when the wheel has no sectors.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Angular range `(start, end)` for `index`, measured from east (atan2 convention).
    pub fn sector_angles(&self, index: usize) -> (f32, f32) {
        let sector = std::f32::consts::TAU / self.len().max(1) as f32;
        let start = -std::f32::consts::FRAC_PI_2 + index as f32 * sector;
        (start, start + sector)
    }

    /// Hit-test a point against the sector annulus; returns `None` inside the hub.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        if self.items.is_empty() {
            return None;
        }
        let dx = x - self.center[0];
        let dy = y - self.center[1];
        let d2 = dx * dx + dy * dy;
        if d2 < self.inner_radius * self.inner_radius || d2 > self.outer_radius * self.outer_radius
        {
            return None;
        }
        let mut angle = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
        while angle < 0.0 {
            angle += std::f32::consts::TAU;
        }
        let sector = std::f32::consts::TAU / self.items.len() as f32;
        Some(((angle / sector) as usize).min(self.items.len() - 1))
    }

    /// Input-appropriate glyph for `index` (gamepad A/B/X/Y or interact key).
    pub fn sector_glyph(&self, index: usize) -> &'static str {
        if let Some(custom) = self.items.get(index).and_then(|item| item.glyph.as_deref()) {
            // Static glyphs from GameInputMode are returned directly; callers
            // needing arbitrary custom text read `items[index].glyph` themselves.
            match custom {
                "A" => return "A",
                "B" => return "B",
                "X" => return "X",
                "Y" => return "Y",
                "E" => return "E",
                _ => {}
            }
        }
        match self.palette.input_mode {
            GameInputMode::KeyboardMouse if index == 0 => self.palette.input_mode.activate_glyph(),
            _ => self.palette.input_mode.slot_glyph(index),
        }
    }

    /// Host-driven hold progress in `[0, 1]`.
    pub fn hold_ratio(&self) -> f32 {
        self.hold_progress
    }

    /// Spring-smoothed radial hold ratio for the current frame.
    pub fn spring_hold_ratio(&self, renderer: &mut dyn Renderer) -> f32 {
        if self.reduce_motion || motion_reduced() {
            return self.hold_progress;
        }
        use_spring(
            self.spring_id,
            SpringParams::fluid(),
            self.hold_progress,
            renderer.delta_time(),
            renderer,
        )
        .value
        .clamp(0.0, 1.0)
    }
}

impl View for GameRadialWheel {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
        let _world_origin = renderer.current_translation();
        if self.items.is_empty() {
            return;
        }
        renderer.register_a11y("menu", "Radial interaction wheel");
        let p = &self.palette;
        let (cx, cy) = (self.center[0], self.center[1]);
        let (ir, or) = (self.inner_radius, self.outer_radius);
        let n = self.items.len();

        // Layered wheel backdrop: outer halo, wedge annulus, divider spokes.
        renderer.stroke_ellipse(
            Rect {
                x: cx - or - 6.0,
                y: cy - or - 6.0,
                width: (or + 6.0) * 2.0,
                height: (or + 6.0) * 2.0,
            },
            theme::with_alpha(p.border, 0.7),
            1.5,
        );
        renderer.fill_ellipse(
            Rect {
                x: cx - or,
                y: cy - or,
                width: or * 2.0,
                height: or * 2.0,
            },
            theme::with_alpha(p.surface_elevated, 0.94),
        );
        for i in 0..n {
            let (start, end) = self.sector_angles(i);
            let mid = (start + end) * 0.5;
            let active = self.selected == Some(i);
            let wedge = if active {
                theme::with_alpha(p.prompt, 0.48)
            } else {
                theme::with_alpha(p.prompt, 0.12)
            };
            // Radial strokes produce a filled wedge on SoftwareRenderer.
            let steps = (((end - start) * (ir + or) * 0.5) / 3.0).ceil().max(6.0) as usize;
            for s in 0..=steps {
                let a = start + (end - start) * (s as f32 / steps as f32);
                renderer.draw_line(
                    cx + a.cos() * (ir + 4.0),
                    cy + a.sin() * (ir + 4.0),
                    cx + a.cos() * (or - 4.0),
                    cy + a.sin() * (or - 4.0),
                    wedge,
                    3.0,
                );
            }
            let border = if active {
                p.focus
            } else {
                theme::with_alpha(p.border, 1.0)
            };
            renderer.draw_line(
                cx + start.cos() * ir,
                cy + start.sin() * ir,
                cx + start.cos() * or,
                cy + start.sin() * or,
                border,
                if active { 2.5 } else { 1.8 },
            );
            renderer.draw_line(
                cx + end.cos() * ir,
                cy + end.sin() * ir,
                cx + end.cos() * or,
                cy + end.sin() * or,
                border,
                1.2,
            );
            // Outer rim accent arc confined to this sector.
            let rim_steps = 12;
            for s in 0..rim_steps {
                let a0 = start + (end - start) * (s as f32 / rim_steps as f32);
                let a1 = start + (end - start) * ((s + 1) as f32 / rim_steps as f32);
                renderer.draw_line(
                    cx + a0.cos() * (or - 2.0),
                    cy + a0.sin() * (or - 2.0),
                    cx + a1.cos() * (or - 2.0),
                    cy + a1.sin() * (or - 2.0),
                    if active { p.focus } else { p.border },
                    if active { 3.0 } else { 1.2 },
                );
            }

            // One radial rail per sector: glyph plate and label share `mid`.
            // Radii are explicit fractions of the annulus span, and both boxes
            // are centered exactly on their ray point via `hud_layout` helpers.
            let span = or - ir;
            let glyph_r = ir + span * 0.32;
            let label_r = ir + span * 0.72;
            let gx = cx + mid.cos() * glyph_r;
            let gy = cy + mid.sin() * glyph_r;
            let plate_size = hud_layout::HEADER_H;
            let plate = Rect {
                x: gx - plate_size * 0.5,
                y: gy - plate_size * 0.5,
                width: plate_size,
                height: plate_size,
            };
            renderer.fill_rounded_rect(plate, 4.0, if active { p.prompt } else { p.track });
            chamfer_frame(
                renderer,
                plate,
                if active { p.focus } else { p.border },
                hud_layout::GAP * 0.5,
                1.2,
            );
            let glyph = self.sector_glyph(i);
            let glyph_size = hud_layout::HEADER_H * 0.5;
            let glyph_x = hud_layout::center_x(renderer, plate, glyph, glyph_size);
            renderer.draw_text_raw(
                glyph,
                glyph_x,
                optical_center_y(gy, glyph_size),
                glyph_size,
                if active { p.surface } else { p.text },
            );

            let lx = cx + mid.cos() * label_r;
            let ly = cy + mid.sin() * label_r;
            let label = &self.items[i].label;
            // Measured box clamped to the sector chord at `label_r`, not a fixed width.
            let sector_arc = std::f32::consts::TAU / n as f32;
            let chord = 2.0 * label_r * (sector_arc * 0.5).sin();
            let label_size = hud_layout::HEADER_H * 0.5;
            let label_w = (chord - hud_layout::PAD * 2.0).max(label_size);
            let label_box = Rect {
                x: lx - label_w * 0.5,
                y: ly - label_size * 0.5,
                width: label_w,
                height: label_size,
            };
            let label_x = hud_layout::center_x(renderer, label_box, label, label_size);
            renderer.draw_text_raw(
                label,
                label_x,
                optical_center_y(ly, label_size),
                label_size,
                p.text,
            );
        }

        // Center hold hub: gradient band, spring ring, progress readout.
        let hub = Rect {
            x: cx - ir,
            y: cy - ir,
            width: ir * 2.0,
            height: ir * 2.0,
        };
        renderer.fill_rounded_rect(hub, 10.0, p.surface);
        renderer.draw_linear_gradient(
            Rect {
                x: hub.x + 3.0,
                y: hub.y + 3.0,
                width: (hub.width - 6.0).max(1.0),
                height: (hub.height * 0.34).max(1.0),
            },
            theme::with_alpha(p.prompt, 0.32),
            theme::with_alpha(p.surface, 0.9),
            0.0,
        );
        chamfer_frame(renderer, hub, p.prompt, 10.0, 2.0);
        let ratio = self.spring_hold_ratio(renderer);
        draw_arc_ticks(renderer, cx, cy, ir - 4.0, ratio, p.focus, 3.0, 28);
        let pct = format!("{:.0}%", ratio * 100.0);
        let pct_size = hud_layout::HEADER_H * 0.5;
        let pct_box = Rect {
            x: hub.x,
            y: cy - pct_size * 0.5,
            width: hub.width,
            height: pct_size,
        };
        let pct_x = hud_layout::center_x(renderer, pct_box, &pct, pct_size);
        renderer.draw_text_raw(
            &pct,
            pct_x,
            optical_center_y(cy, pct_size),
            pct_size,
            p.text,
        );
        // Dismiss hint sits in a dedicated footer band, centered on `cx`.
        let back = format!("{} BACK", p.input_mode.back_glyph());
        let footer = Rect {
            x: cx - or,
            y: cy + or + hud_layout::GAP + hud_layout::PAD,
            width: or * 2.0,
            height: hud_layout::HEADER_H,
        };
        renderer.draw_line(
            footer.x,
            footer.y - hud_layout::GAP,
            footer.x + footer.width,
            footer.y - hud_layout::GAP,
            theme::with_alpha(p.border, 0.6),
            1.0,
        );
        let back_x = hud_layout::center_x(renderer, footer, &back, hud_layout::MIN_GLYPH);
        renderer.draw_text_raw(
            &back,
            back_x,
            optical_center_y(footer.y + footer.height * 0.5, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );

        // Sector selection + Escape/back dismissal handlers.
        if let Some(cb) = &self.on_select {
            let cb = cb.clone();
            let snapshot = self.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && let Some(idx) = snapshot.hit_test(x, y)
                    {
                        (cb)(idx);
                    }
                }),
            );
        }
        if let Some(cb) = &self.on_dismiss {
            let cb = cb.clone();
            let back = p.input_mode.back_glyph().to_string();
            renderer.register_handler(
                "keydown",
                Arc::new(move |event: Event| {
                    if matches!(&event, Event::KeyDown { key, .. } if key == "Escape" || key == &back)
                    {
                        (cb)();
                    }
                }),
            );
        }
    }
}
