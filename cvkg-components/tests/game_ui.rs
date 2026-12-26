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
