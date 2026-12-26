//! Themed liquid and solid material presets with pointer-reactive ripples.
//!
//! [`MaterialPreset`] pairs one of the nine [`MaterialKind`] variants with its
//! physical/tunable [`MaterialSpec`] and a [`cvkg_core::SemanticColors`]
//! palette. [`draw_material_surface`] renders distinct, theme-derived surfaces
//! using only `SoftwareRenderer`-safe primitives (`fill_rect`,
//! `fill_rounded_rect`, `stroke_rounded_rect`, `draw_linear_gradient`,
//! `draw_line`), with every color finalized through
//! [`crate::theme::with_alpha`]. [`MaterialSurface`] wires pointer events into
//! [`LiquidRippleState`] via CVKG system state.

use cvkg_core::{Color, Rect, Renderer, View};
pub use cvkg_materials::{
    LiquidMaterial as LiquidKind, MaterialKind, SolidMaterial as SolidKind,
};
use cvkg_materials::{LiquidMaterial, LiquidRippleState, MaterialSpec, SolidMaterial};

/// A material model bound to a semantic theme palette.
#[derive(Debug, Clone)]
pub struct MaterialPreset {
    /// Visual material family and variant.
    pub kind: MaterialKind,
    /// Physical constants and common tunable color controls.
    pub spec: MaterialSpec,
    /// Semantic colors supplying surface luminance and accents.
    pub palette: cvkg_core::SemanticColors,
}

impl Default for MaterialPreset {
    /// Default preset: Liquid Glass using the active theme's semantic tokens.
    fn default() -> Self {
        Self::for_kind(MaterialKind::Liquid(LiquidMaterial::LiquidGlass))
    }
}

impl MaterialPreset {
    /// Build a preset for `kind` from the currently active theme context.
    pub fn for_kind(kind: MaterialKind) -> Self {
        fn token(key: &str) -> Color {
            let c = crate::theme::color(key);
            Color::new(c[0], c[1], c[2], c[3])
        }
        let palette = cvkg_core::SemanticColors {
            primary: token("primary"),
            secondary: token("secondary"),
            accent: token("accent"),
            background: token("background"),
            surface: token("surface"),
            error: token("error"),
            warning: token("warning"),
            success: token("success"),
            text: token("text"),
            text_dim: token("text_dim"),
        };
        Self {
            kind,
            spec: MaterialSpec::preset(kind),
            palette,
        }
    }

    /// Rebind this preset to a different semantic palette.
    pub fn with_palette(mut self, palette: cvkg_core::SemanticColors) -> Self {
        self.palette = palette;
        self
    }

    /// Apply a tunable spec (hue, brightness, contrast, tint) to this preset.
    pub fn with_spec(mut self, spec: MaterialSpec) -> Self {
        self.spec = spec;
        self
    }
}

/// Interactive View wrapper that owns pointer-driven ripple state in system state.
///
/// Pointer events are ignored for solids and when viscosity is disabled. When
/// reduced motion or `NO_ANIMATIONS` is active, ripples are cleared instead of
/// animated.
#[derive(Debug, Clone)]
pub struct MaterialSurface {
    /// The material rendered by this surface.
    pub preset: MaterialPreset,
    /// Stable system-state key for this surface's ripple simulation.
    pub state_id: u64,
}

impl MaterialSurface {
    /// Create a surface for `kind` with a stable default state key.
    pub fn new(kind: MaterialKind) -> Self {
        Self {
            preset: MaterialPreset::for_kind(kind),
            state_id: cvkg_core::use_state_hash(&format!("material_surface_{kind:?}")),
        }
    }

    /// Use a custom semantic palette.
    pub fn with_palette(mut self, palette: cvkg_core::SemanticColors) -> Self {
        self.preset = self.preset.with_palette(palette);
        self
    }

    /// Use a custom physical/tunable spec.
    pub fn with_spec(mut self, spec: MaterialSpec) -> Self {
        self.preset = self.preset.with_spec(spec);
        self
    }

    /// Use an explicit system-state key (unique per instance).
    pub fn with_state_id(mut self, state_id: u64) -> Self {
        self.state_id = state_id;
        self
    }
}

impl View for MaterialSurface {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let reduce = reduce_motion();
        let (get_state, set_state) = cvkg_core::use_state(self.state_id, LiquidRippleState::new());
        let mut ripples = get_state();
        ripples.step(renderer.delta_time(), reduce);
        set_state(ripples.clone());

        draw_material_surface(renderer, rect, &self.preset, Some(&ripples));

        let state_id = self.state_id;
        let enabled = self.preset.spec.viscosity_enabled && self.preset.spec.is_liquid();
        let force = self.preset.spec.pointer_force.unwrap_or(0.0);
        let surface = rect;

        renderer.register_handler(
            "pointermove",
            std::sync::Arc::new(move |event| {
                if reduce || !enabled {
                    return;
                }
                if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                    let (get, set) = cvkg_core::use_state(state_id, LiquidRippleState::new());
                    let mut state = get();
                    let nx = if surface.width > 0.0 {
                        (x - surface.x) / surface.width
                    } else {
                        0.0
                    };
                    let ny = if surface.height > 0.0 {
                        (y - surface.y) / surface.height
                    } else {
                        0.0
                    };
                    state.push_pointer(nx, ny, force * 0.55, enabled);
                    set(state);
                }
            }),
        );
        renderer.register_handler(
            "pointerdown",
            std::sync::Arc::new(move |event| {
                if reduce || !enabled {
                    return;
                }
                if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                    let (get, set) = cvkg_core::use_state(state_id, LiquidRippleState::new());
                    let mut state = get();
                    let nx = if surface.width > 0.0 {
                        (x - surface.x) / surface.width
                    } else {
                        0.0
                    };
                    let ny = if surface.height > 0.0 {
                        (y - surface.y) / surface.height
                    } else {
                        0.0
                    };
                    state.push_pointer(nx, ny, force, enabled);
                    set(state);
                }
            }),
        );
    }
}

// ── Reduced motion ─────────────────────────────────────────────────────────

fn reduce_motion() -> bool {
    cvkg_core::is_reduced_motion()
        || matches!(
            std::env::var("NO_ANIMATIONS").as_deref(),
            Ok("1" | "true" | "TRUE" | "True")
        )
}

// ── Palette-derived color helpers ──────────────────────────────────────────

trait Rgba {
    fn rgba(self) -> [f32; 4];
}

impl Rgba for Color {
    fn rgba(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Rgba for [f32; 4] {
    fn rgba(self) -> [f32; 4] {
        self
    }
}

fn mix(a: impl Rgba, b: impl Rgba, t: f32) -> [f32; 4] {
    let a = a.rgba();
    let b = b.rgba();
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

fn shade(c: impl Rgba, factor: f32) -> [f32; 4] {
    let c = c.rgba();
    [
        (c[0] * factor).min(1.0),
        (c[1] * factor).min(1.0),
        (c[2] * factor).min(1.0),
        c[3],
    ]
}

fn ink(base: impl Rgba, alpha: f32) -> [f32; 4] {
    crate::theme::with_alpha(base.rgba(), alpha)
}

/// Nominal brightness / contrast for each of the nine materials (sheet values).
fn nominal_brightness_contrast(kind: MaterialKind) -> (f32, f32) {
    match kind {
        MaterialKind::Liquid(LiquidMaterial::LiquidGlass) => (0.85, 0.92),
        MaterialKind::Liquid(LiquidMaterial::LiquidMetal) => (1.00, 0.88),
        MaterialKind::Liquid(LiquidMaterial::LiquidCeramic) => (0.78, 0.82),
        MaterialKind::Liquid(LiquidMaterial::LiquidPorcelain) => (0.84, 0.76),
        MaterialKind::Liquid(LiquidMaterial::LiquidResin) => (0.86, 0.85),
        MaterialKind::Solid(SolidMaterial::Leather) => (0.62, 0.78),
        MaterialKind::Solid(SolidMaterial::MachinedMetal) => (0.50, 0.85),
        MaterialKind::Solid(SolidMaterial::Clay) => (0.70, 0.65),
        MaterialKind::Solid(SolidMaterial::PrismaticMetal) => (0.92, 0.96),
    }
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 4] {
    let h = ((h % 360.0) + 360.0) % 360.0;
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [(r + m).min(1.0), (g + m).min(1.0), (b + m).min(1.0), 1.0]
}

/// Build a themed base tint from a sheet hue, a semantic luminance source, and
/// the spec's common tunable controls (hue offset, brightness, contrast, tint).
///
/// Luminance is taken from `palette.text` (theme-derived), so changing themes
/// changes material brightness without any hardcoded RGBA color.
fn themed_color(
    p: &MaterialPreset,
    hue: f32,
    saturation: f32,
    luminance_scale: f32,
) -> [f32; 4] {
    let c = &p.palette;
    let spec = &p.spec;
    let (nom_b, nom_c) = nominal_brightness_contrast(spec.kind);
    let text_lum = (c.text.r + c.text.g + c.text.b) / 3.0;
    let base_lum = text_lum.max(0.55); // legible on dark IDE surfaces
    let b_scale = (spec.brightness / nom_b).clamp(0.25, 2.0);
    let c_scale = (spec.contrast / nom_c).clamp(0.25, 2.0);

    let mut rgb = hsv_to_rgb(hue + spec.hue_offset, saturation, (base_lum * luminance_scale * b_scale).clamp(0.04, 1.0));
    for ch in &mut rgb[..3] {
        *ch = (((*ch - 0.5) * c_scale) + 0.5).clamp(0.0, 1.0);
    }
    if let Some(t) = spec.tint {
        rgb = mix(rgb, t, 0.45);
        rgb[3] = 1.0;
    }
    rgb
}

fn inset(r: Rect, d: f32) -> Rect {
    Rect::new(
        r.x + d,
        r.y + d,
        (r.width - 2.0 * d).max(1.0),
        (r.height - 2.0 * d).max(1.0),
    )
}

fn offset_rect(r: Rect, dx: f32, dy: f32) -> Rect {
    Rect::new(r.x + dx, r.y + dy, r.width, r.height)
}

fn circle(cx: f32, cy: f32, diameter: f32) -> Rect {
    Rect::new(cx - diameter * 0.5, cy - diameter * 0.5, diameter, diameter)
}

fn is_compact(rect: Rect) -> bool {
    rect.height < 90.0
}

fn polyline(renderer: &mut dyn Renderer, pts: &[[f32; 2]], color: [f32; 4], width: f32) {
    for pair in pts.windows(2) {
        renderer.draw_line(pair[0][0], pair[0][1], pair[1][0], pair[1][1], color, width);
    }
}

fn wave_points(rect: Rect, y_center: f32, amp: f32, phase: f32, cycles: f32) -> Vec<[f32; 2]> {
    let steps = 24;
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            let x = rect.x + rect.width * t;
            let y = y_center + (t * std::f32::consts::TAU * cycles + phase).sin() * amp;
            [x, y]
        })
        .collect()
}

/// Fill a triangular facet with 2px horizontal scanlines clipped to `clip`.
///
/// Uses only `fill_rect`, so it stays SoftwareRenderer-safe while producing
/// genuine polygonal facets for PrismaticMetal.
fn fill_triangle(
    renderer: &mut dyn Renderer,
    a: [f32; 2],
    b: [f32; 2],
    c: [f32; 2],
    clip: Rect,
    color: [f32; 4],
) {
    let mut verts = [a, b, c];
    verts.sort_by(|p, q| p[1].total_cmp(&q[1]));
    let (top, mid, bot) = (verts[0], verts[1], verts[2]);
    let x_at = |p: [f32; 2], q: [f32; 2], y: f32| -> f32 {
        if (q[1] - p[1]).abs() < 1e-4 {
            p[0]
        } else {
            p[0] + (q[0] - p[0]) * ((y - p[1]) / (q[1] - p[1]))
        }
    };
    let y_start = top[1].max(clip.y);
    let y_end = bot[1].min(clip.y + clip.height);
    let mut y = y_start;
    while y < y_end {
        let sample = y + 0.75;
        let (x1, x2) = if sample <= mid[1] {
            (x_at(top, mid, sample), x_at(top, bot, sample))
        } else {
            (x_at(mid, bot, sample), x_at(top, bot, sample))
        };
        let xl = x1.min(x2).max(clip.x);
        let xr = x1.max(x2).min(clip.x + clip.width);
        if xr > xl {
            // Slight vertical overlap prevents 1px seams between scanlines.
            renderer.fill_rect(Rect::new(xl, y, xr - xl, 2.2), color);
        }
        y += 1.5;
    }
}

fn stitches(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], step: f32, dash: f32) {
    let mut x = rect.x;
    while x + dash <= rect.x + rect.width {
        renderer.draw_line(x, rect.y, x + dash, rect.y, color, 1.4);
        renderer.draw_line(
            x,
            rect.y + rect.height,
            x + dash,
            rect.y + rect.height,
            color,
            1.4,
        );
        x += step;
    }
    let mut y = rect.y + step * 0.5;
    while y + dash <= rect.y + rect.height {
        renderer.draw_line(rect.x, y, rect.x, y + dash, color, 1.4);
        renderer.draw_line(
            rect.x + rect.width,
            y,
            rect.x + rect.width,
            y + dash,
            color,
            1.4,
        );
        y += step;
    }
}

/// Draw concentric pointer ripple rings for a liquid surface.
fn draw_ripples(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset, ripples: &LiquidRippleState) {
    if !p.spec.viscosity_enabled || reduce_motion() || ripples.ripples.is_empty() {
        return;
    }
    let base = themed_color(p, p.spec.base_hue.unwrap_or(194.0), 0.22, 1.0);
    let highlight = mix(base, p.palette.text, 0.55);
    for r in &ripples.ripples {
        let t = (r.age / ripples.lifetime.max(0.01)).clamp(0.0, 1.0);
        let fade = (1.0 - t) * r.strength;
        let cx = rect.x + r.x * rect.width;
        let cy = rect.y + r.y * rect.height;
        // Up to three concentric expanding rings per pointer impulse.
        for ring in 0..3 {
            let radius = (t * 0.42 + ring as f32 * 0.07 + 0.03)
                * rect.width.min(rect.height)
                * (0.6 + r.strength * 0.6);
            let alpha = (fade * (0.75 - ring as f32 * 0.18)).max(0.0);
            if alpha > 0.02 && radius > 2.0 {
                renderer.stroke_rounded_rect(
                    circle(cx, cy, radius * 2.0),
                    radius,
                    ink(if ring == 0 { highlight } else { base }, alpha),
                    1.5,
                );
            }
        }
    }
}

// ── PART I: LIQUID MATERIALS ───────────────────────────────────────────────

fn draw_liquid_glass(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.18;
    let hue = p.spec.base_hue.unwrap_or(194.0);
    let body = themed_color(p, hue, 0.42, 0.62);
    let rim = themed_color(p, hue, 0.55, 0.92);
    let dark = shade(mix(c.surface, body, 0.35), 0.65);

    renderer.stroke_rounded_rect(inset(rect, -2.0), r + 2.0, ink(rim, 0.28), 2.6);
    renderer.fill_rounded_rect(rect, r, ink(dark, 0.92));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.25),
        ink(body, 0.72),
        ink(mix(body, rim, 0.45), 0.80),
        0.0,
    );
    // Inner rim refraction rings + frosted band.
    let rings: &[(f32, f32)] = if compact { &[(3.0, 0.75)] } else { &[(3.0, 0.80), (7.0, 0.42), (12.0, 0.22)] };
    for (d, a) in rings {
        renderer.stroke_rounded_rect(
            inset(rect, *d),
            (r - *d).max(2.0),
            ink(if *d > 7.0 { rim } else { c.text.rgba() }, *a),
            1.5,
        );
    }
    let band = Rect::new(
        rect.x + rect.width * 0.10,
        rect.y + rect.height * (if compact { 0.34 } else { 0.38 }),
        rect.width * 0.80,
        rect.height * (if compact { 0.30 } else { 0.24 }),
    );
    renderer.fill_rounded_rect(band, r * 0.4, ink(mix(c.text, body, 0.45), 0.20));

    // Volumetric caustic curves.
    let curves = if compact { 1 } else { 2 };
    for i in 0..curves {
        let phase = if i == 0 { 0.35 } else { 2.45 };
        let yc = rect.y + rect.height * (if compact { 0.52 } else { 0.34 + i as f32 * 0.34 });
        let pts = wave_points(inset(rect, 10.0), yc, rect.height * 0.12, phase, 1.15);
        polyline(renderer, &pts, ink(rim, 0.32), 5.0);
        polyline(renderer, &pts, ink(c.text, 0.62), 1.4);
    }
    renderer.draw_line(
        rect.x + r * 0.7,
        rect.y + 5.0,
        rect.x + rect.width * 0.42,
        rect.y + 5.0,
        ink(c.text, 0.90),
        2.0,
    );
}

fn draw_liquid_metal(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let r = rect.width.min(rect.height) * 0.18;
    let chrome = themed_color(p, p.spec.base_hue.unwrap_or(0.0), 0.04, 1.0);
    let dark = shade(mix(c.surface, chrome, 0.20), 0.55);

    renderer.fill_rounded_rect(rect, r, ink(dark, 0.98));
    let inner = inset(rect, r * 0.22);
    for i in 0..4 {
        let stops: [[f32; 4]; 2] = if i % 2 == 0 {
            [ink(shade(chrome, 0.45), 0.96), ink(chrome, 0.98)]
        } else {
            [ink(chrome, 0.98), ink(shade(chrome, 0.45), 0.96)]
        };
        renderer.draw_linear_gradient(
            Rect::new(
                inner.x + inner.width * (i as f32 / 4.0),
                inner.y,
                inner.width * 0.25 + 1.0,
                inner.height,
            ),
            stops[0],
            stops[1],
            0.0,
        );
    }
    renderer.stroke_rounded_rect(rect, r, ink(c.text, 0.78), 2.0);
    renderer.stroke_rounded_rect(inset(rect, 3.0), (r - 3.0).max(2.0), ink(dark, 0.65), 1.6);

    let ridges = if is_compact(rect) { 2 } else { 4 };
    for i in 0..ridges {
        let yc = rect.y + rect.height * ((i as f32 + 1.0) / (ridges as f32 + 1.0));
        let pts = wave_points(inset(rect, 10.0), yc, rect.height * 0.055, i as f32 * 1.1, 1.6);
        let trough: Vec<[f32; 2]> = pts.iter().map(|[x, y]| [*x, *y + 4.0]).collect();
        polyline(renderer, &trough, ink(dark, 0.45), 2.8);
        polyline(renderer, &pts, ink(c.text, 0.90), 2.0);
    }
    let d = rect.width.min(rect.height) * 0.09;
    for (cx, cy) in [
        (rect.x + r * 0.75, rect.y + r * 0.75),
        (rect.x + rect.width - r * 0.75, rect.y + r * 0.75),
        (rect.x + r * 0.75, rect.y + rect.height - r * 0.75),
        (
            rect.x + rect.width - r * 0.75,
            rect.y + rect.height - r * 0.75,
        ),
    ] {
        renderer.fill_rounded_rect(circle(cx, cy, d), d * 0.5, ink(dark, 0.95));
        renderer.stroke_rounded_rect(circle(cx, cy, d), d * 0.5, ink(c.text, 0.80), 1.2);
        renderer.fill_rounded_rect(
            circle(cx - d * 0.12, cy - d * 0.12, d * 0.36),
            d * 0.18,
            ink(c.text, 0.92),
        );
    }
}

fn draw_liquid_ceramic(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.18;
    let hue = p.spec.base_hue.unwrap_or(24.0);
    let slip = themed_color(p, hue, 0.58, 0.86);
    let sss_rim = themed_color(p, hue + 6.0, 0.66, 1.0);
    let trough = shade(slip, 0.72);

    renderer.fill_rounded_rect(rect, r, ink(slip, 0.98));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.25),
        ink(mix(slip, c.text, 0.10), 0.60),
        ink(shade(slip, 0.82), 0.60),
        0.0,
    );
    // Thick shear-thinning slip waves with a subsurface-scattering rim.
    let waves = if compact { 1 } else { 2 };
    for i in 0..waves {
        let yc = rect.y + rect.height * (if compact { 0.55 } else { 0.36 + i as f32 * 0.30 });
        let pts = wave_points(inset(rect, 10.0), yc, rect.height * 0.09, 0.4 + i as f32 * 1.8, 1.25);
        let shadow: Vec<[f32; 2]> = pts.iter().map(|[x, y]| [*x, *y + 7.0]).collect();
        polyline(renderer, &shadow, ink(trough, 0.34), 11.0);
        polyline(renderer, &pts, ink(sss_rim, 0.58), 4.0);
    }
    renderer.stroke_rounded_rect(inset(rect, 2.0), (r - 2.0).max(2.0), ink(sss_rim, 0.55), 2.0);
    renderer.draw_line(
        rect.x + r * 0.7,
        rect.y + 5.0,
        rect.x + rect.width * 0.38,
        rect.y + 5.0,
        ink(c.text, 0.70),
        1.8,
    );
}

fn draw_liquid_porcelain(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.20;
    let hue = p.spec.base_hue.unwrap_or(38.0);
    let cream = themed_color(p, hue, 0.26, 0.96);
    let warm = themed_color(p, hue - 8.0, 0.30, 0.90);
    let trough = shade(mix(cream, c.text_dim, 0.28), 0.86);

    renderer.fill_rounded_rect(rect, r, ink(cream, 0.99));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.25),
        ink(warm, 0.70),
        ink(mix(cream, c.text_dim, 0.10), 0.70),
        0.0,
    );
    let yc = rect.y + rect.height * 0.50;
    let pts = wave_points(inset(rect, 10.0), yc, rect.height * 0.11, 0.6, 1.05);
    let shadow: Vec<[f32; 2]> = pts.iter().map(|[x, y]| [*x, *y + 7.0]).collect();
    polyline(
        renderer,
        &shadow,
        ink(trough, if compact { 0.24 } else { 0.30 }),
        9.0,
    );
    polyline(renderer, &pts, ink(c.text, 0.56), 4.0);
    if !compact {
        let lower = wave_points(inset(rect, 14.0), rect.y + rect.height * 0.74, rect.height * 0.07, 2.2, 1.1);
        polyline(renderer, &lower, ink(warm, 0.36), 6.0);
    }
    let sweep = Rect::new(
        rect.x + rect.width * 0.12,
        rect.y + rect.height * 0.12,
        rect.width * 0.68,
        rect.height * 0.14,
    );
    renderer.fill_rounded_rect(sweep, sweep.height * 0.5, ink(c.text, 0.46));
    renderer.stroke_rounded_rect(
        inset(rect, 2.0),
        (r - 2.0).max(2.0),
        ink(mix(warm, c.success, 0.25), 0.36),
        1.8,
    );
}

fn draw_liquid_resin(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let r = rect.width.min(rect.height) * 0.18;
    let hue = p.spec.base_hue.unwrap_or(42.0);
    let amber = themed_color(p, hue, 0.78, 0.86);
    let deep = shade(amber, 0.55);
    let glow = themed_color(p, hue + 8.0, 0.65, 1.0);

    renderer.fill_rounded_rect(offset_rect(rect, 2.0, 4.0), r, ink(c.background, 0.30));
    renderer.fill_rounded_rect(rect, r, ink(deep, 0.98));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.22),
        ink(glow, 0.86),
        ink(deep, 0.86),
        0.0,
    );
    // Internal refraction swirl + self-healing sparkling winter glow.
    let pts = wave_points(inset(rect, 12.0), rect.y + rect.height * 0.46, rect.height * 0.10, 0.9, 1.3);
    polyline(renderer, &pts, ink(mix(glow, c.text, 0.40), 0.48), 4.0);
    if !is_compact(rect) {
        for (i, sx) in [0.20, 0.36, 0.55, 0.72, 0.84, 0.28, 0.66].iter().enumerate() {
            let sy = 0.24 + ((i * 3) % 6) as f32 * 0.10;
            let size = 3.5 + (i % 3) as f32 * 1.8;
            let cx = rect.x + rect.width * sx;
            let cy = rect.y + rect.height * sy;
            renderer.fill_rounded_rect(circle(cx, cy, size * 2.4), size * 1.2, ink(glow, 0.22));
            renderer.fill_rounded_rect(circle(cx, cy, size), size * 0.5, ink(c.text, 0.92));
        }
    }
    renderer.stroke_rounded_rect(rect, r, ink(mix(glow, c.text, 0.35), 0.70), 2.0);
    renderer.stroke_rounded_rect(inset(rect, 4.0), (r - 4.0).max(2.0), ink(c.text, 0.28), 1.2);
}

// ── PART II: SOLID MATERIALS ───────────────────────────────────────────────

fn draw_leather(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.12;
    let hue = p.spec.base_hue.unwrap_or(28.0);
    let saddle = themed_color(p, hue, 0.56, 0.68);
    let grain = shade(saddle, 0.70);
    let stitch = themed_color(p, hue + 4.0, 0.35, 0.96);

    // 1.2mm physical depth edge + full-grain saddle leather body.
    for (d, a) in [(8.0, 0.14), (5.0, 0.24), (2.0, 0.36)] {
        renderer.fill_rounded_rect(offset_rect(rect, d * 0.5, d), r, ink(c.background, a));
    }
    renderer.fill_rounded_rect(rect, r, ink(saddle, 0.99));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.20),
        ink(mix(saddle, c.text, 0.12), 0.40),
        ink(shade(saddle, 0.84), 0.40),
        0.0,
    );
    // Full-grain pebble micro-porosity + diffuse leather creases.
    if !compact {
        for iy in 0..9 {
            for ix in 0..14 {
                let sx = rect.x + rect.width * (0.06 + ix as f32 * 0.066 + ((iy * 3 + ix) % 3) as f32 * 0.010);
                let sy = rect.y + rect.height * (0.10 + iy as f32 * 0.095);
                let s = 1.8 + ((ix + iy) % 3) as f32 * 0.9;
                renderer.fill_rounded_rect(
                    circle(sx, sy, s),
                    s * 0.5,
                    ink(if (ix + iy) % 3 == 0 { mix(saddle, c.text, 0.35) } else { grain }, 0.42),
                );
            }
        }
        for i in 0..3 {
            let y = rect.y + rect.height * (0.24 + i as f32 * 0.26);
            renderer.draw_line(
                rect.x + rect.width * (0.14 + i as f32 * 0.10),
                y,
                rect.x + rect.width * (0.52 + i as f32 * 0.10),
                y + 14.0,
                ink(grain, 0.14),
                1.0,
            );
        }
    }
    renderer.stroke_rounded_rect(rect, r, ink(shade(saddle, 0.42), 0.90), 2.4);
    renderer.stroke_rounded_rect(inset(rect, 3.0), (r - 3.0).max(2.0), ink(mix(saddle, c.text, 0.30), 0.32), 1.0);
    stitches(
        renderer,
        inset(rect, if compact { 4.0 } else { 8.0 }),
        ink(stitch, 0.80),
        if compact { 11.0 } else { 15.0 },
        6.0,
    );
}

fn draw_machined_metal(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.08;
    let hue = p.spec.base_hue.unwrap_or(210.0);
    let steel = themed_color(p, hue, 0.12, 0.82);
    let dark = shade(steel, 0.45);

    // 1.5mm chamfered CNC titanium plate.
    renderer.fill_rounded_rect(offset_rect(rect, 3.0, 5.0), r, ink(c.background, 0.30));
    renderer.fill_rounded_rect(rect, r, ink(steel, 0.98));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.30),
        ink(mix(steel, c.text, 0.35), 0.62),
        ink(shade(steel, 0.62), 0.62),
        0.0,
    );
    // Linear anisotropic brush grain + radial CNC turning sheen.
    let lines = if compact { 5 } else { 16 };
    for i in 1..lines {
        let y = rect.y + rect.height * (i as f32 / lines as f32);
        renderer.draw_line(
            rect.x + r * 0.6,
            y,
            rect.x + rect.width - r * 0.6,
            y,
            ink(if i % 2 == 0 { c.text.rgba() } else { dark }, 0.12),
            1.0,
        );
    }
    if !compact {
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let clip = inset(rect, 4.0);
        let reach_x = (clip.width * 0.5 - 10.0).max(1.0);
        let reach_y = (clip.height * 0.5 - 10.0).max(1.0);
        for i in 0..28 {
            let a = i as f32 * std::f32::consts::TAU / 28.0;
            let (ca, sa) = (a.cos(), a.sin());
            // Clip each radial ray to the inset plate bounds.
            let t_x = if ca.abs() > 1e-4 {
                reach_x / ca.abs()
            } else {
                f32::INFINITY
            };
            let t_y = if sa.abs() > 1e-4 {
                reach_y / sa.abs()
            } else {
                f32::INFINITY
            };
            let t = t_x.min(t_y);
            let col = if i % 2 == 0 {
                ink(c.text, 0.20)
            } else {
                ink(dark, 0.22)
            };
            renderer.draw_line(cx + 8.0 * ca, cy + 8.0 * sa, cx + t * ca, cy + t * sa, col, 1.0);
        }
        renderer.fill_rounded_rect(circle(cx, cy, 12.0), 6.0, ink(mix(steel, c.text, 0.45), 0.70));
    }
    renderer.stroke_rounded_rect(rect, r, ink(c.text, 0.62), 1.8);
    renderer.stroke_rounded_rect(inset(rect, 3.0), (r - 3.0).max(2.0), ink(dark, 0.55), 1.2);
}

fn draw_clay(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.14;
    let hue = p.spec.base_hue.unwrap_or(18.0);
    let clay = themed_color(p, hue, 0.42, 0.76);
    let dark = shade(clay, 0.68);

    // 2.2mm matte clay stoneware with zero specular.
    for (d, a) in [(7.0, 0.14), (4.0, 0.24)] {
        renderer.fill_rounded_rect(offset_rect(rect, d * 0.5, d), r, ink(c.background, a));
    }
    renderer.fill_rounded_rect(rect, r, ink(clay, 0.99));
    renderer.draw_linear_gradient(
        inset(rect, r * 0.25),
        ink(mix(clay, c.text, 0.06), 0.34),
        ink(shade(clay, 0.84), 0.34),
        0.0,
    );
    // Pressed organic dimples and mineral inclusions (porosity 0.68).
    if !compact {
        for (i, (px, py)) in [(0.26, 0.34), (0.58, 0.28), (0.44, 0.64), (0.76, 0.56)].iter().enumerate() {
            let d = 22.0 + (i as f32 * 5.0);
            let spot = circle(rect.x + rect.width * px, rect.y + rect.height * py, d);
            renderer.fill_rounded_rect(offset_rect(spot, 1.0, 2.0), d * 0.5, ink(dark, 0.34));
            renderer.fill_rounded_rect(spot, d * 0.5, ink(mix(clay, c.text_dim, 0.18), 0.48));
        }
        for i in 0..28 {
            let sx = rect.x + rect.width * (0.07 + ((i * 7) % 23) as f32 * 0.038);
            let sy = rect.y + rect.height * (0.10 + ((i * 11) % 19) as f32 * 0.045);
            renderer.fill_rounded_rect(circle(sx, sy, 2.0), 1.0, ink(dark, 0.42));
        }
    }
    renderer.stroke_rounded_rect(rect, r, ink(dark, 0.52), 1.6);
}

fn draw_prismatic_metal(renderer: &mut dyn Renderer, rect: Rect, p: &MaterialPreset) {
    let c = &p.palette;
    let compact = is_compact(rect);
    let r = rect.width.min(rect.height) * 0.14;
    let shift = p.spec.hue_offset;
    // Multi-spectrum anodized stops derived from semantic roles + hue offset.
    let stops: [[f32; 4]; 7] = [
        themed_color(p, (48.0 + shift) % 360.0, 0.34, 0.98),
        themed_color(p, (320.0 + shift) % 360.0, 0.40, 0.96),
        themed_color(p, (350.0 + shift) % 360.0, 0.42, 0.98),
        themed_color(p, (194.0 + shift) % 360.0, 0.42, 1.0),
        themed_color(p, (150.0 + shift) % 360.0, 0.34, 0.96),
        themed_color(p, (28.0 + shift) % 360.0, 0.44, 0.98),
        themed_color(p, (270.0 + shift) % 360.0, 0.38, 0.96),
    ];
    renderer.fill_rounded_rect(offset_rect(rect, 3.0, 5.0), r, ink(c.background, 0.32));
    renderer.fill_rounded_rect(rect, r, ink(shade(c.surface, 0.9), 0.98));
    let band = inset(rect, r * 0.32);
    let bx = band.x;
    let by = band.y;
    let bw = band.width;
    let bh = band.height;
    let p_tl = [bx, by];
    let p_tm = [bx + bw * 0.5, by];
    let p_tr = [bx + bw, by];
    let p_rm = [bx + bw, by + bh * 0.5];
    let p_br = [bx + bw, by + bh];
    let p_bm = [bx + bw * 0.5, by + bh];
    let p_bl = [bx, by + bh];
    let p_lm = [bx, by + bh * 0.5];
    let center = [bx + bw * 0.52, by + bh * 0.48];

    // Eight forged triangular facets with pastel dichroic interference colors.
    let rim_pts = [p_tl, p_tm, p_tr, p_rm, p_br, p_bm, p_bl, p_lm];
    for i in 0..8 {
        let a = rim_pts[i];
        let b = rim_pts[(i + 1) % 8];
        let col = ink(stops[i % stops.len()], if compact { 0.62 } else { 0.96 });
        fill_triangle(renderer, a, b, center, band, col);
    }
    renderer.stroke_rounded_rect(rect, r, ink(c.text, 0.72), 2.0);
    for (i, bp) in rim_pts.iter().enumerate() {
        renderer.draw_line(
            center[0],
            center[1],
            bp[0],
            bp[1],
            ink(if i % 2 == 0 { c.text.rgba() } else { shade(c.background, 0.6) }, if compact { 0.24 } else { 0.48 }),
            1.4,
        );
    }
    if compact {
        return;
    }
    // Inner holographic interference diamond for 3.0mm forged facet depth.
    let dx = bw * 0.20;
    let dy = bh * 0.24;
    let diamond = [
        [center[0], center[1] - dy],
        [center[0] + dx, center[1]],
        [center[0], center[1] + dy],
        [center[0] - dx, center[1]],
    ];
    for i in 0..4 {
        let col = ink(stops[(i + 2) % stops.len()], 0.55);
        fill_triangle(renderer, diamond[i], diamond[(i + 1) % 4], center, band, col);
    }
    for i in 0..4 {
        renderer.draw_line(
            diamond[i][0],
            diamond[i][1],
            diamond[(i + 1) % 4][0],
            diamond[(i + 1) % 4][1],
            ink(c.text, 0.62),
            1.5,
        );
    }
    // Faceted spectral badge.
    let bx = rect.x + rect.width - r * 1.1;
    let by = rect.y + rect.height - r * 1.1;
    let bd = r * 1.4;
    renderer.fill_rounded_rect(circle(bx, by, bd), bd * 0.5, ink(shade(c.background, 0.7), 0.90));
    renderer.stroke_rounded_rect(circle(bx, by, bd), bd * 0.5, ink(c.text, 0.82), 1.4);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        renderer.draw_line(
            bx,
            by,
            bx + (bd * 0.42) * a.cos(),
            by + (bd * 0.42) * a.sin(),
            ink(stops[i % stops.len()], 0.95),
            2.2,
        );
    }
}

/// Draw a themed surface for `preset` inside `rect`, optionally overlaying
/// pointer-driven ripple rings from `ripples` on viscous liquids.
///
/// # Contract
/// - Solids ignore `ripples` completely (no viscosity or pointer physics).
/// - Liquids ignore `ripples` when `spec.viscosity_enabled` is false or when
///   reduced motion / `NO_ANIMATIONS` is active.
/// - All colors derive from `preset.palette` via [`crate::theme::with_alpha`].
pub fn draw_material_surface(
    renderer: &mut dyn Renderer,
    rect: Rect,
    preset: &MaterialPreset,
    ripples: Option<&LiquidRippleState>,
) {
    match preset.kind {
        MaterialKind::Liquid(LiquidMaterial::LiquidGlass) => draw_liquid_glass(renderer, rect, preset),
        MaterialKind::Liquid(LiquidMaterial::LiquidMetal) => draw_liquid_metal(renderer, rect, preset),
        MaterialKind::Liquid(LiquidMaterial::LiquidCeramic) => draw_liquid_ceramic(renderer, rect, preset),
        MaterialKind::Liquid(LiquidMaterial::LiquidPorcelain) => {
            draw_liquid_porcelain(renderer, rect, preset)
        }
        MaterialKind::Liquid(LiquidMaterial::LiquidResin) => draw_liquid_resin(renderer, rect, preset),
        MaterialKind::Solid(SolidMaterial::Leather) => draw_leather(renderer, rect, preset),
        MaterialKind::Solid(SolidMaterial::MachinedMetal) => draw_machined_metal(renderer, rect, preset),
        MaterialKind::Solid(SolidMaterial::Clay) => draw_clay(renderer, rect, preset),
        MaterialKind::Solid(SolidMaterial::PrismaticMetal) => {
            draw_prismatic_metal(renderer, rect, preset)
        }
    }
    if preset.spec.is_liquid()
        && let Some(state) = ripples
    {
        draw_ripples(renderer, rect, preset, state);
    }
}
