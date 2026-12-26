//! Wave G1–G4 game UI component behavioral and headless visual validation.
#![allow(dead_code, unused_imports)]

#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::{ColorblindMode, GameInputMode, GamePalette, theme};
use ide_visual::{
    assert_legible, assert_region_not_background, ide_background_rgba, render_frame,
    save_review_png,
};

/// G1.1: the game palette resolves every role from `crate::theme::*` and each
/// colorblind mode pairs critical roles with distinct non-color cues.
#[test]
fn game_palette_derives_theme_roles_and_colorblind_cues() {
    let p = GamePalette::default();
    assert_eq!(p.surface, theme::surface());
    assert_eq!(p.surface_elevated, theme::surface_elevated());
    assert_eq!(p.track, theme::progress_track());
    assert_eq!(p.text, theme::text());
    assert_eq!(p.text_muted, theme::text_muted());
    assert_eq!(p.border, theme::border_strong());
    assert_eq!(p.health, theme::success());
    assert_eq!(p.shield, theme::info());
    assert_eq!(p.stamina, theme::warning());
    assert_eq!(p.mana, theme::accent());
    assert_eq!(p.xp, theme::viking_gold());
    assert_eq!(p.danger, theme::error_color());
    assert_eq!(p.warning, theme::warning());
    assert_eq!(p.critical, theme::critical_red());
    assert_eq!(p.rarity[0], theme::text_muted());
    assert_eq!(p.rarity[1], theme::success());
    assert_eq!(p.rarity[2], theme::info());
    assert_eq!(p.rarity[3], theme::accent());
    assert_eq!(p.rarity[4], theme::magenta_liquid());
    assert_eq!(p.rarity[5], theme::viking_gold());
    assert_eq!(p.team[0], theme::success());
    assert_eq!(p.team[1], theme::error_color());
    assert_eq!(p.team[2], theme::viking_gold());
    assert_eq!(p.marker[0], theme::success());
    assert_eq!(p.marker[1], theme::error_color());
    assert_eq!(p.marker[2], theme::accent());
    assert_eq!(p.prompt, theme::accent());
    assert_eq!(p.focus, theme::focus_ring());

    // Non-color glyph/pattern cues must be distinct across critical roles.
    assert_eq!(p.health_glyph(), "+");
    assert_eq!(p.shield_glyph(), "◆");
    assert_eq!(p.stamina_glyph(), "S");
    assert_eq!(p.mana_glyph(), "M");
    assert_eq!(p.xp_glyph(), "XP");
    assert_eq!(p.low_glyph(), "!");
    assert_eq!(p.critical_glyph(), "!!");
    assert_eq!(p.team_glyph(0), "A");
    assert_eq!(p.team_glyph(1), "E");
    assert_eq!(p.team_glyph(2), "@");
    assert_eq!(p.marker_glyph(0), "circle");
    assert_eq!(p.marker_glyph(1), "triangle");
    assert_eq!(p.marker_glyph(2), "diamond");
    assert_eq!(p.rarity_dots(0), 0);
    assert_eq!(p.rarity_dots(5), 5);

    let modes = [
        ColorblindMode::Default,
        ColorblindMode::Deuteranopia,
        ColorblindMode::Protanopia,
        ColorblindMode::Tritanopia,
    ];
    for mode in modes {
        let cues = mode.critical_cues();
        assert_eq!(cues.low, "!", "{mode:?} must pair low state with a glyph");
        assert_eq!(cues.critical, "!!", "{mode:?} must pair critical state with a glyph");
        assert_ne!(cues.low, cues.critical);
        assert_ne!(cues.pattern_a, cues.pattern_b, "{mode:?} must distinguish roles by pattern");
        assert!(!cues.health_glyph.is_empty());
        assert!(!cues.shield_glyph.is_empty());
        assert_ne!(cues.health_glyph, cues.shield_glyph);
    }
    assert_eq!(GameInputMode::KeyboardMouse.activate_glyph(), "E");
    assert_eq!(GameInputMode::Gamepad.activate_glyph(), "A");
    assert!(cvkg_components::game::hud_text_size() >= 10.0);
    assert_eq!(ide_background_rgba(), [12, 17, 25, 255]);
}

// ── Wave G1.2: Meters & Gauges ────────────────────────────────────────────────

use cvkg_components::game::meters::{
    DamageTrailMeter, MeterState, ManaBar, SegmentedMeter, ShieldBar, StaminaBar, XpBar,
};
use cvkg_core::{Rect, View, testing::MockRenderer};

fn meter_palette() -> GamePalette {
    GamePalette::default()
}

#[test]
fn wave_g1_meters_states_glyphs_and_aria() {
    let p = meter_palette();
    let stamina = StaminaBar::new(60.0, 100.0)
        .palette(p.clone())
        .state(MeterState::Regenerating);
    assert_eq!(stamina.aria_value_now(), 60.0);
    assert_eq!(stamina.role_glyph(), "S");
    assert_eq!(stamina.meter_state(), MeterState::Regenerating);

    let shield = ShieldBar::new(8.0, 100.0)
        .palette(p.clone())
        .state(MeterState::Draining);
    assert_eq!(shield.aria_value_now(), 8.0);
    assert_eq!(shield.role_glyph(), "◆");
    assert_eq!(shield.warning_glyph(), "!!");

    let mana = ManaBar::new(120.0, 120.0)
        .palette(p.clone())
        .state(MeterState::Overcharged);
    assert_eq!(mana.aria_value_now(), 120.0);
    assert_eq!(mana.role_glyph(), "M");
    assert_eq!(mana.meter_state(), MeterState::Overcharged);

    let xp = XpBar::new(45.0, 100.0).palette(p.clone());
    assert_eq!(xp.aria_value_now(), 45.0);
    assert_eq!(xp.role_glyph(), "XP");

    let low = StaminaBar::new(20.0, 100.0).palette(p.clone());
    assert_eq!(low.warning_glyph(), "!");
    let normal = StaminaBar::new(50.0, 100.0).palette(p.clone());
    assert_eq!(normal.warning_glyph(), "");

    let mut r = MockRenderer::new();
    stamina.render(&mut r, Rect::new(0.0, 0.0, 240.0, 40.0));
    r.assert_text_rendered("60/100");
    r.assert_text_rendered("S");
    r.assert_text_rendered("REGEN");

    let mut r2 = MockRenderer::new();
    shield.render(&mut r2, Rect::new(0.0, 0.0, 240.0, 40.0));
    r2.assert_text_rendered("8/100");
    r2.assert_text_rendered("!!");

    let mut r3 = MockRenderer::new();
    let seg = SegmentedMeter::new(10, 6).palette(p.clone()).label("Armor");
    assert_eq!(seg.aria_value_now(), 6.0);
    seg.render(&mut r3, Rect::new(0.0, 0.0, 240.0, 40.0));
    r3.assert_text_rendered("Armor");
    assert!(
        r3.calls.len() >= 10,
        "segmented meter must draw each segment, got {} calls",
        r3.calls.len()
    );
}

#[test]
fn wave_g1_damage_trail_spring_lags_and_snaps_under_reduced_motion() {
    let p = meter_palette();
    let trail = DamageTrailMeter::new(30.0, 100.0, 90.0)
        .palette(p.clone())
        .spring_id(91_201)
        .label("Integrity");
    assert_eq!(trail.aria_value_now(), 30.0);
    if cvkg_components::spring_hook::motion_reduced() {
        assert!((trail.trail_ratio() - trail.current_ratio()).abs() < 0.001);
    } else {
        assert!(trail.trail_ratio() > trail.current_ratio());
    }

    let mut r = MockRenderer::new();
    trail.render(&mut r, Rect::new(0.0, 0.0, 260.0, 44.0));
    r.assert_text_rendered("30/100");

    // Reduced motion suppresses the lagging spring and snaps the trail to current.
    let snapped = trail.reduce_motion(true);
    assert!((snapped.trail_ratio() - snapped.current_ratio()).abs() < 0.001);
    let mut r2 = MockRenderer::new();
    snapped.render(&mut r2, Rect::new(0.0, 0.0, 260.0, 44.0));
    r2.assert_text_rendered("30/100");
}

#[test]
fn wave_g1_meters_render_legibly() {
    let p = meter_palette();
    let scene = MeterScene(p.clone());
    let png = render_frame(&scene, 520, 300);
    save_review_png("game_meters", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(12.0, 12.0, 240.0, 44.0),
        ide_background_rgba(),
        200,
    );
    assert_region_not_background(
        &png,
        Rect::new(268.0, 12.0, 240.0, 44.0),
        ide_background_rgba(),
        200,
    );
    save_review_png("game_meters", &png);
}

/// Display-only [`View`] composing every G1.2 meter for the headless visual gate.
struct MeterScene(GamePalette);

impl View for MeterScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        StaminaBar::new(62.0, 100.0)
            .palette(p.clone())
            .state(MeterState::Regenerating)
            .render(renderer, Rect::new(12.0, 12.0, 240.0, 44.0));
        ShieldBar::new(18.0, 100.0)
            .palette(p.clone())
            .state(MeterState::Draining)
            .render(renderer, Rect::new(268.0, 12.0, 240.0, 44.0));
        ManaBar::new(88.0, 100.0)
            .palette(p.clone())
            .state(MeterState::Overcharged)
            .render(renderer, Rect::new(12.0, 68.0, 240.0, 44.0));
        XpBar::new(45.0, 100.0)
            .palette(p.clone())
            .render(renderer, Rect::new(268.0, 68.0, 240.0, 44.0));
        SegmentedMeter::new(10, 7)
            .palette(p.clone())
            .label("Armor")
            .render(renderer, Rect::new(12.0, 124.0, 240.0, 44.0));
        DamageTrailMeter::new(44.0, 100.0, 86.0)
            .palette(p.clone())
            .spring_id(91_299)
            .label("Integrity")
            .reduce_motion(true)
            .render(renderer, Rect::new(268.0, 124.0, 240.0, 44.0));
        StaminaBar::new(8.0, 100.0)
            .palette(p.clone())
            .render(renderer, Rect::new(12.0, 180.0, 240.0, 44.0));
        ShieldBar::new(96.0, 100.0)
            .palette(p.clone())
            .state(MeterState::Overcharged)
            .render(renderer, Rect::new(268.0, 180.0, 240.0, 44.0));
        let _ = rect;
    }
}

// ── Wave G1.3: Action & Ability Slots ─────────────────────────────────────────

use cvkg_components::game::ability_slots::{
    AbilitySlot, AbilityState, ChargeCounter, CooldownScrim, Hotbar, SkillCard,
};
use cvkg_core::{Event, KeyModifiers};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

fn key_down(key: &str) -> Event {
    Event::KeyDown {
        key: key.to_string(),
        modifiers: KeyModifiers::default(),
    }
}

fn pointer_click(x: f32, y: f32) -> Event {
    Event::PointerClick {
        x,
        y,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

#[test]
fn wave_g1_abilities_pointer_key_callbacks_and_input_mode_swap() {
    let p = meter_palette();
    let hits = Arc::new(AtomicUsize::new(0));
    let hits_cb = hits.clone();
    let slot = AbilitySlot::new(0, "Cleave", "/")
        .palette(p.clone())
        .on_activate(move |index| {
            assert_eq!(index, 0);
            hits_cb.fetch_add(1, Ordering::SeqCst);
        });
    assert_eq!(slot.key_glyph(), "1");
    assert_eq!(slot.ability_state(), AbilityState::Ready);

    let mut r = MockRenderer::new();
    slot.render(&mut r, Rect::new(0.0, 0.0, 72.0, 72.0));
    assert!(r.handler_count("pointerclick") >= 1);
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(key_down("1"));
    r.dispatch(pointer_click(36.0, 36.0));
    assert_eq!(hits.load(Ordering::SeqCst), 2, "both key and pointer must activate");

    let gamepad = slot.clone().input_mode(GameInputMode::Gamepad);
    assert_eq!(gamepad.key_glyph(), "A");
    let mut r2 = MockRenderer::new();
    gamepad.render(&mut r2, Rect::new(0.0, 0.0, 72.0, 72.0));
    r2.assert_text_rendered("A");
    r2.dispatch(key_down("A"));
    assert_eq!(hits.load(Ordering::SeqCst), 3);
}

#[test]
fn wave_g1_abilities_states_cooldown_sweep_and_charges() {
    let p = meter_palette();
    let cooldown = AbilitySlot::new(1, "Whirlwind", "@")
        .palette(p.clone())
        .state(AbilityState::OnCooldown)
        .cooldown(3.0, 6.0)
        .radial(true);
    assert_eq!(cooldown.cooldown_ratio(), 0.5);
    let mut r = MockRenderer::new();
    cooldown.render(&mut r, Rect::new(0.0, 0.0, 72.0, 72.0));
    r.assert_text_rendered("3.0s");

    let channeled = AbilitySlot::new(2, "Focus", "*")
        .palette(p.clone())
        .state(AbilityState::Channeled);
    let insufficient = AbilitySlot::new(3, "Nova", "+")
        .palette(p.clone())
        .state(AbilityState::InsufficientResource);
    let locked = AbilitySlot::new(4, "Ultimate", "#")
        .palette(p.clone())
        .state(AbilityState::Locked);
    let triggered = AbilitySlot::new(5, "Rampage", "!")
        .palette(p.clone())
        .state(AbilityState::Triggered);
    let state_glyphs: std::collections::HashSet<_> = [
        channeled.state_glyph(),
        insufficient.state_glyph(),
        locked.state_glyph(),
        triggered.state_glyph(),
        cooldown.state_glyph(),
    ]
    .into_iter()
    .collect();
    assert_eq!(state_glyphs.len(), 5, "each state needs a distinct glyph cue");

    let counter = ChargeCounter::new(2, 3).palette(p.clone());
    assert_eq!(counter.aria_value_now(), 2.0);
    let mut r2 = MockRenderer::new();
    counter.render(&mut r2, Rect::new(0.0, 0.0, 90.0, 30.0));
    r2.assert_text_rendered("2/3");

    let scrim = CooldownScrim::new(4.0, 8.0)
        .palette(p.clone())
        .radial(true)
        .reduce_motion(true);
    assert_eq!(scrim.ratio(), 0.5);
    let mut r3 = MockRenderer::new();
    scrim.render(&mut r3, Rect::new(0.0, 0.0, 72.0, 72.0));
    r3.assert_text_rendered("4.0s");

    let card = SkillCard::new("Frost Nova", "Chills nearby foes")
        .palette(p.clone())
        .cooldown(4.0, 8.0)
        .charges(1, 2)
        .state(AbilityState::OnCooldown);
    let mut r4 = MockRenderer::new();
    card.render(&mut r4, Rect::new(0.0, 0.0, 220.0, 90.0));
    r4.assert_text_rendered("Frost Nova");
    r4.assert_text_rendered("Chills nearby foes");
    r4.assert_text_rendered("4.0s");

    let hits = Arc::new(AtomicUsize::new(0));
    let cb = hits.clone();
    let hotbar = Hotbar::new(vec![
        AbilitySlot::new(0, "Strike", "/").palette(p.clone()),
        AbilitySlot::new(1, "Parry", "D").palette(p.clone()),
    ])
    .palette(p.clone())
    .on_activate(move |index| {
        assert_eq!(index, 1);
        cb.fetch_add(1, Ordering::SeqCst);
    });
    let mut r5 = MockRenderer::new();
    hotbar.render(&mut r5, Rect::new(0.0, 0.0, 200.0, 72.0));
    r5.dispatch(key_down("2"));
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[test]
fn wave_g1_abilities_render_legibly() {
    let p = meter_palette();
    let scene = AbilityScene(p.clone());
    let png = render_frame(&scene, 560, 290);
    save_review_png("game_hotbar", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(16.0, 16.0, 360.0, 80.0),
        ide_background_rgba(),
        400,
    );
}

/// Display-only [`View`] composing the G1.3 ability widgets for visual review.
struct AbilityScene(GamePalette);

impl View for AbilityScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        let slots = vec![
            AbilitySlot::new(0, "Cleave", "C").palette(p.clone()),
            AbilitySlot::new(1, "Whirlwind", "W")
                .palette(p.clone())
                .state(AbilityState::OnCooldown)
                .cooldown(3.0, 6.0)
                .radial(true),
            AbilitySlot::new(2, "Focus", "F")
                .palette(p.clone())
                .state(AbilityState::Channeled),
            AbilitySlot::new(3, "Nova", "N")
                .palette(p.clone())
                .state(AbilityState::InsufficientResource),
            AbilitySlot::new(4, "Ultimate", "U")
                .palette(p.clone())
                .state(AbilityState::Locked)
                .charges(1, 3),
        ];
        Hotbar::new(slots)
            .palette(p.clone())
            .reduce_motion(true)
            .render(renderer, Rect::new(16.0, 16.0, 360.0, 76.0));

        Hotbar::new(vec![
            AbilitySlot::new(0, "Dash", ">")
                .palette(p.clone())
                .input_mode(GameInputMode::Gamepad),
            AbilitySlot::new(1, "Guard", "D")
                .palette(p.clone())
                .input_mode(GameInputMode::Gamepad)
                .state(AbilityState::Triggered),
            AbilitySlot::new(2, "Rune", "R")
                .palette(p.clone())
                .input_mode(GameInputMode::Gamepad)
                .charges(2, 3),
        ])
        .palette(p.clone())
        .input_mode(GameInputMode::Gamepad)
        .reduce_motion(true)
        .render(renderer, Rect::new(392.0, 16.0, 152.0, 76.0));

        ChargeCounter::new(2, 3)
            .palette(p.clone())
            .render(renderer, Rect::new(16.0, 108.0, 120.0, 36.0));
        CooldownScrim::new(4.0, 8.0)
            .palette(p.clone())
            .radial(true)
            .reduce_motion(true)
            .render(renderer, Rect::new(148.0, 104.0, 72.0, 72.0));
        CooldownScrim::new(2.0, 8.0)
            .palette(p.clone())
            .radial(false)
            .reduce_motion(true)
            .render(renderer, Rect::new(232.0, 104.0, 72.0, 72.0));
        SkillCard::new("Frost Nova", "Chills nearby foes for 4s")
            .palette(p.clone())
            .cooldown(4.0, 8.0)
            .charges(1, 2)
            .state(AbilityState::OnCooldown)
            .render(renderer, Rect::new(320.0, 104.0, 224.0, 80.0));
        let _ = rect;
    }
}
