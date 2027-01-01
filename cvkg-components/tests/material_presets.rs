//! Headless visual validation for all fourteen composable shader-pipeline
//! materials (5 liquids + 9 solids), plus unit tests for the physical lighting
//! model, stage ordering, custom composition, and reduced-motion behavior.
//!
//! Every material is rendered with its hero surface, a mini control strip
//! (button, slider, toggle) carrying the same material, and pointer-ripple
//! demos for viscous liquids. Frames are checked with the shared legibility
//! harness and saved to `temp_dir/opencode/ide-review` for visual inspection.

use cvkg_components::{
    LiquidKind, MaterialKind, MaterialPreset, MaterialSurface, SolidKind, draw_material_surface,
    material_presets::material_pipeline::{
        ALL_STAGES, LightRig, MaterialPipeline, Stage, beer_lambert, f0_from_ior, ggx,
        kelvin_to_rgb, oren_nayar, sample_at, sample_at_timed, schlick_fresnel,
    },
};
use cvkg_core::{Color, Rect, Renderer, View};
use cvkg_materials::{LiquidRippleState, MaterialSpec};

#[path = "common/ide_visual.rs"]
mod ide_visual;

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

fn ink(c: Color, a: f32) -> [f32; 4] {
    cvkg_components::theme::with_alpha(rgba(c), a)
}

const ALL_KINDS: [MaterialKind; 14] = [
    MaterialKind::Liquid(LiquidKind::LiquidGlass),
    MaterialKind::Liquid(LiquidKind::LiquidMetal),
    MaterialKind::Liquid(LiquidKind::LiquidCeramic),
    MaterialKind::Liquid(LiquidKind::LiquidPorcelain),
    MaterialKind::Liquid(LiquidKind::LiquidResin),
    MaterialKind::Solid(SolidKind::SolidGlass),
    MaterialKind::Solid(SolidKind::SolidCeramic),
    MaterialKind::Solid(SolidKind::SolidPorcelain),
    MaterialKind::Solid(SolidKind::StainedGlass),
    MaterialKind::Solid(SolidKind::Leather),
    MaterialKind::Solid(SolidKind::MachinedMetal),
    MaterialKind::Solid(SolidKind::Clay),
    MaterialKind::Solid(SolidKind::PrismaticMetal),
    MaterialKind::Solid(SolidKind::SolidResin),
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
            MaterialKind::Solid(SolidKind::SolidGlass) => "06 | SOLID GLASS",
            MaterialKind::Solid(SolidKind::SolidCeramic) => "07 | SOLID CERAMIC",
            MaterialKind::Solid(SolidKind::SolidPorcelain) => "08 | SOLID PORCELAIN",
            MaterialKind::Solid(SolidKind::StainedGlass) => "09 | STAINED GLASS",
            MaterialKind::Solid(SolidKind::Leather) => "10 | LEATHER",
            MaterialKind::Solid(SolidKind::MachinedMetal) => "11 | MACHINED METAL",
            MaterialKind::Solid(SolidKind::Clay) => "12 | CLAY",
            MaterialKind::Solid(SolidKind::PrismaticMetal) => "13 | PRISMATIC METAL",
            MaterialKind::Solid(SolidKind::SolidResin) => "14 | SOLID RESIN",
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
            MaterialKind::Solid(SolidKind::SolidGlass) => {
                "IOR: 1.52 | CAUSTIC DEPTH: 18% | CHAMFER: 1.4 mm | HUE: 188 | B: 86%"
            }
            MaterialKind::Solid(SolidKind::SolidCeramic) => {
                "MATTE: 92% | POROSITY: 0.55 | HUE: 22 | B: 76% | C: 78%"
            }
            MaterialKind::Solid(SolidKind::SolidPorcelain) => {
                "TRANSLUCENCY: 32% | GLAZE: 0.42 | HUE: 40 | B: 95% | C: 80%"
            }
            MaterialKind::Solid(SolidKind::StainedGlass) => {
                "IOR: 1.52 | LEAD BEVEL: 1.4 mm | HAMMERED | B: 85% | C: 94%"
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
            MaterialKind::Solid(SolidKind::SolidResin) => {
                "IOR: 1.54 | ROUGHNESS: 0.10 | SSS: 0.55 | THICKNESS: 2.2 | HUE: 42 | B: 86% | C: 88%"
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
            MaterialKind::Solid(SolidKind::SolidGlass) => "material_solid_glass",
            MaterialKind::Solid(SolidKind::SolidCeramic) => "material_solid_ceramic",
            MaterialKind::Solid(SolidKind::SolidPorcelain) => "material_solid_porcelain",
            MaterialKind::Solid(SolidKind::StainedGlass) => "material_stained_glass",
            MaterialKind::Solid(SolidKind::Leather) => "material_leather",
            MaterialKind::Solid(SolidKind::MachinedMetal) => "material_machined_metal",
            MaterialKind::Solid(SolidKind::Clay) => "material_clay",
            MaterialKind::Solid(SolidKind::PrismaticMetal) => "material_prismatic_metal",
            MaterialKind::Solid(SolidKind::SolidResin) => "material_solid_resin",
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
        use cvkg_components::game::palette::hud_layout::{
            GAP, HEADER_H, MIN_GLYPH, PAD, baseline, center_x, center_y, right_x,
        };
        use cvkg_components::material_presets::material_pipeline::{
            LightRig, MaterialControlKind, MaterialPipeline, draw_material_control,
        };
        let p = &self.preset;
        let c = &p.palette;
        let family = if p.spec.is_liquid() {
            "PART I | LIQUID"
        } else {
            "PART II | SOLID"
        };

        // ONE shared header band anchored to PAD + HEADER_H.
        let header = Rect::new(PAD, PAD, rect.width - 2.0 * PAD, HEADER_H);
        let title_size = 17.0;
        let family_size = 11.0;
        renderer.draw_text_raw(
            p.kind.label(),
            header.x,
            baseline(header.y + (HEADER_H - title_size) * 0.5, title_size),
            title_size,
            ink(c.text, 0.98),
        );
        let family_x = right_x(renderer, header, family, family_size, PAD);
        renderer.draw_text_raw(
            family,
            family_x,
            baseline(header.y + (HEADER_H - family_size) * 0.5, family_size),
            family_size,
            ink(c.text_dim, 0.95),
        );

        // Shared content rail: hero and control strip start on the same y.
        let content_y = PAD + HEADER_H + GAP;
        let footer_y = rect.height - PAD - MIN_GLYPH;
        let content_h = footer_y - GAP - content_y;
        let hero = Rect::new(PAD, content_y, 300.0, content_h);
        draw_material_surface(renderer, hero, p, self.ripples.as_ref());

        // Footer rail derived from PAD + MIN_GLYPH, never a guessed offset.
        let footer = Rect::new(PAD, footer_y, rect.width - 2.0 * PAD, MIN_GLYPH);
        renderer.draw_text_raw(
            p.kind.spec_line(),
            footer.x,
            baseline(footer.y, MIN_GLYPH),
            MIN_GLYPH,
            ink(c.text_dim, 0.98),
        );

        // Control strip: same material pipeline with inset height-field bevels.
        // Geometric top of a vertically centered shape of height `h`.
        let center_top = |container: Rect, h: f32| container.y + (container.height - h) * 0.5;
        let controls_x = hero.x + hero.width + GAP;
        let controls_w = rect.width - PAD - controls_x;
        let ctrl_h = (content_h - 2.0 * GAP) / 3.0;
        let pipeline = MaterialPipeline::for_kind(p.kind);
        let rig = LightRig::for_palette(c);
        let spec = p.spec;
        let reduced = cvkg_core::is_reduced_motion()
            || matches!(
                std::env::var("NO_ANIMATIONS").as_deref(),
                Ok("1" | "true" | "TRUE" | "True")
            );

        // ── Button ──────────────────────────────────────────────────────
        let button = Rect::new(controls_x, content_y, controls_w, ctrl_h);
        draw_material_control(
            renderer,
            button,
            &spec,
            c,
            &rig,
            &pipeline,
            MaterialControlKind::Button,
            self.ripples.as_ref(),
            reduced,
        );
        let label = "ACTIVATE";
        let label_size = 13.0;
        let label_w = renderer.measure_text(label, label_size).0;
        let backing = Rect::new(
            center_x(renderer, button, label, label_size) - PAD * 0.6,
            center_top(button, label_size + PAD * 0.6),
            label_w + PAD * 1.2,
            label_size + PAD * 0.6,
        );
        // Opaque high-contrast backing centered on the measured text rail.
        renderer.fill_rounded_rect(backing, backing.height * 0.5, ink(c.background, 0.94));
        let label_x = center_x(renderer, backing, label, label_size);
        renderer.draw_text_raw(
            label,
            label_x,
            center_y(backing, label_size),
            label_size,
            ink(c.text, 0.99),
        );

        // ── Slider ──────────────────────────────────────────────────────
        let slider = Rect::new(controls_x, button.y + ctrl_h + GAP, controls_w, ctrl_h);
        draw_material_control(
            renderer,
            slider,
            &spec,
            c,
            &rig,
            &pipeline,
            MaterialControlKind::Slider,
            self.ripples.as_ref(),
            reduced,
        );
        let track_h = MIN_GLYPH * 0.6;
        let track = Rect::new(
            slider.x + PAD * 2.0,
            center_top(slider, track_h),
            slider.width - PAD * 4.0,
            track_h,
        );
        let track_y = center_top(slider, track_h);
        renderer.fill_rounded_rect(
            Rect::new(track.x, track_y - track_h * 0.25, track.width, track_h),
            track_h * 0.5,
            ink(c.background, 0.82),
        );
        renderer.fill_rounded_rect(
            Rect::new(
                track.x,
                track_y - track_h * 0.25,
                track.width * 0.62,
                track_h,
            ),
            track_h * 0.5,
            ink(c.accent, 0.94),
        );
        let thumb_h = MIN_GLYPH * 2.5;
        let thumb_x = track.x + track.width * 0.62;
        let thumb = Rect::new(
            thumb_x - thumb_h * 0.5,
            center_top(slider, thumb_h),
            thumb_h,
            thumb_h,
        );
        renderer.fill_ellipse(thumb, ink(c.text, 0.98));
        renderer.stroke_ellipse(thumb, ink(c.text_dim, 0.65), 1.2);

        // ── Toggle ──────────────────────────────────────────────────────
        let toggle = Rect::new(controls_x, slider.y + ctrl_h + GAP, controls_w, ctrl_h);
        draw_material_control(
            renderer,
            toggle,
            &spec,
            c,
            &rig,
            &pipeline,
            MaterialControlKind::Toggle,
            self.ripples.as_ref(),
            reduced,
        );
        let pill_h = MIN_GLYPH * 2.6;
        let pill_w = MIN_GLYPH * 7.4;
        let pill = Rect::new(
            toggle.x + PAD * 2.0,
            center_top(toggle, pill_h),
            pill_w,
            pill_h,
        );
        renderer.fill_rounded_rect(pill, pill_h * 0.5, ink(c.background, 0.88));
        renderer.stroke_rounded_rect(pill, pill_h * 0.5, ink(c.accent, 0.92), 1.4);
        let knob_h = pill_h - PAD * 0.6;
        let knob = Rect::new(
            pill.x + pill.width - knob_h - PAD * 0.3,
            center_top(pill, knob_h),
            knob_h,
            knob_h,
        );
        renderer.fill_ellipse(knob, ink(c.text, 0.98));
        let on_x = center_x(
            renderer,
            Rect::new(pill.x, pill.y, pill.width - knob_h - PAD, pill.height),
            "ON",
            MIN_GLYPH,
        );
        renderer.draw_text_raw(
            "ON",
            on_x,
            center_y(pill, MIN_GLYPH),
            MIN_GLYPH,
            ink(c.text, 0.99),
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
    // Text on controls must clear 4.5:1 against its own backing, not against
    // the surrounding bright material surface.
    let ctrl_h = (214.0 - 2.0 * 6.0) / 3.0;
    let btn_label = Rect::new(360.0, 40.0 + (ctrl_h - 23.0) * 0.5, 120.0, 23.0);
    let toggle_label = Rect::new(336.0, 40.0 + 2.0 * (ctrl_h + 6.0), 76.0, ctrl_h);
    ide_visual::assert_region_contrast(&png, btn_label, 4.5, 0.04);
    ide_visual::assert_region_contrast(&png, toggle_label, 4.5, 0.04);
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
fn renders_solid_glass() {
    render_kind(MaterialKind::Solid(SolidKind::SolidGlass));
}

#[test]
fn renders_solid_ceramic() {
    render_kind(MaterialKind::Solid(SolidKind::SolidCeramic));
}

#[test]
fn renders_solid_porcelain() {
    render_kind(MaterialKind::Solid(SolidKind::SolidPorcelain));
}

#[test]
fn renders_stained_glass() {
    render_kind(MaterialKind::Solid(SolidKind::StainedGlass));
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
fn all_fourteen_surfaces_are_visually_distinct() {
    let unique: Vec<MaterialKind> = ALL_KINDS.to_vec();
    let frames: Vec<Vec<u8>> = unique.iter().copied().map(render_kind).collect();
    for i in 0..frames.len() {
        for j in (i + 1)..frames.len() {
            assert_ne!(
                frames[i], frames[j],
                "materials {:?} and {:?} produced identical PNGs",
                unique[i], unique[j]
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
        &view(
            MaterialSpec::preset(kind)
                .with_hue(80.0)
                .with_brightness(0.5),
        ),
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
        assert_ne!(
            base, no_viscosity,
            "disabling viscosity must remove ripples"
        );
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
                .render(
                    renderer,
                    Rect::new(rect.x + half, rect.y, half, rect.height),
                );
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

// ── Pipeline & physical-model unit tests ───────────────────────────────────

fn approx(actual: f32, expected: f32, eps: f32) {
    assert!(
        (actual - expected).abs() < eps,
        "expected {expected} ± {eps}, got {actual}"
    );
}

#[test]
fn pipeline_stage_order_is_canonical_and_starts_with_base_albedo() {
    assert_eq!(ALL_STAGES.len(), 10);
    assert_eq!(ALL_STAGES[0], Stage::BaseAlbedo);
    assert_eq!(ALL_STAGES[9], Stage::Emissive);
    for kind in ALL_KINDS.iter().copied().take(13) {
        let stages = MaterialPipeline::for_kind(kind);
        let s = stages.stages();
        assert_eq!(s[0], Stage::BaseAlbedo, "{kind:?} must start with albedo");
        assert!(s.contains(&Stage::Diffuse), "{kind:?} needs diffuse");
        assert!(s.contains(&Stage::Specular), "{kind:?} needs specular");
        // Stages follow the canonical partial order.
        for pair in s.windows(2) {
            let a = ALL_STAGES.iter().position(|x| *x == pair[0]).unwrap();
            let b = ALL_STAGES.iter().position(|x| *x == pair[1]).unwrap();
            assert!(
                a < b,
                "{kind:?} stage order violated: {:?} before {:?}",
                pair[0],
                pair[1]
            );
        }
    }
    let stained = MaterialPipeline::for_kind(MaterialKind::Solid(SolidKind::StainedGlass));
    assert!(stained.stages().contains(&Stage::Absorption));
    assert!(stained.stages().contains(&Stage::Dispersion));
    assert!(stained.stages().contains(&Stage::MicroTexture));
    let clay = MaterialPipeline::for_kind(MaterialKind::Solid(SolidKind::Clay));
    assert!(!clay.stages().contains(&Stage::FresnelRim));
    assert!(!clay.stages().contains(&Stage::Dispersion));
}

#[test]
fn schlick_fresnel_and_f0_from_ior_match_physical_equations() {
    // Glass n = 1.52 => F0 = ((0.52)/(2.52))^2
    let f0 = f0_from_ior(1.52);
    approx(f0, (0.52_f32 / 2.52_f32).powi(2), 1e-6);
    // At normal incidence Schlick returns exactly F0; at grazing returns 1.
    approx(schlick_fresnel(1.0, f0), f0, 1e-6);
    approx(schlick_fresnel(0.0, f0), 1.0, 1e-6);
    // At 45 degrees: F0 + (1-F0)*(1-cos45)^5
    let c = (2.0_f32).sqrt().recip();
    approx(
        schlick_fresnel(c, f0),
        f0 + (1.0 - f0) * (1.0 - c).powi(5),
        1e-6,
    );
    assert!(schlick_fresnel(0.2, f0) > schlick_fresnel(0.8, f0));
}

#[test]
fn beer_lambert_ggx_and_oren_nayar_match_reference_values() {
    let sigma = [0.8, 0.4, 0.2];
    let trans = beer_lambert(sigma, 2.0);
    approx(trans[0], (-1.6_f32).exp(), 1e-6);
    approx(trans[1], (-0.8_f32).exp(), 1e-6);
    approx(trans[2], (-0.4_f32).exp(), 1e-6);
    assert!(trans[0] < trans[1] && trans[1] < trans[2]);
    approx(beer_lambert(sigma, 0.0)[0], 1.0, 1e-6);

    // GGX peaks at N·H = 1 and broadens as roughness increases.
    let sharp = ggx(1.0, 0.08);
    let broad = ggx(1.0, 0.6);
    assert!(sharp > broad && sharp > 1.0);
    assert!(ggx(0.2, 0.08) < sharp * 0.01);

    // Oren-Nayar reduces to Lambert at roughness 0 and stays bounded.
    approx(oren_nayar(0.7, 0.8, 0.0), 0.7, 1e-5);
    let rough = oren_nayar(0.7, 0.8, 0.9);
    assert!((0.0..=1.0).contains(&rough));

    // Kelvin curve is warm below 6500 K and cool above; D65 is near neutral.
    let warm = kelvin_to_rgb(3000.0);
    let cool = kelvin_to_rgb(9000.0);
    assert!(warm[0] > warm[2]);
    assert!(cool[2] > cool[0]);
}

#[test]
fn absorption_optical_depth_scales_with_thickness() {
    // Gap closed: `spec.thickness` now feeds Stage::Absorption. Deeper
    // optical paths attenuate more (monotonic in thickness), the SolidResin
    // preset (thickness 2.2) reproduces the legacy depth exactly, and
    // thickness 0.0 keeps the legacy `depth * 1.6` path for other materials.
    let kind = MaterialKind::Solid(SolidKind::SolidResin);
    let preset = MaterialPreset::for_kind(kind);
    let rig = LightRig::default();
    let hero = Rect::new(0.0, 0.0, 300.0, 220.0);
    let sample = sample_at(0.5, 0.5, &preset.spec, hero, None, true);
    let thin = Stage::Absorption.evaluate(
        &sample,
        &rig,
        &preset.spec.with_thickness(1.2),
        &preset.palette,
    );
    let thick = Stage::Absorption.evaluate(
        &sample,
        &rig,
        &preset.spec.with_thickness(3.5),
        &preset.palette,
    );
    let legacy = Stage::Absorption.evaluate(&sample, &rig, &preset.spec, &preset.palette);
    assert!(
        thick[0] < thin[0] && thick[1] < thin[1] && thick[2] < thin[2],
        "deeper optical path must attenuate every channel: thin={thin:?} thick={thick:?}"
    );
    // Preset thickness 2.2 is the identity scale: same output as the
    // unmodified preset evaluation (self-consistency guard).
    let preset_again = Stage::Absorption.evaluate(
        &sample,
        &rig,
        &preset.spec.with_thickness(2.2),
        &preset.palette,
    );
    for ch in 0..3 {
        approx(preset_again[ch], legacy[ch], 1e-6);
    }
    // A material without a thickness scale keeps the legacy depth path.
    let glass = MaterialKind::Solid(SolidKind::SolidGlass);
    let glass_preset = MaterialPreset::for_kind(glass);
    let glass_sample = sample_at(0.5, 0.5, &glass_preset.spec, hero, None, true);
    let no_thickness = Stage::Absorption.evaluate(
        &glass_sample,
        &rig,
        &glass_preset.spec.with_thickness(0.0),
        &glass_preset.palette,
    );
    let default = Stage::Absorption.evaluate(
        &glass_sample,
        &rig,
        &glass_preset.spec,
        &glass_preset.palette,
    );
    for ch in 0..3 {
        approx(no_thickness[ch], default[ch], 1e-6);
    }
}

#[test]
fn stage_time_is_pure_and_zero_reproduces_legacy_frame() {
    // Gap closed: caustic drift reads the caller-supplied sample time, never
    // a wall clock. time == 0.0 reproduces the legacy frame exactly, and
    // re-evaluating with the same time is bit-identical (purity).
    let kind = MaterialKind::Solid(SolidKind::SolidGlass);
    let preset = MaterialPreset::for_kind(kind);
    let rig = LightRig::default();
    let hero = Rect::new(0.0, 0.0, 300.0, 220.0);
    let legacy = sample_at(0.35, 0.40, &preset.spec, hero, None, true);
    assert_eq!(legacy.time, 0.0);
    let timed = sample_at_timed(0.35, 0.40, &preset.spec, hero, None, true, 1.5);
    assert_eq!(timed.time, 1.5);
    let timed_again = sample_at_timed(0.35, 0.40, &preset.spec, hero, None, true, 1.5);
    let a = Stage::Absorption.evaluate(&timed, &rig, &preset.spec, &preset.palette);
    let b = Stage::Absorption.evaluate(&timed_again, &rig, &preset.spec, &preset.palette);
    assert_eq!(a, b, "same time must reproduce identical radiance");
    // Negative and NaN clocks clamp to the legacy frame.
    let clamped = sample_at_timed(0.35, 0.40, &preset.spec, hero, None, true, -2.0);
    assert_eq!(clamped.time, 0.0);
    let nan = sample_at_timed(0.35, 0.40, &preset.spec, hero, None, true, f32::NAN);
    assert_eq!(nan.time, 0.0);
    // With the caustics flag on (SolidGlass preset), drifting time moves
    // the caustic band, so radiance must differ somewhere on the surface.
    let mut differs = false;
    for (u, v) in [
        (0.35, 0.40),
        (0.50, 0.50),
        (0.65, 0.30),
        (0.30, 0.65),
        (0.55, 0.60),
    ] {
        let at_zero = sample_at_timed(u, v, &preset.spec, hero, None, true, 0.0);
        let at_time = sample_at_timed(u, v, &preset.spec, hero, None, true, 1.5);
        let c0 = Stage::Absorption.evaluate(&at_zero, &rig, &preset.spec, &preset.palette);
        let c1 = Stage::Absorption.evaluate(&at_time, &rig, &preset.spec, &preset.palette);
        if c0[0..3] != c1[0..3] {
            differs = true;
        }
    }
    assert!(
        differs,
        "caustic drift must change Absorption output at some UV for time > 0"
    );
}

#[test]
fn inclusion_density_gates_resin_surfaces_and_zero_is_clean() {
    // Gap closed: `inclusion_density` now gates all three resin consumers
    // (height field, micro-texture, subsurface) through one mask, and 0.0
    // produces a clean surface everywhere.
    let kind = MaterialKind::Solid(SolidKind::SolidResin);
    let preset = MaterialPreset::for_kind(kind);
    let rig = LightRig::default();
    let hero = Rect::new(0.0, 0.0, 300.0, 220.0);
    let pure = preset.spec.with_inclusion_density(0.0);
    let laden = preset.spec.with_inclusion_density(1.0);
    // Height field: at maximum density, some sample must show the +0.012
    // inclusion bump over the pure cast at the same UV.
    let mut bump_found = false;
    for (u, v) in (0..10).flat_map(|i| (0..10).map(move |j| (i as f32 * 0.1, j as f32 * 0.1))) {
        let h_pure = sample_at(u, v, &pure, hero, None, true).height;
        let h_laden = sample_at(u, v, &laden, hero, None, true).height;
        if (h_laden - h_pure - 0.012).abs() < 1e-6 {
            bump_found = true;
        }
    }
    assert!(
        bump_found,
        "inclusion_density 1.0 must raise some height-field cells by 0.012"
    );
    // Micro-texture: pure cast is the constant 0.97 factor; laden varies.
    let mut varied = false;
    for (u, v) in (0..10).flat_map(|i| (0..10).map(move |j| (i as f32 * 0.1, j as f32 * 0.1))) {
        let pure_sample = sample_at(u, v, &pure, hero, None, true);
        let laden_sample = sample_at(u, v, &laden, hero, None, true);
        let p = Stage::MicroTexture.evaluate(&pure_sample, &rig, &pure, &preset.palette);
        let l = Stage::MicroTexture.evaluate(&laden_sample, &rig, &laden, &preset.palette);
        assert_eq!(p[0], 0.97, "density 0.0 must be the constant clean factor");
        if l[0] != p[0] {
            varied = true;
        }
    }
    assert!(varied, "density 1.0 must speckle some micro-texture cells");
    // Subsurface: inclusion cells glow brighter at higher density.
    let mut brighter = false;
    for (u, v) in (0..10).flat_map(|i| (0..10).map(move |j| (i as f32 * 0.1, j as f32 * 0.1))) {
        let p = Stage::Subsurface.evaluate(
            &sample_at(u, v, &pure, hero, None, true),
            &rig,
            &pure,
            &preset.palette,
        );
        let l = Stage::Subsurface.evaluate(
            &sample_at(u, v, &laden, hero, None, true),
            &rig,
            &laden,
            &preset.palette,
        );
        if l[0] > p[0] {
            brighter = true;
        }
    }
    assert!(
        brighter,
        "inclusion cells must boost subsurface scatter at high density"
    );
}

#[test]
fn rasterize_timed_drifts_caustics_and_reduced_motion_freezes_it() {
    use cvkg_components::material_presets::material_pipeline::rasterize_timed;
    let kind = MaterialKind::Solid(SolidKind::SolidGlass);
    let preset = MaterialPreset::for_kind(kind);
    let pipeline = MaterialPipeline::for_kind(kind);
    let rig = LightRig::for_palette(&preset.palette);
    let bg = ide_visual::IDE_BACKGROUND;
    let width = 160u32;
    let height = 140u32;
    let panel = Rect::new(10.0, 10.0, 140.0, 120.0);
    let render = |time: f32, reduced: bool| -> Vec<u8> {
        let mut renderer = cvkg_render_software::SoftwareRenderer::with_color(width, height, bg);
        rasterize_timed(
            &mut renderer,
            panel,
            &preset.spec,
            &preset.palette,
            &rig,
            &pipeline,
            None,
            reduced,
            time,
        );
        renderer
            .framebuffer()
            .pixels()
            .iter()
            .flat_map(|&p| [p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8])
            .collect()
    };
    let at_zero = render(0.0, false);
    let at_time = render(1.5, false);
    assert_ne!(
        at_zero, at_time,
        "rasterize_timed must drift caustics when time advances"
    );
    let frozen = render(1.5, true);
    assert_eq!(
        at_zero, frozen,
        "reduced motion must freeze time at 0.0, matching the legacy frame"
    );
}

#[test]
fn custom_stage_composition_changes_output_and_is_reusable() {
    let kind = MaterialKind::Liquid(LiquidKind::LiquidGlass);
    let spec = MaterialSpec::preset(kind);
    let preset = MaterialPreset::for_kind(kind);
    let rig = LightRig::default();
    let hero = Rect::new(0.0, 0.0, 300.0, 220.0);
    let s = sample_at(0.32, 0.28, &spec, hero, None, true);

    let full = MaterialPipeline::for_kind(kind);
    let diffuse_only =
        MaterialPipeline::compose(vec![Stage::BaseAlbedo, Stage::HeightField, Stage::Diffuse]);
    let custom = MaterialPipeline::compose(ALL_STAGES.to_vec()).with_stages(vec![
        Stage::BaseAlbedo,
        Stage::Diffuse,
        Stage::Specular,
        Stage::FresnelRim,
        Stage::Emissive,
    ]);
    assert_eq!(custom.stages().len(), 5);
    assert_eq!(diffuse_only.stages().len(), 3);

    let a = full.evaluate(&s, &rig, &spec, &preset.palette);
    let b = diffuse_only.evaluate(&s, &rig, &spec, &preset.palette);
    let c = custom.evaluate(&s, &rig, &spec, &preset.palette);
    assert!(a[0..3] != b[0..3], "optics stages must alter radiance");
    assert!(
        a[0..3] != c[0..3],
        "custom composition must produce distinct radiance"
    );
    assert!(
        c[0..3] != b[0..3],
        "custom additive stages must alter radiance"
    );

    // Rendering through a custom pipeline must also change the PNG.
    struct CustomShowcase {
        kind: MaterialKind,
        pipeline: MaterialPipeline,
    }
    impl View for CustomShowcase {
        type Body = Self;
        fn body(self) -> Self::Body {
            self
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            let p = MaterialPreset::for_kind(self.kind);
            cvkg_components::material_presets::material_pipeline::rasterize(
                renderer,
                rect,
                &p.spec,
                &p.palette,
                &LightRig::default(),
                &self.pipeline,
                None,
                true,
            );
        }
    }
    let base_png = ide_visual::render_frame(
        &CustomShowcase {
            kind,
            pipeline: diffuse_only,
        },
        320,
        240,
    );
    assert_ne!(
        base_png,
        ide_visual::render_frame(&MaterialSurface::new(kind).with_state_id(424242), 320, 240),
        "custom stage list must be used by rasterizer, not a dead abstraction"
    );
    ide_visual::save_review_png("material_custom_diffuse_only", &base_png);
}

#[test]
fn reduced_motion_suppresses_ripple_contribution_in_surface_samples() {
    let kind = MaterialKind::Liquid(LiquidKind::LiquidGlass);
    let spec = MaterialSpec::preset(kind);
    let hero = Rect::new(0.0, 0.0, 300.0, 220.0);
    let ripples = demo_ripples(kind).unwrap();
    assert!(!ripples.is_empty());
    let moving = sample_at(0.44, 0.46, &spec, hero, Some(&ripples), false);
    let still = sample_at(0.44, 0.46, &spec, hero, Some(&ripples), true);
    assert_ne!(
        moving.height, still.height,
        "ripples must deform height field"
    );
    assert_eq!(
        still.ripple, 0.0,
        "reduced motion must remove ripple displacement"
    );
    assert_ne!(
        moving.normal, still.normal,
        "ripples must perturb surface normal"
    );

    // Exact same output with ripples present vs absent when reduced motion is on.
    let no_ripples = sample_at(0.44, 0.46, &spec, hero, None, true);
    assert_eq!(still, no_ripples);

    // Solids never take ripple height even if a state is passed.
    let solid_spec = MaterialSpec::preset(MaterialKind::Solid(SolidKind::StainedGlass));
    let solid = sample_at(0.44, 0.46, &solid_spec, hero, Some(&ripples), false);
    assert_eq!(solid.ripple, 0.0, "solids ignore pointer ripples");
}

// ── Canonical 3D GPU MaterialGraph compilation ─────────────────────────────

#[test]
fn all_fourteen_materials_compile_to_valid_wgsl_material_graphs() {
    use cvkg_components::material_presets::material_graph::physical_params;
    use cvkg_render_gpu::{MaterialCompiler, MaterialOp};

    let preset = MaterialPreset::for_kind(MaterialKind::Liquid(LiquidKind::LiquidGlass));
    let colors = &preset.palette;

    for kind in ALL_KINDS {
        let spec = MaterialSpec::preset(kind);
        let pipeline = MaterialPipeline::for_kind(kind);
        let graph = pipeline.graph(&spec, colors);
        graph
            .validate()
            .unwrap_or_else(|e| panic!("{kind:?} graph invalid: {e}"));

        let compiled = MaterialCompiler::compile(&graph)
            .unwrap_or_else(|e| panic!("{kind:?} WGSL compile failed: {e}"));
        assert_eq!(compiled.fn_name, "material_entry");
        assert!(
            compiled.wgsl_fn.contains("fn material_entry(")
                && compiled.wgsl_fn.contains("return v_"),
            "{kind:?} emitted no fragment function"
        );
        let ops: Vec<&MaterialOp> = graph.nodes.iter().map(|(_, op)| op).collect();
        assert!(
            ops.iter().any(|op| matches!(op, MaterialOp::PBRLighting)),
            "{kind:?} must include unified PBR lighting"
        );
        assert!(
            ops.iter().any(|op| matches!(op, MaterialOp::SDFRoundRect)),
            "{kind:?} must include SDF chamfer mask"
        );
        let params = physical_params(&spec, colors);
        assert!(params.roughness > 0.0 && params.roughness <= 1.0);
        assert!(params.f0 >= 0.04 && params.f0 <= 1.0);
    }
}

#[test]
fn gpu_graph_composition_tracks_shader_features_per_material() {
    use cvkg_render_gpu::MaterialOp;

    let preset = MaterialPreset::for_kind(MaterialKind::Liquid(LiquidKind::LiquidGlass));
    let colors = &preset.palette;
    let has_op = |kind: MaterialKind, pred: fn(&MaterialOp) -> bool| {
        let g = MaterialPipeline::for_kind(kind).graph(&MaterialSpec::preset(kind), colors);
        g.nodes.iter().any(|(_, op)| pred(op))
    };

    // Liquids & glass compose GlassBlur transmission.
    assert!(has_op(
        MaterialKind::Liquid(LiquidKind::LiquidGlass),
        |o| matches!(o, MaterialOp::GlassBlur)
    ));
    assert!(has_op(
        MaterialKind::Solid(SolidKind::SolidGlass),
        |o| matches!(o, MaterialOp::GlassBlur)
    ));
    assert!(has_op(
        MaterialKind::Solid(SolidKind::StainedGlass),
        |o| matches!(o, MaterialOp::GlassBlur)
    ));
    // Matte solids do not.
    assert!(!has_op(MaterialKind::Solid(SolidKind::Clay), |o| matches!(
        o,
        MaterialOp::GlassBlur
    )));

    // Jeweled and dichroic materials compose spectral dispersion.
    assert!(has_op(
        MaterialKind::Solid(SolidKind::StainedGlass),
        |o| matches!(o, MaterialOp::LinearGradientMulti { .. })
    ));
    assert!(has_op(
        MaterialKind::Solid(SolidKind::PrismaticMetal),
        |o| matches!(o, MaterialOp::LinearGradientMulti { .. })
    ));

    // Caustic liquids compose NeonGlow emissive.
    assert!(has_op(
        MaterialKind::Liquid(LiquidKind::LiquidResin),
        |o| matches!(o, MaterialOp::NeonGlow { .. })
    ));
}

// ── Headless 3D PBR rasterizer bridge ──────────────────────────────────────

/// Build an axis-aligned beveled plate with outward CCW winding and per-face
/// normals so the 3D PBR rasterizer produces distinct top/bevel/side lighting.
fn beveled_plate(hx: f32, hz: f32, thickness: f32, bevel: f32) -> cvkg_core::Mesh {
    use cvkg_core::Mesh;
    use glam::Vec3;

    let y_bottom = -thickness * 0.5;
    let y_shoulder = thickness * 0.5 - bevel;
    let y_top = thickness * 0.5;
    let ix = hx - bevel;
    let iz = hz - bevel;
    let bottom = [
        [-hx, y_bottom, hz],
        [hx, y_bottom, hz],
        [hx, y_bottom, -hz],
        [-hx, y_bottom, -hz],
    ];
    let shoulder = [
        [-hx, y_shoulder, hz],
        [hx, y_shoulder, hz],
        [hx, y_shoulder, -hz],
        [-hx, y_shoulder, -hz],
    ];
    let top = [
        [-ix, y_top, iz],
        [ix, y_top, iz],
        [ix, y_top, -iz],
        [-ix, y_top, -iz],
    ];
    let mut m = Mesh::default();
    let mut quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], n: Vec3| {
        let base = m.vertices.len() as u32;
        for p in [a, b, c, d] {
            m.vertices.push(p);
            m.normals.push([n.x, n.y, n.z]);
            m.tangents.push([1.0, 0.0, 0.0, 1.0]);
        }
        m.tex_coords
            .extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        m.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };
    quad(top[0], top[1], top[2], top[3], Vec3::Y);
    quad(bottom[3], bottom[2], bottom[1], bottom[0], -Vec3::Y);
    let bevel_x = Vec3::new(bevel, bevel, 0.0).normalize();
    let bevel_z = Vec3::new(0.0, bevel, bevel).normalize();
    let sides = [
        (Vec3::Z, bevel_z, 0),
        (Vec3::X, bevel_x, 1),
        (-Vec3::Z, -bevel_z, 2),
        (-Vec3::X, -bevel_x, 3),
    ];
    for (side_n, bevel_n, i) in sides {
        let j = (i + 1) % 4;
        quad(shoulder[i], shoulder[j], top[j], top[i], bevel_n);
        quad(bottom[i], bottom[j], shoulder[j], shoulder[i], side_n);
    }
    m
}

#[test]
fn material_spec_renders_on_headless_3d_pbr_rasterizer() {
    use cvkg_components::material_presets::material_graph::material_3d;
    use cvkg_core::{Camera3D, Transform3D};
    use cvkg_render_software::SoftwareRenderer;
    use glam::{Quat, Vec3};

    let kind = MaterialKind::Solid(SolidKind::MachinedMetal);
    let preset = MaterialPreset::for_kind(kind);
    let mat = material_3d(&preset.spec, &preset.palette);
    assert!(mat.metallic > 0.5, "machined metal must be a conductor");
    assert!(mat.roughness > 0.0 && mat.roughness < 0.6);

    let width = 420u32;
    let height = 280u32;
    let bg = [0.04, 0.05, 0.08, 1.0];
    let mut renderer = SoftwareRenderer::with_color(width, height, bg);
    renderer.set_camera_3d(&Camera3D {
        position: Vec3::new(2.4, 1.9, 3.1),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: 42.0f32.to_radians(),
        near: 0.1,
        far: 100.0,
        perspective: true,
        aspect: width as f32 / height as f32,
    });
    renderer.draw_mesh_3d(
        &beveled_plate(1.15, 0.75, 0.34, 0.14),
        &mat,
        &Transform3D {
            position: Vec3::new(0.0, -0.05, 0.0),
            rotation: Quat::from_rotation_x(0.22) * Quat::from_rotation_y(-0.30),
            scale: Vec3::ONE,
        },
    );

    // Encode the 3D framebuffer via the shared PNG harness path.
    let pixels: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|&p| [p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8])
        .collect();
    let png = cvkg_export_raster::encode_png(&cvkg_export_raster::CapturedFrame {
        width,
        height,
        rgba: pixels.clone(),
    })
    .expect("valid 3D frame PNG");
    ide_visual::save_review_png("material_3d_machined_metal_plate", &png);

    // Assert non-blank, physically lit, and directional shading variation.
    let bg_u8 = [
        (bg[0] * 255.0) as u8,
        (bg[1] * 255.0) as u8,
        (bg[2] * 255.0) as u8,
        255,
    ];
    let mut covered = 0usize;
    let mut luma_sum = 0f64;
    let mut luma_min = f32::INFINITY;
    let mut luma_max = 0f32;
    for chunk in pixels.as_chunks::<4>().0 {
        let px = [chunk[0], chunk[1], chunk[2], chunk[3]];
        if px == bg_u8 {
            continue;
        }
        covered += 1;
        let luma = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32) / 255.0;
        luma_sum += luma as f64;
        luma_min = luma_min.min(luma);
        luma_max = luma_max.max(luma);
    }
    let mean_luma = (luma_sum / covered.max(1) as f64) as f32;
    assert!(
        covered > 8000,
        "3D plate must cover substantial area, got {covered}"
    );
    assert!(
        mean_luma > 0.15,
        "3D plate must be visibly lit, got {mean_luma:.3}"
    );
    assert!(
        luma_max - luma_min > 0.25,
        "3D plate must show directional/bevel lighting variation, got {}..{}",
        luma_min,
        luma_max
    );
    // MSAA edge assertion: along horizontal scans that cross the plate's
    // diagonal silhouette, coverage must pass through intermediate-luma
    // pixels instead of jumping straight from background to full plate.
    let bg_luma = ide_visual::relative_luminance([
        (bg[0] * 255.0) as u8,
        (bg[1] * 255.0) as u8,
        (bg[2] * 255.0) as u8,
    ]);
    let at = |x: u32, y: u32| -> f32 {
        let i = ((y * width + x) * 4) as usize;
        ide_visual::relative_luminance([pixels[i], pixels[i + 1], pixels[i + 2]])
    };
    let mut aa_edge_pixels = 0usize;
    for y in [120u32, 140, 160] {
        let mut prev = bg_luma;
        for x in 60..220u32 {
            let l = at(x, y);
            if l > bg_luma + 0.008 && l < 0.22 {
                aa_edge_pixels += 1;
            }
            assert!(
                !(prev < bg_luma + 0.008 && l > 0.30),
                "single-pixel hard edge at ({x}, {y}): {prev:.3} -> {l:.3}"
            );
            prev = l;
        }
    }
    assert!(
        aa_edge_pixels >= 20,
        "MSAA diagonal silhouette must yield intermediate-luma edge pixels, got {aa_edge_pixels}"
    );
    ide_visual::assert_legible(&png, 80, 2.0);
}

#[test]
fn diagonal_chamfer_shows_intermediate_antialiased_coverage() {
    use cvkg_components::material_presets::material_pipeline::rasterize;
    let kind = MaterialKind::Solid(SolidKind::SolidGlass);
    let preset = MaterialPreset::for_kind(kind);
    let pipeline = MaterialPipeline::for_kind(kind);
    let rig = cvkg_components::material_presets::material_pipeline::LightRig::for_palette(
        &preset.palette,
    );
    let bg = ide_visual::IDE_BACKGROUND;
    let width = 220u32;
    let height = 180u32;
    let mut renderer = cvkg_render_software::SoftwareRenderer::with_color(width, height, bg);
    let panel = Rect::new(20.0, 20.0, 180.0, 140.0);
    rasterize(
        &mut renderer,
        panel,
        &preset.spec,
        &preset.palette,
        &rig,
        &pipeline,
        None,
        true,
    );
    let pixels: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|&p| [p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8])
        .collect();
    let png = cvkg_export_raster::encode_png(&cvkg_export_raster::CapturedFrame {
        width,
        height,
        rgba: pixels.clone(),
    })
    .expect("valid chamfer PNG");
    ide_visual::save_review_png("material_chamfer_aa_probe", &png);

    let luma = |x: u32, y: u32| -> f32 {
        let i = ((y * width + x) * 4) as usize;
        ide_visual::relative_luminance([pixels[i], pixels[i + 1], pixels[i + 2]])
    };
    let bg_luma = ide_visual::relative_luminance([
        (bg[0] * 255.0) as u8,
        (bg[1] * 255.0) as u8,
        (bg[2] * 255.0) as u8,
    ]);
    let plateau = luma(110, 90);

    // Walk the upper-left diagonal chamfer: from the outside background into
    // the plateau, at least one pixel must have intermediate coverage luma.
    let mut intermediate = 0usize;
    let lo = bg_luma.min(plateau) + 0.008;
    let hi = bg_luma.max(plateau) - 0.008;
    for step in 0..24 {
        let x = 20 + step;
        let y = 20 + step;
        let l = luma(x as u32, y as u32);
        if l > lo && l < hi {
            intermediate += 1;
        }
    }
    assert!(
        intermediate >= 2,
        "diagonal chamfer must have intermediate-luma AA pixels (found {intermediate}, bg={bg_luma:.4}, plateau={plateau:.4})"
    );
}
