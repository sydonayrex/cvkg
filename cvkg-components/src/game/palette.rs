//! Theme-derived game palette, input-mode glyphs and colorblind-safe cues.
//!
//! Every color role is resolved from [`crate::theme`] when a [`GamePalette`] is
//! constructed, so game HUD components inherit the active theme without
//! embedding raw RGBA literals. Critical distinctions always carry a
//! non-color glyph or pattern cue selected by [`ColorblindMode`].

/// Shared HUD layout grid constants (logical pixels).
///
/// Every game HUD view anchors frames, labels, and graphics to this 4px grid
/// so components align when composed into one screen.
pub mod hud_layout {
    /// Outer inset from a component's bounds.
    pub const PAD: f32 = 10.0;
    /// Gap between sibling groups or cells.
    pub const GAP: f32 = 6.0;
    /// Standard header band height.
    pub const HEADER_H: f32 = 24.0;
    /// Minimum readable glyph size at 10-foot distance.
    pub const MIN_GLYPH: f32 = 10.0;

    /// Convert a desired glyph top edge into `Renderer::draw_text_raw`'s y.
    ///
    /// `cvkg_runic_text` shapes text with a half-leading baseline offset that
    /// renderers add to the supplied y, so top-edge placement must subtract it.
    pub fn baseline(top: f32, size: f32) -> f32 {
        top - size * 0.25
    }

    /// X coordinate that horizontally centers measured `text` inside `container`.
    pub fn center_x(
        renderer: &mut dyn cvkg_core::Renderer,
        container: cvkg_core::Rect,
        text: &str,
        size: f32,
    ) -> f32 {
        let w = renderer.measure_text(text, size).0;
        container.x + (container.width - w) * 0.5
    }

    /// X coordinate that right-aligns measured `text` inside `container` with `pad`.
    pub fn right_x(
        renderer: &mut dyn cvkg_core::Renderer,
        container: cvkg_core::Rect,
        text: &str,
        size: f32,
        pad: f32,
    ) -> f32 {
        let w = renderer.measure_text(text, size).0;
        container.x + container.width - pad - w
    }

    /// Vertically center a glyph of `size` inside `container`.
    pub fn center_y(container: cvkg_core::Rect, size: f32) -> f32 {
        baseline(container.y + (container.height - size) * 0.5, size)
    }
}

/// Shared HUD visual language across meters, hotbars, and minimaps.
///
/// The six archetypes follow the game-HUD design reference: holographic sci-fi,
/// runic/elemental fantasy, cyberpunk neon, biometric/military diagnostic,
/// mech/exosuit diegetic, and minimalist competitive. [`crate::game::MeterStyle`]
/// and future `HotbarStyle`/`MiniMapStyle` alias this enum so a single app theme
/// can switch all three surfaces coherently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HudVisualStyle {
    /// Angled bracket frame, glowing segmented/chevron cells.
    #[default]
    Holographic,
    /// Ornate double-bordered frame, medallion crest, elemental glow.
    Runic,
    /// Hard chamfered neon frame, dense diagonal stripes, vent grid.
    ModularNeon,
    /// Rugged diagnostic enclosure with ECG/biometric waveform.
    Biometric,
    /// Curved arc bands with segmented tiles and warning icons.
    Diegetic,
    /// Sleek slanted parallelogram bars with high-readability callouts.
    Competitive,
}

/// Layout archetype for game inventory screens.
///
/// Maps the six reference designs: scavenged survival panel, mythic equipment
/// grid + paper-doll, cybernetic loadout, mech hardpoint diagram, grid-based
/// backpack, and dual-pane bulk stash. All use [`GamePalette`] and preserve
/// rarity glyph/pattern cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InventoryLayout {
    /// Scavenged panel: equipment silhouette on top, loose junk grid below.
    Survival,
    /// Mythic grid: paper-doll equipment column beside a dense rarity grid.
    #[default]
    MythicGrid,
    /// Cybernetic loadout: character silhouette with labeled augment slots.
    Cybernetic,
    /// Mech hardpoints: chassis diagram with component list on the right.
    MechHardpoints,
    /// Tactical backpack: grid-based spatial storage with load/durability sidebar.
    TacticalBackpack,
    /// Dual-pane stash: player inventory beside a transferable container.
    StashContainer,
}

/// Layout archetype for game journals and quest overview screens.
///
/// Maps the six reference designs: branching mission tree, fantasy chronicle
/// tome, cyberpunk dossier, scavenged field journal, detective evidence board,
/// and military deployment briefing. All derive from [`GamePalette`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum JournalLayout {
    /// Branching objective tree with primary/optional/reward cards.
    #[default]
    MissionTree,
    /// Open tome with chapter prose on the left and quest checklist on the right.
    ChronicleTome,
    /// High-tech dossier with target portrait, data stream and threat level.
    Dossier,
    /// Scavenged field journal with taped photograph and diary log.
    FieldJournal,
    /// Case board with suspect photos, red thread connections and active leads.
    EvidenceBoard,
    /// Operational briefing with phased timeline, objectives and squad status.
    DeploymentBriefing,
}

/// Input device whose activation/face-button glyphs are shown in HUD prompts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GameInputMode {
    /// Keyboard and mouse glyphs (e.g. `E`, `1`–`9`).
    #[default]
    KeyboardMouse,
    /// Controller face-button glyphs (e.g. `A`, `X`, `LB`).
    Gamepad,
}

impl GameInputMode {
    /// Return the primary interact/activate glyph for the active input device.
    pub fn activate_glyph(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "E",
            Self::Gamepad => "A",
        }
    }

    /// Return the cancel/back glyph for the active input device.
    pub fn back_glyph(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "Esc",
            Self::Gamepad => "B",
        }
    }

    /// Return the hotbar slot glyph for `index` (0-based).
    ///
    /// Keyboard/mouse uses digit keys `1`–`9`; gamepad uses face/bumper labels
    /// so prompts never show keyboard keys on a controller.
    pub fn slot_glyph(self, index: usize) -> &'static str {
        match self {
            Self::KeyboardMouse => ["1", "2", "3", "4", "5", "6", "7", "8", "9"]
                .get(index)
                .copied()
                .unwrap_or("0"),
            Self::Gamepad => ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "D"]
                .get(index)
                .copied()
                .unwrap_or("A"),
        }
    }
}

/// Accessibility mode that pairs color-coded game roles with glyph/pattern cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorblindMode {
    /// Standard palette with full glyph cues.
    #[default]
    Default,
    /// Deuteranopia (green-weak) safe cues.
    Deuteranopia,
    /// Protanopia (red-weak) safe cues.
    Protanopia,
    /// Tritanopia (blue-weak) safe cues.
    Tritanopia,
}

/// Non-color cues attached to critical game roles for a [`ColorblindMode`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CriticalCues {
    /// Glyph for low-resource / caution state.
    pub low: &'static str,
    /// Glyph for critical / lethal state.
    pub critical: &'static str,
    /// Pattern cue for the first critical role group.
    pub pattern_a: &'static str,
    /// Pattern cue for the second critical role group.
    pub pattern_b: &'static str,
    /// Non-color glyph for health.
    pub health_glyph: &'static str,
    /// Non-color glyph for shield.
    pub shield_glyph: &'static str,
}

impl ColorblindMode {
    /// Return the glyph/pattern cue set for this mode.
    ///
    /// Every mode keeps distinct low vs. critical glyphs and distinct pattern
    /// cues so no state is encoded by hue alone.
    pub fn critical_cues(self) -> CriticalCues {
        match self {
            Self::Default => CriticalCues {
                low: "!",
                critical: "!!",
                pattern_a: "solid",
                pattern_b: "striped",
                health_glyph: "+",
                shield_glyph: "◆",
            },
            Self::Deuteranopia => CriticalCues {
                low: "!",
                critical: "!!",
                pattern_a: "solid",
                pattern_b: "dotted",
                health_glyph: "+",
                shield_glyph: "◆",
            },
            Self::Protanopia => CriticalCues {
                low: "!",
                critical: "!!",
                pattern_a: "solid",
                pattern_b: "hatched",
                health_glyph: "+",
                shield_glyph: "◆",
            },
            Self::Tritanopia => CriticalCues {
                low: "!",
                critical: "!!",
                pattern_a: "solid",
                pattern_b: "crosshatch",
                health_glyph: "+",
                shield_glyph: "◆",
            },
        }
    }
}

/// Palette of themed game HUD roles plus input/colorblind preferences.
#[derive(Debug, Clone)]
pub struct GamePalette {
    /// Base HUD surface.
    pub surface: [f32; 4],
    /// Raised HUD card surface.
    pub surface_elevated: [f32; 4],
    /// Unfilled meter track.
    pub track: [f32; 4],
    /// Primary HUD text.
    pub text: [f32; 4],
    /// Secondary HUD text.
    pub text_muted: [f32; 4],
    /// Strong HUD border.
    pub border: [f32; 4],
    /// Health fill role.
    pub health: [f32; 4],
    /// Shield fill role.
    pub shield: [f32; 4],
    /// Stamina fill role.
    pub stamina: [f32; 4],
    /// Mana fill role.
    pub mana: [f32; 4],
    /// Experience fill role.
    pub xp: [f32; 4],
    /// Danger color role.
    pub danger: [f32; 4],
    /// Warning color role.
    pub warning: [f32; 4],
    /// Critical color role.
    pub critical: [f32; 4],
    /// Six item rarity colors (common → mythic).
    pub rarity: [[f32; 4]; 6],
    /// Three team affiliation colors (ally, enemy, self).
    pub team: [[f32; 4]; 3],
    /// Three spatial marker colors (friend, foe, objective).
    pub marker: [[f32; 4]; 3],
    /// Interactive prompt accent.
    pub prompt: [f32; 4],
    /// Focused control ring.
    pub focus: [f32; 4],
    /// Active input device glyph set.
    pub input_mode: GameInputMode,
    /// Active colorblind cue set.
    pub colorblind: ColorblindMode,
}

impl Default for GamePalette {
    /// Resolve every game role from the active `crate::theme` at construction,
    /// so game views need no hardcoded RGBA and follow theme switches.
    fn default() -> Self {
        use crate::theme;
        Self {
            surface: theme::surface(),
            surface_elevated: theme::surface_elevated(),
            track: theme::progress_track(),
            text: theme::text(),
            text_muted: theme::text_muted(),
            border: theme::border_strong(),
            health: theme::success(),
            shield: theme::info(),
            stamina: theme::warning(),
            mana: theme::accent(),
            xp: theme::viking_gold(),
            danger: theme::error_color(),
            warning: theme::warning(),
            critical: theme::critical_red(),
            rarity: [
                theme::text_muted(),
                theme::success(),
                theme::info(),
                theme::accent(),
                theme::magenta_liquid(),
                theme::viking_gold(),
            ],
            team: [theme::success(), theme::error_color(), theme::viking_gold()],
            marker: [theme::success(), theme::error_color(), theme::accent()],
            prompt: theme::accent(),
            focus: theme::focus_ring(),
            input_mode: GameInputMode::default(),
            colorblind: ColorblindMode::default(),
        }
    }
}

impl GamePalette {
    /// Override the input device glyph set.
    pub fn with_input_mode(mut self, mode: GameInputMode) -> Self {
        self.input_mode = mode;
        self
    }

    /// Override the colorblind cue set.
    pub fn with_colorblind(mut self, mode: ColorblindMode) -> Self {
        self.colorblind = mode;
        self
    }

    /// Return the glyph paired with the health role.
    pub fn health_glyph(&self) -> &'static str {
        self.colorblind.critical_cues().health_glyph
    }

    /// Return the glyph paired with the shield role.
    pub fn shield_glyph(&self) -> &'static str {
        self.colorblind.critical_cues().shield_glyph
    }

    /// Return the glyph paired with the stamina role.
    pub fn stamina_glyph(&self) -> &'static str {
        "S"
    }

    /// Return the glyph paired with the mana role.
    pub fn mana_glyph(&self) -> &'static str {
        "M"
    }

    /// Return the glyph paired with the XP role.
    pub fn xp_glyph(&self) -> &'static str {
        "XP"
    }

    /// Return the low-resource warning glyph.
    pub fn low_glyph(&self) -> &'static str {
        self.colorblind.critical_cues().low
    }

    /// Return the critical-resource warning glyph.
    pub fn critical_glyph(&self) -> &'static str {
        self.colorblind.critical_cues().critical
    }

    /// Return the non-color affiliation glyph for `team` index 0..3.
    pub fn team_glyph(&self, index: usize) -> &'static str {
        ["A", "E", "@"].get(index).copied().unwrap_or("?")
    }

    /// Return the marker silhouette name for `marker` index 0..3.
    pub fn marker_glyph(&self, index: usize) -> &'static str {
        ["circle", "triangle", "diamond"]
            .get(index)
            .copied()
            .unwrap_or("none")
    }

    /// Return the number of border dots encoding a rarity tier (0..5).
    pub fn rarity_dots(&self, tier: usize) -> usize {
        tier.min(5)
    }
}

/// Minimum legible HUD text size for 10-foot readability.
pub fn hud_text_size() -> f32 {
    14.0
}
