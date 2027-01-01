//! Gamified theme presets and embellished window-frame rendering.
//!
//! A [`ThemePreset`] pairs a [`ThemeFlair`] with the structural visual language
//! that makes IDE, agentic, and game HUD surfaces feel like distinct harnesses:
//! corner cuts, border construction, accent glow, surface texture, header
//! ornaments, and typography family. All colors come from the caller's
//! [`crate::theme::SemanticColors`] palette via [`crate::theme::with_alpha`],
//! and all draw calls use SoftwareRenderer-safe primitives (`fill_rect`,
//! `stroke_rounded_rect`, `draw_line`, `fill_ellipse`, `stroke_ellipse`).

use crate::material_presets::material_pipeline::{LightRig, MaterialPipeline, Stage, rasterize};
use crate::material_presets::{LiquidKind, MaterialKind, MaterialPreset, SolidKind};
use cvkg_core::{Color, Rect, Renderer, SemanticColors};
use cvkg_materials::MaterialSpec;
use cvkg_themes::ThemeFlair;

/// How the corners of a themed frame are cut or adorned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerCut {
    /// Straight diagonal chamfer of `n` logical pixels.
    Chamfer(u8),
    /// Ornate gilded corner with crest diamond and filigree of `n` pixels.
    Ornate(u8),
    /// Taped corner strips of `n` pixels with rivets.
    Taped(u8),
    /// Angled holographic brackets of `n` pixels.
    AngledBracket(u8),
    /// Floating card inset by `n` pixels with connector dots.
    Floating(u8),
    /// Crisp square corners.
    Crisp,
}

/// Border construction style for a themed frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderStyle {
    /// Neon magenta outer line with cyan inner line.
    DoubleNeon,
    /// Hammered gold double border with filigree.
    OrnateGold,
    /// Riveted scrap-metal border with segmented seams.
    RivetedScrap,
    /// Translucent cyan angled brackets over a hairline perimeter.
    HoloBracket,
    /// Elevated card border connected to a faint outer canvas frame.
    FloatingCard,
    /// Crisp 2px tactical perimeter with steel inner rule.
    TacticalCrisp,
}

/// Surface texture pattern applied inside a themed frame body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SurfaceTexture {
    /// Diagonal caution stripes along the lower edge.
    HazardStripes,
    /// Warm parchment speckle and faint folio rules.
    Parchment,
    /// Worn metal streaks and scuffs.
    WornMetal,
    /// Fine horizontal holographic scanlines.
    Scanlines,
    /// Sparse connector dot grid.
    DotGrid,
    /// Segmented horizontal status/meter strips.
    SegmentedBars,
}

/// Header ornament drawn along the title rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeaderOrnament {
    /// Circuit trace with terminal nodes.
    CircuitTrim,
    /// Central crest diamond flanked by gilded rules.
    CrestDiamond,
    /// Mechanical gauge dial and warning LEDs.
    ScrapGauge,
    /// Translucent bracket rail with signal pips.
    HoloBracketRail,
    /// Connector line with spaced node dots.
    ConnectorNodes,
    /// Segmented status blocks in a single accent color.
    StatusSegments,
}

/// Complete visual identity for one gamified harness theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemePreset {
    /// Human-readable preset name.
    pub name: &'static str,
    /// The flair family this preset belongs to.
    pub flair: ThemeFlair,
    /// Corner geometry in logical pixels.
    pub corner_cut: CornerCut,
    /// Perimeter border construction.
    pub border_style: BorderStyle,
    /// Alpha of the outer accent glow halo, in `[0.0, 1.0]`.
    pub accent_glow_alpha: f32,
    /// Texture drawn across the frame surface.
    pub surface_texture: SurfaceTexture,
    /// Ornament drawn inside the header rail.
    pub header_ornament: HeaderOrnament,
    /// Preferred typography family override for headers and labels.
    pub typography_family: &'static str,
}

/// Height of the reserved bottom embellishment band (hazard stripes, meter
/// segments, accent rail) in logical pixels.
pub const FOOTER_EMBELLISHMENT_HEIGHT: f32 = 6.0;

/// Height of the dedicated footer status row in logical pixels.
pub const FOOTER_STATUS_HEIGHT: f32 = 26.0;

/// Geometry of the dedicated status row for a framed window.
///
/// The row sits directly above the reserved embellishment band so status text
/// can never collide with hazard stripes, meter segments, or accent rails.
pub fn footer_status_row(rect: Rect, preset: &ThemePreset) -> Rect {
    let inset = match preset.corner_cut {
        CornerCut::Floating(n) => n as f32,
        _ => 3.0,
    };
    let body_bottom = rect.y + rect.height - inset;
    let band_top = body_bottom - 1.0 - FOOTER_EMBELLISHMENT_HEIGHT;
    Rect::new(
        rect.x + inset + 2.0,
        band_top - FOOTER_STATUS_HEIGHT,
        rect.width - inset * 2.0 - 4.0,
        FOOTER_STATUS_HEIGHT,
    )
}

/// Baseline `(x, y)` for 12–13px footer status text inside the dedicated row.
///
/// The CVKG runic text shaper adds a half-leading offset below the baseline,
/// so the baseline sits near the top of the row to center glyphs vertically.
pub fn footer_status_baseline(rect: Rect, preset: &ThemePreset) -> (f32, f32) {
    let row = footer_status_row(rect, preset);
    // Floating cards place connector dots near their lower corners; indent
    // the status label so it never collides with those ornaments.
    let x_pad = if matches!(preset.corner_cut, CornerCut::Floating(_)) {
        30.0
    } else {
        10.0
    };
    (row.x + x_pad, row.y + 4.5)
}

/// Opaque backing of the footer status row for a given semantic palette.
///
/// Uses `background` (the darkest rung of the neutral ladder) so footer text
/// always clears 4.5:1 contrast and decorative bands cannot bleed through.
pub fn footer_status_backing(palette: &crate::theme::SemanticColors) -> [f32; 4] {
    rgba(&palette.background)
}

impl ThemePreset {
    /// Resolve the exact preset for a [`ThemeFlair`].
    pub fn for_flair(flair: ThemeFlair) -> Self {
        match flair {
            ThemeFlair::Cyberpunk => Self {
                name: "Cyberpunk Netrunner",
                flair,
                corner_cut: CornerCut::Chamfer(10),
                border_style: BorderStyle::DoubleNeon,
                accent_glow_alpha: 0.45,
                surface_texture: SurfaceTexture::HazardStripes,
                header_ornament: HeaderOrnament::CircuitTrim,
                typography_family: "JetBrains Mono",
            },
            ThemeFlair::FantasyRune => Self {
                name: "Fantasy Dark Rune",
                flair,
                corner_cut: CornerCut::Ornate(8),
                border_style: BorderStyle::OrnateGold,
                accent_glow_alpha: 0.22,
                surface_texture: SurfaceTexture::Parchment,
                header_ornament: HeaderOrnament::CrestDiamond,
                typography_family: "Cinzel",
            },
            ThemeFlair::PostApocalyptic => Self {
                name: "Post-Apocalyptic Salvage",
                flair,
                corner_cut: CornerCut::Taped(12),
                border_style: BorderStyle::RivetedScrap,
                accent_glow_alpha: 0.14,
                surface_texture: SurfaceTexture::WornMetal,
                header_ornament: HeaderOrnament::ScrapGauge,
                typography_family: "Courier New",
            },
            ThemeFlair::Holographic => Self {
                name: "Futuristic Holographic",
                flair,
                corner_cut: CornerCut::AngledBracket(18),
                border_style: BorderStyle::HoloBracket,
                accent_glow_alpha: 0.55,
                surface_texture: SurfaceTexture::Scanlines,
                header_ornament: HeaderOrnament::HoloBracketRail,
                typography_family: "Space Grotesk",
            },
            ThemeFlair::NodalSpatial => Self {
                name: "Nodal Spatial",
                flair,
                corner_cut: CornerCut::Floating(8),
                border_style: BorderStyle::FloatingCard,
                accent_glow_alpha: 0.18,
                surface_texture: SurfaceTexture::DotGrid,
                header_ornament: HeaderOrnament::ConnectorNodes,
                typography_family: "Inter",
            },
            ThemeFlair::ModernTactical => Self {
                name: "Modern Tactical Command Deck",
                flair,
                corner_cut: CornerCut::Crisp,
                border_style: BorderStyle::TacticalCrisp,
                accent_glow_alpha: 0.16,
                surface_texture: SurfaceTexture::SegmentedBars,
                header_ornament: HeaderOrnament::StatusSegments,
                typography_family: "IBM Plex Mono",
            },
        }
    }

    /// The signature physical material model for this theme's flair.
    pub fn material(&self) -> MaterialKind {
        match self.flair {
            ThemeFlair::Cyberpunk => MaterialKind::Liquid(LiquidKind::LiquidGlass),
            ThemeFlair::FantasyRune => MaterialKind::Solid(SolidKind::Leather),
            ThemeFlair::PostApocalyptic => MaterialKind::Solid(SolidKind::MachinedMetal),
            ThemeFlair::Holographic => MaterialKind::Liquid(LiquidKind::LiquidGlass),
            ThemeFlair::NodalSpatial => MaterialKind::Solid(SolidKind::PrismaticMetal),
            ThemeFlair::ModernTactical => MaterialKind::Solid(SolidKind::MachinedMetal),
        }
    }

    /// Resolve a tuned material preset bound to `palette`, preserving the
    /// theme's single accent hue and dark neutral text contrast.
    pub fn material_preset(&self, palette: &SemanticColors) -> MaterialPreset {
        let mut spec = MaterialSpec::preset(self.material());
        match self.flair {
            ThemeFlair::Cyberpunk => {
                // Cyan+magenta hued liquid glass: cool cyan caustic body with
                // magenta UI accents and a darkened base for legible text.
                spec.base_hue = Some(190.0);
                spec.brightness = 0.48;
                spec.contrast = 0.98;
                spec.tint = Some([0.16, 0.42, 0.52, 0.32]);
            }
            ThemeFlair::FantasyRune => {
                spec.base_hue = Some(32.0);
                spec.brightness = 0.44;
                spec.contrast = 0.90;
            }
            ThemeFlair::PostApocalyptic => {
                spec.base_hue = Some(220.0);
                spec.brightness = 0.42;
                spec.contrast = 0.90;
            }
            ThemeFlair::Holographic => {
                spec.base_hue = Some(194.0);
                spec.brightness = 0.46;
                spec.contrast = 0.94;
                spec.tint = Some([0.12, 0.45, 0.56, 0.28]);
            }
            ThemeFlair::NodalSpatial => {
                // Restrained dichroic anodized facets: real bevel/dispersion
                // lighting, not a saturated one-pixel rainbow strip.
                spec.hue_offset = -12.0;
                spec.brightness = 0.52;
                spec.contrast = 0.92;
                spec.iridescence = 0.32;
                spec.facet_depth_mm = 1.2;
            }
            ThemeFlair::ModernTactical => {
                spec.base_hue = Some(222.0);
                spec.brightness = 0.44;
                spec.contrast = 0.90;
            }
        }
        MaterialPreset {
            kind: self.material(),
            spec,
            palette: palette.clone(),
        }
    }

    /// Ordered composable shading stages for this flair's 3D material graph.
    ///
    /// Every stage is a pure function of `(SurfaceSample, &LightRig,
    /// &MaterialSpec, &SemanticColors)` and compiles to a WGSL
    /// [`cvkg_render_gpu::MaterialGraph`] via [`Self::material_graph`].
    pub fn material_pipeline(&self) -> MaterialPipeline {
        let base = MaterialPipeline::for_kind(self.material());
        let mut stages = base.stages().to_vec();
        match self.flair {
            ThemeFlair::Cyberpunk | ThemeFlair::Holographic => {
                // Optical glass: ensure Fresnel, Beer-Lambert absorption and
                // caustic emissive contribution compose in canonical order.
                if !stages.contains(&Stage::FresnelRim) {
                    stages.push(Stage::FresnelRim);
                }
                if !stages.contains(&Stage::Absorption) {
                    stages.push(Stage::Absorption);
                }
                if !stages.contains(&Stage::Emissive) {
                    stages.push(Stage::Emissive);
                }
            }
            ThemeFlair::NodalSpatial => {
                // Dichroic forged metal: directional bevel + restrained dispersion.
                if !stages.contains(&Stage::Dispersion) {
                    stages.push(Stage::Dispersion);
                }
            }
            _ => {}
        }
        MaterialPipeline::compose(stages)
    }

    /// Three-point physical lighting rig derived from the theme palette.
    pub fn light_rig(&self, palette: &SemanticColors) -> LightRig {
        let mut rig = LightRig::for_palette(palette);
        match self.flair {
            ThemeFlair::FantasyRune => {
                // Warm key and horizon for stitched saddle leather and gilt.
                rig.key.temperature_k = 4600.0;
                rig.horizon_temperature_k = 5200.0;
            }
            ThemeFlair::PostApocalyptic | ThemeFlair::ModernTactical => {
                // Cool industrial key emphasizing machined brush grain.
                rig.key.temperature_k = 6200.0;
                rig.rim.intensity = 0.52;
            }
            ThemeFlair::Cyberpunk | ThemeFlair::Holographic => {
                // Crisp grazing rim reveals Fresnel edges and caustics.
                rig.rim.intensity = 0.60;
                rig.environment_intensity = 0.72;
            }
            ThemeFlair::NodalSpatial => {
                rig.rim.intensity = 0.55;
            }
        }
        rig
    }

    /// Build the canonical 3D GPU [`cvkg_render_gpu::MaterialGraph`] for this
    /// theme's composed pipeline, parameterized by `palette`.
    pub fn material_graph(&self, palette: &SemanticColors) -> cvkg_render_gpu::MaterialGraph {
        let preset = self.material_preset(palette);
        self.material_pipeline().graph(&preset.spec, palette)
    }

    /// Render the flair's material into `rect` through the physically grounded
    /// composable pipeline, using the same stages and light rig as the 3D GPU
    /// graph for the headless `SoftwareRenderer` projection.
    pub fn draw_material(&self, renderer: &mut dyn Renderer, rect: Rect, palette: &SemanticColors) {
        let preset = self.material_preset(palette);
        let rig = self.light_rig(palette);
        let pipeline = self.material_pipeline();
        let (nom_b, nom_c) = nominal_contrast_baseline(self.material());
        let mut spec = preset.spec;
        spec.brightness = (spec.brightness / nom_b).clamp(0.15, 1.5);
        spec.contrast = (spec.contrast / nom_c).clamp(0.15, 1.5);
        rasterize(renderer, rect, &spec, palette, &rig, &pipeline, None, true);
    }
}

/// Build a closed beveled 3D plate centered at the origin in the XY plane,
/// with its front face at `+depth / 2` and its back face at `-depth / 2`.
///
/// The chamfered shoulder around the front face carries 45-degree normals so a
/// directional studio light produces a genuine lit bevel, specular highlight,
/// and readable thickness instead of a flat 2D rectangle with a painted rim.
/// Every face is wound outward (positive signed volume) so the headless PBR
/// rasterizer backface-culls hidden faces and resolves 4x MSAA along bevels.
pub fn beveled_plate(width: f32, height: f32, depth: f32, bevel: f32) -> cvkg_core::Mesh {
    let hw = (width * 0.5).max(bevel + 0.5);
    let hh = (height * 0.5).max(bevel + 0.5);
    let hd = (depth * 0.5).max(0.5);
    let b = bevel.min(hw - 0.5).min(hh - 0.5).min(hd * 0.85).max(0.5);

    // Rings, counter-clockwise when viewed from +Z (front).
    let front = [
        [-hw + b, -hh + b, hd],
        [hw - b, -hh + b, hd],
        [hw - b, hh - b, hd],
        [-hw + b, hh - b, hd],
    ];
    let shoulder = [
        [-hw, -hh, hd - b],
        [hw, -hh, hd - b],
        [hw, hh, hd - b],
        [-hw, hh, hd - b],
    ];
    let back = [
        [-hw, -hh, -hd],
        [hw, -hh, -hd],
        [hw, hh, -hd],
        [-hw, hh, -hd],
    ];

    let mut mesh = cvkg_core::Mesh::default();
    let mut push_quad = |a: [f32; 3], bb: [f32; 3], c: [f32; 3], d: [f32; 3], n: [f32; 3]| {
        let base = mesh.vertices.len() as u32;
        for p in [a, bb, c, d] {
            mesh.vertices.push(p);
            mesh.normals.push(n);
            mesh.tex_coords
                .push([(p[0] + hw) / (2.0 * hw), (p[1] + hh) / (2.0 * hh)]);
        }
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    // Front face and back face.
    push_quad(front[0], front[1], front[2], front[3], [0.0, 0.0, 1.0]);
    push_quad(back[3], back[2], back[1], back[0], [0.0, 0.0, -1.0]);

    // Four bevel shoulders with normalized 45-degree facet normals, plus the
    // four side walls with outward lateral normals.
    let inv = 1.0 / (2.0_f32).sqrt();
    let bevel_normals = [
        [0.0, -inv, inv],
        [inv, 0.0, inv],
        [0.0, inv, inv],
        [-inv, 0.0, inv],
    ];
    let side_normals = [
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
    ];
    for i in 0..4 {
        let j = (i + 1) % 4;
        push_quad(
            shoulder[i],
            shoulder[j],
            front[j],
            front[i],
            bevel_normals[i],
        );
        push_quad(back[i], back[j], shoulder[j], shoulder[i], side_normals[i]);
    }
    mesh
}

/// Nominal sheet brightness/contrast for each material, used to normalize the
/// theme's tunable spec before evaluation in the shared lighting model.
fn nominal_contrast_baseline(kind: MaterialKind) -> (f32, f32) {
    match kind {
        MaterialKind::Liquid(LiquidKind::LiquidGlass) => (0.85, 0.92),
        MaterialKind::Liquid(LiquidKind::LiquidMetal) => (1.00, 0.88),
        MaterialKind::Liquid(LiquidKind::LiquidCeramic) => (0.78, 0.82),
        MaterialKind::Liquid(LiquidKind::LiquidPorcelain) => (0.84, 0.76),
        MaterialKind::Liquid(LiquidKind::LiquidResin) => (0.86, 0.85),
        MaterialKind::Solid(SolidKind::Leather) => (0.62, 0.78),
        MaterialKind::Solid(SolidKind::MachinedMetal) => (0.50, 0.85),
        MaterialKind::Solid(SolidKind::Clay) => (0.70, 0.65),
        MaterialKind::Solid(SolidKind::PrismaticMetal) => (0.92, 0.96),
        MaterialKind::Solid(SolidKind::SolidGlass) => (0.88, 0.90),
        MaterialKind::Solid(SolidKind::SolidCeramic) => (0.72, 0.80),
        MaterialKind::Solid(SolidKind::SolidPorcelain) => (0.84, 0.82),
        MaterialKind::Solid(SolidKind::StainedGlass) => (0.80, 0.92),
        MaterialKind::Solid(SolidKind::SolidResin) => (0.86, 0.88),
    }
}

// ── Color helpers (all derived from the caller's palette) ────────────────────

#[inline]
fn rgba(c: &Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

#[inline]
fn faded(c: &Color, alpha: f32) -> [f32; 4] {
    crate::theme::with_alpha(rgba(c), alpha)
}

#[inline]
fn mix(a: &Color, b: &Color, t: f32) -> [f32; 4] {
    [
        a.r * (1.0 - t) + b.r * t,
        a.g * (1.0 - t) + b.g * t,
        a.b * (1.0 - t) + b.b * t,
        1.0,
    ]
}

/// Draw a 1px horizontal rule.
fn hline(renderer: &mut dyn Renderer, x: f32, y: f32, len: f32, color: [f32; 4]) {
    renderer.draw_line(x, y, x + len, y, color, 1.0);
}

/// Draw a 1px vertical rule.
fn vline(renderer: &mut dyn Renderer, x: f32, y: f32, len: f32, color: [f32; 4]) {
    renderer.draw_line(x, y, x, y + len, color, 1.0);
}

/// Draw a small diamond (crest) centered at `(cx, cy)`.
fn diamond(renderer: &mut dyn Renderer, cx: f32, cy: f32, r: f32, color: [f32; 4]) {
    renderer.draw_line(cx, cy - r, cx + r, cy, color, 1.5);
    renderer.draw_line(cx + r, cy, cx, cy + r, color, 1.5);
    renderer.draw_line(cx, cy + r, cx - r, cy, color, 1.5);
    renderer.draw_line(cx - r, cy, cx, cy - r, color, 1.5);
    renderer.fill_rect(Rect::new(cx - 1.5, cy - 1.5, 3.0, 3.0), color);
}

/// Draw a small square rivet centered at `(cx, cy)`.
fn rivet(renderer: &mut dyn Renderer, cx: f32, cy: f32, palette: &crate::theme::SemanticColors) {
    renderer.fill_rect(
        Rect::new(cx - 2.0, cy - 2.0, 4.0, 4.0),
        faded(&palette.background, 0.9),
    );
    renderer.fill_rect(
        Rect::new(cx - 1.0, cy - 1.0, 2.0, 2.0),
        faded(&palette.text_dim, 0.8),
    );
}

/// Draw a small connector dot centered at `(cx, cy)`.
fn connector_dot(renderer: &mut dyn Renderer, cx: f32, cy: f32, color: [f32; 4]) {
    renderer.fill_ellipse(Rect::new(cx - 3.0, cy - 3.0, 6.0, 6.0), color);
}

// ── Surface textures ─────────────────────────────────────────────────────────

fn draw_texture(
    renderer: &mut dyn Renderer,
    body: Rect,
    header_bottom: f32,
    footer_top: f32,
    preset: &ThemePreset,
    palette: &crate::theme::SemanticColors,
) {
    match preset.surface_texture {
        // Hazard stripes and segmented status bars belong to the reserved
        // bottom embellishment band, drawn by `draw_footer_band` after the
        // status row so they can never overlap footer text.
        SurfaceTexture::HazardStripes | SurfaceTexture::SegmentedBars => {}
        SurfaceTexture::Parchment => {
            // Subtle folio horizontal rules and warm speckle.
            let mut y = header_bottom + 18.0;
            let mut idx = 0usize;
            while y < footer_top - 8.0 {
                hline(
                    renderer,
                    body.x + 14.0,
                    y,
                    body.width - 28.0,
                    faded(&palette.accent, 0.10),
                );
                y += 26.0;
                idx += 1;
                if idx > 40 {
                    break;
                }
            }
            for i in 0..24 {
                let px = body.x + 16.0 + ((i * 37) as f32 % (body.width - 32.0).max(1.0));
                let py = header_bottom
                    + 10.0
                    + ((i * 53) as f32 % (footer_top - header_bottom - 20.0).max(1.0));
                renderer.fill_rect(Rect::new(px, py, 2.0, 2.0), faded(&palette.accent, 0.18));
            }
        }
        SurfaceTexture::WornMetal => {
            let mut y = header_bottom + 12.0;
            let mut i = 0usize;
            while y < footer_top - 8.0 {
                let offset = ((i * 17) as f32) % 24.0;
                hline(
                    renderer,
                    body.x + 10.0 + offset,
                    y,
                    body.width * 0.42,
                    faded(&palette.text_dim, 0.14),
                );
                y += 22.0;
                i += 1;
                if i > 40 {
                    break;
                }
            }
            // Vertical scuffs near the sides.
            for (frac, len) in [(0.16, 34.0), (0.84, 26.0)] {
                vline(
                    renderer,
                    body.x + body.width * frac,
                    header_bottom + 14.0,
                    len,
                    faded(&palette.primary, 0.18),
                );
            }
        }
        SurfaceTexture::Scanlines => {
            let mut y = header_bottom + 4.0;
            while y < footer_top - 2.0 {
                hline(
                    renderer,
                    body.x + 6.0,
                    y,
                    body.width - 12.0,
                    faded(&palette.primary, 0.10),
                );
                y += 6.0;
            }
        }
        SurfaceTexture::DotGrid => {
            let mut y = header_bottom + 14.0;
            while y < footer_top - 8.0 {
                let mut x = body.x + 14.0;
                while x < body.x + body.width - 10.0 {
                    renderer.fill_rect(Rect::new(x, y, 2.0, 2.0), faded(&palette.text_dim, 0.20));
                    x += 24.0;
                }
                y += 24.0;
            }
        }
    }
}

/// Draw the reserved bottom embellishment band (6px tall) below the status row.
///
/// Every flair gets a distinct band treatment; Cyberpunk hazard stripes and
/// Modern Tactical segmented bars live here, isolated from status text.
fn draw_footer_band(
    renderer: &mut dyn Renderer,
    body: Rect,
    preset: &ThemePreset,
    palette: &crate::theme::SemanticColors,
) {
    let band = Rect::new(
        body.x + 2.0,
        body.y + body.height - 1.0 - FOOTER_EMBELLISHMENT_HEIGHT,
        body.width - 4.0,
        FOOTER_EMBELLISHMENT_HEIGHT,
    );
    renderer.fill_rect(band, mix(&palette.surface, &palette.background, 0.50));
    hline(
        renderer,
        band.x,
        band.y,
        band.width,
        faded(&palette.primary, 0.45),
    );

    match preset.surface_texture {
        SurfaceTexture::HazardStripes => {
            let step = 12.0;
            let mut x = band.x + 4.0;
            while x + 7.0 < band.x + band.width {
                renderer.draw_line(
                    x,
                    band.y + band.height - 1.0,
                    x + 6.0,
                    band.y + 1.0,
                    faded(&palette.primary, 0.70),
                    2.0,
                );
                x += step;
            }
        }
        SurfaceTexture::SegmentedBars => {
            let seg = 10.0;
            let mut x = band.x + 4.0;
            let mut i = 0usize;
            while x + seg - 2.0 < band.x + band.width {
                let c = if i % 5 == 0 {
                    faded(&palette.secondary, 0.85)
                } else {
                    faded(&palette.primary, 0.70)
                };
                renderer.fill_rect(Rect::new(x, band.y + 2.0, seg - 2.0, 3.0), c);
                x += seg;
                i += 1;
            }
        }
        _ => {
            // Subtle flair-tinted rail with small terminal nodes.
            hline(
                renderer,
                band.x + 6.0,
                band.y + 3.0,
                band.width - 12.0,
                faded(&palette.primary, 0.65),
            );
            connector_dot(
                renderer,
                band.x + 6.0,
                band.y + 3.0,
                faded(&palette.secondary, 0.95),
            );
            connector_dot(
                renderer,
                band.x + band.width - 6.0,
                band.y + 3.0,
                faded(&palette.secondary, 0.95),
            );
        }
    }
}

// ── Header ornaments ─────────────────────────────────────────────────────────

fn draw_header_ornament(
    renderer: &mut dyn Renderer,
    body: Rect,
    _header_bottom: f32,
    preset: &ThemePreset,
    palette: &crate::theme::SemanticColors,
) {
    let mid_y = body.y + 16.0;
    // Leave the left third of the header clear for the title label.
    let left = body.x + (body.width * 0.32).max(210.0);
    let right = body.x + body.width - 58.0;
    match preset.header_ornament {
        HeaderOrnament::CircuitTrim => {
            hline(
                renderer,
                left,
                mid_y,
                (right - left).max(0.0),
                faded(&palette.accent, 0.75),
            );
            hline(
                renderer,
                left + 24.0,
                mid_y - 4.0,
                46.0,
                faded(&palette.primary, 0.55),
            );
            for i in 0..4 {
                let x = left + 8.0 + i as f32 * 18.0;
                renderer.fill_rect(
                    Rect::new(x, mid_y - 2.0, 4.0, 4.0),
                    if i % 2 == 0 {
                        faded(&palette.accent, 0.9)
                    } else {
                        faded(&palette.primary, 0.9)
                    },
                );
            }
            diamond(
                renderer,
                right - 54.0,
                mid_y,
                4.0,
                faded(&palette.primary, 0.9),
            );
        }
        HeaderOrnament::CrestDiamond => {
            let cx = body.x + body.width * 0.5;
            hline(
                renderer,
                left,
                mid_y,
                cx - left - 22.0,
                faded(&palette.primary, 0.65),
            );
            hline(
                renderer,
                cx + 22.0,
                mid_y,
                right - cx - 22.0,
                faded(&palette.primary, 0.65),
            );
            diamond(renderer, cx, mid_y, 7.0, rgba(&palette.primary));
            diamond(renderer, cx, mid_y, 3.0, faded(&palette.background, 0.9));
        }
        HeaderOrnament::ScrapGauge => {
            let gx = right - 44.0;
            renderer.stroke_ellipse(
                Rect::new(gx - 8.0, mid_y - 8.0, 16.0, 16.0),
                faded(&palette.primary, 0.9),
                1.5,
            );
            renderer.draw_line(
                gx,
                mid_y,
                gx + 5.0,
                mid_y - 5.0,
                rgba(&palette.primary),
                1.5,
            );
            renderer.fill_rect(
                Rect::new(gx - 1.5, mid_y - 1.5, 3.0, 3.0),
                rgba(&palette.secondary),
            );
            for i in 0..3 {
                renderer.fill_rect(
                    Rect::new(right - 22.0 + i as f32 * 7.0, mid_y - 2.0, 4.0, 4.0),
                    if i == 0 {
                        rgba(&palette.primary)
                    } else {
                        faded(&palette.text_dim, 0.55)
                    },
                );
            }
            hline(
                renderer,
                left,
                mid_y,
                (right - left - 60.0).max(0.0),
                faded(&palette.secondary, 0.55),
            );
        }
        HeaderOrnament::HoloBracketRail => {
            hline(
                renderer,
                left,
                mid_y,
                (right - left).max(0.0),
                faded(&palette.primary, 0.45),
            );
            for i in 0..6 {
                let x = left + 6.0 + i as f32 * 16.0;
                renderer.fill_rect(
                    Rect::new(x, mid_y - 2.0, 8.0, 4.0),
                    faded(&palette.accent, 0.35 + 0.1 * i as f32),
                );
            }
            connector_dot(renderer, right - 38.0, mid_y, faded(&palette.primary, 0.95));
        }
        HeaderOrnament::ConnectorNodes => {
            let stop = body.x + body.width * 0.62;
            hline(
                renderer,
                left + 8.0,
                mid_y,
                stop - left - 8.0,
                faded(&palette.primary, 0.45),
            );
            for i in 0..4 {
                connector_dot(
                    renderer,
                    left + 12.0 + i as f32 * 34.0,
                    mid_y,
                    if i == 3 {
                        rgba(&palette.accent)
                    } else {
                        faded(&palette.primary, 0.85)
                    },
                );
            }
        }
        HeaderOrnament::StatusSegments => {
            let seg = 14.0;
            let mut x = left;
            for i in 0..8 {
                let c = if i < 5 {
                    rgba(&palette.primary)
                } else {
                    faded(&palette.secondary, 0.65)
                };
                renderer.fill_rect(Rect::new(x, mid_y - 3.0, seg - 3.0, 6.0), c);
                x += seg;
            }
            hline(
                renderer,
                x + 4.0,
                mid_y,
                right - x - 4.0,
                faded(&palette.secondary, 0.45),
            );
        }
    }
}

// ── Border / corner styles ───────────────────────────────────────────────────

fn draw_frame_border(
    renderer: &mut dyn Renderer,
    body: Rect,
    preset: &ThemePreset,
    palette: &crate::theme::SemanticColors,
) {
    let x = body.x;
    let y = body.y;
    let w = body.width;
    let h = body.height;
    let glow = preset.accent_glow_alpha;

    match preset.border_style {
        BorderStyle::DoubleNeon => {
            let cut = match preset.corner_cut {
                CornerCut::Chamfer(n) => n as f32,
                _ => 0.0,
            };
            // Outer glow then crisp magenta perimeter with chamfered corners.
            let g = faded(&palette.primary, glow);
            renderer.draw_line(x + cut, y - 2.0, x + w - cut, y - 2.0, g, 3.0);
            renderer.draw_line(x + cut, y + h + 2.0, x + w - cut, y + h + 2.0, g, 3.0);
            renderer.draw_line(x - 2.0, y + cut, x - 2.0, y + h - cut, g, 3.0);
            renderer.draw_line(x + w + 2.0, y + cut, x + w + 2.0, y + h - cut, g, 3.0);

            let p = rgba(&palette.primary);
            renderer.draw_line(x + cut, y, x + w - cut, y, p, 2.0);
            renderer.draw_line(x + cut, y + h, x + w - cut, y + h, p, 2.0);
            renderer.draw_line(x, y + cut, x, y + h - cut, p, 2.0);
            renderer.draw_line(x + w, y + cut, x + w, y + h - cut, p, 2.0);
            // Chamfer diagonals.
            renderer.draw_line(x, y + cut, x + cut, y, p, 2.0);
            renderer.draw_line(x + w - cut, y, x + w, y + cut, p, 2.0);
            renderer.draw_line(x, y + h - cut, x + cut, y + h, p, 2.0);
            renderer.draw_line(x + w - cut, y + h, x + w, y + h - cut, p, 2.0);

            // Inner cyan double border.
            let ci = cut + 4.0;
            let i = 4.0;
            let a = faded(&palette.accent, 0.90);
            renderer.draw_line(x + ci, y + i, x + w - ci, y + i, a, 1.0);
            renderer.draw_line(x + ci, y + h - i, x + w - ci, y + h - i, a, 1.0);
            renderer.draw_line(x + i, y + ci, x + i, y + h - ci, a, 1.0);
            renderer.draw_line(x + w - i, y + ci, x + w - i, y + h - ci, a, 1.0);
            renderer.draw_line(x + i, y + ci, x + ci, y + i, a, 1.0);
            renderer.draw_line(x + w - ci, y + i, x + w - i, y + ci, a, 1.0);
            // Neon corner ticks.
            for (cx, cy) in [(x + cut + 8.0, y + 8.0), (x + w - cut - 8.0, y + h - 8.0)] {
                renderer.fill_rect(
                    Rect::new(cx - 3.0, cy - 1.0, 6.0, 2.0),
                    rgba(&palette.accent),
                );
            }
        }
        BorderStyle::OrnateGold => {
            let g = faded(&palette.primary, glow);
            renderer.stroke_rounded_rect(
                Rect::new(x - 2.0, y - 2.0, w + 4.0, h + 4.0),
                3.0,
                g,
                2.0,
            );
            renderer.stroke_rect(body, rgba(&palette.primary), 2.0);
            let inner = Rect::new(x + 4.0, y + 4.0, w - 8.0, h - 8.0);
            renderer.stroke_rect(inner, faded(&palette.primary, 0.65), 1.0);
            // Corner crest diamonds + L filigree.
            let r = match preset.corner_cut {
                CornerCut::Ornate(n) => n as f32,
                _ => 8.0,
            };
            for (cx, cy, sx, sy) in [
                (x + r, y + r, 1.0, 1.0),
                (x + w - r, y + r, -1.0, 1.0),
                (x + r, y + h - r, 1.0, -1.0),
                (x + w - r, y + h - r, -1.0, -1.0),
            ] {
                diamond(renderer, cx, cy, 5.0, rgba(&palette.primary));
                hline(
                    renderer,
                    cx + sx * 7.0,
                    cy,
                    16.0 * sx,
                    faded(&palette.accent, 0.7),
                );
                vline(
                    renderer,
                    cx,
                    cy + sy * 7.0,
                    10.0 * sy,
                    faded(&palette.accent, 0.7),
                );
            }
        }
        BorderStyle::RivetedScrap => {
            renderer.stroke_rect(
                Rect::new(x - 1.0, y - 1.0, w + 2.0, h + 2.0),
                faded(&palette.primary, glow),
                3.0,
            );
            renderer.stroke_rect(body, rgba(&palette.primary), 2.0);
            renderer.stroke_rect(
                Rect::new(x + 4.0, y + 4.0, w - 8.0, h - 8.0),
                faded(&palette.secondary, 0.45),
                1.0,
            );
            // Rivets along perimeter.
            let mut rx = x + 22.0;
            while rx < x + w - 18.0 {
                rivet(renderer, rx, y + 4.0, palette);
                rivet(renderer, rx, y + h - 4.0, palette);
                rx += 46.0;
            }
            let mut ry = y + 36.0;
            while ry < y + h - 24.0 {
                rivet(renderer, x + 4.0, ry, palette);
                rivet(renderer, x + w - 4.0, ry, palette);
                ry += 46.0;
            }
            // Taped corner strips.
            let t = match preset.corner_cut {
                CornerCut::Taped(n) => n as f32,
                _ => 12.0,
            };
            let tape = faded(&palette.secondary, 0.55);
            let tape_edge = faded(&palette.primary, 0.70);
            for (cx, cy, sx, sy) in [
                (x + 2.0, y + 2.0, 1.0, 1.0),
                (x + w - 2.0, y + 2.0, -1.0, 1.0),
                (x + 2.0, y + h - 2.0, 1.0, -1.0),
                (x + w - 2.0, y + h - 2.0, -1.0, -1.0),
            ] {
                renderer.draw_line(cx, cy, cx + sx * t * 1.4, cy + sy * t * 1.4, tape, 7.0);
                renderer.draw_line(cx, cy, cx + sx * t * 1.4, cy + sy * t * 1.4, tape_edge, 1.0);
            }
        }
        BorderStyle::HoloBracket => {
            let b = match preset.corner_cut {
                CornerCut::AngledBracket(n) => n as f32,
                _ => 18.0,
            };
            renderer.stroke_rect(body, faded(&palette.primary, 0.35), 1.0);
            // Glow halo.
            let g = faded(&palette.accent, glow);
            renderer.draw_line(x + 4.0, y - 2.0, x + b + 8.0, y - 2.0, g, 3.0);
            renderer.draw_line(
                x + w - b - 8.0,
                y + h + 2.0,
                x + w - 4.0,
                y + h + 2.0,
                g,
                3.0,
            );
            // Translucent angled brackets.
            let c = faded(&palette.primary, 0.95);
            for (cx, cy, sx, sy) in [
                (x, y, 1.0, 1.0),
                (x + w, y, -1.0, 1.0),
                (x, y + h, 1.0, -1.0),
                (x + w, y + h, -1.0, -1.0),
            ] {
                renderer.draw_line(cx + sx * 6.0, cy, cx + sx * b, cy, c, 2.0);
                renderer.draw_line(cx, cy + sy * 6.0, cx, cy + sy * b, c, 2.0);
                renderer.draw_line(cx, cy + sy * 6.0, cx + sx * 10.0, cy, c, 2.0);
            }
            // Inner hairline accent.
            renderer.stroke_rounded_rect(
                Rect::new(x + 4.0, y + 4.0, w - 8.0, h - 8.0),
                2.0,
                faded(&palette.accent, 0.35),
                1.0,
            );
        }
        BorderStyle::FloatingCard => {
            // Faint outer canvas frame.
            renderer.stroke_rounded_rect(
                Rect::new(x, y, w, h),
                6.0,
                faded(&palette.secondary, 0.30),
                1.0,
            );
            let inset = match preset.corner_cut {
                CornerCut::Floating(n) => n as f32,
                _ => 8.0,
            };
            let card = Rect::new(x + inset, y + inset, w - inset * 2.0, h - inset * 2.0);
            // Soft offset shadow.
            renderer.fill_rounded_rect(
                Rect::new(card.x + 2.0, card.y + 3.0, card.width, card.height),
                6.0,
                faded(&palette.background, 0.55),
            );
            renderer.fill_rounded_rect(card, 6.0, mix(&palette.surface, &palette.background, 0.25));
            renderer.stroke_rounded_rect(card, 6.0, faded(&palette.primary, 0.80), 1.5);
            // Connector dots and tethers from outer frame to floating card.
            let cx = x + w * 0.5;
            renderer.draw_line(cx, y + 1.0, cx, card.y, faded(&palette.primary, 0.45), 1.0);
            renderer.draw_line(
                cx,
                card.y + card.height,
                cx,
                y + h - 1.0,
                faded(&palette.primary, 0.45),
                1.0,
            );
            connector_dot(renderer, cx, y + 2.0, faded(&palette.accent, 0.9));
            connector_dot(renderer, cx, y + h - 2.0, faded(&palette.accent, 0.9));
            for (dx, dy) in [
                (card.x + 6.0, card.y + 6.0),
                (card.x + card.width - 6.0, card.y + 6.0),
                (card.x + 6.0, card.y + card.height - 6.0),
                (card.x + card.width - 6.0, card.y + card.height - 6.0),
            ] {
                connector_dot(renderer, dx, dy, faded(&palette.accent, 0.75));
            }
        }
        BorderStyle::TacticalCrisp => {
            renderer.stroke_rect(
                Rect::new(x - 2.0, y - 2.0, w + 4.0, h + 4.0),
                faded(&palette.primary, glow),
                2.0,
            );
            renderer.stroke_rect(body, rgba(&palette.primary), 2.0);
            renderer.stroke_rect(
                Rect::new(x + 4.0, y + 4.0, w - 8.0, h - 8.0),
                faded(&palette.secondary, 0.40),
                1.0,
            );
            // Corner L-brackets in accent.
            let l = 14.0;
            for (cx, cy, sx, sy) in [
                (x + 1.0, y + 1.0, 1.0, 1.0),
                (x + w - 1.0, y + 1.0, -1.0, 1.0),
                (x + 1.0, y + h - 1.0, 1.0, -1.0),
                (x + w - 1.0, y + h - 1.0, -1.0, -1.0),
            ] {
                renderer.draw_line(cx, cy, cx + sx * l, cy, rgba(&palette.accent), 2.5);
                renderer.draw_line(cx, cy, cx, cy + sy * l, rgba(&palette.accent), 2.5);
            }
        }
    }
}

/// Draw a themed window frame and all embellishments into `rect`.
///
/// Paints the opaque surface, a tinted header rail, the texture pattern, the
/// header ornament, a footer status rail, and the flair-specific border and
/// corner geometry. Every color is derived from `palette`; no hardcoded RGBA
/// literals are used.
pub fn apply_frame(
    renderer: &mut dyn Renderer,
    rect: Rect,
    preset: &ThemePreset,
    palette: &crate::theme::SemanticColors,
) {
    if rect.width < 40.0 || rect.height < 40.0 {
        return;
    }

    let inset = match preset.corner_cut {
        CornerCut::Floating(n) => n as f32,
        _ => 3.0,
    };
    let body = Rect::new(
        rect.x + inset,
        rect.y + inset,
        rect.width - inset * 2.0,
        rect.height - inset * 2.0,
    );

    // Opaque calm neutral surface (no accent tint muddied into body fill).
    renderer.fill_rect(body, rgba(&palette.surface));

    // Header rail with the flair's signature material, then a calm matte wash
    // over the left title zone so title text clears 4.5:1 contrast.
    let header_h = 32.0;
    let header = Rect::new(body.x + 1.0, body.y + 1.0, body.width - 2.0, header_h);
    let header_bottom = header.y + header.height;
    let status_row = footer_status_row(rect, preset);
    preset.draw_material(renderer, header, palette);
    renderer.fill_rect(
        Rect::new(header.x, header.y, header.width * 0.32, header.height),
        [
            palette.background.r,
            palette.background.g,
            palette.background.b,
            0.78,
        ],
    );
    hline(
        renderer,
        body.x + 2.0,
        header_bottom,
        body.width - 4.0,
        rgba(&palette.secondary),
    );

    // Three window control pips at the right of the header.
    let pip_y = body.y + header_h * 0.5;
    let pip_right = body.x + body.width - 14.0;
    for (i, c) in [palette.primary, palette.secondary, palette.text_dim]
        .iter()
        .enumerate()
    {
        let px = pip_right - (2 - i) as f32 * 14.0;
        renderer.fill_rect(Rect::new(px - 3.0, pip_y - 3.0, 6.0, 6.0), faded(c, 0.9));
    }

    // Surface textures stay strictly above the status row.
    draw_texture(renderer, body, header_bottom, status_row.y, preset, palette);
    draw_header_ornament(renderer, body, header_bottom, preset, palette);

    // Opaque dedicated status backing, drawn after textures to prevent bleed.
    renderer.fill_rect(
        Rect::new(
            body.x + 1.0,
            status_row.y - 1.0,
            body.width - 2.0,
            FOOTER_STATUS_HEIGHT + 1.0,
        ),
        footer_status_backing(palette),
    );
    hline(
        renderer,
        body.x + 2.0,
        status_row.y - 1.0,
        body.width - 4.0,
        faded(&palette.primary, 0.45),
    );

    // Isolated bottom embellishment band, then the framed perimeter.
    draw_footer_band(renderer, body, preset, palette);
    draw_frame_border(renderer, body, preset, palette);
}
