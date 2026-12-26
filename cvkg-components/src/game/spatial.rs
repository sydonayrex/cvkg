//! Navigation and spatial cues: compass, off-screen indicators, waypoints, reticle and spatial minimap.
//!
//! All bearings, distances and world positions are host-driven; CVKG only draws
//! them. Every role (friend/foe/objective, combat/ping/occlusion) carries a
//! distinct silhouette or glyph so no distinction relies on color alone, and all
//! HUD glyphs are at least 10px for 10-foot readability.

use crate::{
    game::{GamePalette, MiniMap},
    spring_hook::motion_reduced,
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
    desired_top - size * 0.25
}

/// Draw one of the three marker silhouettes (circle, triangle, diamond) centered
/// at `(cx, cy)` with at least `size` px extent.
///
/// Shapes are drawn as outlines plus a small center pip so they remain readable
/// over the minimap surface and distinguishable in grayscale.
fn draw_silhouette(
    renderer: &mut dyn Renderer,
    cx: f32,
    cy: f32,
    size: f32,
    silhouette: &str,
    color: [f32; 4],
) {
    let r = (size * 0.5).max(5.0);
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

        let cx = rect.x + rect.width * 0.5;
        let span_deg = 240.0;
        let px_per_deg = rect.width / span_deg;
        let center_y = rect.y + rect.height * 0.62;

        // Center heading caret and degree readout.
        renderer.draw_line(
            cx,
            rect.y + 4.0,
            cx,
            rect.y + rect.height - 4.0,
            p.prompt,
            2.0,
        );
        renderer.draw_text_raw(
            "^",
            cx - 5.0,
            text_baseline(rect.y + 3.0, 12.0),
            12.0,
            p.prompt,
        );
        let heading = format!("{:.0}° {}", self.bearing, Self::cardinal_label(self.bearing));
        renderer.draw_text_raw(
            &heading,
            rect.x + 8.0,
            text_baseline(rect.y + rect.height - 15.0, 10.0),
            10.0,
            p.text,
        );

        // Minor graduated ticks across the visible arc.
        let mut deg = -120;
        while deg <= 120 {
            let x = cx + deg as f32 * px_per_deg;
            renderer.draw_line(
                x,
                center_y - 6.0,
                x,
                center_y + 2.0,
                p.text_muted,
                1.0,
            );
            deg += 15;
        }

        // Cardinal labels at their exact bearings, even when off the 15° grid.
        for (cardinal, label) in [
            (0.0, "N"),
            (90.0, "E"),
            (180.0, "S"),
            (270.0, "W"),
        ] {
            let delta = ((cardinal - self.bearing + 540.0).rem_euclid(360.0)) - 180.0;
            if delta.abs() > 115.0 {
                continue;
            }
            let x = cx + delta * px_per_deg;
            renderer.draw_line(x, center_y - 13.0, x, center_y + 3.0, p.text, 2.0);
            let (lw, _) = renderer.measure_text(label, 12.0);
            renderer.draw_text_raw(
                label,
                (x - lw * 0.5).clamp(rect.x + 3.0, rect.x + rect.width - lw - 3.0),
                text_baseline(rect.y + 6.0, 12.0),
                12.0,
                p.text,
            );
        }

        // Target caret clamped to the strip width.
        if let Some((_, label)) = &self.target {
            let offset = self.target_offset().clamp(-115.0, 115.0);
            let tx = cx + offset * px_per_deg;
            let (lw, _) = renderer.measure_text(label, 12.0);
            let lx = (tx - lw * 0.5).clamp(rect.x + 3.0, rect.x + rect.width - lw - 3.0);
            renderer.draw_text_raw(
                label,
                lx,
                text_baseline(center_y + 5.0, 12.0),
                12.0,
                p.prompt,
            );
            renderer.draw_line(
                tx,
                center_y - 16.0,
                tx,
                center_y - 8.0,
                p.prompt,
                2.5,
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
    ///
    /// Contract: the returned point always lies on or inside `viewport`, so an
    /// off-screen target arrow never escapes the frame.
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
        renderer.stroke_rounded_rect(rect, 6.0, color, 2.0);

        // Arrow triangle rotated toward the target bearing.
        let cx = rect.x + 18.0;
        let cy = rect.y + rect.height * 0.5;
        let a = self.bearing.to_radians();
        let (dx, dy) = (a.cos(), a.sin());
        let (px, py) = (-dy, dx);
        let tip = (cx + dx * 9.0, cy + dy * 9.0);
        let l = (cx - dx * 7.0 + px * 7.0, cy - dy * 7.0 + py * 7.0);
        let r = (cx - dx * 7.0 - px * 7.0, cy - dy * 7.0 - py * 7.0);
        renderer.draw_line(tip.0, tip.1, l.0, l.1, color, 2.5);
        renderer.draw_line(l.0, l.1, r.0, r.1, color, 2.5);
        renderer.draw_line(r.0, r.1, tip.0, tip.1, color, 2.5);
        draw_silhouette(
            renderer,
            rect.x + rect.width - 16.0,
            cy,
            12.0,
            self.kind.silhouette(p),
            color,
        );
        if !self.label.is_empty() {
            renderer.draw_text_raw(
                &self.label,
                rect.x + 32.0,
                text_baseline(rect.y + rect.height * 0.5 - 7.0, 12.0),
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
        renderer.fill_rounded_rect(rect, 6.0, p.surface_elevated);
        renderer.stroke_rounded_rect(rect, 6.0, color, 2.0);
        draw_silhouette(
            renderer,
            rect.x + 18.0,
            rect.y + rect.height * 0.5,
            14.0,
            self.silhouette(),
            color,
        );
        renderer.draw_text_raw(
            self.kind.glyph(),
            rect.x + 12.0,
            text_baseline(rect.y + rect.height - 15.0, 10.0),
            10.0,
            p.text,
        );
        let text_x = rect.x + 34.0;
        let name = if self.label.is_empty() {
            self.state.state_tag()
        } else {
            self.label.as_str()
        };
        renderer.draw_text_raw(
            name,
            text_x,
            text_baseline(rect.y + 7.0, 12.0),
            12.0,
            p.text,
        );
        let dist = format!("{:.0}m", self.distance);
        renderer.draw_text_raw(
            &dist,
            text_x,
            text_baseline(rect.y + rect.height - 18.0, 12.0),
            12.0,
            p.text_muted,
        );
        let cue = format!("{} {}", self.state.cue_glyph(), self.state.state_tag());
        let (cw, _) = renderer.measure_text(&cue, 10.0);
        renderer.draw_text_raw(
            &cue,
            rect.x + rect.width - cw - 6.0,
            text_baseline(rect.y + 7.0, 10.0),
            10.0,
            if self.state == SpatialState::InCombat {
                p.danger
            } else {
                p.prompt
            },
        );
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

    /// Force a full hit pulse (use this when driving pulses from host state
    /// rather than renderer elapsed time).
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
    ///
    /// Reduced motion snaps to either full pulse or idle rather than fading;
    /// otherwise the pulse decays linearly over `duration`.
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
            renderer.draw_text_raw(
                "HIT",
                cx - 10.0,
                text_baseline(rect.y + rect.height - 14.0, 10.0),
                10.0,
                p.text,
            );
            renderer.draw_text_raw(
                "X",
                cx + 12.0,
                text_baseline(rect.y + 3.0, 10.0),
                10.0,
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
        // balance that push so our overlay coordinates stay absolute and do
        // not double-translate when multiple minimaps share a frame.
        renderer.pop_vnode();

        let (min_x, min_y, max_x, max_y) = self.base.world_bounds;
        let x_scale = rect.width / ((max_x - min_x).max(0.001) * self.base.zoom);
        let y_scale = rect.height / ((max_y - min_y).max(0.001) * self.base.zoom);

        for (kind, pos) in &self.spatial_markers {
            let x = rect.x + (pos.0 - min_x) * x_scale;
            let y = rect.y + (pos.1 - min_y) * y_scale;
            if x >= rect.x + 6.0
                && x <= rect.x + rect.width - 6.0
                && y >= rect.y + 18.0
                && y <= rect.y + rect.height - 6.0
            {
                draw_silhouette(
                    renderer,
                    x,
                    y,
                    14.0,
                    kind.silhouette(p),
                    kind.color(p),
                );
                renderer.draw_text_raw(
                    kind.glyph(),
                    x + 7.0,
                    text_baseline(y - 12.0, 10.0),
                    10.0,
                    p.text,
                );
            }
        }

        // State border and status tag: always paired with a unique glyph.
        let state_color = match self.state {
            SpatialState::InCombat => p.danger,
            SpatialState::Pinged => p.prompt,
            SpatialState::Occluded => p.warning,
            SpatialState::Zoomed => p.shield,
            SpatialState::Behind => p.text_muted,
            SpatialState::Active => p.focus,
        };
        if self.state == SpatialState::InCombat {
            let outer = Rect {
                x: rect.x - 2.0,
                y: rect.y - 2.0,
                width: rect.width + 4.0,
                height: rect.height + 4.0,
            };
            renderer.stroke_rounded_rect(outer, 6.0, state_color, 2.0);
        } else {
            renderer.stroke_rounded_rect(rect, 4.0, state_color, 2.0);
        }
        if self.state == SpatialState::Pinged {
            let cx = rect.x + (self.base.player_position.0 - min_x) * x_scale;
            let cy = rect.y + (self.base.player_position.1 - min_y) * y_scale;
            let r = if self.reduce_motion || motion_reduced() {
                16.0
            } else {
                12.0 + (renderer.elapsed_time() * 12.0).rem_euclid(16.0)
            };
            renderer.stroke_ellipse(
                Rect {
                    x: cx - r,
                    y: cy - r,
                    width: r * 2.0,
                    height: r * 2.0,
                },
                state_color,
                2.0,
            );
        }
        if self.state == SpatialState::Occluded && rect.height >= 40.0 {
            let mut x = rect.x + 10.0;
            while x < rect.x + rect.width - 8.0 {
                renderer.draw_line(
                    x,
                    rect.y + 20.0,
                    (x + 10.0).min(rect.x + rect.width - 4.0),
                    rect.y + rect.height - 6.0,
                    p.text_muted,
                    1.0,
                );
                x += 20.0;
            }
        }
        let tag = format!(
            "{} {}",
            self.state.cue_glyph(),
            self.state.state_tag()
        );
        renderer.draw_text_raw(
            &tag,
            rect.x + 6.0,
            text_baseline(rect.y + 4.0, 10.0),
            10.0,
            state_color,
        );
        let zoom_tag = format!("{}x", self.base.zoom);
        let (zw, _) = renderer.measure_text(&zoom_tag, 10.0);
        renderer.draw_text_raw(
            &zoom_tag,
            rect.x + rect.width - zw - 6.0,
            text_baseline(rect.y + 4.0, 10.0),
            10.0,
            p.text,
        );
        if rect.height >= 60.0 {
            let legend = format!(
                "{} {} {}",
                MarkerKind::Friend.glyph(),
                MarkerKind::Foe.glyph(),
                MarkerKind::Objective.glyph()
            );
            renderer.draw_text_raw(
                &legend,
                rect.x + 6.0,
                text_baseline(rect.y + rect.height - 15.0, 10.0),
                10.0,
                p.text_muted,
            );
        }
    }
}
