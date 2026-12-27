//! Six visual archetypes for game minimaps, derived from [`GamePalette`] and
//! [`HudVisualStyle`].
//!
//! Uses only `SoftwareRenderer`-compatible primitives (lines, rounded rects,
//! text) to draw radar rings, ornate borders, isometric city blocks, GPS
//! contours, spherical orbital grids, and competitive tactical floorplans.

use crate::{
    game::{GamePalette, HudVisualStyle, hud_text_size},
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};

/// Marker kinds with distinct silhouettes (non-color cue).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapPointKind {
    /// Friend: circle.
    Friend,
    /// Enemy: triangle.
    Foe,
    /// Objective: diamond.
    Objective,
}

/// One minimap marker in normalized `[0, 1]` coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct MapPoint {
    /// Normalized x in `[0, 1]`.
    pub x: f32,
    /// Normalized y in `[0, 1]`.
    pub y: f32,
    /// Silhouette kind.
    pub kind: MapPointKind,
}

/// Themeable minimap in one of six HUD visual languages.
#[derive(Clone)]
pub struct StyledMiniMap {
    /// Visual archetype.
    pub style: HudVisualStyle,
    /// Heading label (e.g. `"034° NE"`).
    pub heading: String,
    /// Range/location subtitle.
    pub subtitle: String,
    /// Normalized markers.
    pub points: Vec<MapPoint>,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl StyledMiniMap {
    /// Create a styled minimap in `style`.
    pub fn new(style: HudVisualStyle) -> Self {
        Self {
            style,
            heading: String::new(),
            subtitle: String::new(),
            points: Vec::new(),
            palette: GamePalette::default(),
        }
    }

    /// Set the compass heading label.
    pub fn heading(mut self, text: impl Into<String>) -> Self {
        self.heading = text.into();
        self
    }

    /// Set the range/location subtitle.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = text.into();
        self
    }

    /// Set normalized markers.
    pub fn points(mut self, points: Vec<MapPoint>) -> Self {
        self.points = points;
        self
    }

    /// Override the theme-derived palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    fn color_for(&self, kind: MapPointKind) -> [f32; 4] {
        match kind {
            MapPointKind::Friend => self.palette.marker[0],
            MapPointKind::Foe => self.palette.marker[1],
            MapPointKind::Objective => self.palette.marker[2],
        }
    }
}

fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

fn draw_marker(renderer: &mut dyn Renderer, cx: f32, cy: f32, kind: MapPointKind, color: [f32; 4]) {
    match kind {
        MapPointKind::Friend => renderer.stroke_rounded_rect(
            Rect {
                x: cx - 4.0,
                y: cy - 4.0,
                width: 8.0,
                height: 8.0,
            },
            4.0,
            color,
            2.0,
        ),
        MapPointKind::Foe => {
            renderer.draw_line(cx, cy - 5.0, cx - 5.0, cy + 4.0, color, 2.0);
            renderer.draw_line(cx - 5.0, cy + 4.0, cx + 5.0, cy + 4.0, color, 2.0);
            renderer.draw_line(cx + 5.0, cy + 4.0, cx, cy - 5.0, color, 2.0);
        }
        MapPointKind::Objective => {
            renderer.draw_line(cx, cy - 6.0, cx + 6.0, cy, color, 2.0);
            renderer.draw_line(cx + 6.0, cy, cx, cy + 6.0, color, 2.0);
            renderer.draw_line(cx, cy + 6.0, cx - 6.0, cy, color, 2.0);
            renderer.draw_line(cx - 6.0, cy, cx, cy - 6.0, color, 2.0);
        }
    }
}

impl View for StyledMiniMap {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", "MiniMap");
        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface);
        renderer.stroke_rounded_rect(rect, 6.0, self.palette.border, 2.0);
        let pad = 12.0;
        let plot = Rect {
            x: rect.x + pad,
            y: rect.y + pad + 14.0,
            width: rect.width - pad * 2.0,
            height: rect.height - pad * 2.0 - 22.0,
        };

        match self.style {
            HudVisualStyle::Holographic => {
                // Elliptical radar rings + sweep wedge + cardinal labels.
                let cx = plot.x + plot.width * 0.5;
                let cy = plot.y + plot.height * 0.5;
                let rx = plot.width * 0.45;
                let ry = plot.height * 0.45;
                for ring in [0.35, 0.68, 1.0] {
                    let a = rx * ring;
                    let b = ry * ring;
                    let steps = 24usize;
                    for i in 0..steps {
                        let t0 = i as f32 * std::f32::consts::TAU / steps as f32;
                        let t1 = (i + 1) as f32 * std::f32::consts::TAU / steps as f32;
                        renderer.draw_line(
                            cx + a * t0.cos(),
                            cy + b * t0.sin(),
                            cx + a * t1.cos(),
                            cy + b * t1.sin(),
                            theme::with_alpha(self.palette.prompt, 0.65),
                            1.0,
                        );
                    }
                }
                renderer.draw_line(
                    cx,
                    cy,
                    cx + rx * 0.7,
                    cy - ry * 0.7,
                    self.palette.prompt,
                    2.0,
                );
            }
            HudVisualStyle::Runic => {
                // Ornate double frame with diamond corner crests.
                renderer.stroke_rounded_rect(
                    Rect {
                        x: plot.x + 4.0,
                        y: plot.y + 4.0,
                        width: plot.width - 8.0,
                        height: plot.height - 8.0,
                    },
                    4.0,
                    self.palette.xp,
                    1.5,
                );
                for (px, py) in [
                    (plot.x, plot.y),
                    (plot.x + plot.width, plot.y),
                    (plot.x, plot.y + plot.height),
                    (plot.x + plot.width, plot.y + plot.height),
                ] {
                    renderer.draw_line(px, py - 4.0, px + 4.0, py, self.palette.xp, 2.0);
                    renderer.draw_line(px + 4.0, py, px, py + 4.0, self.palette.xp, 2.0);
                }
            }
            HudVisualStyle::ModularNeon => {
                // Isometric city blocks.
                for row in 0..3 {
                    for col in 0..4 {
                        let x = plot.x + col as f32 * (plot.width / 4.0) + 4.0;
                        let y = plot.y + row as f32 * (plot.height / 3.0) + 4.0;
                        let bw = plot.width / 4.0 - 8.0;
                        let bh = plot.height / 3.0 - 8.0;
                        renderer.stroke_rounded_rect(
                            Rect {
                                x,
                                y,
                                width: bw,
                                height: bh,
                            },
                            2.0,
                            theme::with_alpha(self.palette.marker[2], 0.6),
                            1.0,
                        );
                    }
                }
            }
            HudVisualStyle::Biometric => {
                // Tactical GPS contour grid.
                for i in 1..4 {
                    let x = plot.x + plot.width * i as f32 / 4.0;
                    renderer.draw_line(
                        x,
                        plot.y,
                        x,
                        plot.y + plot.height,
                        theme::with_alpha(self.palette.border, 0.45),
                        1.0,
                    );
                }
                for i in 1..3 {
                    let y = plot.y + plot.height * i as f32 / 3.0;
                    renderer.draw_line(
                        plot.x,
                        y,
                        plot.x + plot.width,
                        y,
                        theme::with_alpha(self.palette.border, 0.45),
                        1.0,
                    );
                }
            }
            HudVisualStyle::Diegetic => {
                // Spherical orbital grid.
                for ring in [0.45, 0.8, 1.0] {
                    let a = plot.width * 0.45 * ring;
                    let b = plot.height * 0.45 * ring;
                    let steps = 16usize;
                    let cx = plot.x + plot.width * 0.5;
                    let cy = plot.y + plot.height * 0.5;
                    for i in 0..steps {
                        let t0 = i as f32 * std::f32::consts::TAU / steps as f32;
                        let t1 = (i + 1) as f32 * std::f32::consts::TAU / steps as f32;
                        renderer.draw_line(
                            cx + a * t0.cos(),
                            cy + b * t0.sin(),
                            cx + a * t1.cos(),
                            cy + b * t1.sin(),
                            theme::with_alpha(self.palette.prompt, 0.6),
                            1.0,
                        );
                    }
                }
            }
            HudVisualStyle::Competitive => {
                // Minimalist tactical floorplan with sector polygons.
                renderer.stroke_rect(plot, theme::with_alpha(self.palette.border, 0.6), 1.0);
                let mid_x = plot.x + plot.width * 0.5;
                let mid_y = plot.y + plot.height * 0.5;
                renderer.draw_line(
                    mid_x,
                    plot.y,
                    mid_x,
                    plot.y + plot.height,
                    theme::with_alpha(self.palette.border, 0.5),
                    1.0,
                );
                renderer.draw_line(
                    plot.x,
                    mid_y,
                    plot.x + plot.width,
                    mid_y,
                    theme::with_alpha(self.palette.border, 0.5),
                    1.0,
                );
                renderer.fill_rect(
                    Rect {
                        x: plot.x + 6.0,
                        y: mid_y + 6.0,
                        width: mid_x - plot.x - 12.0,
                        height: mid_y - plot.y - 12.0,
                    },
                    theme::with_alpha(self.palette.marker[0], 0.35),
                );
                renderer.fill_rect(
                    Rect {
                        x: mid_x + 6.0,
                        y: plot.y + 6.0,
                        width: mid_x - plot.x - 12.0,
                        height: mid_y - plot.y - 12.0,
                    },
                    theme::with_alpha(self.palette.marker[1], 0.35),
                );
            }
        }

        // Player dot at center.
        renderer.fill_rounded_rect(
            Rect {
                x: plot.x + plot.width * 0.5 - 3.0,
                y: plot.y + plot.height * 0.5 - 3.0,
                width: 6.0,
                height: 6.0,
            },
            3.0,
            self.palette.text,
        );
        for p in &self.points {
            let x = plot.x + p.x.clamp(0.0, 1.0) * plot.width;
            let y = plot.y + p.y.clamp(0.0, 1.0) * plot.height;
            draw_marker(renderer, x, y, p.kind, self.color_for(p.kind));
        }
        if !self.heading.is_empty() {
            renderer.draw_text_raw(
                &self.heading,
                rect.x + pad,
                baseline(rect.y + 4.0, hud_text_size()),
                hud_text_size(),
                self.palette.text,
            );
        }
        if !self.subtitle.is_empty() {
            let sw = renderer.measure_text(&self.subtitle, 10.0).0;
            renderer.draw_text_raw(
                &self.subtitle,
                rect.x + rect.width - pad - sw,
                baseline(rect.y + 4.0, 10.0),
                10.0,
                self.palette.text_muted,
            );
        }
    }
}
