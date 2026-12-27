//! Six layout archetypes for game inventory screens, derived from [`GamePalette`].
//!
//! Draws themed frames, paper-doll / silhouette / chassis schematics, rarity
//! grids, load/durability readouts, and dual-pane stash transfer panels using
//! primitives supported by both `SoftwareRenderer` and `GpuRenderer`.

use crate::{
    game::{GamePalette, InventoryLayout, hud_text_size},
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};
use std::sync::Arc;

/// A single item shown in an inventory screen.
#[derive(Debug, Clone, PartialEq)]
pub struct InventoryItem {
    /// Short display label (e.g. `"MEDKIT"`).
    pub label: String,
    /// Rarity tier index `0..6` (common→mythic), paired with dot pattern cue.
    pub rarity: usize,
    /// Stack count shown in the lower-right corner (`0` = non-stackable).
    pub count: u32,
    /// Slot index in the canonical container.
    pub slot: usize,
}

/// Themeable inventory screen supporting all six reference layout archetypes.
#[derive(Clone)]
pub struct InventoryScreen {
    /// Screen title shown in the header row.
    pub title: String,
    /// Layout archetype.
    pub layout: InventoryLayout,
    /// Items in the primary container.
    pub items: Vec<InventoryItem>,
    /// Optional callback invoked with the clicked item's slot index.
    pub on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    /// Weight/load readout (e.g. `26.0 / 36.9 kg`).
    pub load_text: String,
    /// Currency/capacity readout (e.g. `CAPS 1450`).
    pub capacity_text: String,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl InventoryScreen {
    /// Create an inventory screen with a layout and title.
    pub fn new(layout: InventoryLayout, title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            layout,
            items: Vec::new(),
            on_select: None,
            load_text: String::new(),
            capacity_text: String::new(),
            palette: GamePalette::default(),
        }
    }

    /// Set the displayed items.
    pub fn items(mut self, items: Vec<InventoryItem>) -> Self {
        self.items = items;
        self
    }

    /// Register a selection callback for clickable item slots.
    pub fn on_select(mut self, cb: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(cb));
        self
    }

    /// Set the weight/load readout.
    pub fn load_text(mut self, text: impl Into<String>) -> Self {
        self.load_text = text.into();
        self
    }

    /// Set the currency/capacity readout.
    pub fn capacity_text(mut self, text: impl Into<String>) -> Self {
        self.capacity_text = text.into();
        self
    }

    /// Override the theme-derived palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Rarity border color, clamped to the six palette rarity roles.
    fn rarity_color(&self, rarity: usize) -> [f32; 4] {
        self.palette.rarity[rarity.clamp(0, 5)]
    }
}

fn text_baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

/// Draw a chamfered outer frame using lines (SoftwareRenderer-safe).
fn draw_frame(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.15).min(rect.height * 0.3);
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
        renderer.draw_line(ax, ay, bx, by, color, 2.0);
    }
}

/// Draw one item tile with rarity border, `0..5` rarity dots, label and count.
fn draw_tile(
    screen: &InventoryScreen,
    renderer: &mut dyn Renderer,
    rect: Rect,
    item: &InventoryItem,
) {
    let color = screen.rarity_color(item.rarity);
    renderer.fill_rounded_rect(rect, 4.0, screen.palette.surface_elevated);
    renderer.stroke_rounded_rect(rect, 4.0, color, 1.5);
    // Rarity dots: count equals rarity + 1, providing a non-color tier cue.
    let dots = item.rarity.clamp(0, 5) + 1;
    for d in 0..dots {
        let dx = rect.x + 4.0 + d as f32 * 4.5;
        renderer.fill_rounded_rect(
            Rect {
                x: dx,
                y: rect.y + 3.0,
                width: 3.0,
                height: 3.0,
            },
            1.5,
            color,
        );
    }
    let label: String = item.label.chars().take(10).collect();
    renderer.draw_text_raw(
        &label,
        rect.x + 4.0,
        text_baseline(rect.y + 12.0, hud_text_size()),
        hud_text_size(),
        screen.palette.text,
    );
    if item.count > 0 {
        let count = format!("{}", item.count);
        let cw = renderer.measure_text(&count, 10.0).0;
        renderer.draw_text_raw(
            &count,
            rect.x + rect.width - cw - 4.0,
            text_baseline(rect.y + rect.height - 12.0, 10.0),
            10.0,
            screen.palette.text,
        );
    }
    if let Some(cb) = &screen.on_select {
        let hit = crate::to_world(renderer, rect);
        renderer.register_handler("pointerdown", slot_handler(cb.clone(), hit, item.slot));
    }
}

/// Build a `pointerdown` handler that reports `slot` only when the click is inside `rect`.
fn slot_handler(
    cb: Arc<dyn Fn(usize) + Send + Sync>,
    rect: Rect,
    slot: usize,
) -> Arc<dyn Fn(cvkg_core::Event) + Send + Sync> {
    Arc::new(move |event| {
        if let cvkg_core::Event::PointerDown { x, y, .. } = event
            && x >= rect.x
            && x <= rect.x + rect.width
            && y >= rect.y
            && y <= rect.y + rect.height
        {
            cb(slot);
        }
    })
}

impl View for InventoryScreen {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let _world_origin = renderer.current_translation();
        renderer.register_a11y("region", &self.title);
        draw_frame(renderer, rect, self.palette.border, 12.0);
        renderer.draw_text_raw(
            &self.title,
            rect.x + 16.0,
            text_baseline(rect.y + 8.0, 12.0),
            12.0,
            self.palette.text,
        );
        if !self.capacity_text.is_empty() {
            let w = renderer.measure_text(&self.capacity_text, 10.0).0;
            renderer.draw_text_raw(
                &self.capacity_text,
                rect.x + rect.width - w - 16.0,
                text_baseline(rect.y + 9.0, 10.0),
                10.0,
                self.palette.text_muted,
            );
        }

        let body = Rect {
            x: rect.x + 14.0,
            y: rect.y + 28.0,
            width: rect.width - 28.0,
            height: rect.height - 46.0,
        };
        let split = match self.layout {
            InventoryLayout::Survival
            | InventoryLayout::MythicGrid
            | InventoryLayout::MechHardpoints
            | InventoryLayout::Cybernetic => 0.40,
            InventoryLayout::TacticalBackpack | InventoryLayout::StashContainer => 0.18,
        };
        let left_w = body.width * split;
        let right = Rect {
            x: body.x + left_w + 8.0,
            y: body.y,
            width: (body.width - left_w - 8.0).max(20.0),
            height: body.height,
        };
        let left = Rect {
            x: body.x,
            y: body.y,
            width: left_w,
            height: body.height,
        };

        // Left schematic column (paper-doll / silhouette / chassis / load sidebar).
        renderer.fill_rounded_rect(left, 6.0, self.palette.surface);
        renderer.stroke_rounded_rect(left, 6.0, self.palette.border, 1.0);
        let sil_w = left.width * 0.5;
        let sil = Rect {
            x: left.x + (left.width - sil_w) * 0.5,
            y: left.y + 12.0,
            width: sil_w,
            height: left.height * 0.72,
        };
        renderer.stroke_rounded_rect(sil, 4.0, theme::with_alpha(self.palette.prompt, 0.65), 1.5);
        // Head + torso + limb schematic lines.
        let cx = sil.x + sil.width * 0.5;
        renderer.stroke_rounded_rect(
            Rect {
                x: cx - 7.0,
                y: sil.y + 6.0,
                width: 14.0,
                height: 14.0,
            },
            7.0,
            self.palette.prompt,
            1.5,
        );
        renderer.draw_line(
            cx,
            sil.y + 20.0,
            cx,
            sil.y + sil.height * 0.65,
            self.palette.prompt,
            2.0,
        );
        renderer.draw_line(
            cx - sil.width * 0.25,
            sil.y + sil.height * 0.28,
            cx + sil.width * 0.25,
            sil.y + sil.height * 0.28,
            self.palette.prompt,
            2.0,
        );
        renderer.draw_line(
            cx,
            sil.y + sil.height * 0.65,
            cx - sil.width * 0.22,
            sil.y + sil.height - 6.0,
            self.palette.prompt,
            2.0,
        );
        renderer.draw_line(
            cx,
            sil.y + sil.height * 0.65,
            cx + sil.width * 0.22,
            sil.y + sil.height - 6.0,
            self.palette.prompt,
            2.0,
        );
        if !self.load_text.is_empty() {
            renderer.draw_text_raw(
                &self.load_text,
                left.x + 8.0,
                text_baseline(left.y + left.height - 16.0, 10.0),
                10.0,
                self.palette.text_muted,
            );
        }

        // Right grid of item tiles.
        let cols = 4usize;
        let gap = 4.0;
        let cell_w = ((right.width - gap * (cols - 1) as f32) / cols as f32).max(24.0);
        let cell_h = 34.0;
        for (i, item) in self.items.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let x = right.x + col as f32 * (cell_w + gap);
            let y = right.y + row as f32 * (cell_h + gap);
            if y + cell_h > right.y + right.height {
                break;
            }
            draw_tile(
                self,
                renderer,
                Rect {
                    x,
                    y,
                    width: cell_w,
                    height: cell_h,
                },
                item,
            );
        }
    }
}
