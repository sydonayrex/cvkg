//! Headless visual validation for the nine liquids-vs-solids material presets.
//!
//! Every material is rendered with its hero surface, a mini control strip
//! (button, slider, toggle) carrying the same material, and pointer-ripple
//! demos for viscous liquids. Frames are checked with the shared legibility
//! harness and saved to `temp_dir/opencode/ide-review` for visual inspection.

use cvkg_components::{
    LiquidKind, MaterialKind, MaterialPreset, MaterialSurface, SolidKind, draw_material_surface,
};
use cvkg_core::{Color, Rect, Renderer, TextHAlign, TextVAlign, View};
use cvkg_materials::{LiquidRippleState, MaterialSpec};

#[path = "common/ide_visual.rs"]
mod ide_visual;

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

fn ink(c: Color, a: f32) -> [f32; 4] {
    cvkg_components::theme::with_alpha(rgba(c), a)
}

const ALL_KINDS: [MaterialKind; 9] = [
    MaterialKind::Liquid(LiquidKind::LiquidGlass),
    MaterialKind::Liquid(LiquidKind::LiquidMetal),
    MaterialKind::Liquid(LiquidKind::LiquidCeramic),
    MaterialKind::Liquid(LiquidKind::LiquidPorcelain),
    MaterialKind::Liquid(LiquidKind::LiquidResin),
    MaterialKind::Solid(SolidKind::Leather),
    MaterialKind::Solid(SolidKind::MachinedMetal),
    MaterialKind::Solid(SolidKind::Clay),
    MaterialKind::Solid(SolidKind::PrismaticMetal),
];

trait MaterialLabel {
    fn label(&self) -> &'static str;
    fn spec_line(&self) -> &'static str;
    fn png_name(&self) -> &'static str;
}

impl MaterialLabel for MaterialKind {
    fn label(&self) -> &'static str {
        match self {
            MaterialKind::Liquid(LiquidKind::LiquidGlass) => "01 | LIQUID GLASS",
            MaterialKind::Liquid(LiquidKind::LiquidMetal) => "02 | LIQUID METAL",
            MaterialKind::Liquid(LiquidKind::LiquidCeramic) => "03 | LIQUID CERAMIC",
            MaterialKind::Liquid(LiquidKind::LiquidPorcelain) => "04 | LIQUID PORCELAIN",
            MaterialKind::Liquid(LiquidKind::LiquidResin) => "05 | LIQUID RESIN",
            MaterialKind::Solid(SolidKind::Leather) => "06 | LEATHER",
            MaterialKind::Solid(SolidKind::MachinedMetal) => "07 | MACHINED METAL",
            MaterialKind::Solid(SolidKind::Clay) => "08 | CLAY",
            MaterialKind::Solid(SolidKind::PrismaticMetal) => "09 | PRISMATIC METAL",
        }
    }

    fn spec_line(&self) -> &'static str {
        match self {
            MaterialKind::Liquid(LiquidKind::LiquidGlass) => {
                "VISCOSITY: 1850 mPa.s | IOR: 1.54 | HUE: 194 | B: 85% | C: 92% | FORCE: 72%"
            }
            MaterialKind::Liquid(LiquidKind::LiquidMetal) => {
                "VISCOSITY: 920 mPa.s | TENSION: 0.94 N/m | HUE: 0 | B: 100% | C: 88%"
            }
            MaterialKind::Liquid(LiquidKind::LiquidCeramic) => {
                "VISCOSITY: 4200 mPa.s | SHEAR: 0.65 | HUE: 24 | B: 78% | C: 82%"
            }
            MaterialKind::Liquid(LiquidKind::LiquidPorcelain) => {
                "VISCOSITY: 6800 mPa.s | FLOW: 12 mm/s | HUE: 38 | B: 84% | C: 76%"
            }
            MaterialKind::Liquid(LiquidKind::LiquidResin) => {
                "VISCOSITY: 3100 mPa.s | IOR: 1.49 | HUE: 42 | B: 86% | C: 85%"
            }
            MaterialKind::Solid(SolidKind::Leather) => {
                "ROUGHNESS: 0.72 | GRAIN: 0.35 mm | STITCH: 1.2 mm | HUE: 28 | B: 62%"
            }
            MaterialKind::Solid(SolidKind::MachinedMetal) => {
                "ROUGHNESS: 0.24 | BRUSH: Anisotropic | CHAMFER: 1.5 mm | HUE: 210 | B: 50%"
            }
            MaterialKind::Solid(SolidKind::Clay) => {
                "ROUGHNESS: 0.94 | POROSITY: 0.68 | DEPTH: 2.2 mm | HUE: 18 | B: 70%"
            }
            MaterialKind::Solid(SolidKind::PrismaticMetal) => {
                "ROUGHNESS: 0.12 | FACET: 3.0 mm | IRIDESCENCE: 100% | B: 92% | C: 96%"
            }
        }
    }

    fn png_name(&self) -> &'static str {
        match self {
            MaterialKind::Liquid(LiquidKind::LiquidGlass) => "material_liquid_glass",
            MaterialKind::Liquid(LiquidKind::LiquidMetal) => "material_liquid_metal",
            MaterialKind::Liquid(LiquidKind::LiquidCeramic) => "material_liquid_ceramic",
            MaterialKind::Liquid(LiquidKind::LiquidPorcelain) => "material_liquid_porcelain",
            MaterialKind::Liquid(LiquidKind::LiquidResin) => "material_liquid_resin",
            MaterialKind::Solid(SolidKind::Leather) => "material_leather",
            MaterialKind::Solid(SolidKind::MachinedMetal) => "material_machined_metal",
            MaterialKind::Solid(SolidKind::Clay) => "material_clay",
            MaterialKind::Solid(SolidKind::PrismaticMetal) => "material_prismatic_metal",
        }
    }
}

struct MaterialShowcase {
    preset: MaterialPreset,
    ripples: Option<LiquidRippleState>,
}

impl View for MaterialShowcase {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.preset;
        let c = &p.palette;
        let family = if p.spec.is_liquid() {
            "PART I | LIQUID"
        } else {
            "PART II | SOLID"
        };

        renderer.draw_text(
            p.kind.label(),
            &Rect::new(20.0, 6.0, 360.0, 26.0),
            17.0,
            ink(c.text, 0.98),
            TextHAlign::Left,
            TextVAlign::Middle,
        );
        renderer.draw_text(
            family,
            &Rect::new(380.0, 8.0, 230.0, 22.0),
            11.0,
            ink(c.text_dim, 0.95),
            TextHAlign::Right,
            TextVAlign::Middle,
        );
        renderer.draw_text(
            p.kind.spec_line(),
            &Rect::new(20.0, rect.height - 28.0, 600.0, 18.0),
            10.0,
            ink(c.text_dim, 0.98),
            TextHAlign::Left,
            TextVAlign::Middle,
        );

        // Hero material surface + pointer ripple demo for viscous liquids.
        draw_material_surface(
            renderer,
            Rect::new(20.0, 42.0, 300.0, 220.0),
            p,
            self.ripples.as_ref(),
        );

        // Mini control strip (button, slider, toggle) themed with this material.
        let button = Rect::new(352.0, 42.0, 248.0, 60.0);
        draw_material_surface(renderer, button, p, None);
        renderer.draw_text(
            "ACTIVATE",
            &Rect::new(button.x + 12.0, button.y, button.width - 24.0, button.height),
            13.0,
            ink(c.text, 0.98),
            TextHAlign::Center,
            TextVAlign::Middle,
        );

        let slider = Rect::new(352.0, 122.0, 248.0, 60.0);
        draw_material_surface(renderer, slider, p, None);
        let track = Rect::new(
            slider.x + 20.0,
            slider.y + slider.height * 0.5 - 3.0,
            slider.width - 40.0,
            6.0,
        );
        renderer.fill_rounded_rect(track, 3.0, ink(c.text_dim, 0.55));
        renderer.fill_rounded_rect(
            Rect::new(track.x, track.y, track.width * 0.62, track.height),
            3.0,
            ink(c.accent, 0.92),
        );
        let thumb = Rect::new(track.x + track.width * 0.62 - 8.0, slider.y + 15.0, 24.0, 30.0);
        renderer.fill_rounded_rect(thumb, 12.0, ink(c.text, 0.96));
        renderer.stroke_rounded_rect(thumb, 12.0, ink(c.text_dim, 0.70), 1.4);

        let toggle = Rect::new(352.0, 202.0, 248.0, 60.0);
        draw_material_surface(renderer, toggle, p, None);
        let pill = Rect::new(toggle.x + 20.0, toggle.y + 16.0, 76.0, 28.0);
        renderer.fill_rounded_rect(pill, 14.0, ink(c.accent, 0.95));
        renderer.stroke_rounded_rect(pill, 14.0, ink(c.text, 0.55), 1.2);
        renderer.fill_rounded_rect(
            Rect::new(pill.x + pill.width - 26.0, pill.y + 3.0, 22.0, 22.0),
            11.0,
            ink(c.text, 0.98),
        );
        renderer.draw_text(
            "ON",
            &Rect::new(pill.x + 10.0, pill.y, 34.0, pill.height),
            11.0,
            ink(c.text, 0.98),
            TextHAlign::Center,
            TextVAlign::Middle,
        );
    }
}

fn demo_ripples(kind: MaterialKind) -> Option<LiquidRippleState> {
    let spec = MaterialSpec::preset(kind);
    if !spec.is_liquid() || !spec.viscosity_enabled {
        return None;
    }
    let mut state = LiquidRippleState::new();
    let force = spec.pointer_force.unwrap_or(0.5);
    state.push_pointer(0.44, 0.46, force, true);
    state.step(0.18, false);
    state.push_pointer(0.68, 0.34, force * 0.65, true);
    state.step(0.10, false);
    Some(state)
}

fn render_kind(kind: MaterialKind) -> Vec<u8> {
    let preset = MaterialPreset::for_kind(kind);
    let view = MaterialShowcase {
        preset,
        ripples: demo_ripples(kind),
    };
    let png = ide_visual::render_frame(&view, 620, 280);
    ide_visual::assert_legible(&png, 150, 3.0);
    ide_visual::save_review_png(kind.png_name(), &png);
    png
}

#[test]
fn renders_liquid_glass() {
    render_kind(MaterialKind::Liquid(LiquidKind::LiquidGlass));
}

#[test]
fn renders_liquid_metal() {
    render_kind(MaterialKind::Liquid(LiquidKind::LiquidMetal));
}

#[test]
fn renders_liquid_ceramic() {
    render_kind(MaterialKind::Liquid(LiquidKind::LiquidCeramic));
}

#[test]
fn renders_liquid_porcelain() {
    render_kind(MaterialKind::Liquid(LiquidKind::LiquidPorcelain));
}

#[test]
fn renders_liquid_resin() {
    render_kind(MaterialKind::Liquid(LiquidKind::LiquidResin));
}

#[test]
fn renders_leather() {
    render_kind(MaterialKind::Solid(SolidKind::Leather));
}

#[test]
fn renders_machined_metal() {
    render_kind(MaterialKind::Solid(SolidKind::MachinedMetal));
}

#[test]
fn renders_clay() {
    render_kind(MaterialKind::Solid(SolidKind::Clay));
}

#[test]
fn renders_prismatic_metal() {
    render_kind(MaterialKind::Solid(SolidKind::PrismaticMetal));
}

#[test]
fn all_nine_surfaces_are_visually_distinct() {
    let frames: Vec<Vec<u8>> = ALL_KINDS.iter().copied().map(render_kind).collect();
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            assert_ne!(
                frames[i], frames[j],
                "materials {:?} and {:?} produced identical PNGs",
                ALL_KINDS[i], ALL_KINDS[j]
            );
        }
    }
}

#[test]
fn preset_default_with_palette_and_tunable_builders() {
    let default = MaterialPreset::default();
    assert_eq!(default.kind, MaterialKind::Liquid(LiquidKind::LiquidGlass));
    assert_eq!(
        default.spec,
        MaterialSpec::preset(MaterialKind::Liquid(LiquidKind::LiquidGlass))
    );

    let expected_spec = default.spec;
    let custom = Color::new(0.2, 0.4, 0.6, 1.0);
    let mut palette = default.palette.clone();
    palette.accent = custom;
    let themed = default.with_palette(palette);
    assert_eq!(themed.palette.accent, custom);
    assert_eq!(themed.spec, expected_spec);

    let tuned = MaterialSpec::preset(MaterialKind::Solid(SolidKind::Clay))
        .with_hue(24.0)
        .with_brightness(0.55)
        .with_contrast(0.80)
        .with_tint(Some([0.3, 0.2, 0.15, 1.0]));
    assert_eq!(tuned.hue_offset, 24.0);
    assert_eq!(tuned.brightness, 0.55);
    assert_eq!(tuned.contrast, 0.80);
    assert_eq!(tuned.tint, Some([0.3, 0.2, 0.15, 1.0]));
    assert_eq!(tuned.viscosity_mpas, None);
}

#[test]
fn tuned_spec_and_disabled_viscosity_change_rendered_frame() {
    let kind = MaterialKind::Liquid(LiquidKind::LiquidGlass);
    let preset = MaterialPreset::for_kind(kind);
    let view = |spec: MaterialSpec| MaterialShowcase {
        preset: preset.clone().with_spec(spec),
        ripples: demo_ripples(kind),
    };
    let base = ide_visual::render_frame(&view(MaterialSpec::preset(kind)), 620, 280);
    let tuned = ide_visual::render_frame(
        &view(MaterialSpec::preset(kind).with_hue(80.0).with_brightness(0.5)),
        620,
        280,
    );
    let no_viscosity = ide_visual::render_frame(
        &view(MaterialSpec::preset(kind).with_viscosity_enabled(false)),
        620,
        280,
    );
    assert_ne!(base, tuned, "hue/brightness tuning must change output");
    let reduced_motion = cvkg_core::is_reduced_motion()
        || matches!(
            std::env::var("NO_ANIMATIONS").as_deref(),
            Ok("1" | "true" | "TRUE" | "True")
        );
    if !reduced_motion {
        assert_ne!(base, no_viscosity, "disabling viscosity must remove ripples");
    }
    ide_visual::save_review_png("material_liquid_glass_tuned", &tuned);
}

#[test]
fn material_surface_view_renders_liquid_and_solid_with_reduced_motion() {
    struct SurfacePair;
    impl View for SurfacePair {
        type Body = Self;
        fn body(self) -> Self::Body {
            self
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            let half = rect.width * 0.5;
            MaterialSurface::new(MaterialKind::Liquid(LiquidKind::LiquidGlass))
                .with_state_id(987654321)
                .render(renderer, Rect::new(rect.x, rect.y, half, rect.height));
            MaterialSurface::new(MaterialKind::Solid(SolidKind::Clay))
                .with_state_id(987654322)
                .render(renderer, Rect::new(rect.x + half, rect.y, half, rect.height));
        }
    }
    let png = ide_visual::render_frame(&SurfacePair, 640, 220);
    ide_visual::assert_legible(&png, 150, 3.0);

    // Reduced motion clears pointer ripples immediately.
    let mut ripples = demo_ripples(MaterialKind::Liquid(LiquidKind::LiquidGlass)).unwrap();
    assert!(!ripples.is_empty());
    ripples.step(0.016, true);
    assert!(ripples.is_empty());
}
