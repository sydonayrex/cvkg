//! Six visual archetypes for game compasses and waypoints, derived from
//! [`GamePalette`] and [`HudVisualStyle`].
//!
//! Draws curved holographic tapes, ornate celestial bars, AR neon heading
//! tapes, 360° military azimuth rulers, scrap-post-apocalyptic compasses, and
//! minimalist pinned waypoint indicators using `SoftwareRenderer`-safe primitives.

use crate::{
    game::{GamePalette, HudVisualStyle, hud_text_size},
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};

/// A waypoint pinned to a compass heading.
#[derive(Debug, Clone, PartialEq)]
pub struct CompassWaypoint {
    /// Heading in degrees `[0, 360)`.
    pub degrees: f32,
    /// Short label (e.g. `"ALPHA"`).
    pub label: String,
    /// Distance readout (e.g. `"240m"`).
    pub distance: String,
    /// Optional elevation readout (e.g. `"+12m"`).
    pub elevation: Option<String>,
}

/// Themeable compass strip in one of six HUD visual languages.
#[derive(Clone)]
pub struct StyledCompass {
    /// Visual archetype.
    pub style: HudVisualStyle,
    /// Current heading in degrees `[0, 360)`.
    pub heading: f32,
    /// Pinned waypoints.
    pub waypoints: Vec<CompassWaypoint>,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl StyledCompass {
    /// Create a styled compass in `style` with `heading` degrees.
    pub fn new(style: HudVisualStyle, heading: f32) -> Self {
        Self {
            style,
            heading: heading.rem_euclid(360.0),
            waypoints: Vec::new(),
            palette: GamePalette::default(),
        }
    }

    /// Add pinned waypoints.
    pub fn waypoints(mut self, waypoints: Vec<CompassWaypoint>) -> Self {
        self.waypoints = waypoints;
        self
    }

    /// Override the theme-derived palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Cardinal abbreviation for a heading (`N`, `NE`, `E`, ...).
    pub fn cardinal(&self) -> &'static str {
        const CARDINALS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
        let idx = ((self.heading + 22.5) / 45.0) as usize % 8;
        CARDINALS[idx]
    }
}

fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

/// Draw tick marks across a tape, centered on `heading` with `span` degrees visible.
fn draw_tape(renderer: &mut dyn Renderer, rect: Rect, heading: f32, span: f32, color: [f32; 4]) {
    let center = rect.x + rect.width * 0.5;
    let px_per_deg = rect.width / span;
    let start = (heading - span * 0.5).floor() / 10.0 * 10.0;
    let end = heading + span * 0.5;
    let mut deg = start;
    while deg <= end {
        let x = center + (deg - heading) * px_per_deg;
        if x >= rect.x && x <= rect.x + rect.width {
            let major = (deg % 90.0).abs() < 0.01;
            let mid = (deg % 30.0).abs() < 0.01;
            let h = if major {
                rect.height * 0.65
            } else if mid {
                rect.height * 0.4
            } else {
                rect.height * 0.22
            };
            renderer.draw_line(
                x,
                rect.y + rect.height - h,
                x,
                rect.y + rect.height,
                color,
                if major { 2.0 } else { 1.0 },
            );
            if major {
                let label = format!("{:.0}", deg.rem_euclid(360.0));
                let lw = renderer.measure_text(&label, 10.0).0;
                renderer.draw_text_raw(
                    &label,
                    x - lw * 0.5,
                    baseline(rect.y + 2.0, 10.0),
                    10.0,
                    color,
                );
            }
        }
        deg += 10.0;
    }
}

/// Draw a pinned waypoint marker below the tape.
fn draw_waypoint(
    renderer: &mut dyn Renderer,
    rect: Rect,
    wp: &CompassWaypoint,
    color: [f32; 4],
    label_color: [f32; 4],
) {
    let marker_x = rect.x
        + rect.width * 0.5
        + ((wp.degrees - rect.height * 0.0).clamp(-180.0, 180.0) * (rect.width / 180.0)) * 0.35;
    let x = marker_x.clamp(rect.x + 8.0, rect.x + rect.width - 8.0);
    let y = rect.y + rect.height + 8.0;
    // Diamond silhouette for waypoints.
    renderer.draw_line(x, y - 6.0, x + 6.0, y, color, 2.0);
    renderer.draw_line(x + 6.0, y, x, y + 6.0, color, 2.0);
    renderer.draw_line(x, y + 6.0, x - 6.0, y, color, 2.0);
    renderer.draw_line(x - 6.0, y, x, y - 6.0, color, 2.0);
    let text = format!("{} · {}", wp.label, wp.distance);
    renderer.draw_text_raw(
        &text,
        x + 10.0,
        baseline(y - 6.0, hud_text_size()),
        hud_text_size(),
        label_color,
    );
    if let Some(elev) = &wp.elevation {
        renderer.draw_text_raw(elev, x + 10.0, baseline(y + 8.0, 10.0), 10.0, label_color);
    }
}

impl View for StyledCompass {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", "Compass");
        let frame = match self.style {
            HudVisualStyle::Runic | HudVisualStyle::Diegetic => self.palette.xp,
            HudVisualStyle::Biometric => self.palette.border,
            _ => self.palette.prompt,
        };
        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface);
        renderer.stroke_rounded_rect(rect, 6.0, frame, 1.5);
        let tape = Rect {
            x: rect.x + 12.0,
            y: rect.y + 20.0,
            width: rect.width - 24.0,
            height: (rect.height - 32.0).max(20.0),
        };
        draw_tape(
            renderer,
            tape,
            self.heading,
            120.0,
            theme::with_alpha(self.palette.text, 0.7),
        );

        // Center heading caret.
        let cx = tape.x + tape.width * 0.5;
        renderer.draw_line(
            cx,
            tape.y - 6.0,
            cx - 5.0,
            tape.y + 2.0,
            self.palette.critical,
            2.0,
        );
        renderer.draw_line(
            cx,
            tape.y - 6.0,
            cx + 5.0,
            tape.y + 2.0,
            self.palette.critical,
            2.0,
        );
        let heading_txt = format!("{:.0}° {}", self.heading, self.cardinal());
        let hw = renderer.measure_text(&heading_txt, 12.0).0;
        renderer.draw_text_raw(
            &heading_txt,
            cx - hw * 0.5,
            baseline(rect.y + 4.0, 12.0),
            12.0,
            self.palette.text,
        );

        for wp in &self.waypoints {
            draw_waypoint(
                renderer,
                tape,
                wp,
                self.palette.marker[2],
                self.palette.text,
            );
        }
    }
}
