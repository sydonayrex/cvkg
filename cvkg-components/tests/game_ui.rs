//! Wave G1–G4 game UI component behavioral and headless visual validation.
#![allow(dead_code, unused_imports)]

#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::{ColorblindMode, GameInputMode, GamePalette, theme};
use ide_visual::{
    assert_legible, assert_region_contrast, assert_region_not_background, ide_background_rgba,
    render_frame, save_review_png,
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
        assert_eq!(
            cues.critical, "!!",
            "{mode:?} must pair critical state with a glyph"
        );
        assert_ne!(cues.low, cues.critical);
        assert_ne!(
            cues.pattern_a, cues.pattern_b,
            "{mode:?} must distinguish roles by pattern"
        );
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
    DamageTrailMeter, ManaBar, MeterState, SegmentedMeter, ShieldBar, StaminaBar, XpBar,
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
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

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
    assert_eq!(
        hits.load(Ordering::SeqCst),
        2,
        "both key and pointer must activate"
    );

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
    assert_eq!(
        state_glyphs.len(),
        5,
        "each state needs a distinct glyph cue"
    );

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

// ── Wave G2.1: Inventory & Item Tiles ────────────────────────────────────────

use cvkg_components::game::inventory::{CompareTooltip, InventoryGrid, ItemState, ItemTile};

fn pointer_drag(x: f32, y: f32) -> Event {
    Event::DragStart {
        x,
        y,
        button: 0,
        pointer_precision: 1.0,
    }
}

fn pointer_drop(x: f32, y: f32) -> Event {
    Event::DragEnd {
        x,
        y,
        pointer_precision: 1.0,
    }
}

#[test]
fn wave_g2_inventory_rarity_dots_stack_bars_and_states() {
    let p = meter_palette();
    let tile = ItemTile::new(2, "Runic Blade", "!")
        .palette(p.clone())
        .rarity(4)
        .stack(7, 20)
        .weight(6.5, 10.0)
        .durability(4.0, 20.0)
        .state(ItemState::Broken);
    assert_eq!(tile.rarity_dots(), p.rarity_dots(4));
    assert_eq!(tile.rarity_border_color(), p.rarity[4]);
    assert_eq!(tile.stack_text(), "7/20");
    assert!((tile.weight_ratio() - 0.65).abs() < 0.001);
    assert!((tile.durability_ratio() - 0.2).abs() < 0.001);
    assert_eq!(tile.state_cue(), "X"); // broken pairs color with glyph

    let mut r = MockRenderer::new();
    tile.render(&mut r, Rect::new(0.0, 0.0, 72.0, 72.0));
    r.assert_text_rendered("Runic Blade");
    r.assert_text_rendered("7/20");
    r.assert_text_rendered("X");

    // All required interaction/lifecycle states have distinct non-color cues.
    let states = [
        ItemState::Empty,
        ItemState::Occupied,
        ItemState::Hovered,
        ItemState::Selected,
        ItemState::Dragging,
        ItemState::Equipped,
        ItemState::New,
        ItemState::Broken,
    ];
    let cues: std::collections::HashSet<_> = states.iter().map(|s| s.cue_glyph()).collect();
    assert_eq!(
        cues.len(),
        states.len(),
        "every item state needs a unique glyph"
    );
    assert_eq!(
        ItemTile::new(0, "Empty", "")
            .state(ItemState::Empty)
            .rarity_dots(),
        0
    );
}

#[test]
fn wave_g2_inventory_drag_start_drop_callbacks_and_compare_tooltip() {
    let p = meter_palette();
    let starts = Arc::new(AtomicUsize::new(0));
    let drops = Arc::new(AtomicUsize::new(0));
    let s_cb = starts.clone();
    let d_cb = drops.clone();
    let tiles = vec![
        ItemTile::new(0, "Iron Axe", "/")
            .palette(p.clone())
            .rarity(1)
            .stack(1, 1)
            .weight(3.0, 10.0)
            .durability(18.0, 20.0),
        ItemTile::new(1, "Runic Axe", "*")
            .palette(p.clone())
            .rarity(4)
            .stack(1, 1)
            .weight(4.0, 10.0)
            .durability(20.0, 20.0)
            .state(ItemState::Equipped),
        ItemTile::new(2, "Health Potion", "+")
            .palette(p.clone())
            .rarity(2)
            .stack(5, 10)
            .state(ItemState::New),
    ];
    let grid = InventoryGrid::new(tiles, 3, 1)
        .palette(p.clone())
        .on_drag_start(move |slot| {
            assert_eq!(slot, 0);
            s_cb.fetch_add(1, Ordering::SeqCst);
        })
        .on_drop(move |from, to| {
            assert_eq!((from, to), (0, 1));
            d_cb.fetch_add(1, Ordering::SeqCst);
        });
    assert_eq!(grid.slot_count(), 3);

    let mut r = MockRenderer::new();
    grid.render(&mut r, Rect::new(0.0, 0.0, 240.0, 80.0));
    assert!(r.handler_count("dragstart") >= 1);
    assert!(r.handler_count("dragend") >= 1);
    r.dispatch(pointer_drag(36.0, 40.0));
    r.dispatch(pointer_drop(108.0, 40.0));
    assert_eq!(starts.load(Ordering::SeqCst), 1);
    assert_eq!(drops.load(Ordering::SeqCst), 1);

    let tooltip = CompareTooltip::new("Iron Axe", "Runic Axe")
        .palette(p.clone())
        .anchor(Rect::new(10.0, 10.0, 72.0, 72.0));
    assert_eq!(tooltip.anchor_rect().x, 10.0);
    assert!(tooltip.anchored_rect(800.0, 600.0).x >= 0.0);
    let mut r2 = MockRenderer::new();
    tooltip.render(&mut r2, Rect::new(0.0, 0.0, 220.0, 110.0));
    r2.assert_text_rendered("Iron Axe");
    r2.assert_text_rendered("Runic Axe");
}

#[test]
fn wave_g2_inventory_renders_legibly() {
    let p = meter_palette();
    let scene = InventoryScene(p.clone());
    let png = render_frame(&scene, 660, 340);
    save_review_png("game_inventory", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(12.0, 12.0, 380.0, 168.0),
        ide_background_rgba(),
        600,
    );
    assert_region_not_background(
        &png,
        Rect::new(404.0, 12.0, 240.0, 168.0),
        ide_background_rgba(),
        300,
    );
    save_review_png("game_inventory", &png);
}

/// Display-only [`View`] composing item tiles, an inventory grid and a compare tooltip.
struct InventoryScene(GamePalette);

impl View for InventoryScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        let tiles = vec![
            ItemTile::new(0, "Iron Axe", "/")
                .palette(p.clone())
                .rarity(0)
                .stack(1, 1)
                .weight(3.0, 10.0)
                .durability(18.0, 20.0),
            ItemTile::new(1, "Runic Axe", "*")
                .palette(p.clone())
                .rarity(4)
                .stack(1, 1)
                .weight(4.0, 10.0)
                .durability(20.0, 20.0)
                .state(ItemState::Equipped),
            ItemTile::new(2, "Health Potion", "+")
                .palette(p.clone())
                .rarity(1)
                .stack(5, 10)
                .state(ItemState::New),
            ItemTile::new(3, "Mythic Crown", "#")
                .palette(p.clone())
                .rarity(5)
                .stack(1, 1)
                .weight(2.0, 10.0)
                .durability(10.0, 10.0)
                .state(ItemState::Selected),
            ItemTile::new(4, "Broken Shield", "X")
                .palette(p.clone())
                .rarity(2)
                .stack(1, 1)
                .weight(8.0, 10.0)
                .durability(1.0, 20.0)
                .state(ItemState::Broken),
            ItemTile::new(5, "Arcane Orb", "O")
                .palette(p.clone())
                .rarity(3)
                .stack(3, 5)
                .weight(1.5, 10.0)
                .durability(14.0, 20.0)
                .state(ItemState::Hovered),
            ItemTile::new(6, "Moving Relic", ">")
                .palette(p.clone())
                .rarity(2)
                .stack(1, 1)
                .state(ItemState::Dragging),
            ItemTile::new(7, "Empty", "")
                .palette(p.clone())
                .state(ItemState::Empty),
        ];
        InventoryGrid::new(tiles, 4, 2)
            .palette(p.clone())
            .render(renderer, Rect::new(12.0, 12.0, 376.0, 168.0));

        CompareTooltip::new("Iron Axe", "Runic Axe")
            .palette(p.clone())
            .left_stat("DMG", "24")
            .right_stat("DMG", "38")
            .left_stat("WGT", "3.0")
            .right_stat("WGT", "4.0")
            .anchor(Rect::new(404.0, 12.0, 240.0, 168.0))
            .render(renderer, Rect::new(404.0, 12.0, 240.0, 168.0));

        ItemTile::new(9, "Solo Rarity", "@")
            .palette(p.clone())
            .rarity(5)
            .stack(12, 99)
            .weight(9.0, 10.0)
            .durability(6.0, 20.0)
            .render(renderer, Rect::new(12.0, 196.0, 92.0, 92.0));
        let _ = rect;
    }
}

// ── Wave G2.2: Navigation & Spatial Cues ─────────────────────────────────────

use cvkg_components::game::spatial::{
    CompassStrip, MarkerKind, OffscreenIndicator, ReticleHitmarker, SpatialMiniMap, SpatialState,
    WaypointMarker,
};

#[test]
fn wave_g2_spatial_bearings_clamping_and_silhouettes() {
    let p = meter_palette();
    let compass = CompassStrip::new(350.0)
        .palette(p.clone())
        .target(20.0, "Rune");
    assert!((compass.target_offset() - 30.0).abs() < 0.001);
    assert_eq!(CompassStrip::cardinal_label(0.0), "N");
    assert_eq!(CompassStrip::cardinal_label(90.0), "E");
    assert_eq!(CompassStrip::cardinal_label(180.0), "S");
    assert_eq!(CompassStrip::cardinal_label(270.0), "W");

    let mut r = MockRenderer::new();
    compass.render(&mut r, Rect::new(0.0, 0.0, 360.0, 44.0));
    r.assert_text_rendered("N");
    r.assert_text_rendered("Rune");

    let viewport = Rect::new(0.0, 0.0, 800.0, 600.0);
    let east = OffscreenIndicator::new(0.0).palette(p.clone()).label("Foe");
    let (ex, ey) = east.edge_position(viewport);
    assert!((ex - 800.0).abs() < 1.0 && (ey - 300.0).abs() < 1.0);
    let west = OffscreenIndicator::new(180.0).palette(p.clone());
    let (wx, wy) = west.edge_position(viewport);
    assert!((wx - 0.0).abs() < 1.0 && (wy - 300.0).abs() < 1.0);
    for bearing in [0.0, 37.0, 91.0, 145.0, 210.0, 315.0] {
        let (x, y) = OffscreenIndicator::new(bearing).edge_position(viewport);
        assert!((0.0..=800.0).contains(&x) && (0.0..=600.0).contains(&y));
    }

    assert_eq!(MarkerKind::Friend.silhouette(&p), p.marker_glyph(0));
    assert_eq!(MarkerKind::Foe.silhouette(&p), p.marker_glyph(1));
    assert_eq!(MarkerKind::Objective.silhouette(&p), p.marker_glyph(2));
    let wp = WaypointMarker::new(MarkerKind::Objective, 42.0, 120.0)
        .palette(p.clone())
        .label("Shrine");
    assert_eq!(wp.silhouette(), "diamond");
    let mut r2 = MockRenderer::new();
    wp.render(&mut r2, Rect::new(0.0, 0.0, 120.0, 44.0));
    r2.assert_text_rendered("Shrine");
    r2.assert_text_rendered("120m");
    assert!(
        r2.calls.len() >= 8,
        "diamond silhouette draws multiple edges"
    );
}

#[test]
fn wave_g2_spatial_states_hitmarker_and_minimap() {
    let p = meter_palette();
    let states = [
        SpatialState::Active,
        SpatialState::Pinged,
        SpatialState::Zoomed,
        SpatialState::InCombat,
        SpatialState::Occluded,
        SpatialState::Behind,
    ];
    let cues: std::collections::HashSet<_> = states.iter().map(|s| s.cue_glyph()).collect();
    assert_eq!(
        cues.len(),
        states.len(),
        "each spatial state needs a unique glyph"
    );

    let map = SpatialMiniMap::new((0.0, 0.0, 1000.0, 1000.0))
        .palette(p.clone())
        .state(SpatialState::InCombat)
        .player_position(500.0, 500.0)
        .zoom(2.0)
        .spatial_marker(MarkerKind::Friend, 300.0, 400.0)
        .spatial_marker(MarkerKind::Foe, 700.0, 300.0)
        .spatial_marker(MarkerKind::Objective, 600.0, 700.0);
    assert_eq!(map.state_cue(), SpatialState::InCombat.cue_glyph());
    assert_eq!(map.marker_silhouette(0), "circle");
    assert_eq!(map.marker_silhouette(1), "triangle");
    assert_eq!(map.marker_silhouette(2), "diamond");

    let mut r = MockRenderer::new();
    map.render(&mut r, Rect::new(0.0, 0.0, 220.0, 180.0));
    r.assert_text_rendered("COMBAT");
    assert!(
        r.calls.len() >= 20,
        "map must draw base and marker silhouettes"
    );

    let reticle = ReticleHitmarker::new().palette(p.clone()).trigger_at(1.0);
    assert!((reticle.pulse_ratio(1.0) - 1.0).abs() < 0.001);
    if cvkg_components::spring_hook::motion_reduced() {
        assert!((reticle.pulse_ratio(1.5) - 1.0).abs() < 0.001);
        assert!((reticle.pulse_ratio(2.5)).abs() < 0.001);
    } else {
        assert!(reticle.pulse_ratio(1.5) < 1.0 && reticle.pulse_ratio(1.5) > 0.0);
        assert!((reticle.pulse_ratio(2.5)).abs() < 0.001);
    }
    let snapped = reticle.clone().reduce_motion(true);
    assert!((snapped.pulse_ratio(1.5) - 1.0).abs() < 0.001);
    assert!((snapped.pulse_ratio(2.5)).abs() < 0.001);

    let mut r2 = MockRenderer::new();
    reticle
        .clone()
        .triggered(true)
        .render(&mut r2, Rect::new(0.0, 0.0, 60.0, 60.0));
    r2.assert_text_rendered("HIT");
    let mut r3 = MockRenderer::new();
    snapped.render(&mut r3, Rect::new(0.0, 0.0, 60.0, 60.0));
    assert!(
        !r3.calls.iter().any(|c| matches!(
            c,
            cvkg_core::testing::DrawCall::DrawText { text, .. } if text == "HIT"
        )),
        "idle reticle must not draw a hit pulse"
    );
}

#[test]
fn wave_g2_spatial_renders_legibly() {
    let p = meter_palette();
    let scene = SpatialScene(p.clone());
    let png = render_frame(&scene, 700, 380);
    save_review_png("game_spatial", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(12.0, 12.0, 676.0, 56.0),
        ide_background_rgba(),
        500,
    );
    assert_region_not_background(
        &png,
        Rect::new(12.0, 164.0, 240.0, 200.0),
        ide_background_rgba(),
        600,
    );
    save_review_png("game_spatial", &png);
}

/// Display-only [`View`] composing the G2.2 spatial widgets for visual review.
struct SpatialScene(GamePalette);

impl View for SpatialScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        CompassStrip::new(340.0)
            .palette(p.clone())
            .target(25.0, "Shrine")
            .render(renderer, Rect::new(12.0, 12.0, 676.0, 56.0));

        OffscreenIndicator::new(45.0)
            .palette(p.clone())
            .label("Foe")
            .kind(MarkerKind::Foe)
            .render(renderer, Rect::new(280.0, 88.0, 100.0, 60.0));
        OffscreenIndicator::new(300.0)
            .palette(p.clone())
            .label("Ally")
            .kind(MarkerKind::Friend)
            .render(renderer, Rect::new(400.0, 88.0, 100.0, 60.0));

        WaypointMarker::new(MarkerKind::Friend, 20.0, 45.0)
            .palette(p.clone())
            .label("Ally")
            .state(SpatialState::Active)
            .render(renderer, Rect::new(520.0, 88.0, 168.0, 60.0));
        WaypointMarker::new(MarkerKind::Foe, 120.0, 18.0)
            .palette(p.clone())
            .label("Foe")
            .state(SpatialState::Pinged)
            .render(renderer, Rect::new(520.0, 156.0, 168.0, 60.0));
        WaypointMarker::new(MarkerKind::Objective, 210.0, 120.0)
            .palette(p.clone())
            .label("Shrine")
            .state(SpatialState::Behind)
            .render(renderer, Rect::new(520.0, 224.0, 168.0, 60.0));

        ReticleHitmarker::new()
            .palette(p.clone())
            .triggered(true)
            .render(renderer, Rect::new(296.0, 224.0, 88.0, 88.0));
        ReticleHitmarker::new()
            .palette(p.clone())
            .render(renderer, Rect::new(400.0, 224.0, 88.0, 88.0));

        SpatialMiniMap::new((0.0, 0.0, 1000.0, 1000.0))
            .palette(p.clone())
            .player_position(500.0, 500.0)
            .state(SpatialState::InCombat)
            .zoom(2.0)
            .spatial_marker(MarkerKind::Friend, 300.0, 400.0)
            .spatial_marker(MarkerKind::Foe, 700.0, 300.0)
            .spatial_marker(MarkerKind::Objective, 600.0, 700.0)
            .render(renderer, Rect::new(12.0, 164.0, 240.0, 200.0));
        SpatialMiniMap::new((0.0, 0.0, 1000.0, 1000.0))
            .palette(p.clone())
            .player_position(500.0, 500.0)
            .state(SpatialState::Occluded)
            .spatial_marker(MarkerKind::Objective, 400.0, 650.0)
            .render(renderer, Rect::new(264.0, 324.0, 208.0, 40.0));
        let _ = rect;
    }
}

// ── Wave G3.1: Prompt & Interaction Callouts ─────────────────────────────────

use cvkg_components::game::prompts::{DiegeticTag, GameRadialWheel, HoldPrompt, PromptState};

#[test]
fn wave_g3_prompts_hold_states_spring_and_toggle_accessibility() {
    let p = GamePalette::default();
    let states = [
        PromptState::InRange,
        PromptState::Holding,
        PromptState::Completed,
        PromptState::Unavailable,
    ];
    let cues: std::collections::HashSet<_> = states.iter().map(|s| s.cue_glyph()).collect();
    assert_eq!(
        cues.len(),
        states.len(),
        "each prompt state needs a unique glyph cue"
    );

    let hits = Arc::new(AtomicUsize::new(0));
    let cb = hits.clone();
    let prompt = HoldPrompt::new("Open Relic")
        .palette(p.clone())
        .state(PromptState::Holding)
        .hold_duration(2.0)
        .hold_elapsed(1.0)
        .spring_id(93_101)
        .on_complete(move || {
            cb.fetch_add(1, Ordering::SeqCst);
        });
    assert_eq!(prompt.prompt_state(), PromptState::Holding);
    assert!((prompt.hold_ratio() - 0.5).abs() < 0.001);
    assert_eq!(prompt.key_glyph(), "E");

    let mut r = MockRenderer::new();
    prompt.render(&mut r, Rect::new(0.0, 0.0, 260.0, 84.0));
    r.assert_text_rendered("Open Relic");
    r.assert_text_rendered("E");
    assert!(r.handler_count("pointerclick") >= 1);
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(key_down("E"));
    r.dispatch(pointer_click(130.0, 42.0));
    assert_eq!(hits.load(Ordering::SeqCst), 2);

    // Toggle-instead-of-hold accessibility option completes on a single press.
    let toggle_hits = Arc::new(AtomicUsize::new(0));
    let tcb = toggle_hits.clone();
    let toggle = HoldPrompt::new("Toggle Lever")
        .palette(p.clone())
        .toggle_mode(true)
        .on_complete(move || {
            tcb.fetch_add(1, Ordering::SeqCst);
        });
    assert!(toggle.is_toggle_mode());
    assert_eq!(toggle.mode_glyph(), "T");
    let mut r2 = MockRenderer::new();
    toggle.render(&mut r2, Rect::new(0.0, 0.0, 260.0, 84.0));
    r2.assert_text_rendered("T");
    r2.dispatch(key_down("E"));
    assert_eq!(toggle_hits.load(Ordering::SeqCst), 1);

    // Gamepad input swaps the activate glyph to a face button.
    let gamepad = prompt.clone().input_mode(GameInputMode::Gamepad);
    assert_eq!(gamepad.key_glyph(), "A");
    let mut r3 = MockRenderer::new();
    gamepad.render(&mut r3, Rect::new(0.0, 0.0, 260.0, 84.0));
    r3.assert_text_rendered("A");

    let unavailable = HoldPrompt::new("Locked Gate")
        .palette(p.clone())
        .state(PromptState::Unavailable);
    let mut r4 = MockRenderer::new();
    unavailable.render(&mut r4, Rect::new(0.0, 0.0, 260.0, 84.0));
    r4.assert_text_rendered("X");
    assert!((unavailable.hold_ratio() - 0.0).abs() < 0.001);
}

#[test]
fn wave_g3_prompts_diegetic_tag_inverse_distance_scale_is_clamped() {
    let p = GamePalette::default();
    let near = DiegeticTag::new("Chest").palette(p.clone()).distance(2.0);
    let reference = DiegeticTag::new("Chest").palette(p.clone()).distance(10.0);
    let far = DiegeticTag::new("Chest").palette(p.clone()).distance(100.0);
    assert!(near.scale() > reference.scale(), "closer tags scale up");
    assert!(far.scale() < reference.scale(), "farther tags scale down");
    assert!((near.scale() - 1.8).abs() < 0.001, "near clamp must be 1.8");
    assert!((far.scale() - 0.6).abs() < 0.001, "far clamp must be 0.6");
    assert!((DiegeticTag::scale_for_distance(10.0, 10.0) - 1.0).abs() < 0.001);
    assert_eq!(near.label(), "Chest");

    let mut r = MockRenderer::new();
    near.render(&mut r, Rect::new(0.0, 0.0, 180.0, 60.0));
    r.assert_text_rendered("Chest");
    r.assert_text_rendered("2m");
    assert!(
        r.calls.len() >= 8,
        "diegetic tag must draw chamfered frame and bands"
    );
}

#[test]
fn wave_g3_prompts_radial_wheel_sectors_hold_and_dismiss() {
    let p = GamePalette::default().with_input_mode(GameInputMode::Gamepad);
    let selects = Arc::new(AtomicUsize::new(0));
    let dismisses = Arc::new(AtomicUsize::new(0));
    let s_cb = selects.clone();
    let d_cb = dismisses.clone();
    let wheel = GameRadialWheel::new(vec!["Attack", "Guard", "Interact", "Flee"])
        .palette(p.clone())
        .at(160.0, 160.0)
        .hold_progress(0.5)
        .spring_id(93_201)
        .on_select(move |index| {
            assert_eq!(index, 1);
            s_cb.fetch_add(1, Ordering::SeqCst);
        })
        .on_dismiss(move || {
            d_cb.fetch_add(1, Ordering::SeqCst);
        });
    assert_eq!(wheel.len(), 4);
    assert_eq!(wheel.sector_glyph(0), "A");
    assert_eq!(wheel.sector_glyph(1), "B");
    assert_eq!(wheel.sector_glyph(2), "X");
    assert_eq!(wheel.sector_glyph(3), "Y");
    assert!((wheel.hold_ratio() - 0.5).abs() < 0.001);
    assert_eq!(
        wheel.hit_test(160.0, 100.0),
        Some(0),
        "north is first sector"
    );
    assert_eq!(
        wheel.hit_test(220.0, 160.0),
        Some(1),
        "east is second sector"
    );
    assert_eq!(wheel.hit_test(160.0, 160.0), None, "center is the hold hub");

    let mut r = MockRenderer::new();
    wheel.render(&mut r, Rect::new(0.0, 0.0, 320.0, 320.0));
    r.assert_text_rendered("Attack");
    r.assert_text_rendered("B");
    assert!(r.handler_count("pointerclick") >= 1);
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(pointer_click(220.0, 160.0));
    r.dispatch(key_down("Escape"));
    assert_eq!(selects.load(Ordering::SeqCst), 1);
    assert_eq!(dismisses.load(Ordering::SeqCst), 1);

    // Keyboard/mouse mode keeps the standard interact glyph.
    let kbm = GameRadialWheel::new(vec!["Talk", "Trade"])
        .palette(GamePalette::default())
        .at(160.0, 160.0);
    assert_eq!(kbm.sector_glyph(0), "E");
    let mut r2 = MockRenderer::new();
    kbm.render(&mut r2, Rect::new(0.0, 0.0, 320.0, 320.0));
    r2.assert_text_rendered("Talk");
}

#[test]
fn wave_g3_prompts_render_legibly() {
    let p = GamePalette::default();
    let scene = PromptScene(p.clone());
    let png = render_frame(&scene, 720, 420);
    save_review_png("game_prompts", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(12.0, 12.0, 300.0, 96.0),
        ide_background_rgba(),
        500,
    );
    assert_region_not_background(
        &png,
        Rect::new(384.0, 12.0, 324.0, 396.0),
        ide_background_rgba(),
        1000,
    );
    assert_region_contrast(&png, Rect::new(328.0, 12.0, 180.0, 52.0), 4.5, 0.04);
    assert_region_contrast(&png, Rect::new(520.0, 12.0, 188.0, 52.0), 4.5, 0.04);
    assert_region_contrast(&png, Rect::new(434.0, 128.0, 224.0, 224.0), 4.5, 0.04);
    save_review_png("game_prompts", &png);
}

/// Display-only [`View`] composing G3.1 prompt widgets for headless visual review.
struct PromptScene(GamePalette);

impl View for PromptScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        HoldPrompt::new("Open Relic")
            .palette(p.clone())
            .state(PromptState::Holding)
            .hold_duration(2.0)
            .hold_elapsed(1.2)
            .spring_id(93_901)
            .render(renderer, Rect::new(12.0, 12.0, 300.0, 96.0));
        HoldPrompt::new("Toggle Lever")
            .palette(p.clone())
            .state(PromptState::InRange)
            .toggle_mode(true)
            .spring_id(93_903)
            .render(renderer, Rect::new(12.0, 124.0, 300.0, 84.0));
        HoldPrompt::new("Runic Gate")
            .palette(p.clone())
            .state(PromptState::Completed)
            .spring_id(93_904)
            .render(renderer, Rect::new(12.0, 224.0, 300.0, 84.0));
        HoldPrompt::new("Sealed Door")
            .palette(p.clone())
            .state(PromptState::Unavailable)
            .spring_id(93_905)
            .render(renderer, Rect::new(12.0, 324.0, 300.0, 84.0));

        DiegeticTag::new(" Ancient Chest")
            .palette(p.clone())
            .distance(3.0)
            .render(renderer, Rect::new(328.0, 12.0, 180.0, 52.0));
        DiegeticTag::new("Waystone")
            .palette(p.clone())
            .distance(40.0)
            .render(renderer, Rect::new(520.0, 12.0, 188.0, 52.0));

        GameRadialWheel::new(vec!["Attack", "Guard", "Interact", "Flee"])
            .palette(p.clone().with_input_mode(GameInputMode::Gamepad))
            .at(546.0, 240.0)
            .selected(1)
            .hold_progress(0.62)
            .spring_id(93_902)
            .render(renderer, Rect::new(384.0, 80.0, 324.0, 328.0));
        let _ = rect;
    }
}

// ── Wave G3.2: Narrative & Comms ─────────────────────────────────────────────

use cvkg_components::game::narrative::{
    ChoiceList, DialogueBox, QuestObjective, QuestTracker, SubtitleStrip,
};

#[test]
fn wave_g3_narrative_dialogue_portrait_and_typewriter() {
    let p = GamePalette::default();
    let full = "The rune gate stirs beneath the frost.";
    let dialogue = DialogueBox::new("Freya", full)
        .palette(p.clone())
        .portrait_glyph("F")
        .portrait_role(0)
        .visible_chars(11);
    assert_eq!(dialogue.speaker(), "Freya");
    assert_eq!(dialogue.text(), full);
    assert_eq!(dialogue.portrait_initial(), "F");
    assert_eq!(dialogue.displayed_text(), "The rune ga");
    assert!(dialogue.is_typing());

    let mut r = MockRenderer::new();
    dialogue.render(&mut r, Rect::new(0.0, 0.0, 380.0, 120.0));
    r.assert_text_rendered("Freya");
    r.assert_text_rendered("The rune ga");
    r.assert_text_rendered("F");
    assert!(
        r.calls.len() >= 12,
        "dialogue needs portrait, frame and layered bands"
    );

    let done = dialogue.clone().visible_chars(999);
    assert_eq!(done.displayed_text(), full);
    assert!(!done.is_typing());
}

#[test]
fn wave_g3_narrative_subtitle_size_opacity_and_outline() {
    let p = GamePalette::default();
    let sub = SubtitleStrip::new("Follow the northern stars.")
        .palette(p.clone())
        .font_size(30.0)
        .background_opacity(1.5)
        .outline(true)
        .speaker("Freya");
    assert_eq!(
        sub.effective_font_size(),
        24.0,
        "subtitle size must clamp to 24px"
    );
    assert!((sub.effective_opacity() - 1.0).abs() < 0.001);
    assert!(sub.has_outline());

    let quiet = SubtitleStrip::new("Whisper")
        .palette(p.clone())
        .font_size(4.0)
        .background_opacity(-0.2)
        .outline(false);
    assert_eq!(
        quiet.effective_font_size(),
        12.0,
        "subtitle size must clamp to 12px"
    );
    assert!((quiet.effective_opacity() - 0.0).abs() < 0.001);
    assert!(!quiet.has_outline());

    let mut r = MockRenderer::new();
    sub.render(&mut r, Rect::new(0.0, 0.0, 460.0, 84.0));
    r.assert_text_rendered("Follow the northern stars.");
    r.assert_text_rendered("Freya");
    let text_draws = r
        .calls
        .iter()
        .filter(|c| matches!(c, cvkg_core::testing::DrawCall::DrawText { .. }))
        .count();
    assert!(
        text_draws >= 4,
        "high-contrast outline must draw shadow/outline passes, got {text_draws}"
    );
}

#[test]
fn wave_g3_narrative_choice_list_keyboard_and_callback() {
    let p = GamePalette::default();
    let picks = Arc::new(AtomicUsize::new(0));
    let cb = picks.clone();
    let choices = ChoiceList::new(vec!["Trust the seer", "Draw the blade", "Flee"])
        .palette(p.clone())
        .focus_id(93_911)
        .selected(0)
        .on_choose(move |index| {
            cb.store(index + 1, Ordering::SeqCst);
        });
    assert_eq!(choices.len(), 3);
    assert_eq!(choices.selected_index(), 0);
    assert_eq!(choices.choice_text(1), "Draw the blade");

    let mut r = MockRenderer::new();
    choices.render(&mut r, Rect::new(0.0, 0.0, 300.0, 150.0));
    r.assert_text_rendered("Trust the seer");
    r.assert_text_rendered("Draw the blade");
    assert!(r.handler_count("keydown") >= 1);
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(key_down("ArrowDown"));
    r.dispatch(key_down("Enter"));
    assert_eq!(
        picks.load(Ordering::SeqCst),
        2,
        "down + enter picks second choice"
    );
    r.dispatch(pointer_click(120.0, 110.0));
    assert_eq!(
        picks.load(Ordering::SeqCst),
        3,
        "pointer picks third choice"
    );

    let gamepad = choices.clone().input_mode(GameInputMode::Gamepad);
    assert_eq!(gamepad.confirm_glyph(), "A");
    let mut r2 = MockRenderer::new();
    gamepad.render(&mut r2, Rect::new(0.0, 0.0, 300.0, 150.0));
    r2.assert_text_rendered("A");
}

#[test]
fn wave_g3_narrative_quest_tracker_progress_and_completion() {
    let p = GamePalette::default();
    let obj = QuestObjective::new("Recover rune shards", 2.0, 5.0);
    assert!((obj.ratio() - 0.4).abs() < 0.001);
    assert!(!obj.is_complete());
    let tracker = QuestTracker::new("The Frozen Gate")
        .palette(p.clone())
        .objective("Recover rune shards", 2.0, 5.0)
        .objective("Light the beacon", 1.0, 1.0);
    assert_eq!(tracker.objective_count(), 2);
    assert!(!tracker.is_complete());
    assert!((tracker.overall_ratio() - 0.7).abs() < 0.001);

    let mut r = MockRenderer::new();
    tracker.render(&mut r, Rect::new(0.0, 0.0, 280.0, 130.0));
    r.assert_text_rendered("The Frozen Gate");
    r.assert_text_rendered("Recover rune shards");
    r.assert_text_rendered("2/5");
    r.assert_text_rendered("1/1");
    r.assert_text_rendered("✓");

    let completed = QuestTracker::new("The Frozen Gate")
        .palette(p.clone())
        .objective("Recover rune shards", 5.0, 5.0)
        .objective("Light the beacon", 1.0, 1.0);
    assert!(completed.is_complete());
    assert_eq!(completed.completion_cue(), "✓");
    let mut r2 = MockRenderer::new();
    completed.render(&mut r2, Rect::new(0.0, 0.0, 280.0, 130.0));
    r2.assert_text_rendered("COMPLETE");
}

#[test]
fn wave_g3_narrative_renders_legibly() {
    let p = GamePalette::default();
    let scene = NarrativeScene(p.clone());
    let png = render_frame(&scene, 740, 430);
    save_review_png("game_narrative", &png);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(12.0, 12.0, 440.0, 124.0),
        ide_background_rgba(),
        800,
    );
    assert_region_not_background(
        &png,
        Rect::new(12.0, 296.0, 440.0, 120.0),
        ide_background_rgba(),
        600,
    );
    save_review_png("game_narrative", &png);
}

/// Display-only [`View`] composing G3.2 narrative widgets for visual review.
struct NarrativeScene(GamePalette);

impl View for NarrativeScene {
    type Body = cvkg_core::Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let p = &self.0;
        DialogueBox::new(
            "Freya",
            "The rune gate stirs beneath the frost. Light the beacon before the horde arrives.",
        )
        .palette(p.clone())
        .portrait_glyph("F")
        .portrait_role(0)
        .visible_chars(62)
        .style(cvkg_components::game::HudVisualStyle::Runic)
        .render(renderer, Rect::new(12.0, 12.0, 440.0, 124.0));

        SubtitleStrip::new("Follow the northern stars, champion.")
            .palette(p.clone())
            .font_size(18.0)
            .background_opacity(0.78)
            .outline(true)
            .speaker("Freya")
            .render(renderer, Rect::new(12.0, 152.0, 440.0, 60.0));

        SubtitleStrip::new("The gate remembers your name.")
            .palette(p.clone())
            .font_size(14.0)
            .background_opacity(0.35)
            .outline(true)
            .render(renderer, Rect::new(12.0, 224.0, 440.0, 56.0));

        ChoiceList::new(vec![
            "Trust the seer",
            "Draw the blade",
            "Flee into the mist",
        ])
        .palette(p.clone())
        .focus_id(93_912)
        .selected(1)
        .render(renderer, Rect::new(12.0, 296.0, 440.0, 120.0));

        QuestTracker::new("The Frozen Gate")
            .palette(p.clone())
            .objective("Recover rune shards", 2.0, 5.0)
            .objective("Light the beacon", 0.0, 1.0)
            .objective("Defeat the warden", 0.0, 1.0)
            .render(renderer, Rect::new(472.0, 12.0, 256.0, 196.0));

        QuestTracker::new("Echoes of Asgard")
            .palette(p.clone())
            .objective("Speak with the oracle", 1.0, 1.0)
            .objective("Claim the relic", 3.0, 3.0)
            .render(renderer, Rect::new(472.0, 224.0, 256.0, 192.0));
        let _ = rect;
    }
}
