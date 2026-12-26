//! Navigation and spatial cues: compass, off-screen indicators, waypoints, reticle and spatial minimap.
//!
//! All bearings, distances and world positions are host-driven; CVKG only draws
//! them. Every role (friend/foe/objective, combat/ping/occlusion) carries a
//! distinct silhouette or glyph so no distinction relies on color alone, and all
//! HUD glyphs are at least 10px for 10-foot readability.
//!
//! Visual language: layered bracket frames, compass tape geometry and radar
//! rings/sweep, silhouettes with halos, and anchored status badges aligned on
//! the shared [`hud_layout`] grid.

use crate::{
    game::{GamePalette, MiniMap, hud_layout, hud_text_size},
    spring_hook::motion_reduced,
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};

/// World-space affiliation of a spatial marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MarkerKind {
    /// Friendly unit or ally.
    #[default]
    Friend,
    /// Hostile unit or enemy.
    Foe,
    /// Mission objective or point of interest.
    Objective,
}

impl MarkerKind {
    /// Palette `marker` index for this affiliation.
    pub fn index(self) -> usize {
        match self {
            Self::Friend => 0,
            Self::Foe => 1,
            Self::Objective => 2,
        }
    }

    /// Non-color silhouette name from the palette (`circle`, `triangle`, `diamond`).
    pub fn silhouette(self, palette: &GamePalette) -> &'static str {
        palette.marker_glyph(self.index())
    }

    /// Short letter cue paired with the silhouette for colorblind readability.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Friend => "A",
            Self::Foe => "E",
            Self::Objective => "O",
        }
    }

    /// Themed color role for this affiliation.
    pub fn color(self, palette: &GamePalette) -> [f32; 4] {
        palette.marker[self.index()]
    }
}

/// Domain 3 spatial lifecycle/visibility state shared by waypoints and minimaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpatialState {
    /// Normal, unobstructed tracking.
    #[default]
    Active,
    /// Just pinged by the player or a teammate.
    Pinged,
    /// Map is zoomed to a tighter world window.
    Zoomed,
    /// Player is in active combat.
    InCombat,
    /// Marker or terrain is occluded from line of sight.
    Occluded,
    /// Target is behind the player's view cone.
    Behind,
}

impl SpatialState {
    /// Unique non-color glyph cue for this state.
    pub fn cue_glyph(self) -> &'static str {
        match self {
            Self::Active => "+",
            Self::Pinged => "*",
            Self::Zoomed => "Z",
            Self::InCombat => "#",
            Self::Occluded => "?",
            Self::Behind => "/",
        }
    }

    /// Short uppercase status tag paired with the glyph cue.
    pub fn state_tag(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Pinged => "PING",
            Self::Zoomed => "ZOOM",
            Self::InCombat => "COMBAT",
            Self::Occluded => "OCCL",
            Self::Behind => "BEHIND",
        }
    }
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn text_baseline(desired_top: f32, size: f32) -> f32 {
    hud_layout::baseline(desired_top, size)
}

/// Truncate `text` to fit `max_w` at `size`, appending an ellipsis when clipped.
fn truncate(renderer: &mut dyn Renderer, text: &str, size: f32, max_w: f32) -> String {
    let measured = renderer.measure_text(text, size).0;
    if measured <= f32::EPSILON || measured <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        if renderer.measure_text(&format!("{ch}…"), size).0 > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".into()
    } else {
        out.push('…');
        out
    }
}

/// Draw chamfered corner brackets (SoftwareRenderer-safe).
fn chamfer_brackets(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let (x0, y0) = (rect.x, rect.y);
    let (x1, y1) = (rect.x + rect.width, rect.y + rect.height);
    let c = cut.min(rect.width * 0.2).min(rect.height * 0.35);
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

/// Draw an elliptical radar ring centered on `(cx, cy)`.
fn radar_ring(
    renderer: &mut dyn Renderer,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: [f32; 4],
    steps: usize,
    w: f32,
) {
    for i in 0..steps {
        let t0 = i as f32 * std::f32::consts::TAU / steps as f32;
        let t1 = (i + 1) as f32 * std::f32::consts::TAU / steps as f32;
        renderer.draw_line(
            cx + rx * t0.cos(),
            cy + ry * t0.sin(),
            cx + rx * t1.cos(),
            cy + ry * t1.sin(),
            color,
            w,
        );
    }
}

/// Draw one of the three marker silhouettes (circle, triangle, diamond) centered
/// at `(cx, cy)` with a soft halo ring and a center pip.
fn draw_silhouette(
    renderer: &mut dyn Renderer,
    cx: f32,
    cy: f32,
    size: f32,
    silhouette: &str,
    color: [f32; 4],
    halo: [f32; 4],
) {
    let r = (size * 0.5).max(5.0);
    radar_ring(renderer, cx, cy, r + 3.0, r + 3.0, halo, 12, 1.0);
    match silhouette {
        "triangle" => {
            let top = (cx, cy - r);
            let bl = (cx - r, cy + r * 0.8);
            let br = (cx + r, cy + r * 0.8);
            renderer.draw_line(top.0, top.1, bl.0, bl.1, color, 2.0);
            renderer.draw_line(bl.0, bl.1, br.0, br.1, color, 2.0);
            renderer.draw_line(br.0, br.1, top.0, top.1, color, 2.0);
        }
        "diamond" => {
            let top = (cx, cy - r);
            let right = (cx + r, cy);
            let bottom = (cx, cy + r);
            let left = (cx - r, cy);
            renderer.draw_line(top.0, top.1, right.0, right.1, color, 2.0);
            renderer.draw_line(right.0, right.1, bottom.0, bottom.1, color, 2.0);
            renderer.draw_line(bottom.0, bottom.1, left.0, left.1, color, 2.0);
            renderer.draw_line(left.0, left.1, top.0, top.1, color, 2.0);
        }
        _ => {
            renderer.stroke_ellipse(
                Rect {
                    x: cx - r,
                    y: cy - r,
                    width: r * 2.0,
                    height: r * 2.0,
                },
                color,
                2.0,
            );
        }
    }
    renderer.fill_ellipse(
        Rect {
            x: cx - 2.0,
            y: cy - 2.0,
            width: 4.0,
            height: 4.0,
        },
        color,
    );
}

/// Display-only [`View`] showing a horizontal bearing strip with cardinal ticks
/// and a clamped target indicator.
#[derive(Clone)]
pub struct CompassStrip {
    /// Player heading in degrees (0 = N, 90 = E, 180 = S, 270 = W).
    pub bearing: f32,
    /// Optional target bearing and short label.
    pub target: Option<(f32, String)>,
    /// Force reduced-motion snapping.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl CompassStrip {
    /// Create a compass strip centered on `bearing` degrees.
    pub fn new(bearing: f32) -> Self {
        Self {
            bearing: bearing.rem_euclid(360.0),
            target: None,
            reduce_motion: false,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the target bearing and label shown on the strip.
    pub fn target(mut self, bearing: f32, label: impl Into<String>) -> Self {
        self.target = Some((bearing.rem_euclid(360.0), label.into()));
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Current heading in degrees `[0, 360)`.
    pub fn bearing(&self) -> f32 {
        self.bearing
    }

    /// Signed shortest angular delta from current heading to target `[-180, 180]`.
    pub fn target_offset(&self) -> f32 {
        let Some((target, _)) = self.target else {
            return 0.0;
        };
        ((target - self.bearing + 540.0).rem_euclid(360.0)) - 180.0
    }

    /// Nearest 8-point cardinal label for `bearing` degrees.
    pub fn cardinal_label(bearing: f32) -> &'static str {
        let sector = ((bearing.rem_euclid(360.0) + 22.5) / 45.0) as usize % 8;
        ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][sector]
    }
}

impl View for CompassStrip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("group", "Compass strip");
        let p = &self.palette;
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, p.border, 1.5);
        chamfer_brackets(renderer, rect, p.prompt, 10.0, 1.5);
        // Header band anchors the heading readout on a shared baseline.
        let header = Rect {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            width: (rect.width - 4.0).max(4.0),
            height: 20.0,
        };
        renderer.draw_linear_gradient(
            header,
            theme::with_alpha(p.prompt, 0.14),
            theme::with_alpha(p.prompt, 0.0),
            0.0,
        );
        let heading = format!(
            "{:.0}° {}",
            self.bearing,
            Self::cardinal_label(self.bearing)
        );
        renderer.draw_text_raw(
            &heading,
            rect.x + hud_layout::PAD,
            text_baseline(header.y + 4.0, hud_text_size()),
            hud_text_size(),
            p.text,
        );
        let tape_tag = "BEARING";
        let tag_x = hud_layout::right_x(
            renderer,
            rect,
            tape_tag,
            hud_layout::MIN_GLYPH,
            hud_layout::PAD,
        );
        renderer.draw_text_raw(
            tape_tag,
            tag_x,
            text_baseline(header.y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text_muted,
        );

        let cx = rect.x + rect.width * 0.5;
        let span_deg = 240.0;
        let px_per_deg = rect.width / span_deg;
        let tape_top = header.y + header.height + 2.0;
        let tape_bottom = rect.y + rect.height - 4.0;
        let center_y = tape_top + (tape_bottom - tape_top) * 0.42;

        // Tape rails + graduated minor ticks.
        renderer.draw_line(
            rect.x + hud_layout::PAD,
            tape_top,
            rect.x + rect.width - hud_layout::PAD,
            tape_top,
            theme::with_alpha(p.border, 0.65),
            1.0,
        );
        renderer.draw_line(
            rect.x + hud_layout::PAD,
            tape_bottom,
            rect.x + rect.width - hud_layout::PAD,
            tape_bottom,
            theme::with_alpha(p.border, 0.45),
            1.0,
        );
        let mut deg = -120;
        while deg <= 120 {
            let x = cx + deg as f32 * px_per_deg;
            let major = deg % 45 == 0;
            renderer.draw_line(
                x,
                center_y - if major { 10.0 } else { 5.0 },
                x,
                center_y + 2.0,
                if major {
                    p.text
                } else {
                    theme::with_alpha(p.text_muted, 0.8)
                },
                if major { 1.5 } else { 1.0 },
            );
            deg += 15;
        }

        // Center heading caret diamond anchored to the tape.
        renderer.draw_line(cx, tape_top, cx, tape_bottom, p.prompt, 2.0);
        renderer.draw_line(cx, tape_top - 2.0, cx + 5.0, tape_top + 3.0, p.prompt, 1.5);
        renderer.draw_line(cx + 5.0, tape_top + 3.0, cx, tape_top + 8.0, p.prompt, 1.5);
        renderer.draw_line(cx, tape_top + 8.0, cx - 5.0, tape_top + 3.0, p.prompt, 1.5);
        renderer.draw_line(cx - 5.0, tape_top + 3.0, cx, tape_top - 2.0, p.prompt, 1.5);

        // Cardinal labels above the tape, centered on their exact bearing.
        for (cardinal, label) in [(0.0, "N"), (90.0, "E"), (180.0, "S"), (270.0, "W")] {
            let delta = ((cardinal - self.bearing + 540.0).rem_euclid(360.0)) - 180.0;
            if delta.abs() > 115.0 {
                continue;
            }
            let x = cx + delta * px_per_deg;
            let label_rect = Rect {
                x: (x - 12.0).clamp(rect.x + 4.0, rect.x + rect.width - 28.0),
                y: tape_top + 2.0,
                width: 24.0,
                height: 14.0,
            };
            let lx = hud_layout::center_x(renderer, label_rect, label, 12.0);
            renderer.draw_text_raw(
                label,
                lx,
                hud_layout::center_y(label_rect, 12.0),
                12.0,
                p.text,
            );
        }

        // Target caret and label sit on the lower half of the tape, aligned to tx.
        if let Some((_, label)) = &self.target {
            let offset = self.target_offset().clamp(-115.0, 115.0);
            let tx = cx + offset * px_per_deg;
            let label = truncate(renderer, label, 12.0, rect.width - 24.0);
            let lw = renderer.measure_text(&label, 12.0).0;
            let lx = (tx - lw * 0.5).clamp(rect.x + 4.0, rect.x + rect.width - lw - 4.0);
            renderer.draw_text_raw(
                &label,
                lx,
                text_baseline(tape_bottom - 14.0, 12.0),
                12.0,
                p.prompt,
            );
            renderer.draw_line(tx, center_y - 10.0, tx, center_y - 4.0, p.prompt, 2.5);
            renderer.draw_line(
                tx - 4.0,
                center_y - 10.0,
                tx + 4.0,
                center_y - 10.0,
                p.prompt,
                1.5,
            );
        }
        let _ = self.reduce_motion;
    }
}

/// Display-only [`View`] pointing to a target outside the visible viewport.
#[derive(Clone)]
pub struct OffscreenIndicator {
    /// Screen-relative bearing in degrees (0 = right/east, 90 = down/south).
    pub bearing: f32,
    /// Short target label drawn next to the arrow.
    pub label: String,
    /// Affiliation controlling silhouette and color role.
    pub kind: MarkerKind,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl OffscreenIndicator {
    /// Create an indicator for `bearing` degrees.
    pub fn new(bearing: f32) -> Self {
        Self {
            bearing,
            label: String::new(),
            kind: MarkerKind::Objective,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the short target label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Set the affiliation (friend/foe/objective).
    pub fn kind(mut self, kind: MarkerKind) -> Self {
        self.kind = kind;
        self
    }

    /// Clamp a bearing ray onto the perimeter of `viewport`.
    pub fn edge_position(&self, viewport: Rect) -> (f32, f32) {
        let cx = viewport.x + viewport.width * 0.5;
        let cy = viewport.y + viewport.height * 0.5;
        let angle = self.bearing.to_radians();
        let (dx, dy) = (angle.cos(), angle.sin());
        let tx = if dx.abs() > 1e-4 {
            (viewport.width * 0.5) / dx.abs()
        } else {
            f32::INFINITY
        };
        let ty = if dy.abs() > 1e-4 {
            (viewport.height * 0.5) / dy.abs()
        } else {
            f32::INFINITY
        };
        let t = tx.min(ty);
        (
            (cx + dx * t).clamp(viewport.x, viewport.x + viewport.width),
            (cy + dy * t).clamp(viewport.y, viewport.y + viewport.height),
        )
    }
}

impl View for OffscreenIndicator {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("img", &format!("Off-screen {}", self.label));
        let p = &self.palette;
        let color = self.kind.color(p);
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, theme::with_alpha(color, 0.9), 1.5);
        chamfer_brackets(renderer, rect, color, 8.0, 1.5);

        // Arrow medallion on the left, rotated toward the target bearing.
        let badge = Rect {
            x: rect.x + hud_layout::PAD,
            y: rect.y + hud_layout::PAD,
            width: 26.0,
            height: (rect.height - hud_layout::PAD * 2.0).max(18.0),
        };
        renderer.fill_rounded_rect(badge, 4.0, theme::with_alpha(color, 0.16));
        renderer.stroke_rounded_rect(badge, 4.0, theme::with_alpha(color, 0.6), 1.0);
        let cx = badge.x + badge.width * 0.5;
        let cy = badge.y + badge.height * 0.5;
        let a = self.bearing.to_radians();
        let (dx, dy) = (a.cos(), a.sin());
        let (px, py) = (-dy, dx);
        let tip = (cx + dx * 8.0, cy + dy * 8.0);
        let l = (cx - dx * 6.0 + px * 6.0, cy - dy * 6.0 + py * 6.0);
        let r = (cx - dx * 6.0 - px * 6.0, cy - dy * 6.0 - py * 6.0);
        renderer.draw_line(tip.0, tip.1, l.0, l.1, color, 2.0);
        renderer.draw_line(l.0, l.1, r.0, r.1, color, 2.0);
        renderer.draw_line(r.0, r.1, tip.0, tip.1, color, 2.0);

        // Silhouette medallion on the right, anchored to the same vertical center.
        let sil_x = rect.x + rect.width - 18.0;
        draw_silhouette(
            renderer,
            sil_x,
            cy,
            12.0,
            self.kind.silhouette(p),
            color,
            theme::with_alpha(color, 0.35),
        );

        if !self.label.is_empty() {
            let text_area = Rect {
                x: badge.x + badge.width + hud_layout::GAP,
                y: rect.y + 4.0,
                width: (sil_x - 12.0 - badge.x - badge.width - hud_layout::GAP).max(4.0),
                height: rect.height - 8.0,
            };
            let label = truncate(renderer, &self.label, 12.0, text_area.width);
            let lx = hud_layout::center_x(renderer, text_area, &label, 12.0);
            renderer.draw_text_raw(
                &label,
                lx,
                hud_layout::center_y(text_area, 12.0),
                12.0,
                p.text,
            );
        }
    }
}

/// Display-only [`View`] for a world-space waypoint with distance and state.
#[derive(Clone)]
pub struct WaypointMarker {
    /// Affiliation controlling silhouette and color role.
    pub kind: MarkerKind,
    /// Bearing in degrees from the player.
    pub bearing: f32,
    /// Distance to the waypoint in world meters.
    pub distance: f32,
    /// Short waypoint name.
    pub label: String,
    /// Visibility/lifecycle state.
    pub state: SpatialState,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl WaypointMarker {
    /// Create a waypoint for `kind` at `bearing` degrees and `distance` meters.
    pub fn new(kind: MarkerKind, bearing: f32, distance: f32) -> Self {
        Self {
            kind,
            bearing,
            distance: distance.max(0.0),
            label: String::new(),
            state: SpatialState::Active,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the short waypoint name.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Set the visibility/lifecycle state.
    pub fn state(mut self, state: SpatialState) -> Self {
        self.state = state;
        self
    }

    /// Silhouette name (`circle`, `triangle`, `diamond`) for this waypoint.
    pub fn silhouette(&self) -> &'static str {
        self.kind.silhouette(&self.palette)
    }

    /// Themed affiliation color.
    pub fn color(&self) -> [f32; 4] {
        self.kind.color(&self.palette)
    }
}

impl View for WaypointMarker {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y(
            "img",
            &format!(
                "{} {} {:.0}m {}",
                self.kind.glyph(),
                self.label,
                self.distance,
                self.state.state_tag()
            ),
        );
        let p = &self.palette;
        let color = self.color();
        let status_color = if self.state == SpatialState::InCombat {
            p.danger
        } else {
            p.prompt
        };
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, theme::with_alpha(color, 0.9), 1.5);
        chamfer_brackets(renderer, rect, status_color, 8.0, 1.5);

        // Left silhouette bay.
        let bay = Rect {
            x: rect.x + 4.0,
            y: rect.y + 4.0,
            width: 30.0,
            height: (rect.height - 8.0).max(18.0),
        };
        renderer.fill_rounded_rect(bay, 4.0, theme::with_alpha(color, 0.14));
        let bay_cx = bay.x + bay.width * 0.5;
        let bay_cy = bay.y + bay.height * 0.5;
        draw_silhouette(
            renderer,
            bay_cx,
            bay_cy - 2.0,
            14.0,
            self.silhouette(),
            color,
            theme::with_alpha(color, 0.4),
        );
        let glyph = self.kind.glyph();
        let glyph_x = hud_layout::center_x(renderer, bay, glyph, hud_layout::MIN_GLYPH);
        renderer.draw_text_raw(
            glyph,
            glyph_x,
            text_baseline(bay.y + bay.height - 12.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text,
        );

        // Right content column: row 1 = name, row 2 = distance + status badge.
        let text_x = bay.x + bay.width + hud_layout::GAP;
        let content_right = rect.x + rect.width - hud_layout::PAD;
        let content_w = (content_right - text_x).max(12.0);
        let name = truncate(
            renderer,
            if self.label.is_empty() {
                self.state.state_tag()
            } else {
                &self.label
            },
            12.0,
            content_w,
        );
        renderer.draw_text_raw(
            &name,
            text_x,
            text_baseline(rect.y + 6.0, 12.0),
            12.0,
            p.text,
        );

        let dist = format!("{:.0}m", self.distance);
        renderer.draw_text_raw(
            &dist,
            text_x,
            text_baseline(rect.y + rect.height - 19.0, 12.0),
            12.0,
            p.text_muted,
        );
        let dist_w = renderer.measure_text(&dist, 12.0).0;
        let full_cue = format!("{} {}", self.state.cue_glyph(), self.state.state_tag());
        let short_cue = self.state.cue_glyph().to_string();
        let full_w = renderer.measure_text(&full_cue, hud_layout::MIN_GLYPH).0 + 10.0;
        let (cue, cue_w) = if content_right - full_w >= text_x + dist_w + 4.0 {
            (full_cue, full_w)
        } else {
            (
                short_cue.clone(),
                (renderer.measure_text(&short_cue, hud_layout::MIN_GLYPH).0 + 10.0).max(16.0),
            )
        };
        let badge = Rect {
            x: content_right - cue_w,
            y: rect.y + rect.height - 20.0,
            width: cue_w,
            height: 14.0,
        };
        if badge.x >= text_x + dist_w + 4.0 {
            renderer.fill_rounded_rect(badge, 3.0, theme::with_alpha(status_color, 0.20));
            renderer.stroke_rounded_rect(badge, 3.0, theme::with_alpha(status_color, 0.7), 1.0);
            let cue_x = hud_layout::center_x(renderer, badge, &cue, hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                &cue,
                cue_x,
                hud_layout::center_y(badge, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                status_color,
            );
        }
    }
}

/// Display-only [`View`] drawing a crosshair with a decaying diagonal hit pulse.
#[derive(Clone)]
pub struct ReticleHitmarker {
    /// Elapsed-time timestamp at which the last hit occurred (negative = never).
    pub trigger_at: f32,
    /// Force a live hit pulse independent of the renderer clock.
    pub triggered: bool,
    /// Pulse lifetime in seconds.
    pub duration: f32,
    /// Force reduced-motion snapping of the pulse.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl ReticleHitmarker {
    /// Create an idle reticle with no active hit pulse.
    pub fn new() -> Self {
        Self {
            trigger_at: -100.0,
            triggered: false,
            duration: 0.6,
            reduce_motion: false,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Register a hit at renderer elapsed timestamp `time`.
    pub fn trigger_at(mut self, time: f32) -> Self {
        self.trigger_at = time;
        self
    }

    /// Force a full hit pulse (use this when driving pulses from host state).
    pub fn triggered(mut self, active: bool) -> Self {
        self.triggered = active;
        self
    }

    /// Force reduced-motion snapping of the hit pulse.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Hit pulse intensity in `[0, 1]` at elapsed `now`.
    pub fn pulse_ratio(&self, now: f32) -> f32 {
        if self.triggered {
            return 1.0;
        }
        let dt = now - self.trigger_at;
        if dt < 0.0 || dt > self.duration {
            return 0.0;
        }
        if self.reduce_motion || motion_reduced() {
            if dt <= self.duration * 0.85 { 1.0 } else { 0.0 }
        } else {
            (1.0 - dt / self.duration).clamp(0.0, 1.0)
        }
    }
}

impl Default for ReticleHitmarker {
    fn default() -> Self {
        Self::new()
    }
}

impl View for ReticleHitmarker {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("img", "Reticle hitmarker");
        let p = &self.palette;
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let pulse = if self.triggered {
            1.0
        } else {
            self.pulse_ratio(renderer.elapsed_time())
        };

        // Outer reticle ring and four corner registration brackets.
        radar_ring(
            renderer,
            cx,
            cy,
            26.0,
            26.0,
            theme::with_alpha(p.prompt, 0.35),
            20,
            1.0,
        );
        let frame = Rect {
            x: cx - 30.0,
            y: cy - 30.0,
            width: 60.0,
            height: 60.0,
        };
        chamfer_brackets(renderer, frame, theme::with_alpha(p.border, 0.7), 8.0, 1.0);
        // Four static crosshair arms with a center gap.
        let gap = 5.0;
        let arm = 12.0;
        renderer.draw_line(cx - gap - arm, cy, cx - gap, cy, p.text, 2.0);
        renderer.draw_line(cx + gap, cy, cx + gap + arm, cy, p.text, 2.0);
        renderer.draw_line(cx, cy - gap - arm, cx, cy - gap, p.text, 2.0);
        renderer.draw_line(cx, cy + gap, cx, cy + gap + arm, p.text, 2.0);
        renderer.fill_ellipse(
            Rect {
                x: cx - 2.0,
                y: cy - 2.0,
                width: 4.0,
                height: 4.0,
            },
            p.prompt,
        );

        if pulse > 0.0 {
            let d = 6.0 + 12.0 * pulse;
            let color = p.critical;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                renderer.draw_line(
                    cx + sx * 4.0,
                    cy + sy * 4.0,
                    cx + sx * d,
                    cy + sy * d,
                    color,
                    2.5,
                );
            }
            // Centered status chip below the ring, clear of the reticle.
            let chip = Rect {
                x: cx - 16.0,
                y: rect.y + rect.height - 16.0,
                width: 32.0,
                height: 14.0,
            };
            renderer.fill_rounded_rect(chip, 3.0, theme::with_alpha(p.critical, 0.20));
            let hit = "HIT";
            let hit_x = hud_layout::center_x(renderer, chip, hit, hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                hit,
                hit_x,
                hud_layout::center_y(chip, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.text,
            );
            let x_badge = Rect {
                x: cx + 18.0,
                y: rect.y + 2.0,
                width: 14.0,
                height: 14.0,
            };
            renderer.fill_rounded_rect(x_badge, 3.0, theme::with_alpha(p.critical, 0.25));
            let xx = hud_layout::center_x(renderer, x_badge, "X", hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                "X",
                xx,
                hud_layout::center_y(x_badge, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.critical,
            );
        }
    }
}

/// Display-only [`View`] wrapping the existing [`MiniMap`] with Domain 3 states
/// and circle/triangle/diamond marker silhouettes.
#[derive(Clone)]
pub struct SpatialMiniMap {
    /// Underlying map geometry and player dot renderer.
    pub base: MiniMap,
    /// Typed affiliation markers in world coordinates.
    pub spatial_markers: Vec<(MarkerKind, (f32, f32))>,
    /// Active visibility/combat state.
    pub state: SpatialState,
    /// Force reduced-motion snapping on ping rings.
    pub reduce_motion: bool,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl SpatialMiniMap {
    /// Create a spatial minimap over `world_bounds`.
    pub fn new(world_bounds: (f32, f32, f32, f32)) -> Self {
        Self {
            base: MiniMap::new(world_bounds),
            spatial_markers: Vec::new(),
            state: SpatialState::Active,
            reduce_motion: false,
            palette: GamePalette::default(),
        }
    }

    /// Attach a palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Set the player's world position.
    pub fn player_position(mut self, x: f32, y: f32) -> Self {
        self.base = self.base.player_position(x, y);
        self
    }

    /// Set zoom (`1.0` = full world).
    pub fn zoom(mut self, zoom: f32) -> Self {
        self.base = self.base.zoom(zoom);
        self
    }

    /// Set the active spatial state.
    pub fn state(mut self, state: SpatialState) -> Self {
        self.state = state;
        self
    }

    /// Add a typed affiliation marker at world `(x, y)`.
    pub fn spatial_marker(mut self, kind: MarkerKind, x: f32, y: f32) -> Self {
        self.spatial_markers.push((kind, (x, y)));
        self
    }

    /// Force reduced-motion snapping.
    pub fn reduce_motion(mut self, reduced: bool) -> Self {
        self.reduce_motion = reduced;
        self
    }

    /// Non-color glyph cue for the current state.
    pub fn state_cue(&self) -> &'static str {
        self.state.cue_glyph()
    }

    /// Silhouette name of the `index`-th typed marker.
    pub fn marker_silhouette(&self, index: usize) -> &'static str {
        self.spatial_markers
            .get(index)
            .map(|(kind, _)| kind.silhouette(&self.palette))
            .unwrap_or("none")
    }
}

impl View for SpatialMiniMap {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", "Spatial minimap");
        let p = &self.palette;
        self.base.render(renderer, rect);
        // `MiniMap::render` pushes a vnode translation without popping it;
        // balance that push so our overlay coordinates stay absolute.
        renderer.pop_vnode();

        let (min_x, min_y, max_x, max_y) = self.base.world_bounds;
        let x_scale = rect.width / ((max_x - min_x).max(0.001) * self.base.zoom);
        let y_scale = rect.height / ((max_y - min_y).max(0.001) * self.base.zoom);

        // Radar rings + sweep centered on the player, clipped to the map interior.
        if rect.height >= 60.0 {
            let header_bottom = rect.y + 2.0 + hud_layout::HEADER_H;
            let footer_top = rect.y + rect.height - 20.0;
            let cx = rect.x + (self.base.player_position.0 - min_x) * x_scale;
            let cy = rect.y + (self.base.player_position.1 - min_y) * y_scale;
            let max_r = (cx - (rect.x + 8.0))
                .min((rect.x + rect.width - 8.0) - cx)
                .min(cy - (header_bottom + 4.0))
                .min((footer_top - 4.0) - cy)
                .max(8.0);
            let r = (rect.width.min(rect.height) * 0.42).min(max_r);
            let ring_color = theme::with_alpha(p.prompt, 0.42);
            radar_ring(renderer, cx, cy, r * 0.45, r * 0.45, ring_color, 20, 1.0);
            radar_ring(renderer, cx, cy, r * 0.78, r * 0.78, ring_color, 24, 1.0);
            radar_ring(
                renderer,
                cx,
                cy,
                r,
                r,
                theme::with_alpha(p.prompt, 0.30),
                28,
                1.0,
            );
            renderer.draw_line(
                cx,
                cy,
                cx + r * 0.72,
                cy - r * 0.72,
                theme::with_alpha(p.prompt, 0.75),
                1.5,
            );
            renderer.draw_line(
                rect.x + 4.0,
                cy,
                rect.x + rect.width - 4.0,
                cy,
                theme::with_alpha(p.border, 0.35),
                1.0,
            );
            renderer.draw_line(
                cx,
                header_bottom,
                cx,
                footer_top,
                theme::with_alpha(p.border, 0.35),
                1.0,
            );
        }

        for (kind, pos) in &self.spatial_markers {
            let x = rect.x + (pos.0 - min_x) * x_scale;
            let y = rect.y + (pos.1 - min_y) * y_scale;
            if x >= rect.x + 8.0
                && x <= rect.x + rect.width - 8.0
                && y >= rect.y + 22.0
                && y <= rect.y + rect.height - 8.0
            {
                let color = kind.color(p);
                draw_silhouette(
                    renderer,
                    x,
                    y,
                    13.0,
                    kind.silhouette(p),
                    color,
                    theme::with_alpha(color, 0.35),
                );
                let g = kind.glyph();
                let g_rect = Rect {
                    x: x - 8.0,
                    y: y - 21.0,
                    width: 16.0,
                    height: 12.0,
                };
                let gx = hud_layout::center_x(renderer, g_rect, g, hud_layout::MIN_GLYPH);
                renderer.draw_text_raw(
                    g,
                    gx,
                    hud_layout::center_y(g_rect, hud_layout::MIN_GLYPH),
                    hud_layout::MIN_GLYPH,
                    p.text,
                );
            }
        }

        // Layered status border and anchored header badge.
        let state_color = match self.state {
            SpatialState::InCombat => p.danger,
            SpatialState::Pinged => p.prompt,
            SpatialState::Occluded => p.warning,
            SpatialState::Zoomed => p.shield,
            SpatialState::Behind => p.text_muted,
            SpatialState::Active => p.focus,
        };
        let frame = if self.state == SpatialState::InCombat {
            Rect {
                x: rect.x - 2.0,
                y: rect.y - 2.0,
                width: rect.width + 4.0,
                height: rect.height + 4.0,
            }
        } else {
            rect
        };
        renderer.stroke_rounded_rect(frame, 6.0, theme::with_alpha(state_color, 0.85), 2.0);
        chamfer_brackets(renderer, frame, state_color, 10.0, 1.5);
        let header = Rect {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            width: (rect.width - 4.0).max(4.0),
            height: hud_layout::HEADER_H,
        };
        renderer.draw_linear_gradient(
            header,
            theme::with_alpha(state_color, 0.18),
            theme::with_alpha(state_color, 0.0),
            0.0,
        );
        renderer.draw_line(
            rect.x + 4.0,
            header.y + header.height,
            rect.x + rect.width - 4.0,
            header.y + header.height,
            theme::with_alpha(state_color, 0.6),
            1.0,
        );
        if self.state == SpatialState::Pinged {
            let cx = rect.x + (self.base.player_position.0 - min_x) * x_scale;
            let cy = rect.y + (self.base.player_position.1 - min_y) * y_scale;
            let r = if self.reduce_motion || motion_reduced() {
                16.0
            } else {
                12.0 + (renderer.elapsed_time() * 12.0).rem_euclid(16.0)
            };
            radar_ring(renderer, cx, cy, r, r, state_color, 20, 2.0);
        }
        if self.state == SpatialState::Occluded && rect.height >= 40.0 {
            let mut x = rect.x + 10.0;
            while x < rect.x + rect.width - 8.0 {
                renderer.draw_line(
                    x,
                    rect.y + 24.0,
                    (x + 10.0).min(rect.x + rect.width - 4.0),
                    rect.y + rect.height - 6.0,
                    theme::with_alpha(p.text_muted, 0.55),
                    1.0,
                );
                x += 20.0;
            }
        }
        let tag = format!("{} {}", self.state.cue_glyph(), self.state.state_tag());
        renderer.draw_text_raw(
            &tag,
            rect.x + hud_layout::PAD,
            text_baseline(header.y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            state_color,
        );
        let zoom_tag = format!("{}x", self.base.zoom);
        let zx = hud_layout::right_x(
            renderer,
            rect,
            &zoom_tag,
            hud_layout::MIN_GLYPH,
            hud_layout::PAD,
        );
        renderer.draw_text_raw(
            &zoom_tag,
            zx,
            text_baseline(header.y + 6.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            p.text,
        );
        if rect.height >= 60.0 {
            let footer = Rect {
                x: rect.x + 2.0,
                y: rect.y + rect.height - 20.0,
                width: (rect.width - 4.0).max(4.0),
                height: 18.0,
            };
            renderer.draw_line(
                footer.x,
                footer.y,
                footer.x + footer.width,
                footer.y,
                theme::with_alpha(p.border, 0.5),
                1.0,
            );
            let legend = format!(
                "{} {} {}",
                MarkerKind::Friend.glyph(),
                MarkerKind::Foe.glyph(),
                MarkerKind::Objective.glyph()
            );
            let lx = hud_layout::center_x(renderer, footer, &legend, hud_layout::MIN_GLYPH);
            renderer.draw_text_raw(
                &legend,
                lx,
                hud_layout::center_y(footer, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                p.text_muted,
            );
        }
    }
}
