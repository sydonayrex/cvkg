//! Inventory widgets: item tiles, inventory grid and anchored compare tooltip.
//!
//! Rarity is encoded by both a themed border color and a 0–5 dot pattern, so
//! every tier remains distinguishable in all [`crate::ColorblindMode`] variants.
//! Drag start and drop are host-driven callbacks; no drag loop or item database
//! lives inside CVKG. All rects and glyphs stay inside the supplied bounds and
//! text is at least 10px for 10-foot readability.
//!
//! Visual language: layered rarity frames, chamfered corner brackets, corner
//! rivets, patterned scrap/mythic backdrops, equipment/paper-doll crests and
//! measured alignment on the shared [`hud_layout`] grid.

use crate::{
    game::{GamePalette, hud_layout, hud_text_size},
    theme,
};
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::{
    Arc,
    atomic::{AtomicIsize, Ordering},
};

/// Interaction and lifecycle state of an [`ItemTile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ItemState {
    /// Unfilled inventory slot.
    Empty,
    /// Occupied slot at rest.
    #[default]
    Occupied,
    /// Pointer is over the tile.
    Hovered,
    /// Tile is selected for inspection or action.
    Selected,
    /// Tile is currently being dragged.
    Dragging,
    /// Item is equipped on the player.
    Equipped,
    /// Newly acquired item awaiting acknowledgement.
    New,
    /// Item has no remaining durability and cannot be used.
    Broken,
}

impl ItemState {
    /// Return a unique non-color glyph cue for this state.
    ///
    /// Eight distinct glyphs guarantee state never depends on border hue alone.
    pub fn cue_glyph(self) -> &'static str {
        match self {
            Self::Empty => ".",
            Self::Occupied => "O",
            Self::Hovered => "^",
            Self::Selected => "+",
            Self::Dragging => "~",
            Self::Equipped => "E",
            Self::New => "N",
            Self::Broken => "X",
        }
    }

    /// Return a short uppercase state tag rendered beside the glyph cue.
    pub fn state_tag(self) -> &'static str {
        match self {
            Self::Empty => "EMP",
            Self::Occupied => "",
            Self::Hovered => "HOV",
            Self::Selected => "SEL",
            Self::Dragging => "DRG",
            Self::Equipped => "EQP",
            Self::New => "NEW",
            Self::Broken => "BRK",
        }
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
        let candidate = format!("{ch}…");
        if renderer.measure_text(&candidate, size).0 > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".to_string()
    } else {
        out.push('…');
        out
    }
}

/// Draw chamfered corner brackets around `rect` (SoftwareRenderer-safe).
fn chamfer_brackets(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.22).min(rect.height * 0.22);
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

/// Draw the 0–5 rarity dots and layered frame reinforcement for a tier.
fn draw_rarity_cues(
    renderer: &mut dyn Renderer,
    rect: Rect,
    tier: usize,
    color: [f32; 4],
    state: ItemState,
    palette: &GamePalette,
) {
    if state == ItemState::Empty || tier == 0 {
        return;
    }
    let dots = tier.min(5);
    let dot = 5.0;
    let gap = 2.0;
    let start_x = rect.x + hud_layout::PAD;
    let y = rect.y + 4.0;
    for i in 0..dots {
        renderer.fill_ellipse(
            Rect {
                x: start_x + i as f32 * (dot + gap),
                y,
                width: dot,
                height: dot,
            },
            color,
        );
    }
    if tier >= 2 {
        let inset = Rect {
            x: rect.x + 3.0,
            y: rect.y + 3.0,
            width: (rect.width - 6.0).max(1.0),
            height: (rect.height - 6.0).max(1.0),
        };
        renderer.stroke_rounded_rect(inset, 4.0, theme::with_alpha(color, 0.75), 1.0);
    }
    if tier >= 4 {
        chamfer_brackets(renderer, rect, color, 8.0, 1.5);
        let inner = Rect {
            x: rect.x + 6.0,
            y: rect.y + 6.0,
            width: (rect.width - 12.0).max(1.0),
            height: (rect.height - 12.0).max(1.0),
        };
        renderer.stroke_rounded_rect(inner, 3.0, theme::with_alpha(color, 0.55), 1.0);
    }
    // Corner rivets on the framed tiers.
    if tier >= 3 {
        for (rx, ry) in [
            (rect.x + 5.0, rect.y + rect.height - 5.0),
            (rect.x + rect.width - 5.0, rect.y + rect.height - 5.0),
        ] {
            renderer.fill_ellipse(
                Rect {
                    x: rx - 1.5,
                    y: ry - 1.5,
                    width: 3.0,
                    height: 3.0,
                },
                color,
            );
        }
    }
    let _ = palette;
}

/// Patterned backdrop that encodes rarity by geometry, not only hue.
fn draw_tile_pattern(
    renderer: &mut dyn Renderer,
    rect: Rect,
    tier: usize,
    color: [f32; 4],
    palette: &GamePalette,
) {
    let band = Rect {
        x: rect.x + 4.0,
        y: rect.y + 14.0,
        width: (rect.width - 8.0).max(4.0),
        height: (rect.height * 0.36).max(10.0),
    };
    if tier >= 4 {
        // Mythic: radial star rays with a bright central crest halo.
        let cx = band.x + band.width * 0.5;
        let cy = band.y + band.height * 0.5;
        for i in 0..8 {
            let a = i as f32 * std::f32::consts::TAU / 8.0;
            let r = band.width.min(band.height) * 0.42;
            renderer.draw_line(
                cx,
                cy,
                cx + a.cos() * r,
                cy + a.sin() * r,
                theme::with_alpha(color, 0.35),
                1.0,
            );
        }
        renderer.stroke_ellipse(
            Rect {
                x: cx - 9.0,
                y: cy - 9.0,
                width: 18.0,
                height: 18.0,
            },
            theme::with_alpha(color, 0.35),
            1.0,
        );
    } else if tier >= 2 {
        // Scrap/rare: diagonal hatch strips.
        let mut x = band.x;
        while x < band.x + band.width {
            renderer.draw_line(
                x,
                band.y + band.height,
                (x + band.height * 0.6).min(band.x + band.width),
                band.y,
                theme::with_alpha(color, 0.28),
                1.0,
            );
            x += 9.0;
        }
    } else {
        // Common: quiet horizontal scanlines.
        let mut y = band.y + 3.0;
        while y < band.y + band.height {
            renderer.draw_line(
                band.x,
                y,
                band.x + band.width,
                y,
                theme::with_alpha(palette.border, 0.22),
                1.0,
            );
            y += 6.0;
        }
    }
}

/// Draw a compact labeled bar (weight or durability) inside `row`.
fn draw_stat_bar(
    renderer: &mut dyn Renderer,
    row: Rect,
    ratio: f32,
    glyph: &str,
    color: [f32; 4],
    palette: &GamePalette,
    broken: bool,
) {
    let label_w = 14.0;
    let label_rect = Rect {
        x: row.x,
        y: row.y,
        width: label_w,
        height: row.height,
    };
    renderer.draw_text_raw(
        glyph,
        label_rect.x,
        text_baseline(
            row.y + (row.height - hud_layout::MIN_GLYPH) * 0.5,
            hud_layout::MIN_GLYPH,
        ),
        hud_layout::MIN_GLYPH,
        palette.text_muted,
    );
    let track = Rect {
        x: row.x + label_w,
        y: row.y + 3.0,
        width: (row.width - label_w).max(4.0),
        height: 5.0,
    };
    renderer.fill_rect(track, palette.track);
    let fill_w = track.width * ratio.clamp(0.0, 1.0);
    if fill_w > 0.5 {
        renderer.fill_rect(
            Rect {
                x: track.x,
                y: track.y,
                width: fill_w,
                height: track.height,
            },
            color,
        );
    }
    if broken {
        let mut x = track.x + 3.0;
        while x < track.x + track.width - 1.0 {
            renderer.draw_line(
                x,
                track.y,
                (x - 4.0).max(track.x),
                track.y + track.height,
                palette.critical,
                1.5,
            );
            x += 8.0;
        }
    }
}

/// Interactive [`View`] for one inventory slot with rarity, stack and bars.
#[derive(Clone)]
pub struct ItemTile {
    /// Zero-based slot index reported to drag callbacks.
    pub slot_index: usize,
    /// Item display name announced to assistive tech and drawn on the tile.
    pub name: String,
    /// Short center icon glyph.
    pub glyph: String,
    /// Rarity tier 0..6 (common → mythic); clamped to 0..5 for border cues.
    pub rarity: usize,
    /// Current stack count.
    pub stack: usize,
    /// Maximum stack size (0 hides the stack counter).
    pub stack_max: usize,
    /// Current carried weight.
    pub weight: f32,
    /// Maximum carry weight used to scale the weight bar.
    pub weight_max: f32,
    /// Remaining durability.
    pub durability: f32,
    /// Maximum durability used to scale the durability bar.
    pub durability_max: f32,
    /// Interaction/lifecycle state.
    pub state: ItemState,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl ItemTile {
    /// Create an item tile at `slot_index` with `name` and center `glyph`.
    pub fn new(slot_index: usize, name: impl Into<String>, glyph: impl Into<String>) -> Self {
        Self {
            slot_index,
            name: name.into(),
            glyph: glyph.into(),
            rarity: 0,
            stack: 0,
            stack_max: 0,
            weight: 0.0,
            weight_max: 10.0,
            durability: 0.0,
            durability_max: 0.0,
            state: ItemState::Occupied,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the rarity tier (0..6, clamped to 0..5 for dots and color).
    pub fn rarity(mut self, tier: usize) -> Self {
        self.rarity = tier.min(5);
        self
    }

    /// Set current stack count and maximum stack size.
    pub fn stack(mut self, current: usize, max: usize) -> Self {
        self.stack = current;
        self.stack_max = max;
        self
    }

    /// Set current and maximum carried weight.
    pub fn weight(mut self, current: f32, max: f32) -> Self {
        self.weight = current.max(0.0);
        self.weight_max = max.max(0.001);
        self
    }

    /// Set remaining and maximum durability.
    pub fn durability(mut self, current: f32, max: f32) -> Self {
        self.durability = current.max(0.0);
        self.durability_max = max.max(0.0);
        self
    }

    /// Set the interaction/lifecycle state.
    pub fn state(mut self, state: ItemState) -> Self {
        self.state = state;
        self
    }

    /// Number of border dots encoding this tile's rarity tier (0..5).
    pub fn rarity_dots(&self) -> usize {
        if self.state == ItemState::Empty {
            0
        } else {
            self.palette.rarity_dots(self.rarity)
        }
    }

    /// Themed border color for this tile's rarity tier.
    pub fn rarity_border_color(&self) -> [f32; 4] {
        self.palette.rarity[self.rarity.min(5)]
    }

    /// Non-color glyph cue for the current state.
    pub fn state_cue(&self) -> &'static str {
        self.state.cue_glyph()
    }

    /// Stack counter text, or an empty string when stacking is disabled.
    pub fn stack_text(&self) -> String {
        if self.stack_max > 1 {
            format!("{}/{}", self.stack, self.stack_max)
        } else {
            String::new()
        }
    }

    /// Weight fill ratio in `[0, 1]`.
    pub fn weight_ratio(&self) -> f32 {
        (self.weight / self.weight_max).clamp(0.0, 1.0)
    }

    /// Durability fill ratio in `[0, 1]`; zero when the item has no durability.
    pub fn durability_ratio(&self) -> f32 {
        if self.durability_max <= 0.0 {
            0.0
        } else {
            (self.durability / self.durability_max).clamp(0.0, 1.0)
        }
    }
}

impl View for ItemTile {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y(
            "button",
            &format!(
                "{} ({}): {} {}",
                self.name,
                self.slot_index,
                self.state.cue_glyph(),
                self.state.state_tag()
            ),
        );
        let p = &self.palette;
        let empty = self.state == ItemState::Empty;
        let rarity_color = self.rarity_border_color();
        let border = match self.state {
            ItemState::Empty => p.text_muted,
            ItemState::Broken => p.critical,
            _ => rarity_color,
        };
        let stroke_w = if self.rarity >= 4 { 2.0 } else { 1.5 };

        // Layered tile shell: dark recessed well + subtle top sheen + border.
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: (rect.height - 4.0).max(1.0),
            },
            4.0,
            p.surface,
        );
        renderer.draw_linear_gradient(
            Rect {
                x: rect.x + 2.0,
                y: rect.y + 2.0,
                width: (rect.width - 4.0).max(1.0),
                height: 12.0,
            },
            theme::with_alpha(rarity_color, 0.20),
            theme::with_alpha(rarity_color, 0.0),
            0.0,
        );
        if empty {
            let inset = Rect {
                x: rect.x + 4.0,
                y: rect.y + 4.0,
                width: (rect.width - 8.0).max(1.0),
                height: (rect.height - 8.0).max(1.0),
            };
            let mut x = inset.x;
            while x < inset.x + inset.width {
                renderer.draw_line(
                    x,
                    inset.y,
                    (x + 6.0).min(inset.x + inset.width),
                    inset.y,
                    border,
                    1.5,
                );
                renderer.draw_line(
                    x,
                    inset.y + inset.height,
                    (x + 6.0).min(inset.x + inset.width),
                    inset.y + inset.height,
                    border,
                    1.5,
                );
                x += 11.0;
            }
            let mut y = inset.y;
            while y < inset.y + inset.height {
                renderer.draw_line(
                    inset.x,
                    y,
                    inset.x,
                    (y + 6.0).min(inset.y + inset.height),
                    border,
                    1.5,
                );
                renderer.draw_line(
                    inset.x + inset.width,
                    y,
                    inset.x + inset.width,
                    (y + 6.0).min(inset.y + inset.height),
                    border,
                    1.5,
                );
                y += 11.0;
            }
            let dot = ".";
            let dx = hud_layout::center_x(renderer, rect, dot, 14.0);
            renderer.draw_text_raw(
                dot,
                dx,
                hud_layout::center_y(rect, 14.0),
                14.0,
                p.text_muted,
            );
            return;
        }
        renderer.stroke_rounded_rect(rect, 6.0, border, stroke_w);
        draw_tile_pattern(renderer, rect, self.rarity, rarity_color, p);
        draw_rarity_cues(renderer, rect, self.rarity, rarity_color, self.state, p);

        // Interaction halo + equipped paper-doll crest brackets.
        match self.state {
            ItemState::Selected | ItemState::Hovered | ItemState::Dragging => {
                let halo = Rect {
                    x: rect.x - 2.0,
                    y: rect.y - 2.0,
                    width: rect.width + 4.0,
                    height: rect.height + 4.0,
                };
                renderer.stroke_rounded_rect(halo, 8.0, p.focus, 2.0);
            }
            ItemState::Equipped | ItemState::New => {
                let halo = Rect {
                    x: rect.x - 2.0,
                    y: rect.y - 2.0,
                    width: rect.width + 4.0,
                    height: rect.height + 4.0,
                };
                renderer.stroke_rounded_rect(halo, 8.0, p.prompt, 2.0);
                chamfer_brackets(renderer, halo, p.prompt, 10.0, 1.5);
            }
            _ => {}
        }

        // State cue badge top-right; measured width keeps it inside the frame.
        let badge = Rect {
            x: rect.x + rect.width - 20.0,
            y: rect.y + 4.0,
            width: 16.0,
            height: 15.0,
        };
        renderer.fill_rounded_rect(badge, 3.0, theme::with_alpha(p.track, 0.95));
        renderer.stroke_rounded_rect(badge, 3.0, theme::with_alpha(border, 0.7), 1.0);
        let cue = self.state.cue_glyph();
        let cue_x = hud_layout::center_x(renderer, badge, cue, 11.0);
        renderer.draw_text_raw(
            cue,
            cue_x,
            hud_layout::center_y(badge, 11.0),
            11.0,
            if self.state == ItemState::Broken {
                p.critical
            } else if self.state == ItemState::New || self.state == ItemState::Equipped {
                p.prompt
            } else {
                p.text
            },
        );

        // Center icon glyph inside an inset medallion, independent of the text rows.
        let med_size = (rect.height * 0.32).clamp(16.0, 30.0);
        let medallion = Rect {
            x: rect.x + (rect.width - med_size) * 0.5,
            y: rect.y + 15.0,
            width: med_size,
            height: med_size,
        };
        renderer.fill_rounded_rect(medallion, 4.0, theme::with_alpha(rarity_color, 0.14));
        renderer.stroke_rounded_rect(medallion, 4.0, theme::with_alpha(rarity_color, 0.55), 1.0);
        let glyph_size = hud_text_size();
        let gx = hud_layout::center_x(renderer, medallion, &self.glyph, glyph_size);
        renderer.draw_text_raw(
            &self.glyph,
            gx,
            hud_layout::center_y(medallion, glyph_size),
            glyph_size,
            if self.state == ItemState::Broken {
                p.text_muted
            } else {
                p.text
            },
        );

        // Stack count shares the name row on the right; name truncates to clear it.
        let stack = self.stack_text();
        let stack_badge = if stack.is_empty() {
            None
        } else {
            Some(Rect {
                x: rect.x + rect.width - 36.0,
                y: medallion.y + medallion.height + 4.0,
                width: 32.0,
                height: 14.0,
            })
        };
        let name_size = hud_layout::MIN_GLYPH;
        let name_x = rect.x + 5.0;
        let name_y = medallion.y + medallion.height + 5.0;
        let name_max = stack_badge
            .map(|b| b.x - name_x - hud_layout::GAP)
            .unwrap_or(rect.width - 10.0)
            .max(10.0);
        let name = truncate(renderer, &self.name, name_size, name_max);
        renderer.draw_text_raw(
            &name,
            name_x,
            text_baseline(name_y, name_size),
            name_size,
            p.text,
        );
        if let Some(badge) = stack_badge {
            renderer.fill_rounded_rect(badge, 3.0, theme::with_alpha(p.track, 0.95));
            renderer.stroke_rounded_rect(badge, 3.0, theme::with_alpha(p.xp, 0.6), 1.0);
            let sx = hud_layout::center_x(renderer, badge, &stack, hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                &stack,
                sx,
                hud_layout::center_y(badge, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.xp,
            );
        }

        // Weight and durability bars on the bottom rows.
        let bar_x = rect.x + 5.0;
        let bar_w = rect.width - 10.0;
        if rect.height >= 60.0 {
            draw_stat_bar(
                renderer,
                Rect {
                    x: bar_x,
                    y: rect.y + rect.height - 30.0,
                    width: bar_w,
                    height: 10.0,
                },
                self.weight_ratio(),
                "W",
                p.stamina,
                p,
                false,
            );
            draw_stat_bar(
                renderer,
                Rect {
                    x: bar_x,
                    y: rect.y + rect.height - 17.0,
                    width: bar_w,
                    height: 10.0,
                },
                self.durability_ratio(),
                "D",
                if self.state == ItemState::Broken || self.durability_ratio() <= 0.25 {
                    p.danger
                } else {
                    p.health
                },
                p,
                self.state == ItemState::Broken,
            );
        }

        if self.state == ItemState::Dragging {
            let mut x = rect.x + 6.0;
            while x < rect.x + rect.width - 4.0 {
                renderer.draw_line(
                    x,
                    rect.y + rect.height - 4.0,
                    (x + 12.0).min(rect.x + rect.width - 2.0),
                    rect.y + rect.height - 16.0,
                    p.focus,
                    1.5,
                );
                x += 14.0;
            }
        }
    }
}

/// Interactive [`View`] arranging [`ItemTile`]s in a fixed `columns` x `rows` grid.
///
/// A single `dragstart`/`dragend` handler pair maps pointer coordinates onto
/// cells and reports `(from, to)` slot indices to host callbacks.
#[derive(Clone)]
pub struct InventoryGrid {
    /// Explicit item tiles; omitted cells render as empty slots.
    pub tiles: Vec<ItemTile>,
    /// Number of columns in the grid.
    pub columns: usize,
    /// Number of rows in the grid.
    pub rows: usize,
    /// Host callback invoked with the source slot index when a drag begins.
    pub on_drag_start: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Host callback invoked with `(source, target)` when a drag ends.
    pub on_drop: Option<Arc<dyn Fn(usize, usize) + Send + Sync>>,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
    /// Index of the slot currently being dragged, shared by render handler clones.
    drag_source: Arc<AtomicIsize>,
}

impl InventoryGrid {
    /// Create a grid with `columns` x `rows` cells populated from `tiles`.
    pub fn new(tiles: Vec<ItemTile>, columns: usize, rows: usize) -> Self {
        Self {
            tiles,
            columns: columns.max(1),
            rows: rows.max(1),
            on_drag_start: None,
            on_drop: None,
            palette: GamePalette::default(),
            drag_source: Arc::new(AtomicIsize::new(-1)),
        }
    }

    /// Attach a palette (also propagated to rendered slots).
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Wire a host callback for drag initiation.
    pub fn on_drag_start(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_drag_start = Some(Arc::new(callback));
        self
    }

    /// Wire a host callback for drag completion with source and target indices.
    pub fn on_drop(mut self, callback: impl Fn(usize, usize) + Send + Sync + 'static) -> Self {
        self.on_drop = Some(Arc::new(callback));
        self
    }

    /// Total number of cells in the grid.
    pub fn slot_count(&self) -> usize {
        self.columns * self.rows
    }

    /// Resolve a pointer position to a cell index, or `None` outside the grid.
    fn cell_at(&self, rect: Rect, x: f32, y: f32) -> Option<usize> {
        if x < rect.x || x > rect.x + rect.width || y < rect.y || y > rect.y + rect.height {
            return None;
        }
        let col = ((x - rect.x) / (rect.width / self.columns as f32)) as usize;
        let row = ((y - rect.y) / (rect.height / self.rows as f32)) as usize;
        let idx = row * self.columns + col;
        (idx < self.slot_count()).then_some(idx)
    }
}

impl View for InventoryGrid {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        renderer.register_a11y("grid", "Inventory grid");
        let p = &self.palette;
        // Layered panel frame with chamfer brackets and header band.
        renderer.fill_rounded_rect(rect, 8.0, p.surface);
        renderer.stroke_rounded_rect(rect, 8.0, p.border, 1.5);
        chamfer_brackets(renderer, rect, p.prompt, 10.0, 1.5);
        let header = Rect {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            width: (rect.width - 4.0).max(4.0),
            height: hud_layout::HEADER_H,
        };
        renderer.draw_linear_gradient(
            header,
            theme::with_alpha(p.prompt, 0.16),
            theme::with_alpha(p.prompt, 0.02),
            0.0,
        );
        renderer.draw_line(
            rect.x + 4.0,
            header.y + header.height,
            rect.x + rect.width - 4.0,
            header.y + header.height,
            theme::with_alpha(p.border, 0.8),
            1.0,
        );
        let title = "PACK // SLOTS";
        renderer.draw_text_raw(
            title,
            rect.x + hud_layout::PAD,
            text_baseline(header.y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );
        let count = format!(
            "{}/{}",
            self.tiles
                .iter()
                .filter(|t| t.state != ItemState::Empty)
                .count(),
            self.slot_count()
        );
        let cx = hud_layout::right_x(
            renderer,
            rect,
            &count,
            hud_layout::MIN_GLYPH,
            hud_layout::PAD,
        );
        renderer.draw_text_raw(
            &count,
            cx,
            text_baseline(header.y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.xp,
        );

        let grid = Rect {
            x: rect.x + hud_layout::PAD,
            y: header.y + header.height + hud_layout::GAP,
            width: (rect.width - hud_layout::PAD * 2.0).max(20.0),
            height: (rect.height - header.height - hud_layout::PAD * 2.0 - hud_layout::GAP)
                .max(20.0),
        };
        let cols = self.columns as f32;
        let rows = self.rows as f32;
        let gap = hud_layout::GAP;
        let cell_w = (grid.width - gap * (cols - 1.0)) / cols;
        let cell_h = (grid.height - gap * (rows - 1.0)) / rows;
        let mut cells = Vec::with_capacity(self.slot_count());

        for idx in 0..self.slot_count() {
            let col = idx % self.columns;
            let row = idx / self.columns;
            let cell = Rect {
                x: grid.x + col as f32 * (cell_w + gap),
                y: grid.y + row as f32 * (cell_h + gap),
                width: cell_w.max(20.0),
                height: cell_h.max(20.0),
            };
            cells.push(cell);
            let mut tile = self
                .tiles
                .iter()
                .find(|t| t.slot_index == idx)
                .cloned()
                .unwrap_or_else(|| ItemTile::new(idx, "Empty", "").state(ItemState::Empty));
            tile.slot_index = idx;
            tile.palette = self.palette.clone();
            tile.render(renderer, cell);
        }

        if let Some(cb) = &self.on_drag_start {
            let cb = cb.clone();
            let source = self.drag_source.clone();
            let grid_view = self.clone();
            let hit = rect.offset(world_origin.x, world_origin.y);
            renderer.register_handler(
                "dragstart",
                Arc::new(move |event: Event| {
                    if let Event::DragStart { x, y, .. } = event
                        && let Some(idx) = grid_view.cell_at(hit, x, y)
                    {
                        source.store(idx as isize, Ordering::SeqCst);
                        (cb)(idx);
                    }
                }),
            );
        }
        if let Some(cb) = &self.on_drop {
            let cb = cb.clone();
            let source = self.drag_source.clone();
            let grid_view = self.clone();
            let hit = rect.offset(world_origin.x, world_origin.y);
            renderer.register_handler(
                "dragend",
                Arc::new(move |event: Event| {
                    if let Event::DragEnd { x, y, .. } = event {
                        let from = source.swap(-1, Ordering::SeqCst);
                        if from >= 0
                            && let Some(to) = grid_view.cell_at(hit, x, y)
                        {
                            (cb)(from as usize, to);
                        }
                    }
                }),
            );
        }
    }
}

/// Display-only [`View`] comparing two items with an anchor-linked pointer.
#[derive(Clone)]
pub struct CompareTooltip {
    /// Name of the currently held or hovered item.
    pub left_name: String,
    /// Name of the equipped or comparison item.
    pub right_name: String,
    /// Label/value pairs shown in the left column.
    pub left_stats: Vec<(String, String)>,
    /// Label/value pairs shown in the right column.
    pub right_stats: Vec<(String, String)>,
    /// Anchor rect of the tile that triggered the comparison.
    pub anchor: Rect,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl CompareTooltip {
    /// Create a comparison tooltip for `left_name` vs. `right_name`.
    pub fn new(left_name: impl Into<String>, right_name: impl Into<String>) -> Self {
        Self {
            left_name: left_name.into(),
            right_name: right_name.into(),
            left_stats: Vec::new(),
            right_stats: Vec::new(),
            anchor: Rect::new(0.0, 0.0, 0.0, 0.0),
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Add a labeled stat to the left (candidate) column.
    pub fn left_stat(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.left_stats.push((label.into(), value.into()));
        self
    }

    /// Add a labeled stat to the right (comparison) column.
    pub fn right_stat(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.right_stats.push((label.into(), value.into()));
        self
    }

    /// Set the rect of the tile that owns this tooltip.
    pub fn anchor(mut self, anchor: Rect) -> Self {
        self.anchor = anchor;
        self
    }

    /// Return the anchor rect.
    pub fn anchor_rect(&self) -> Rect {
        self.anchor
    }

    /// Compute a frame-clamped tooltip rect adjacent to the anchor.
    pub fn anchored_rect(&self, frame_w: f32, frame_h: f32) -> Rect {
        let w = 220.0_f32.min(frame_w.max(40.0));
        let h = 140.0_f32.min(frame_h.max(40.0));
        let gap = 8.0;
        let mut x = self.anchor.x + self.anchor.width + gap;
        if x + w > frame_w {
            x = self.anchor.x - w - gap;
        }
        let y = self.anchor.y;
        Rect {
            x: x.clamp(0.0, (frame_w - w).max(0.0)),
            y: y.clamp(0.0, (frame_h - h).max(0.0)),
            width: w,
            height: h,
        }
    }
}

impl View for CompareTooltip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("tooltip", "Item comparison");
        let p = &self.palette;
        renderer.fill_rounded_rect(rect, 8.0, p.surface_elevated);
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x + 3.0,
                y: rect.y + 3.0,
                width: (rect.width - 6.0).max(1.0),
                height: (rect.height - 6.0).max(1.0),
            },
            6.0,
            p.surface,
        );
        renderer.stroke_rounded_rect(rect, 8.0, p.focus, 2.0);
        chamfer_brackets(renderer, rect, p.prompt, 12.0, 1.5);
        for (rx, ry) in [
            (rect.x + 7.0, rect.y + 7.0),
            (rect.x + rect.width - 7.0, rect.y + 7.0),
            (rect.x + 7.0, rect.y + rect.height - 7.0),
            (rect.x + rect.width - 7.0, rect.y + rect.height - 7.0),
        ] {
            renderer.fill_ellipse(
                Rect {
                    x: rx - 1.5,
                    y: ry - 1.5,
                    width: 3.0,
                    height: 3.0,
                },
                theme::with_alpha(p.prompt, 0.8),
            );
        }

        // Connector from the anchor edge toward this tooltip, with a diamond pin.
        if self.anchor.width > 0.0 && self.anchor.height > 0.0 {
            let anchor_cy = self.anchor.y + self.anchor.height * 0.5;
            let from_x = (self.anchor.x + self.anchor.width).min(rect.x);
            let to_x = rect.x.max(from_x);
            renderer.draw_line(from_x, anchor_cy, to_x, anchor_cy, p.prompt, 2.0);
            renderer.draw_line(
                from_x,
                anchor_cy - 4.0,
                from_x + 4.0,
                anchor_cy,
                p.prompt,
                1.5,
            );
            renderer.draw_line(
                from_x + 4.0,
                anchor_cy,
                from_x,
                anchor_cy + 4.0,
                p.prompt,
                1.5,
            );
            renderer.draw_line(
                from_x,
                anchor_cy + 4.0,
                from_x - 4.0,
                anchor_cy,
                p.prompt,
                1.5,
            );
            renderer.draw_line(
                from_x - 4.0,
                anchor_cy,
                from_x,
                anchor_cy - 4.0,
                p.prompt,
                1.5,
            );
        }

        let header = Rect {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            width: (rect.width - 4.0).max(4.0),
            height: hud_layout::HEADER_H + 6.0,
        };
        renderer.draw_linear_gradient(
            header,
            theme::with_alpha(p.prompt, 0.14),
            theme::with_alpha(p.prompt, 0.0),
            0.0,
        );
        let col_w = (rect.width - hud_layout::PAD * 2.0 - hud_layout::GAP) * 0.5;
        let left_x = rect.x + hud_layout::PAD;
        let divider_x = left_x + col_w + hud_layout::GAP * 0.5;
        let right_x = divider_x + hud_layout::GAP;
        let col_rect = Rect {
            x: left_x,
            y: header.y,
            width: col_w,
            height: header.height,
        };
        let left_name = truncate(renderer, &self.left_name, hud_text_size(), col_rect.width);
        let right_name = truncate(renderer, &self.right_name, hud_text_size(), col_rect.width);
        renderer.draw_text_raw(
            &left_name,
            left_x,
            text_baseline(header.y + 5.0, hud_text_size()),
            hud_text_size(),
            p.text,
        );
        renderer.draw_text_raw(
            &right_name,
            right_x,
            text_baseline(header.y + 5.0, hud_text_size()),
            hud_text_size(),
            p.prompt,
        );
        renderer.draw_line(
            left_x,
            header.y + header.height,
            rect.x + rect.width - hud_layout::PAD,
            header.y + header.height,
            p.border,
            1.0,
        );
        renderer.draw_line(
            divider_x,
            header.y + 4.0,
            divider_x,
            rect.y + rect.height - 28.0,
            theme::with_alpha(p.border, 0.8),
            1.0,
        );

        renderer.draw_text_raw(
            "HELD",
            left_x,
            text_baseline(header.y + header.height + 5.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );
        renderer.draw_text_raw(
            "EQUIPPED",
            right_x,
            text_baseline(header.y + header.height + 5.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );
        let rows = self.left_stats.len().max(self.right_stats.len()).min(5);
        for i in 0..rows {
            let y = header.y + header.height + 22.0 + i as f32 * 20.0;
            if i > 0 {
                renderer.draw_line(
                    left_x,
                    y - 5.0,
                    rect.x + rect.width - hud_layout::PAD,
                    y - 5.0,
                    theme::with_alpha(p.border, 0.35),
                    1.0,
                );
            }
            if let Some((label, value)) = self.left_stats.get(i) {
                let line = truncate(renderer, &format!("{} {}", label, value), 12.0, col_w);
                renderer.draw_text_raw(&line, left_x, text_baseline(y, 12.0), 12.0, p.text);
            }
            if let Some((label, value)) = self.right_stats.get(i) {
                let line = truncate(renderer, &format!("{} {}", label, value), 12.0, col_w);
                renderer.draw_text_raw(&line, right_x, text_baseline(y, 12.0), 12.0, p.prompt);
            }
        }

        // Footer separator + input-bound hint.
        let footer_y = rect.y + rect.height - 24.0;
        renderer.draw_line(
            left_x,
            footer_y,
            rect.x + rect.width - hud_layout::PAD,
            footer_y,
            theme::with_alpha(p.border, 0.7),
            1.0,
        );
        let hint = format!("[{}] {}", p.input_mode.activate_glyph(), "compare");
        renderer.draw_text_raw(
            &hint,
            left_x,
            text_baseline(footer_y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );
    }
}
