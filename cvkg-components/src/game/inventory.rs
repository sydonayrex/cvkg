//! Inventory widgets: item tiles, inventory grid and anchored compare tooltip.
//!
//! Rarity is encoded by both a themed border color and a 0–5 dot pattern, so
//! every tier remains distinguishable in all [`crate::ColorblindMode`] variants.
//! Drag start and drop are host-driven callbacks; no drag loop or item database
//! lives inside CVKG. All rects and glyphs stay inside the supplied bounds and
//! text is at least 10px for 10-foot readability.

use crate::game::{GamePalette, hud_text_size};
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
///
/// `cvkg_runic_text` shapes text with a small half-leading baseline offset;
/// subtracting it aligns glyphs to layout rows.
fn text_baseline(desired_top: f32, size: f32) -> f32 {
    desired_top - size * 0.25
}

/// Draw the 0–5 rarity dots and border-style reinforcement for a tier.
///
/// Higher rarities add more dots and an extra inset stroke so the tier can be
/// counted even when all hues collapse to one luminance.
fn draw_rarity_cues(
    renderer: &mut dyn Renderer,
    rect: Rect,
    tier: usize,
    color: [f32; 4],
    state: ItemState,
) {
    if state == ItemState::Empty || tier == 0 {
        return;
    }
    let dots = tier.min(5);
    let dot = 6.0;
    let gap = 2.0;
    let start_x = rect.x + 6.0;
    let y = rect.y + 5.0;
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
            x: rect.x + 2.5,
            y: rect.y + 2.5,
            width: (rect.width - 5.0).max(1.0),
            height: (rect.height - 5.0).max(1.0),
        };
        renderer.stroke_rounded_rect(inset, 4.0, color, 1.0);
    }
    if tier >= 4 {
        let inner = Rect {
            x: rect.x + 5.0,
            y: rect.y + 5.0,
            width: (rect.width - 10.0).max(1.0),
            height: (rect.height - 10.0).max(1.0),
        };
        renderer.stroke_rounded_rect(inner, 3.0, color, 1.0);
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
    renderer.draw_text_raw(
        glyph,
        row.x,
        text_baseline(row.y + 1.0, 10.0),
        10.0,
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
        // Rarity always owns the primary border so the six tiers remain visible;
        // interaction states add an outer ring and a distinct glyph badge.
        let border = match self.state {
            ItemState::Empty => p.text_muted,
            ItemState::Broken => p.critical,
            _ => rarity_color,
        };
        let stroke_w = if self.rarity >= 4 { 2.5 } else { 1.5 };

        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        if empty {
            // Dashed outline marks an unfilled slot without a rarity border.
            let inset = Rect {
                x: rect.x + 3.0,
                y: rect.y + 3.0,
                width: (rect.width - 6.0).max(1.0),
                height: (rect.height - 6.0).max(1.0),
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
            renderer.draw_text_raw(
                self.state.cue_glyph(),
                rect.x + rect.width * 0.5 - 4.0,
                text_baseline(rect.y + rect.height * 0.5 - 7.0, 14.0),
                14.0,
                p.text_muted,
            );
            return;
        }
        renderer.stroke_rounded_rect(rect, 6.0, border, stroke_w);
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
            }
            _ => {}
        }
        draw_rarity_cues(renderer, rect, self.rarity, rarity_color, self.state);

        // State cue badge in the top-right corner.
        let badge = Rect {
            x: rect.x + rect.width - 20.0,
            y: rect.y + 4.0,
            width: 16.0,
            height: 15.0,
        };
        renderer.fill_rounded_rect(badge, 3.0, p.track);
        renderer.draw_text_raw(
            self.state.cue_glyph(),
            badge.x + 4.0,
            text_baseline(badge.y + 2.0, 11.0),
            11.0,
            if self.state == ItemState::Broken {
                p.critical
            } else if self.state == ItemState::New || self.state == ItemState::Equipped {
                p.prompt
            } else {
                p.text
            },
        );

        // Center item glyph.
        let glyph_size = hud_text_size() + 4.0;
        let (gw, _) = renderer.measure_text(&self.glyph, glyph_size);
        renderer.draw_text_raw(
            &self.glyph,
            rect.x + (rect.width - gw) * 0.5,
            text_baseline(rect.y + rect.height * 0.25, glyph_size),
            glyph_size,
            if self.state == ItemState::Broken {
                p.text_muted
            } else {
                p.text
            },
        );

        // Item name occupies the full tile width on its own row.
        let name_size = 10.0;
        let name_y = rect.y + rect.height * 0.52;
        let max_chars = ((rect.width - 8.0) / (name_size * 0.55))
            .floor()
            .max(1.0) as usize;
        let name: String = self.name.chars().take(max_chars).collect();
        renderer.draw_text_raw(
            &name,
            rect.x + 4.0,
            text_baseline(name_y, name_size),
            name_size,
            p.text,
        );

        // Weight and durability bars on the bottom rows.
        let bar_x = rect.x + 4.0;
        let bar_w = rect.width - 8.0;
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

        // Stack count in its own badge under the state cue, clear of the name.
        let stack = self.stack_text();
        if !stack.is_empty() {
            let badge = Rect {
                x: rect.x + rect.width - 30.0,
                y: rect.y + 21.0,
                width: 26.0,
                height: 14.0,
            };
            renderer.fill_rounded_rect(badge, 3.0, p.track);
            renderer.draw_text_raw(
                &stack,
                badge.x + 2.0,
                text_baseline(badge.y + 2.0, 10.0),
                10.0,
                p.xp,
            );
        }

        if self.state == ItemState::Dragging {
            // Diagonal hatch identifies the dragged tile independent of hue.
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
        renderer.register_a11y("grid", "Inventory grid");
        let cols = self.columns as f32;
        let rows = self.rows as f32;
        let gap = 6.0;
        let cell_w = (rect.width - gap * (cols - 1.0)) / cols;
        let cell_h = (rect.height - gap * (rows - 1.0)) / rows;
        let mut cells = Vec::with_capacity(self.slot_count());

        for idx in 0..self.slot_count() {
            let col = idx % self.columns;
            let row = idx / self.columns;
            let cell = Rect {
                x: rect.x + col as f32 * (cell_w + gap),
                y: rect.y + row as f32 * (cell_h + gap),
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
            let grid = self.clone();
            let hit = rect;
            renderer.register_handler(
                "dragstart",
                Arc::new(move |event: Event| {
                    if let Event::DragStart { x, y, .. } = event
                        && let Some(idx) = grid.cell_at(hit, x, y)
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
            let grid = self.clone();
            let hit = rect;
            renderer.register_handler(
                "dragend",
                Arc::new(move |event: Event| {
                    if let Event::DragEnd { x, y, .. } = event {
                        let from = source.swap(-1, Ordering::SeqCst);
                        if from >= 0
                            && let Some(to) = grid.cell_at(hit, x, y)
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
    ///
    /// Prefers the right side of the anchor, flips left when it would overflow,
    /// and clamps both axes to `[0, frame_w]` / `[0, frame_h]` so the tooltip
    /// never disappears off-screen.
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
        renderer.stroke_rounded_rect(rect, 8.0, p.focus, 2.0);

        // Connector from the anchor edge toward this tooltip, when distinguishable.
        if self.anchor.width > 0.0 && self.anchor.height > 0.0 {
            let anchor_cy = self.anchor.y + self.anchor.height * 0.5;
            let from_x = (self.anchor.x + self.anchor.width).min(rect.x);
            let to_x = rect.x.max(from_x);
            renderer.draw_line(from_x, anchor_cy, to_x, anchor_cy, p.prompt, 2.0);
        }

        let col_w = (rect.width - 24.0) * 0.5;
        let left_x = rect.x + 10.0;
        let divider_x = left_x + col_w;
        let right_x = divider_x + 6.0;
        renderer.draw_text_raw(
            &self.left_name,
            left_x,
            text_baseline(rect.y + 10.0, hud_text_size()),
            hud_text_size(),
            p.text,
        );
        renderer.draw_text_raw(
            &self.right_name,
            right_x,
            text_baseline(rect.y + 10.0, hud_text_size()),
            hud_text_size(),
            p.prompt,
        );
        renderer.draw_line(
            left_x,
            rect.y + 32.0,
            rect.x + rect.width - 10.0,
            rect.y + 32.0,
            p.border,
            1.0,
        );
        renderer.draw_line(
            divider_x,
            rect.y + 10.0,
            divider_x,
            rect.y + rect.height - 28.0,
            p.border,
            1.0,
        );

        renderer.draw_text_raw(
            "HELD",
            left_x,
            text_baseline(rect.y + 38.0, 10.0),
            10.0,
            p.text_muted,
        );
        renderer.draw_text_raw(
            "EQUIPPED",
            right_x,
            text_baseline(rect.y + 38.0, 10.0),
            10.0,
            p.text_muted,
        );
        let rows = self.left_stats.len().max(self.right_stats.len()).min(5);
        for i in 0..rows {
            let y = rect.y + 60.0 + i as f32 * 22.0;
            if let Some((label, value)) = self.left_stats.get(i) {
                let line = format!("{} {}", label, value);
                renderer.draw_text_raw(&line, left_x, text_baseline(y, 12.0), 12.0, p.text);
            }
            if let Some((label, value)) = self.right_stats.get(i) {
                let line = format!("{} {}", label, value);
                renderer.draw_text_raw(&line, right_x, text_baseline(y, 12.0), 12.0, p.prompt);
            }
        }

        let hint = format!("{} {}", p.input_mode.activate_glyph(), "compare");
        renderer.draw_text_raw(
            &hint,
            left_x,
            text_baseline(rect.y + rect.height - 20.0, 10.0),
            10.0,
            p.text_muted,
        );
    }
}
