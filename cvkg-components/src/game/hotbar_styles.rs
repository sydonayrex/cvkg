//! Six visual archetypes for game hotbars and skill slots, derived from
//! [`GamePalette`] and [`HudVisualStyle`].
//!
//! Maps the reference concepts: holographic sci-fi ability bar, runic/elemental
//! fantasy bar, cyberpunk netrunner module bar, hero-action combo bar, soulslike
//! minimalist tactical bar, and mech/exosuit hardpoint bar. All slot activation
//! handlers and cooldown state remain host-driven via typed callbacks.

use crate::{
    game::{GamePalette, HudVisualStyle, hud_text_size},
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::Arc;

/// One ability shown in a styled hotbar.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledAbility {
    /// Ability name (truncated to fit the slot).
    pub name: String,
    /// Short icon/glyph text shown centered in the slot.
    pub glyph: String,
    /// Key/button binding label (already resolved for `GameInputMode`).
    pub binding: String,
    /// Remaining cooldown in seconds (`0.0` = ready).
    pub cooldown: f32,
    /// Optional charge/stack text (e.g. `"2/2"`).
    pub charges: Option<String>,
}

/// Themeable hotbar in one of six HUD visual languages.
#[derive(Clone)]
pub struct StyledHotbar {
    /// Visual archetype.
    pub style: HudVisualStyle,
    /// Abilities in slot order.
    pub abilities: Vec<StyledAbility>,
    /// Optional callback invoked with the activated slot index.
    pub on_activate: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl StyledHotbar {
    /// Create a styled hotbar in `style`.
    pub fn new(style: HudVisualStyle) -> Self {
        Self {
            style,
            abilities: Vec::new(),
            on_activate: None,
            palette: GamePalette::default(),
        }
    }

    /// Set the abilities to display.
    pub fn abilities(mut self, abilities: Vec<StyledAbility>) -> Self {
        self.abilities = abilities;
        self
    }

    /// Register a slot activation callback.
    pub fn on_activate(mut self, cb: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_activate = Some(Arc::new(cb));
        self
    }

    /// Override the theme-derived palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }
}

fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

fn slot_handler(
    cb: Arc<dyn Fn(usize) + Send + Sync>,
    rect: Rect,
    index: usize,
) -> Arc<dyn Fn(cvkg_core::Event) + Send + Sync> {
    Arc::new(move |event| {
        if let cvkg_core::Event::PointerDown { x, y, .. } = event
            && x >= rect.x
            && x <= rect.x + rect.width
            && y >= rect.y
            && y <= rect.y + rect.height
        {
            cb(index);
        }
    })
}

/// Draw one ability slot with cooldown timer, binding, charges and click handler.
fn draw_slot(
    hotbar: &StyledHotbar,
    renderer: &mut dyn Renderer,
    rect: Rect,
    ability: &StyledAbility,
    index: usize,
) {
    let accent = hotbar.palette.team[0];
    let ready = ability.cooldown <= 0.0;
    renderer.fill_rounded_rect(rect, 6.0, hotbar.palette.surface_elevated);
    renderer.stroke_rounded_rect(
        rect,
        6.0,
        if ready { accent } else { hotbar.palette.border },
        2.0,
    );
    // Cooldown scrim: dim bottom portion proportionally.
    if !ready {
        let ratio = (ability.cooldown / 10.0).clamp(0.0, 1.0);
        renderer.fill_rect(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + rect.height * (1.0 - ratio),
                width: rect.width - 4.0,
                height: rect.height * ratio - 2.0,
            },
            theme::with_alpha(hotbar.palette.track, 0.75),
        );
        let timer = format!("{:.1}s", ability.cooldown);
        let tw = renderer.measure_text(&timer, 12.0).0;
        renderer.draw_text_raw(
            &timer,
            rect.x + (rect.width - tw) * 0.5,
            baseline(rect.y + rect.height * 0.5 - 6.0, 12.0),
            12.0,
            hotbar.palette.text,
        );
    } else {
        let gw = renderer.measure_text(&ability.glyph, 14.0).0;
        renderer.draw_text_raw(
            &ability.glyph,
            rect.x + (rect.width - gw) * 0.5,
            baseline(rect.y + rect.height * 0.32, 14.0),
            14.0,
            hotbar.palette.text,
        );
    }
    // Binding tag top-left.
    renderer.draw_text_raw(
        &ability.binding,
        rect.x + 4.0,
        baseline(rect.y + 3.0, 10.0),
        10.0,
        hotbar.palette.text_muted,
    );
    // Charges top-right.
    if let Some(charges) = &ability.charges {
        let cw = renderer.measure_text(charges, 10.0).0;
        renderer.draw_text_raw(
            charges,
            rect.x + rect.width - cw - 4.0,
            baseline(rect.y + 3.0, 10.0),
            10.0,
            hotbar.palette.xp,
        );
    }
    // Name below slot.
    let name: String = ability.name.chars().take(12).collect();
    let nw = renderer.measure_text(&name, hud_text_size()).0;
    renderer.draw_text_raw(
        &name,
        rect.x + (rect.width - nw) * 0.5,
        baseline(rect.y + rect.height + 2.0, hud_text_size()),
        hud_text_size(),
        hotbar.palette.text,
    );
    if let Some(cb) = &hotbar.on_activate {
        let hit = crate::to_world(renderer, rect);
        renderer.register_handler("pointerdown", slot_handler(cb.clone(), hit, index));
    }
}

impl View for StyledHotbar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let _world_origin = renderer.current_translation();
        renderer.register_a11y("toolbar", "Ability hotbar");
        let frame_color = match self.style {
            HudVisualStyle::Holographic
            | HudVisualStyle::ModularNeon
            | HudVisualStyle::Competitive => self.palette.prompt,
            HudVisualStyle::Runic | HudVisualStyle::Diegetic => self.palette.xp,
            HudVisualStyle::Biometric => self.palette.border,
        };
        renderer.fill_rounded_rect(rect, 8.0, self.palette.surface);
        renderer.stroke_rounded_rect(rect, 8.0, frame_color, 2.0);
        let n = self.abilities.len().max(1);
        let gap = 6.0;
        let pad = 10.0;
        let label_h = 18.0;
        let slot_w = ((rect.width - pad * 2.0 - gap * (n - 1) as f32) / n as f32).max(24.0);
        let slot_h = (rect.height - pad * 2.0 - label_h).max(28.0);
        for (i, ability) in self.abilities.iter().enumerate() {
            let x = rect.x + pad + i as f32 * (slot_w + gap);
            let y = rect.y + pad;
            draw_slot(
                self,
                renderer,
                Rect {
                    x,
                    y,
                    width: slot_w,
                    height: slot_h,
                },
                ability,
                i,
            );
        }
        // Style-specific footer legend.
        let footer = match self.style {
            HudVisualStyle::Holographic => "HUD // ABILITY MATRIX",
            HudVisualStyle::Runic => "RUNIC ARSENAL",
            HudVisualStyle::ModularNeon => "NEURAL LOADOUT",
            HudVisualStyle::Biometric => "COMBAT SYSTEMS",
            HudVisualStyle::Diegetic => "HARDPOINTS",
            HudVisualStyle::Competitive => "COMBO CHAIN",
        };
        renderer.draw_text_raw(
            footer,
            rect.x + pad,
            baseline(rect.y + rect.height - 12.0, 10.0),
            10.0,
            self.palette.text_muted,
        );
    }
}
