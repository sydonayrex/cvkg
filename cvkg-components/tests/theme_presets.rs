//! Headless visual integration tests for all six gamified theme presets.
//!
//! Every primary surface is real 3D beveled geometry shaded by the headless
//! MSAA PBR rasterizer (`Renderer::draw_mesh_3d`) with physical constants from
//! `cvkg_components::material_presets::material_graph::material_3d` driven by
//! `ThemePreset::material_preset(palette).spec`. A screen-aligned orthographic
//! studio camera maps 3D world XY onto framebuffer pixels so crisp 2D text can
//! be composited on opaque high-contrast backings after the 3D pass. Nodal
//! Spatial switches to a perspective camera for tilted floating prismatic
//! plates, soft contact shadows, and depth-curved edges.
//!
//! Each test asserts WCAG legibility including regional interior contrast and
//! saves a review PNG under `<temp_dir>/opencode/ide-review/theme_<flair>.png`.

pub(crate) use cvkg_components::game::palette::hud_layout;
use cvkg_components::material_presets::material_graph::material_3d;
use cvkg_components::theme_presets::{
    beveled_plate, footer_status_baseline, footer_status_row, FOOTER_EMBELLISHMENT_HEIGHT,
    FOOTER_STATUS_HEIGHT,
};
use cvkg_components::{footer_status_backing, ThemePreset};
use cvkg_core::{
    Camera3D, Color, CornerRadii, Rect, Renderer, SemanticColors, SdfPanel, Transform3D, View,
};
use cvkg_materials::MaterialSpec;
use cvkg_themes::{Theme, ThemeFlair};
use glam::{Quat, Vec3};

#[path = "common/ide_visual.rs"]
mod ide_visual;
#[path = "cyberpunk_composed.rs"]
mod cyberpunk_composed;
#[path = "apocalyptic_composed.rs"]
mod apocalyptic_composed;

/// Nominal label size; the runic shaper renders ~0.64x cap height, so 13px
/// gives ~8.3px crisp glyphs with ≥12.5:1 contrast on the dark neutral well.
const LABEL: f32 = 13.0;

/// Shared token-driven palette, physical material, and 3D/2D drawing helpers.
struct ThemedChrome {
    preset: ThemePreset,
    palette: SemanticColors,
    mat: cvkg_core::Material3D,
    width: f32,
    height: f32,
}

impl ThemedChrome {
    fn new(theme: &Theme, width: f32, height: f32) -> Self {
        let preset = ThemePreset::for_flair(theme.flair().expect("flair theme"));
        let palette = SemanticColors::from(theme.colors.clone());
        let spec: MaterialSpec = preset.material_preset(&palette).spec;
        let mat = material_3d(&spec, &palette);
        Self {
            preset,
            palette,
            mat,
            width,
            height,
        }
    }

    fn rgba(&self, c: &Color, alpha: f32) -> [f32; 4] {
        [c.r, c.g, c.b, alpha]
    }

    fn bg(&self) -> [f32; 4] {
        self.rgba(&self.palette.background, 1.0)
    }

    fn surface(&self) -> [f32; 4] {
        self.rgba(&self.palette.surface, 1.0)
    }

    fn border(&self) -> [f32; 4] {
        let e = &self.palette.secondary;
        let t = &self.palette.text;
        [
            e.r + (t.r - e.r) * 0.35,
            e.g + (t.g - e.g) * 0.35,
            e.b + (t.b - e.b) * 0.35,
            1.0,
        ]
    }

    fn text(&self) -> [f32; 4] {
        self.rgba(&self.palette.text, 1.0)
    }

    fn text_dim(&self) -> [f32; 4] {
        self.rgba(&self.palette.text_dim, 1.0)
    }

    fn accent(&self) -> [f32; 4] {
        self.rgba(&self.palette.primary, 1.0)
    }

    /// Screen-aligned orthographic studio camera: world XY == framebuffer pixels,
    /// +Z points toward the viewer.
    fn ortho_camera(&self) -> Camera3D {
        Camera3D {
            position: Vec3::new(self.width * 0.5, self.height * 0.5, 4000.0),
            target: Vec3::new(self.width * 0.5, self.height * 0.5, 0.0),
            up: Vec3::new(0.0, -1.0, 0.0),
            fov_y: self.height * 0.5,
            near: 0.1,
            far: 10000.0,
            perspective: false,
            aspect: self.width / self.height,
        }
    }

    /// Perspective camera centered on the Nodal Spatial canvas for visibly
    /// floating, foreshortened 3D cards with lit bevel faces.
    fn perspective_camera(&self, center: Rect) -> Camera3D {
        let cx = center.x + center.width * 0.5;
        let cy = center.y + center.height * 0.5;
        let distance = center.width * 1.45;
        let half_height = center.height * 0.62;
        Camera3D {
            position: Vec3::new(cx, cy - center.height * 0.10, distance),
            target: Vec3::new(cx, cy, 0.0),
            up: Vec3::new(0.0, -1.0, 0.0),
            fov_y: 2.0 * (half_height / distance).atan(),
            near: 1.0,
            far: 4000.0,
            perspective: true,
            aspect: self.width / self.height,
        }
    }

    /// Derive a lit 3D material variant from the flair's canonical physical
    /// constants, shifting albedo/emissive inside the theme's palette.
    fn mat_variant(
        &self,
        albedo: [f32; 4],
        metallic: f32,
        roughness: f32,
        emissive: [f32; 3],
    ) -> cvkg_core::Material3D {
        cvkg_core::Material3D {
            base_color: albedo,
            metallic,
            roughness,
            emissive,
            opacity: 1.0,
            ..self.mat.clone()
        }
    }

    /// Scale the canonical material's albedo so bevel and face shading stay
    /// visible while preserving the flair's metallic/roughness response.
    fn shade_mat(&self, gain: f32, roughness: Option<f32>) -> cvkg_core::Material3D {
        let a = self.mat.base_color;
        self.mat_variant(
            [
                (a[0] * gain).clamp(0.02, 0.96),
                (a[1] * gain).clamp(0.02, 0.96),
                (a[2] * gain).clamp(0.02, 0.96),
                1.0,
            ],
            self.mat.metallic,
            roughness.unwrap_or(self.mat.roughness),
            self.mat.emissive,
        )
    }

    /// Dark recessed substrate with lit bevels, used inside a 3D panel rim so
    /// the interior itself is shaded geometry rather than a flat black fill.
    fn recess_mat(&self) -> cvkg_core::Material3D {
        let s = &self.palette.surface;
        self.mat_variant(
            [s.r * 0.16, s.g * 0.16, s.b * 0.16, 1.0],
            (self.mat.metallic * 0.12).min(0.12),
            0.60,
            [0.0; 3],
        )
    }

    /// The flair's canonical accent-light material: retains physical roughness
    /// and metalness while carrying the single palette accent as emissive glow.
    fn accent_mat(&self, boost: f32) -> cvkg_core::Material3D {
        let p = &self.palette.primary;
        self.mat_variant(
            [p.r, p.g, p.b, 1.0],
            self.mat.metallic * 0.55,
            (self.mat.roughness * 0.65).max(0.08),
            [p.r * boost, p.g * boost, p.b * boost],
        )
    }

    /// Flair-specific shaded substrate for recessed panel wells, giving each
    /// harness its material identity (leather, rusted steel, liquid glass,
    /// projection chamber, titanium) without muddying text contrast.
    fn flair_recess_mat(&self) -> cvkg_core::Material3D {
        let tint: [f32; 3] = match self.preset.flair {
            ThemeFlair::Cyberpunk => [0.045, 0.105, 0.145], // cyan-tinted dark glass
            ThemeFlair::FantasyRune => [0.135, 0.080, 0.045], // dark saddle leather
            ThemeFlair::PostApocalyptic => [0.105, 0.095, 0.075], // oxidized steel / rust
            ThemeFlair::Holographic => [0.022, 0.068, 0.088], // cyan projection chamber
            ThemeFlair::NodalSpatial => [0.055, 0.075, 0.105], // cool spatial slate
            ThemeFlair::ModernTactical => [0.075, 0.085, 0.100], // brushed titanium
        };
        self.mat_variant(
            [tint[0], tint[1], tint[2], 1.0],
            (self.mat.metallic * 0.22).min(0.22),
            0.58,
            [0.0; 3],
        )
    }

    /// Bright metallic bevel-frame material derived from the theme's neutral
    /// text rung. 45-degree bevel facets catch the key light strongly while the
    /// flat front face stays calm, producing lit 3D rims around dark text wells.
    fn rim_mat(&self, gain: f32) -> cvkg_core::Material3D {
        let t = &self.palette.text;
        self.mat_variant(
            [
                (t.r * gain).clamp(0.05, 0.92),
                (t.g * gain).clamp(0.05, 0.92),
                (t.b * gain).clamp(0.05, 0.92),
                1.0,
            ],
            0.15,
            0.32,
            [0.008, 0.009, 0.011],
        )
    }

    /// Cool neutral optical-glass highlight material derived from the text rung.
    /// Moderate roughness keeps the studio reflection broad and smooth instead
    /// of a blown-out white lens-flare blob.
    fn glass_mat(&self, gain: f32) -> cvkg_core::Material3D {
        let t = &self.palette.text;
        self.mat_variant(
            [t.r * gain, t.g * gain, t.b * gain, 1.0],
            0.16,
            0.42,
            [0.004, 0.006, 0.010],
        )
    }

    /// Cyan/teal optical glass derived from the theme's 190-degree liquid-glass
    /// albedo (`material_3d`), not from the magenta UI accent. Used for the
    /// thick beveled Cyberpunk chassis and glass shells.
    fn cyan_glass_mat(&self, gain: f32, emissive: f32) -> cvkg_core::Material3D {
        let a = self.mat.base_color;
        self.mat_variant(
            [
                (a[0] * gain * 0.72).clamp(0.02, 0.85),
                (a[1] * gain * 1.08).clamp(0.02, 0.95),
                (a[2] * gain * 1.20).clamp(0.02, 0.98),
                1.0,
            ],
            0.10,
            0.18,
            [a[0] * emissive * 0.45, a[1] * emissive, a[2] * emissive * 1.15],
        )
    }

    /// 2D cyan/teal chrome accent derived from the 3D liquid-glass albedo,
    /// lifted toward the neutral text rung for ≥4.5:1 label contrast.
    fn chrome_accent(&self) -> [f32; 4] {
        if self.preset.flair != ThemeFlair::Cyberpunk {
            return self.accent();
        }
        let a = self.mat.base_color;
        let t = &self.palette.text;
        [
            (a[0] * 0.55 + t.r * 0.45).clamp(0.0, 1.0),
            (a[1] * 0.65 + t.g * 0.35).clamp(0.0, 1.0),
            (a[2] * 0.68 + t.b * 0.32).clamp(0.0, 1.0),
            1.0,
        ]
    }

    /// Measured, non-overlapping vertical row bands derived from `hud_layout`.
    fn measured_bands(start_y: f32, row_h: f32, stride: f32, count: usize) -> Vec<f32> {
        assert!(stride >= row_h, "measured bands must not overlap");
        assert!(row_h >= hud_layout::MIN_GLYPH, "row band below min glyph");
        (0..count).map(|i| start_y + i as f32 * stride).collect()
    }

    /// Draw a beveled 3D plate covering `rect` at depth `z`, shaded by `mat`.
    fn plate3d(
        &self,
        r: &mut dyn Renderer,
        rect: Rect,
        z: f32,
        depth: f32,
        bevel: f32,
        mat: &cvkg_core::Material3D,
    ) {
        let mesh = beveled_plate(rect.width, rect.height, depth, bevel);
        r.push_transform_3d(&Transform3D {
            position: Vec3::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5, z),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        });
        r.draw_mesh_3d(&mesh, mat, &Transform3D::default());
        r.pop_transform_3d();
    }

    /// Beveled accent bar with specular response.
    fn bar3d(&self, r: &mut dyn Renderer, rect: Rect, z: f32, mat: &cvkg_core::Material3D) {
        self.plate3d(r, rect, z, 4.0, 1.6, mat);
    }

    /// Draw sentence-case label vertically centered in a measured box via
    /// `hud_layout::center_y`.
    #[allow(clippy::too_many_arguments)]
    fn label_in(
        &self,
        r: &mut dyn Renderer,
        text: &str,
        x: f32,
        y: f32,
        h: f32,
        size: f32,
        color: [f32; 4],
    ) {
        let baseline = hud_layout::center_y(Rect::new(x, y, 1.0, h), size);
        r.draw_text_raw(text, x, baseline, size, color);
    }

    /// Compact opaque high-contrast backing for a text row, itself a bevelled
    /// 3D dark plate so bevel and specular edges frame the calm text surface.
    fn row_well(&self, r: &mut dyn Renderer, rect: Rect, pad: f32) {
        let _ = pad;
        let frame = match self.preset.flair {
            ThemeFlair::FantasyRune => {
                self.mat_variant([0.72, 0.50, 0.20, 1.0], 0.25, 0.28, [0.015, 0.010, 0.002])
            }
            ThemeFlair::PostApocalyptic => {
                self.mat_variant([0.74, 0.67, 0.52, 1.0], 0.25, 0.30, [0.010, 0.008, 0.004])
            }
            ThemeFlair::Cyberpunk => self.fresnel_glass(0.90, 0.05),
            ThemeFlair::Holographic => self.rim_mat(0.92),
            // Softened slate bevel: text stays the focal point while the 3D rim
            // still reads as dimensional metal rather than a bright white stripe.
            ThemeFlair::NodalSpatial => self.rim_mat(0.40),
            _ => self.rim_mat(0.74),
        };
        self.plate3d(r, rect, 19.0, 5.0, 3.5, &frame);
        let calm = self.mat_variant([0.045, 0.055, 0.075, 1.0], 0.18, 0.66, [0.0; 3]);
        let inset = Rect::new(
            rect.x + 3.5,
            rect.y + 3.5,
            rect.width - 7.0,
            rect.height - 7.0,
        );
        if inset.width > 8.0 && inset.height > 8.0 {
            self.plate3d(r, inset, 23.0, 2.0, 1.2, &calm);
        }
    }

    /// Calm opaque telemetry chip with a single lit cyan bevel rail on the left.
    /// Replaces bright white outlined boxes that read like debug widgets.
    fn telemetry_chip(&self, r: &mut dyn Renderer, rect: Rect, text: &str) {
        r.fill_rect(rect, self.bg());
        let rail = self.rgba(&self.palette.primary, 0.95);
        r.fill_rect(Rect::new(rect.x, rect.y + 1.0, 3.0, rect.height - 2.0), rail);
        let ca = self.chrome_accent();
        r.fill_rect(
            Rect::new(rect.x + 3.0, rect.y, rect.width - 3.0, 1.0),
            [ca[0], ca[1], ca[2], 0.60],
        );
        r.fill_rect(
            Rect::new(rect.x + rect.width - 1.0, rect.y + 2.0, 1.0, rect.height - 4.0),
            self.rgba(&self.palette.secondary, 0.35),
        );
        self.label_in(r, text, rect.x + 8.0, rect.y, rect.height, LABEL, self.text());
    }

    /// Measured content band below a panel header, derived from `hud_layout`.
    ///
    /// Both the 3D geometry pass and the 2D text pass anchor to this exact rect
    /// so no beveled backing can drift into a neighboring text row.
    fn content_rect(&self, well: Rect) -> Rect {
        let header = hud_layout::HEADER_H + 2.0;
        Rect::new(
            well.x + 2.0,
            well.y + header,
            well.width - 4.0,
            well.height - header - 1.0,
        )
    }

    /// Measured interior well of one outer column panel.
    fn well_rect(&self, c: Rect) -> Rect {
        Rect::new(c.x + 9.0, c.y + 9.0, c.width - 18.0, c.height - 18.0)
    }

    /// Measured content band of one outer column panel (3D pass anchor).
    fn content_of(&self, c: Rect) -> Rect {
        self.content_rect(self.well_rect(c))
    }

    /// Draw the three 2D panel headers and return their measured content bands.
    fn panel_headers(
        &self,
        r: &mut dyn Renderer,
        cols: [Rect; 3],
        headings: [&str; 3],
    ) -> [Rect; 3] {
        let mut content = [Rect::new(0.0, 0.0, 1.0, 1.0); 3];
        for (i, (c, heading)) in cols.iter().zip(headings).enumerate() {
            content[i] = self.panel(r, self.well_rect(*c), heading);
        }
        content
    }

    /// Crisp opaque panel with a measured one-line header on a dark backing.
    fn panel(&self, renderer: &mut dyn Renderer, rect: Rect, heading: &str) -> Rect {
        let header_h = hud_layout::HEADER_H;
        renderer.fill_rect(
            Rect::new(rect.x + 2.0, rect.y + 1.0, rect.width - 4.0, header_h),
            self.bg(),
        );
        self.label_in(
            renderer,
            heading,
            rect.x + 10.0,
            rect.y + 1.0,
            header_h,
            LABEL,
            self.text(),
        );
        renderer.fill_rect(
            Rect::new(rect.x + 2.0, rect.y + header_h + 1.0, rect.width - 4.0, 1.0),
            self.border(),
        );
        self.content_rect(rect)
    }

    /// Footer status text placed on the dedicated opaque status row.
    fn footer_status(&self, renderer: &mut dyn Renderer, frame: Rect, text: &str) {
        let (x, y) = footer_status_baseline(frame, &self.preset);
        renderer.draw_text_raw(text, x, y, LABEL, self.text());
        if self.preset.flair == ThemeFlair::Cyberpunk {
            let right = "UTF-8 | GLSL";
            let rw = renderer.measure_text(right, LABEL).0;
            renderer.draw_text_raw(right, frame.x + frame.width - rw - 26.0, y, LABEL, self.text_dim());
        }
    }

    /// 2D frame overlay: header title backing, ornaments, status row, footer
    /// band, and perimeter drawn after the 3D pass.
    fn frame_overlay_2d(&self, renderer: &mut dyn Renderer, frame: Rect) {
        let preset = &self.preset;
        let palette = &self.palette;
        let inset = 3.0;
        let body = Rect::new(
            frame.x + inset,
            frame.y + inset,
            frame.width - inset * 2.0,
            frame.height - inset * 2.0,
        );
        let cyber = preset.flair == ThemeFlair::Cyberpunk;
        let header_h = if cyber { 64.0 } else { 33.0 };
        let header_bottom = body.y + header_h;
        let status_row = footer_status_row(frame, preset);

        if cyber {
            // App emblem: layered cyan-glass netrunner sigil.
            let mark = Rect::new(body.x + 10.0, body.y + 8.0, 20.0, 20.0);
            renderer.fill_rounded_rect(mark, 4.0, [0.04, 0.24, 0.34, 0.95]);
            renderer.stroke_rounded_rect(mark, 4.0, self.chrome_accent(), 1.2);
            renderer.fill_rect(Rect::new(mark.x + 5.0, mark.y + 5.0, 10.0, 10.0), self.chrome_accent());
            renderer.fill_rect(Rect::new(mark.x + 8.0, mark.y + 8.0, 4.0, 4.0), self.bg());
        }
        let title_w = if cyber { 330.0 } else { body.width * 0.32 };
        if !cyber {
            renderer.fill_rect(
                Rect::new(body.x + 1.0, body.y + 1.0, title_w, 32.0),
                self.bg(),
            );
        }
        self.label_in(
            renderer,
            if cyber {
                "CYBER_IDE // NETRUNNER_OS v4.82"
            } else {
                preset.name
            },
            frame.x + 38.0,
            frame.y + 1.0,
            28.0,
            if cyber { 17.0 } else { LABEL },
            self.text(),
        );
        renderer.draw_line(
            body.x + 2.0,
            header_bottom,
            body.x + body.width - 2.0,
            header_bottom,
            self.border(),
            1.0,
        );

        let pip_y = body.y + 16.0;
        let pip_right = body.x + body.width - 16.0;
        if preset.flair == ThemeFlair::Cyberpunk {
            // Window controls: minimize / maximize / close in the measured
            // header rail, matching the reference IDE chrome.
            let c = self.chrome_accent();
            for i in 0..3 {
                let cx = pip_right - (2 - i) as f32 * 24.0;
                renderer.stroke_rect(Rect::new(cx - 6.0, pip_y - 6.0, 12.0, 12.0), c, 1.0);
                match i {
                    0 => renderer.draw_line(cx - 3.0, pip_y + 2.0, cx + 3.0, pip_y + 2.0, c, 1.2),
                    1 => renderer.stroke_rect(Rect::new(cx - 3.0, pip_y - 3.0, 6.0, 6.0), c, 1.0),
                    _ => {
                        renderer.draw_line(cx - 3.0, pip_y - 3.0, cx + 3.0, pip_y + 3.0, c, 1.2);
                        renderer.draw_line(cx + 3.0, pip_y - 3.0, cx - 3.0, pip_y + 3.0, c, 1.2);
                    }
                }
            }
        } else {
            for (i, c) in [palette.primary, palette.secondary, palette.text_dim]
                .iter()
                .enumerate()
            {
                let px = pip_right - (2 - i) as f32 * 14.0;
                renderer.fill_rect(
                    Rect::new(px - 3.0, pip_y - 3.0, 6.0, 6.0),
                    self.rgba(c, 0.9),
                );
            }
        }

        let left = body.x + (body.width * 0.32).max(210.0);
        let right = body.x + body.width - 58.0;
        let mid_y = body.y + 16.0;
        if cyber {
            // Top header row (body.y+2..+32): compact file menu + centered
            // rounded search with ⌘K keycap, inline on the same measured rail.
            // Compact file menu on the top row, right of the search field and
            // left of the window controls (all on one measured rail).
            let menu_row = Rect::new(body.x + body.width - 250.0, body.y + 2.0, 190.0, 28.0);
            let mut mx = menu_row.x;
            for menu in ["File", "Edit", "View", "Agent"] {
                let menu_w = renderer.measure_text(menu, 11.5).0;
                renderer.draw_text_raw(
                    menu,
                    mx.round(),
                    hud_layout::center_y(menu_row, 11.5).round(),
                    11.5,
                    self.text_dim(),
                );
                mx += menu_w + 14.0;
            }
            let sw = 430.0;
            let search = Rect::new(body.x + (body.width - sw) * 0.5 - 10.0, body.y + 3.0, sw, 26.0);
            renderer.fill_rounded_rect(search, 8.0, [0.006, 0.022, 0.034, 0.78]);
            renderer.stroke_rounded_rect(search, 8.0, self.chrome_accent(), 1.1);
            let keycap = Rect::new(search.x + 8.0, search.y + 5.0, 24.0, 16.0);
            renderer.fill_rounded_rect(keycap, 4.0, [0.04, 0.14, 0.20, 0.95]);
            renderer.stroke_rounded_rect(keycap, 4.0, self.chrome_accent(), 0.8);
            self.label_in(renderer, "K", keycap.x, keycap.y, keycap.height, 11.0, self.text());
            self.label_in(
                renderer,
                "Search Netrunner modules...",
                search.x + 40.0,
                search.y,
                search.height,
                13.0,
                self.text_dim(),
            );
            // Lower header row (body.y+34..+58): status chips right-aligned
            // with the file tabs drawn on the left.
            let status_w = 460.0;
            let status = Rect::new(
                body.x + body.width - status_w - 14.0,
                body.y + 34.0,
                status_w,
                24.0,
            );
            let status_text = "[SESSION: NETRUNNER_01] [THREAT: LOW] [LATENCY: 8ms] [SECURE: 100%]";
            let status_size = 11.5;
            let sx = hud_layout::center_x(renderer, status, status_text, status_size);
            renderer.draw_text_raw(
                status_text,
                sx,
                hud_layout::center_y(status, status_size),
                status_size,
                self.chrome_accent(),
            );
            // Magenta/cyan accent bar under the title (reference harness mark).
            renderer.fill_rect(Rect::new(body.x + 38.0, body.y + 29.0, 68.0, 3.0), [palette.primary.r, palette.primary.g, palette.primary.b, 0.85]);
            renderer.fill_rect(Rect::new(body.x + 106.0, body.y + 29.0, 68.0, 3.0), [self.chrome_accent()[0], self.chrome_accent()[1], self.chrome_accent()[2], 0.55]);
        }
        if preset.flair != ThemeFlair::Cyberpunk {
            renderer.draw_line(left, mid_y, right - 16.0, mid_y, self.chrome_accent(), 1.0);
            for i in 0..4 {
                renderer.fill_rect(
                    Rect::new(left + 12.0 + i as f32 * 30.0, mid_y - 1.5, 4.0, 3.0),
                    self.chrome_accent(),
                );
            }
        }

        renderer.fill_rect(
            Rect::new(
                body.x + 1.0,
                status_row.y - 1.0,
                body.width - 2.0,
                FOOTER_STATUS_HEIGHT + 1.0,
            ),
            footer_status_backing(palette),
        );
        renderer.draw_line(
            body.x + 2.0,
            status_row.y - 1.0,
            body.x + body.width - 2.0,
            status_row.y - 1.0,
            self.rgba(&palette.primary, 0.25),
            1.0,
        );

        let band = Rect::new(
            body.x + 2.0,
            body.y + body.height - 1.0 - FOOTER_EMBELLISHMENT_HEIGHT,
            body.width - 4.0,
            FOOTER_EMBELLISHMENT_HEIGHT,
        );
        renderer.fill_rect(band, self.surface());
        renderer.draw_line(
            band.x,
            band.y,
            band.x + band.width,
            band.y,
            self.chrome_accent(),
            1.0,
        );
        let mut x = band.x + 4.0;
        while x + 6.0 < band.x + band.width {
            if preset.flair == ThemeFlair::Cyberpunk {
                renderer.fill_rect(
                    Rect::new(x, band.y + 2.0, 6.0, band.height - 3.0),
                    [self.chrome_accent()[0], self.chrome_accent()[1], self.chrome_accent()[2], 0.35],
                );
            } else {
                renderer.draw_line(
                    x,
                    band.y + band.height - 1.0,
                    x + 5.0,
                    band.y + 1.0,
                    self.rgba(&palette.primary, 0.65),
                    1.0,
                );
            }
            x += 12.0;
        }

        renderer.stroke_rect(body, self.border(), 1.0);
        for (cx, cy, sx, sy) in [
            (body.x + 1.0, body.y + 1.0, 1.0, 1.0),
            (body.x + body.width - 1.0, body.y + 1.0, -1.0, 1.0),
            (body.x + 1.0, body.y + body.height - 1.0, 1.0, -1.0),
            (
                body.x + body.width - 1.0,
                body.y + body.height - 1.0,
                -1.0,
                -1.0,
            ),
        ] {
            renderer.draw_line(cx, cy, cx + sx * 10.0, cy, self.chrome_accent(), 1.5);
            renderer.draw_line(cx, cy, cx, cy + sy * 10.0, self.chrome_accent(), 1.5);
        }
    }

    /// Full frame: 3D PBR pass followed by crisp 2D content and text.
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let frame = Rect::new(20.0, 18.0, rect.width - 40.0, rect.height - 36.0);
        let inset = 3.0;
        let header_h = 32.0;
        let body = Rect::new(
            frame.x + 12.0,
            frame.y + 38.0,
            frame.width - 24.0,
            frame.height - 70.0,
        );

        renderer.fill_rect(
            Rect::new(
                frame.x + inset,
                frame.y + inset,
                frame.width - inset * 2.0,
                frame.height - inset * 2.0,
            ),
            self.surface(),
        );
        if false {
            // (retired bespoke chassis) (Gemini ui_panel.wgsl model):
            // rounded dark teal glass with flowing caustic glaze, soft outer glow
            // and an emissive cyan rim — replacing hard 1px vector outlines.
            let mut chassis = SdfPanel::ceramic(Rect::new(
                frame.x + 2.0,
                frame.y + 2.0,
                frame.width - 4.0,
                frame.height - 4.0,
            ));
            chassis.radii = CornerRadii::uniform(16.0);
            chassis.fill_color = [0.012, 0.036, 0.052, 0.98];
            chassis.border_color = [0.14, 0.72, 0.88, 0.95];
            chassis.border_width = 2.2;
            chassis.shadow_blur = 12.0;
            chassis.wave_amplitude = 0.20;
            chassis.wave_frequency = 0.015;
            renderer.draw_sdf_panel(&chassis);
        }
        renderer.set_camera_3d(&self.ortho_camera());

        // Pass 1: all 3D shaded geometry.
        self.outer_frame_3d(renderer, frame);
        let header = Rect::new(frame.x + 3.0, frame.y + 3.0, frame.width - 6.0, header_h);
        if false {
            let mut glass_bar = SdfPanel::ceramic(header);
            glass_bar.radii = CornerRadii::uniform(12.0);
            glass_bar.fill_color = [0.018, 0.065, 0.086, 0.96];
            glass_bar.border_color = [0.22, 0.86, 1.0, 0.95];
            glass_bar.border_width = 1.4;
            glass_bar.shadow_blur = 6.0;
            glass_bar.wave_amplitude = 0.55;
            glass_bar.wave_frequency = 0.008;
            glass_bar.specular_power = 24.0;
            renderer.draw_sdf_panel(&glass_bar);
        } else {
            self.plate3d(
                renderer,
                header,
                2.0,
                12.0,
                5.0,
                &self.shade_mat(0.62, Some(0.32)),
            );
        }
        let seam = Rect::new(frame.x + 3.0, frame.y + 3.0 + header_h, frame.width - 6.0, 3.0);
        let seam_mat = self.accent_mat(0.08);
        self.bar3d(renderer, seam, 5.0, &seam_mat);

        match self.preset.flair {
            ThemeFlair::Cyberpunk => {}
            ThemeFlair::FantasyRune => self.render_fantasy_3d(renderer, body),
            ThemeFlair::PostApocalyptic => self.render_salvage_3d(renderer, body),
            ThemeFlair::Holographic => self.render_holographic_3d(renderer, body),
            ThemeFlair::NodalSpatial => self.render_nodal_3d(renderer, body),
            ThemeFlair::ModernTactical => self.render_tactical_3d(renderer, body),
        }

        // Pass 2: soft volumetric glow first, then opaque text backings, labels,
        // ornaments, and frame chrome so chrome text keeps full contrast.
        self.frame_overlay_2d(renderer, frame);

        match self.preset.flair {
            ThemeFlair::Cyberpunk => {}
            ThemeFlair::FantasyRune => self.render_fantasy_2d(renderer, body),
            ThemeFlair::PostApocalyptic => self.render_salvage_2d(renderer, body),
            ThemeFlair::Holographic => self.render_holographic_2d(renderer, body),
            ThemeFlair::NodalSpatial => self.render_nodal_2d(renderer, body),
            ThemeFlair::ModernTactical => self.render_tactical_2d(renderer, body),
        }

        let footer_line = match self.preset.flair {
            ThemeFlair::Cyberpunk => "",
            ThemeFlair::NodalSpatial => {
                "Canvas: agent graph  |  Active nodes: 6  |  Zoom 100%  |  Ready"
            }
            ThemeFlair::FantasyRune => "Codex: open  |  Runes: 12 bound  |  Build pass  |  Ready",
            ThemeFlair::PostApocalyptic => {
                "Salvage: sorted  |  Gauges: nominal  |  Build pass  |  Ready"
            }
            ThemeFlair::Holographic => "Projection: locked  |  Layers: 4  |  Build pass  |  Ready",
            ThemeFlair::ModernTactical => "Deck: nominal  |  Sectors: 8  |  Build pass  |  Ready",
        };
        self.footer_status(renderer, frame, footer_line);

        // Selective bloom post-process for the Cyberpunk harness: extract
        // emissive cyan/magenta rims and viewport cores, blur, additively glow.
    }

    fn columns(&self, body: Rect, left_w: f32, right_w: f32) -> [Rect; 3] {
        let gap = 10.0;
        let mid_x = body.x + left_w + gap;
        let mid_w = body.width - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;
        [
            Rect::new(body.x, body.y, left_w, body.height),
            Rect::new(mid_x, body.y, mid_w, body.height),
            Rect::new(right_x, body.y, right_w, body.height),
        ]
    }
}

impl View for ThemedChrome {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        ThemedChrome::render(self, renderer, rect);
    }
}

impl ThemedChrome {
    /// Three thick bevelled 3D panels with a wide lit rim and a recessed,
    /// shaded 3D well inside. No flat 2D black panel fills anywhere.
    fn three_panel_bases_3d(&self, r: &mut dyn Renderer, cols: [Rect; 3]) -> [Rect; 3] {
        let mut wells = [Rect::new(0.0, 0.0, 1.0, 1.0); 3];
        let shadow_mat = self.mat_variant([0.008, 0.010, 0.014, 1.0], 0.0, 0.95, [0.0; 3]);
        let outer = match self.preset.flair {
            ThemeFlair::FantasyRune => {
                self.mat_variant([0.68, 0.46, 0.18, 1.0], 0.28, 0.30, [0.02, 0.012, 0.003])
            }
            ThemeFlair::PostApocalyptic => {
                self.mat_variant([0.50, 0.44, 0.34, 1.0], 0.68, 0.40, [0.008, 0.006, 0.004])
            }
            ThemeFlair::Cyberpunk => self.cyan_glass_mat(1.35, 0.05),
            ThemeFlair::Holographic => self.fresnel_glass(0.92, 0.05),
            _ => self.rim_mat(0.64),
        };
        let recess = self.flair_recess_mat();
        for (i, c) in cols.iter().enumerate() {
            let shadow = Rect::new(c.x + 4.0, c.y + 5.0, c.width, c.height);
            self.plate3d(r, shadow, 1.0, 5.0, 2.0, &shadow_mat);
            self.plate3d(r, *c, 7.0 + i as f32 * 0.1, 14.0, 9.0, &outer);
            let inner = Rect::new(c.x + 9.0, c.y + 9.0, c.width - 18.0, c.height - 18.0);
            self.plate3d(r, inner, 11.0, 7.0, 5.0, &recess);
            // Specular caustic sweep across the upper lit rim and side bevels.
            let rim = self.glass_mat(0.48);
            self.bar3d(
                r,
                Rect::new(c.x + 9.0, c.y + 2.0, c.width - 18.0, 3.5),
                15.0,
                &rim,
            );
            self.bar3d(
                r,
                Rect::new(c.x + 2.0, c.y + 9.0, 3.5, c.height - 18.0),
                15.0,
                &rim,
            );
            self.bar3d(
                r,
                Rect::new(c.x + c.width - 5.5, c.y + 9.0, 3.5, c.height - 18.0),
                15.0,
                &rim,
            );
            wells[i] = Rect::new(
                inner.x + 3.0,
                inner.y + 3.0,
                inner.width - 6.0,
                inner.height - 6.0,
            );
        }
        wells
    }

    /// Flair-specific 3D outer chassis material for the window's bevelled rails
    /// and chamfered corner blocks, mirroring the reference harness frames.
    fn chassis_mat(&self) -> cvkg_core::Material3D {
        match self.preset.flair {
            ThemeFlair::Cyberpunk => self.cyan_glass_mat(1.55, 0.08),
            ThemeFlair::FantasyRune => {
                self.mat_variant([0.72, 0.50, 0.20, 1.0], 0.32, 0.26, [0.02, 0.012, 0.002])
            }
            ThemeFlair::PostApocalyptic => {
                self.mat_variant([0.48, 0.42, 0.32, 1.0], 0.72, 0.38, [0.006, 0.004, 0.002])
            }
            ThemeFlair::Holographic => self.fresnel_glass(0.95, 0.08),
            ThemeFlair::NodalSpatial => {
                self.mat_variant([0.42, 0.50, 0.62, 1.0], 0.40, 0.34, [0.005, 0.008, 0.012])
            }
            ThemeFlair::ModernTactical => self.rim_mat(0.68),
        }
    }

    /// Thick bevelled 3D outer chassis with chamfered corner blocks. Replaces
    /// the flat 1px perimeter with a lit, dimensional harness frame.
    fn outer_frame_3d(&self, r: &mut dyn Renderer, frame: Rect) {
        let mat = self.chassis_mat();
        let glow = self.accent_mat(0.10);
        let t = 7.0;
        // Four bevelled rails; the header slab sits inside, above them.
        self.plate3d(
            r,
            Rect::new(frame.x, frame.y, frame.width, t),
            3.0,
            12.0,
            4.0,
            &mat,
        );
        self.plate3d(
            r,
            Rect::new(frame.x, frame.y + frame.height - t, frame.width, t),
            3.0,
            12.0,
            4.0,
            &mat,
        );
        self.plate3d(
            r,
            Rect::new(frame.x, frame.y + t, t, frame.height - t * 2.0),
            3.0,
            12.0,
            4.0,
            &mat,
        );
        self.plate3d(
            r,
            Rect::new(
                frame.x + frame.width - t,
                frame.y + t,
                t,
                frame.height - t * 2.0,
            ),
            3.0,
            12.0,
            4.0,
            &mat,
        );
        // Lit accent inlay along the lower chassis rail.
        self.bar3d(
            r,
            Rect::new(
                frame.x + t,
                frame.y + frame.height - 4.0,
                frame.width - t * 2.0,
                2.0,
            ),
            8.0,
            &glow,
        );
        if self.preset.flair == ThemeFlair::Cyberpunk {
            // Bright glass specular bevel on the top and bottom chassis rails.
            let bevel = self.cyan_glass_mat(2.2, 0.18);
            self.bar3d(
                r,
                Rect::new(frame.x + t, frame.y + 1.0, frame.width - t * 2.0, 2.0),
                9.0,
                &bevel,
            );
            self.bar3d(
                r,
                Rect::new(frame.x + t, frame.y + frame.height - 3.0, frame.width - t * 2.0, 2.0),
                9.0,
                &bevel,
            );
        }
        // Cyberpunk uses crisp thin hairline framing with no corner brackets.
        if self.preset.flair == ThemeFlair::Cyberpunk {
            return;
        }
        // Chamfered 3D corner blocks rotated 45 degrees.
        let corner = beveled_plate(10.0, 10.0, 10.0, 3.0);
        for (cx, cy, rot) in [
            (frame.x + 4.0, frame.y + 4.0, 0.7854),
            (frame.x + frame.width - 4.0, frame.y + 4.0, -0.7854),
            (frame.x + 4.0, frame.y + frame.height - 4.0, -0.7854),
            (
                frame.x + frame.width - 4.0,
                frame.y + frame.height - 4.0,
                0.7854,
            ),
        ] {
            r.push_transform_3d(&Transform3D {
                position: Vec3::new(cx, cy, 6.0),
                rotation: Quat::from_rotation_z(rot),
                scale: Vec3::ONE,
            });
            r.draw_mesh_3d(&corner, &glow, &Transform3D::default());
            r.pop_transform_3d();
        }
    }

    /// A translucent-looking Fresnel glass material: low dielectric albedo,
    /// mirror-smooth roughness, and subtle palette-derived caustic emissive.
    /// Layered plates at staggered Z produce volumetric depth and edge glow.
    fn fresnel_glass(&self, gain: f32, emissive: f32) -> cvkg_core::Material3D {
        let a = &self.palette.accent;
        let p = &self.palette.primary;
        self.mat_variant(
            [
                (a.r * 0.35 + p.r * 0.25) * gain,
                (a.g * 0.35 + p.g * 0.25) * gain,
                (a.b * 0.35 + p.b * 0.25) * gain,
                1.0,
            ],
            0.06,
            0.13,
            [p.r * emissive, p.g * emissive, p.b * emissive],
        )
    }

    /// Add soft horizontal refraction ribs along a glass panel's upper rim.
    fn caustic_bands_3d(&self, r: &mut dyn Renderer, rect: Rect, z: f32, count: usize) {
        let glass = self.glass_mat(0.18);
        for i in 0..count {
            let y = rect.y + 6.0 + i as f32 * 7.0;
            self.bar3d(
                r,
                Rect::new(rect.x + 4.0, y, rect.width - 8.0, 2.5),
                z + i as f32 * 0.1,
                &glass,
            );
        }
    }
}

// ── 2. FantasyRune: 3D stitched leather tome + gilded seal ──────────────────

impl ThemedChrome {
    fn render_fantasy_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 150.0, 210.0);
        let _wells = self.three_panel_bases_3d(r, cols);
        let gold = self.mat_variant([0.78, 0.56, 0.24, 1.0], 0.92, 0.18, [0.05, 0.03, 0.005]);
        let leather = self.mat_variant([0.34, 0.22, 0.13, 1.0], 0.05, 0.62, [0.0; 3]);
        // Gilded double rules and stitched leather band across the codex.
        for c in &cols {
            self.bar3d(
                r,
                Rect::new(c.x + 4.0, c.y + 3.0, c.width - 8.0, 4.0),
                15.0,
                &gold,
            );
            self.bar3d(
                r,
                Rect::new(c.x + 4.0, c.y + c.height - 7.0, c.width - 8.0, 4.0),
                15.0,
                &gold,
            );
        }
        self.plate3d(
            r,
            Rect::new(
                cols[1].x + 10.0,
                cols[1].y + 10.0,
                cols[1].width - 20.0,
                14.0,
            ),
            15.0,
            6.0,
            3.0,
            &gold,
        );
        // Raised gilded seal medallion on the right column.
        let s = self.content_of(cols[2]);
        self.plate3d(
            r,
            Rect::new(s.x + s.width * 0.5 - 34.0, s.y + 26.0, 68.0, 68.0),
            17.0,
            12.0,
            12.0,
            &gold,
        );
        let seal_rim = self.rim_mat(0.74);
        for i in 0..8 {
            let y = s.y + 118.0 + i as f32 * 28.0;
            self.bar3d(
                r,
                Rect::new(s.x + 6.0, y, s.width - 12.0, 23.0),
                17.0,
                &seal_rim,
            );
        }
        self.plate3d(
            r,
            Rect::new(s.x + s.width * 0.5 - 24.0, s.y + 36.0, 48.0, 48.0),
            20.0,
            8.0,
            8.0,
            &leather,
        );
        // Two columns of 3D beveled vellum/leather rune tiles.
        let f = self.content_of(cols[1]);
        let col_w = (f.width - 10.0) * 0.5;
        for c in 0..2 {
            let cx = f.x + 4.0 + c as f32 * (col_w + 2.0);
            for i in 0..7 {
                let y = f.y + 36.0 + i as f32 * 30.0;
                self.bar3d(
                    r,
                    Rect::new(cx, y, col_w - 4.0, 24.0),
                    16.0,
                    &self.glass_mat(0.36),
                );
            }
        }
        let note = Rect::new(f.x + 4.0, f.y + 266.0, f.width - 8.0, 76.0);
        self.plate3d(
            r,
            Rect::new(note.x, note.y, 22.0, note.height),
            16.0,
            10.0,
            4.0,
            &leather,
        );
        self.plate3d(
            r,
            Rect::new(note.x + 22.0, note.y, note.width - 22.0, note.height),
            14.0,
            8.0,
            4.0,
            &gold,
        );
    }

    fn render_fantasy_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 150.0, 210.0);
        let [s, f, sr] = self.panel_headers(r, cols, ["Grimoire", "Rune codex", "Gilded seal"]);
        let ccx = cols[1].x + cols[1].width * 0.5;
        let ccy = cols[1].y + 16.0;
        for (dx, dy) in [(0.0, 6.0), (6.0, 0.0), (0.0, -6.0), (-6.0, 0.0)] {
            r.draw_line(ccx, ccy, ccx + dx, ccy + dy, self.accent(), 1.5);
        }
        for (i, name) in ["Architect", "Scribe", "Warden", "Seer", "Smith", "Oracle"]
            .iter()
            .enumerate()
        {
            let y = s.y + 40.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(s.x + 6.0, y, s.width - 12.0, 26.0), 8.0);
            self.label_in(r, name, s.x + 14.0, y, 26.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "XII runes bound",
            s.x + 8.0,
            s.y + s.height - 24.0,
            22.0,
            LABEL,
            self.text_dim(),
        );
        let col_w = (f.width - 10.0) * 0.5;
        for c in 0..2 {
            let cx = f.x + 4.0 + c as f32 * (col_w + 2.0);
            self.label_in(
                r,
                if c == 0 { "Incantations" } else { "Wardings" },
                cx + 4.0,
                f.y + 8.0,
                22.0,
                LABEL,
                self.accent(),
            );
            for i in 0..7 {
                let y = f.y + 36.0 + i as f32 * 30.0;
                self.row_well(r, Rect::new(cx, y, col_w - 4.0, 24.0), 5.0);
                let glyph = match (c + i) % 5 {
                    0 => "Fehu: charge",
                    1 => "Uruz: resolve",
                    2 => "Thurisaz: ward",
                    3 => "Ansuz: speak",
                    _ => "Raido: travel",
                };
                self.label_in(r, glyph, cx + 6.0, y, 24.0, LABEL, self.text());
            }
        }
        let note_y = f.y + 266.0;
        let inner = Rect::new(f.x + 26.0, note_y + 2.0, f.width - 30.0, 72.0);
        r.fill_rect(inner, self.bg());
        self.label_in(
            r,
            "Marginalia",
            inner.x + 8.0,
            inner.y + 4.0,
            22.0,
            LABEL,
            self.accent(),
        );
        for (i, line) in [
            "Runic index: XII entries verified",
            "Vellum grain: full-grain saddle",
            "Seal intact  |  Codex verified",
        ]
        .iter()
        .enumerate()
        {
            self.label_in(
                r,
                line,
                inner.x + 8.0,
                inner.y + 26.0 + i as f32 * 16.0,
                16.0,
                LABEL,
                self.text(),
            );
        }
        self.label_in(
            r,
            "Codex verified  |  Build pass",
            f.x + 10.0,
            f.y + f.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
        let sx = sr.x + sr.width * 0.5;
        let sy = sr.y + 60.0;
        for rad in [18.0, 30.0] {
            r.stroke_ellipse(
                Rect::new(sx - rad, sy - rad, rad * 2.0, rad * 2.0),
                self.accent(),
                1.5,
            );
        }
        r.draw_line(sx, sy - 22.0, sx, sy + 22.0, self.accent(), 1.0);
        r.draw_line(sx - 22.0, sy, sx + 22.0, sy, self.accent(), 1.0);
        for (i, (label, val)) in [
            ("Gold", "84%"),
            ("Wards", "12/12"),
            ("Lore", "Bound"),
            ("Verse", "VII"),
            ("Oath", "Kept"),
            ("Ink", "Iron"),
            ("Foil", "Gilt"),
            ("Seal", "True"),
        ]
        .iter()
        .enumerate()
        {
            let y = sr.y + 118.0 + i as f32 * 28.0;
            self.label_in(r, label, sr.x + 12.0, y, 23.0, LABEL, self.text());
            self.label_in(r, val, sr.x + sr.width - 56.0, y, 23.0, LABEL, self.text());
        }
    }
}

// ── 3. PostApocalyptic: riveted brushed salvage metal ────────────────────────

impl ThemedChrome {
    fn render_salvage_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 185.0, 225.0);
        let _wells = self.three_panel_bases_3d(r, cols);
        let steel = self.mat_variant([0.40, 0.43, 0.46, 1.0], 0.85, 0.44, [0.0; 3]);
        for c in &cols {
            self.bar3d(
                r,
                Rect::new(c.x + 3.0, c.y + 3.0, c.width - 6.0, 5.0),
                15.0,
                &steel,
            );
            let mut rx = c.x + 18.0;
            while rx < c.x + c.width - 12.0 {
                self.plate3d(
                    r,
                    Rect::new(rx, c.y + 3.0, 5.0, 5.0),
                    18.0,
                    3.0,
                    1.5,
                    &steel,
                );
                rx += 44.0;
            }
        }
        let l = self.content_of(cols[0]);
        for i in 0..6 {
            let y = l.y + 40.0 + i as f32 * 34.0;
            self.bar3d(
                r,
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                16.0,
                &steel,
            );
            self.bar3d(
                r,
                Rect::new(l.x + 7.0, y + 1.0, 3.5, 24.0),
                19.0,
                &self.accent_mat(0.10),
            );
        }
        let m = self.content_of(cols[1]);
        for i in 0..8 {
            let y = m.y + 38.0 + i as f32 * 30.0;
            self.bar3d(
                r,
                Rect::new(m.x + 8.0, y, m.width - 16.0, 25.0),
                16.0,
                &steel,
            );
        }
        let plate = Rect::new(m.x + 8.0, m.y + 286.0, m.width - 16.0, 46.0);
        self.plate3d(r, plate, 18.0, 13.0, 5.0, &steel);
        self.bar3d(
            r,
            Rect::new(plate.x + 4.0, plate.y + 3.0, plate.width - 8.0, 3.5),
            22.0,
            &self.accent_mat(0.12),
        );
        let rr = self.content_of(cols[2]);
        // Machined gauge bezels as 3D discs (octagonal beveled plates).
        for i in 0..2 {
            let cx = rr.x + 48.0 + i as f32 * 100.0;
            let cy = rr.y + 62.0;
            self.plate3d(
                r,
                Rect::new(cx - 26.0, cy - 26.0, 52.0, 52.0),
                18.0,
                10.0,
                14.0,
                &self.rim_mat(0.74),
            );
            self.plate3d(
                r,
                Rect::new(cx - 18.0, cy - 18.0, 36.0, 36.0),
                21.0,
                7.0,
                10.0,
                &self.recess_mat(),
            );
        }
        for (i, pct) in [0.72_f32, 0.55, 0.38, 0.88].iter().enumerate() {
            let y = rr.y + 168.0 + i as f32 * 30.0;
            let track = Rect::new(rr.x + 80.0, y + 4.0, rr.width - 92.0, 14.0);
            self.bar3d(r, track, 15.0, &self.rim_mat(0.74));
            self.bar3d(
                r,
                Rect::new(
                    track.x + 3.0,
                    track.y + 3.0,
                    track.width - 6.0,
                    track.height - 6.0,
                ),
                19.0,
                &self.recess_mat(),
            );
            self.bar3d(
                r,
                Rect::new(track.x, track.y, track.width * pct, track.height),
                21.0,
                &self.accent_mat(0.10),
            );
        }
    }

    fn render_salvage_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 185.0, 225.0);
        let [l, m, rr] = self.panel_headers(
            r,
            cols,
            ["Scrap roster", "Salvage manifest", "Salvage gauges"],
        );
        for (i, (name, ok)) in [
            ("Architect v1", true),
            ("Builder Rex", true),
            ("Recon Unit", false),
            ("Forge Lint", true),
            ("Field Medic", true),
            ("Scrap Hound", false),
        ]
        .iter()
        .enumerate()
        {
            let y = l.y + 40.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0), 9.0);
            self.label_in(r, name, l.x + 14.0, y, 26.0, LABEL, self.text());
            self.label_in(
                r,
                if *ok { "OK" } else { "IDLE" },
                l.x + l.width - 48.0,
                y,
                26.0,
                LABEL,
                self.text_dim(),
            );
        }
        self.label_in(
            r,
            "Parts: 24 sorted",
            l.x + 8.0,
            l.y + l.height - 24.0,
            22.0,
            LABEL,
            self.text_dim(),
        );
        for (i, name) in [
            "Sync coil",
            "Fuel cell",
            "Signal mast",
            "Plate rivets",
            "Gauge glass",
            "Relay bus",
            "Tool ledger",
            "Filter core",
        ]
        .iter()
        .enumerate()
        {
            let y = m.y + 38.0 + i as f32 * 30.0;
            self.row_well(r, Rect::new(m.x + 8.0, y, m.width - 16.0, 25.0), 12.0);
            self.label_in(r, name, m.x + 18.0, y, 25.0, LABEL, self.text());
            self.label_in(
                r,
                ["OK", "OK", "OK", "LOW", "OK", "OK", "OK", "OK"][i],
                m.x + m.width - 48.0,
                y,
                25.0,
                LABEL,
                self.text_dim(),
            );
        }
        let plate = Rect::new(m.x + 8.0, m.y + 286.0, m.width - 16.0, 46.0);
        let inner = Rect::new(
            plate.x + 8.0,
            plate.y + 7.0,
            plate.width - 16.0,
            plate.height - 14.0,
        );
        r.fill_rect(inner, self.bg());
        self.label_in(
            r,
            "Calibration: pressure 84%  |  Voltage nominal",
            inner.x + 8.0,
            inner.y + 1.0,
            20.0,
            LABEL,
            self.text(),
        );
        for i in 0..16 {
            let tx = inner.x + 8.0 + i as f32 * 16.0;
            r.draw_line(
                tx,
                inner.y + 23.0,
                tx,
                inner.y + (if i % 4 == 0 { 30.0 } else { 27.0 }),
                self.accent(),
                1.0,
            );
        }
        self.label_in(
            r,
            "[OK] Build pass  |  cycle 42",
            m.x + 16.0,
            m.y + m.height - 30.0,
            24.0,
            LABEL,
            self.text(),
        );
        for i in 0..2 {
            let cx = rr.x + 48.0 + i as f32 * 100.0;
            let cy = rr.y + 62.0;
            r.stroke_ellipse(
                Rect::new(cx - 24.0, cy - 24.0, 48.0, 48.0),
                self.border(),
                2.0,
            );
            r.stroke_ellipse(
                Rect::new(cx - 18.0, cy - 18.0, 36.0, 36.0),
                self.accent(),
                1.0,
            );
            let a: f32 = if i == 0 { -0.8 } else { 0.6 };
            r.draw_line(
                cx,
                cy,
                cx + 16.0 * a.sin(),
                cy - 16.0 * a.cos(),
                self.accent(),
                2.0,
            );
            r.fill_ellipse(Rect::new(cx - 2.5, cy - 2.5, 5.0, 5.0), self.accent());
            self.label_in(
                r,
                if i == 0 { "Charge" } else { "Signal" },
                cx - 24.0,
                cy + 30.0,
                22.0,
                LABEL,
                self.text_dim(),
            );
        }
        for (i, name) in ["Tokens", "Cycles", "Latency", "Uptime"].iter().enumerate() {
            let y = rr.y + 168.0 + i as f32 * 30.0;
            self.label_in(r, name, rr.x + 10.0, y, 22.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "Gauges nominal  |  Ready",
            rr.x + 10.0,
            rr.y + rr.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
    }
}

// ── 4. Holographic: 3D cyan glass projection ────────────────────────────────

impl ThemedChrome {
    fn render_holographic_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 185.0, 225.0);
        let _wells = self.three_panel_bases_3d(r, cols);
        let emitter = self.mat_variant([0.10, 0.34, 0.46, 1.0], 0.22, 0.24, [0.010, 0.045, 0.065]);
        let cyan_glass = self.fresnel_glass(0.72, 0.08);
        let soft_halo = self.fresnel_glass(0.30, 0.03);

        for c in &cols {
            self.bar3d(
                r,
                Rect::new(c.x + 3.0, c.y + 3.0, c.width - 6.0, 5.0),
                15.0,
                &emitter,
            );
            self.caustic_bands_3d(
                r,
                Rect::new(c.x + 9.0, c.y + 30.0, c.width - 18.0, c.height - 40.0),
                13.0,
                2,
            );
        }
        let l = self.content_of(cols[0]);
        for i in 0..6 {
            let y = l.y + 12.0 + i as f32 * 34.0;
            let row = Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0);
            self.bar3d(r, row, 15.0, &emitter);
            self.bar3d(
                r,
                Rect::new(row.x + 2.0, row.y + 2.0, row.width - 4.0, row.height - 4.0),
                18.0,
                &cyan_glass,
            );
        }

        // Central holographic emitter: layered translucent Fresnel planes with
        // depth-separated tilts rising out of a luminous pedestal. Flat
        // concentric rings are replaced by a volumetric light field composited
        // in the 2D additive glow pass (see `holographic_field_2d`).
        let m = self.content_of(cols[1]);
        let cx = m.x + m.width * 0.5;
        let cy = m.y + 112.0;
        // Dark recessed emitter chamber with a thick lit bevel catching the key
        // and rim light; the projection rises out of it instead of a flat box.
        self.plate3d(
            r,
            Rect::new(cx - 88.0, cy - 88.0, 176.0, 176.0),
            13.0,
            14.0,
            40.0,
            &self.recess_mat(),
        );
        self.plate3d(
            r,
            Rect::new(cx - 84.0, cy - 84.0, 168.0, 168.0),
            14.0,
            8.0,
            34.0,
            &emitter,
        );
        // Layered tilted Fresnel planes with additive glow falloff: each plane
        // is offset in depth and tilt so its lit bevel separates from the rest
        // and produces visible volumetric depth rather than concentric rings.
        for (i, (half, z, tilt_y, tilt_x, dx, gain, emit)) in [
            (76.0_f32, 20.0_f32, 0.42_f32, -0.14_f32, -8.0_f32, 0.32_f32, 0.030_f32),
            (58.0, 24.0, -0.34, -0.10, 10.0, 0.48, 0.055),
            (38.0, 28.0, 0.26, -0.06, -4.0, 0.68, 0.090),
        ]
        .iter()
        .enumerate()
        {
            let mat = self.fresnel_glass(*gain, *emit);
            let mesh = beveled_plate(half * 2.0, half * 1.75, 5.0, 12.0);
            r.push_transform_3d(&Transform3D {
                position: Vec3::new(cx + *dx, cy - 6.0 - i as f32 * 4.0, *z),
                rotation: Quat::from_rotation_y(*tilt_y)
                    * Quat::from_rotation_x(*tilt_x),
                scale: Vec3::ONE,
            });
            r.draw_mesh_3d(&mesh, &mat, &Transform3D::default());
            r.pop_transform_3d();
        }
        // Volumetric dome crown: shrinking bevelled Fresnel arcs rising above
        // the emitter, echoing the curved quantum projection in reference 04.
        for (i, (half, y_off)) in [(56.0_f32, -34.0_f32), (42.0, -58.0), (26.0, -76.0)]
            .iter()
            .enumerate()
        {
            let mesh = beveled_plate(half * 2.0, 12.0, 4.0, 4.0);
            r.push_transform_3d(&Transform3D {
                position: Vec3::new(cx, cy + y_off, 30.0 + i as f32),
                rotation: Quat::from_rotation_x(-0.22 - i as f32 * 0.08),
                scale: Vec3::ONE,
            });
            r.draw_mesh_3d(
                &mesh,
                &self.fresnel_glass(0.62 + i as f32 * 0.10, 0.08),
                &Transform3D::default(),
            );
            r.pop_transform_3d();
        }
        // Volumetric holo-emitter pedestal: the bright base of the light field.
        let pedestal = self.fresnel_glass(0.95, 0.20);
        self.plate3d(
            r,
            Rect::new(cx - 48.0, cy + 86.0, 96.0, 10.0),
            28.0,
            6.0,
            4.0,
            &emitter,
        );
        self.plate3d(
            r,
            Rect::new(cx - 38.0, cy + 88.0, 76.0, 5.0),
            32.0,
            4.0,
            2.5,
            &pedestal,
        );

        // Projection log tray: thick bevelled glass slab over a shaded recess.
        let log_y = cy + 106.0;
        self.plate3d(
            r,
            Rect::new(m.x + 8.0, log_y, m.width - 16.0, 76.0),
            16.0,
            14.0,
            7.0,
            &emitter,
        );
        self.plate3d(
            r,
            Rect::new(m.x + 12.0, log_y + 4.0, m.width - 24.0, 68.0),
            20.0,
            8.0,
            5.0,
            &cyan_glass,
        );
        self.plate3d(
            r,
            Rect::new(m.x + 14.0, log_y + 6.0, m.width - 28.0, 64.0),
            24.0,
            4.0,
            3.0,
            &self.recess_mat(),
        );

        let rr = self.content_of(cols[2]);
        for (i, pct) in [0.82_f32, 0.64, 0.48, 0.76].iter().enumerate() {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            let track = Rect::new(rr.x + 90.0, y + 3.0, rr.width - 102.0, 16.0);
            self.bar3d(r, track, 15.0, &self.rim_mat(0.82));
            self.bar3d(
                r,
                Rect::new(
                    track.x + 3.0,
                    track.y + 3.0,
                    track.width - 6.0,
                    track.height - 6.0,
                ),
                18.0,
                &self.recess_mat(),
            );
            self.bar3d(
                r,
                Rect::new(track.x, track.y, track.width * pct, track.height),
                21.0,
                &cyan_glass,
            );
        }
        // Projected waveform as lit 3D glass segments with soft bloom underlay.
        let wy = rr.y + 156.0;
        let pts = [0.35, 0.62, 0.44, 0.80, 0.55, 0.72, 0.48, 0.85, 0.60];
        for i in 1..pts.len() {
            let x0 = rr.x + 10.0 + (i - 1) as f32 * ((rr.width - 20.0) / (pts.len() - 1) as f32);
            let x1 = rr.x + 10.0 + i as f32 * ((rr.width - 20.0) / (pts.len() - 1) as f32);
            let y0 = wy + 40.0 - pts[i - 1] * 30.0;
            let y1 = wy + 40.0 - pts[i] * 30.0;
            let len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() + 1.5;
            let seg = beveled_plate(12.0, 3.0, 2.5, 1.0);
            r.push_transform_3d(&Transform3D {
                position: Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, 18.0),
                rotation: Quat::from_rotation_z((y1 - y0).atan2(x1 - x0)),
                scale: Vec3::new(len / 12.0, 1.0, 1.0),
            });
            r.draw_mesh_3d(
                &seg,
                &soft_halo,
                &Transform3D {
                    position: Vec3::new(0.0, 0.0, -1.5),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::new(1.05, 3.0, 1.0),
                },
            );
            r.draw_mesh_3d(&seg, &cyan_glass, &Transform3D::default());
            r.pop_transform_3d();
        }
    }

    /// Volumetric additive glow field composited over the 3D emitter: soft
    /// Fresnel shell falloff, converging caustic beams, horizontal projection
    /// scanlines, and a bright elliptical base — matching reference panel 04.
    fn holographic_field_2d(&self, r: &mut dyn Renderer, m: Rect) {
        let cx = m.x + m.width * 0.5;
        let cy = m.y + 112.0;
        let p = &self.palette.primary;
        let a = &self.palette.accent;
        let t = &self.palette.text;
        // Nested translucent ellipses accumulate a soft additive bloom that
        // fades out radially instead of drawing hard concentric rings.
        for (rx, ry, dy, alpha) in [
            (92.0_f32, 108.0_f32, -8.0_f32, 0.045_f32),
            (76.0, 94.0, -12.0, 0.055),
            (60.0, 78.0, -14.0, 0.070),
            (44.0, 58.0, -12.0, 0.085),
            (28.0, 38.0, -8.0, 0.095),
        ] {
            r.fill_ellipse(
                Rect::new(cx - rx, cy + dy - ry, rx * 2.0, ry * 2.0),
                self.rgba(p, alpha),
            );
        }
        // Converging caustic beams rising from the pedestal into the field.
        for i in 0..9 {
            let f = (i as f32 / 8.0) * 2.0 - 1.0;
            let top_x = cx + f * 78.0;
            let top_y = cy - 72.0 + f.abs() * 34.0;
            r.draw_line(cx, cy + 88.0, top_x, top_y, self.rgba(p, 0.10), 3.0);
            r.draw_line(cx, cy + 88.0, top_x, top_y, self.rgba(t, 0.18), 1.0);
        }
        // Fine horizontal holographic scanlines clipped to the dome silhouette.
        for i in 0..19 {
            let y = cy - 88.0 + i as f32 * 9.0;
            let dy = (y - (cy - 12.0)) / 100.0;
            if dy.abs() >= 0.98 {
                continue;
            }
            let half = 82.0 * (1.0 - dy * dy).sqrt();
            r.draw_line(cx - half, y, cx + half, y, self.rgba(a, 0.12), 1.0);
        }
        // Soft Fresnel shell silhouettes (translucent, not solid teal rings).
        r.stroke_ellipse(
            Rect::new(cx - 80.0, cy - 100.0, 160.0, 188.0),
            self.rgba(p, 0.30),
            1.5,
        );
        r.stroke_ellipse(
            Rect::new(cx - 58.0, cy - 78.0, 116.0, 146.0),
            self.rgba(t, 0.18),
            1.0,
        );
        // Bright emitter base: the volumetric source of the projection.
        r.fill_ellipse(Rect::new(cx - 44.0, cy + 82.0, 88.0, 14.0), self.rgba(p, 0.42));
        r.fill_ellipse(Rect::new(cx - 26.0, cy + 85.0, 52.0, 8.0), self.rgba(t, 0.55));
    }

    fn render_holographic_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 185.0, 225.0);
        let [l, m, rr] = self.panel_headers(
            r,
            cols,
            ["Projection stack", "Holographic reticle", "Emission spectrum"],
        );
        self.holographic_field_2d(r, m);
        for (i, name) in [
            "Architect beam",
            "Builder beam",
            "Tester beam",
            "Mirror beam",
            "Echo beam",
            "Send beam",
        ]
        .iter()
        .enumerate()
        {
            let y = l.y + 12.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0), 9.0);
            self.label_in(r, name, l.x + 14.0, y, 26.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "Layers: 4 locked",
            l.x + 8.0,
            l.y + l.height - 24.0,
            22.0,
            LABEL,
            self.text_dim(),
        );
        let log_y = m.y + 112.0 + 106.0;
        let inner = Rect::new(m.x + 18.0, log_y + 10.0, m.width - 36.0, 56.0);
        for (i, line) in [
            "Projection locked  |  Coherence 94%",
            "Layers: 4  |  Echo beam synced",
            "Build pass  |  cycle 42",
        ]
        .iter()
        .enumerate()
        {
            self.label_in(
                r,
                line,
                inner.x + 8.0,
                inner.y + 2.0 + i as f32 * 18.0,
                18.0,
                LABEL,
                self.text(),
            );
        }
        for (i, name) in ["Lumen", "Coherence", "Phase", "Depth"].iter().enumerate() {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            self.telemetry_chip(r, Rect::new(rr.x + 6.0, y, 78.0, 22.0), name);
        }
        self.telemetry_chip(
            r,
            Rect::new(rr.x + 6.0, rr.y + rr.height - 26.0, rr.width - 12.0, 24.0),
            "Signal: nominal  |  Ready",
        );
    }
}

// ── 5. NodalSpatial: perspective floating prismatic plates ──────────────────

impl ThemedChrome {
    fn nodal_nodes(&self) -> [(&'static str, &'static str, f32, f32, f32); 6] {
        [
            ("Architect", "Plans the graph", 24.0, 42.0, 18.0),
            ("Builder", "Applies patches", 214.0, 32.0, 12.0),
            ("Tester", "Verifies output", 214.0, 166.0, 16.0),
            ("Inspector", "Reviews state", 24.0, 194.0, 14.0),
            ("Memory", "Stores context", 114.0, 284.0, 20.0),
            ("Router", "Routes signals", 254.0, 274.0, 15.0),
        ]
    }

    fn nodal_layout(&self, body: Rect) -> ([Rect; 3], Rect, Vec<Rect>) {
        let gap = 10.0;
        let list_w = 148.0;
        let inspector_w = 180.0;
        let canvas_x = body.x + list_w + gap;
        let canvas_w = body.width - list_w - inspector_w - gap * 2.0;
        let inspector_x = canvas_x + canvas_w + gap;
        let cols = [
            Rect::new(body.x, body.y, list_w, body.height),
            Rect::new(canvas_x, body.y, canvas_w, body.height),
            Rect::new(inspector_x, body.y, inspector_w, body.height),
        ];
        let c = cols[1];
        let cards: Vec<Rect> = self
            .nodal_nodes()
            .iter()
            .map(|(_, _, dx, dy, _)| Rect::new(c.x + dx, c.y + 36.0 + dy, 136.0, 62.0))
            .collect();
        (cols, c, cards)
    }

    /// Perspective 3D spatial canvas: recessed dot-grid plane, soft layered
    /// contact shadows, depth-curved edges, and tilted floating prismatic-metal
    /// plates with lit dichroic bevel facets.
    fn render_nodal_spatial_3d(&self, r: &mut dyn Renderer, canvas: Rect, cards: &[Rect]) {
        let cx = canvas.x + canvas.width * 0.5;
        let cy = canvas.y + canvas.height * 0.5;
        r.set_camera_3d(&self.perspective_camera(canvas));

        // Bevelled outer canvas frame and recessed spatial plane, both in the
        // same perspective depth space as the floating cards.
        let frame = self.rim_mat(0.58);
        let frame_mesh = beveled_plate(canvas.width, canvas.height, 12.0, 8.0);
        r.draw_mesh_3d(
            &frame_mesh,
            &frame,
            &Transform3D {
                position: Vec3::new(cx, cy, -8.0),
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
        );
        let plane_mat = self.mat_variant([0.16, 0.19, 0.25, 1.0], 0.32, 0.66, [0.0; 3]);
        let plane = beveled_plate(canvas.width - 18.0, canvas.height - 18.0, 8.0, 3.0);
        r.draw_mesh_3d(
            &plane,
            &plane_mat,
            &Transform3D {
                position: Vec3::new(cx, cy, -2.0),
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
        );

        let edges = [
            (0, 1),
            (0, 3),
            (1, 2),
            (2, 4),
            (3, 4),
            (0, 2),
            (1, 5),
            (2, 5),
            (4, 5),
        ];
        // Reference-05-style curved graph edges: warm amber signal arcs paired
        // with cool ice-blue structural arcs, each with a soft bloom underlay.
        let cool = self.fresnel_glass(0.95, 0.18);
        let warm = self.mat_variant([0.92, 0.54, 0.20, 1.0], 0.12, 0.20, [0.16, 0.075, 0.020]);
        let bloom = self.fresnel_glass(0.28, 0.05);
        for (idx, &(a, b)) in edges.iter().enumerate() {
            let (ax, ay) = anchor(&cards[a], &cards[b]);
            let (bx, by) = anchor(&cards[b], &cards[a]);
            let mx = (ax + bx) * 0.5;
            let my = (ay + by) * 0.5 - 18.0;
            let core = if idx % 3 == 0 { &warm } else { &cool };
            bezier_3d(r, [ax, ay], [mx, my], [mx, my], [bx, by], 2.0, &bloom, 4.2);
            bezier_3d(r, [ax, ay], [mx, my], [mx, my], [bx, by], 5.0, core, 1.8);
        }

        let elevations = self.nodal_nodes().map(|n| n.4);
        let card_mesh = beveled_plate(136.0, 62.0, 18.0, 7.0);
        let shadow_mat = self.mat_variant([0.004, 0.006, 0.010, 1.0], 0.0, 0.98, [0.0; 3]);
        let shadow_mesh = beveled_plate(148.0, 72.0, 2.0, 5.0);
        let dichroic = self.rim_mat(0.70);
        let accent_facet = self.accent_mat(0.14);
        let glass_facet = self.glass_mat(0.55);

        for (i, card) in cards.iter().enumerate() {
            let ccx = card.x + card.width * 0.5;
            let ccy = card.y + card.height * 0.5;
            let z = elevations[i];
            let tilt_y = ((i as f32 - 2.5) * 0.12).clamp(-0.30, 0.30);
            let tilt_x = -0.18 + (i % 3) as f32 * 0.06;
            let rot = Quat::from_rotation_y(tilt_y) * Quat::from_rotation_x(tilt_x);

            for (layer, spread) in [(0.0_f32, 1.0_f32), (5.0, 1.05), (10.0, 1.10)] {
                let mut sm = shadow_mat.clone();
                sm.opacity = 0.78 - layer * 0.055;
                r.draw_mesh_3d(
                    &shadow_mesh,
                    &sm,
                    &Transform3D {
                        position: Vec3::new(ccx + 7.0, ccy + 10.0, 0.5 + layer * 0.4),
                        rotation: rot,
                        scale: Vec3::new(spread, spread, 1.0),
                    },
                );
            }

            r.push_transform_3d(&Transform3D {
                position: Vec3::new(ccx, ccy, z),
                rotation: rot,
                scale: Vec3::ONE,
            });
            r.draw_mesh_3d(&card_mesh, &dichroic, &Transform3D::default());
            // Directional dichroic bevel facets catching key and rim light.
            let inlay = beveled_plate(124.0, 4.0, 4.5, 1.5);
            r.draw_mesh_3d(
                &inlay,
                &accent_facet,
                &Transform3D {
                    position: Vec3::new(0.0, -26.0, 10.0),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                },
            );
            let side_facet = beveled_plate(5.0, 50.0, 4.0, 1.5);
            r.draw_mesh_3d(
                &side_facet,
                &glass_facet,
                &Transform3D {
                    position: Vec3::new(-62.0, 0.0, 10.0),
                    rotation: Quat::IDENTITY,
                    scale: Vec3::ONE,
                },
            );
            r.pop_transform_3d();
        }
        r.set_camera_3d(&self.ortho_camera());
    }

    fn render_nodal_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let (cols, canvas, cards) = self.nodal_layout(body);
        // Side columns use the screen-aligned orthographic studio; the central
        // spatial canvas is drawn entirely in the perspective pass so a single
        // depth convention governs the recessed plane, edges, shadows, and cards.
        for c in [cols[0], cols[2]] {
            self.plate3d(
                r,
                Rect::new(c.x + 4.0, c.y + 5.0, c.width, c.height),
                1.0,
                5.0,
                2.0,
                &self.recess_mat(),
            );
            self.plate3d(r, c, 7.0, 14.0, 9.0, &self.rim_mat(0.46));
            let inner = Rect::new(c.x + 9.0, c.y + 9.0, c.width - 18.0, c.height - 18.0);
            self.plate3d(r, inner, 11.0, 7.0, 5.0, &self.recess_mat());
            let rim = self.glass_mat(0.22);
            self.bar3d(
                r,
                Rect::new(c.x + 9.0, c.y + 2.0, c.width - 18.0, 3.5),
                15.0,
                &rim,
            );
        }
        self.render_nodal_spatial_3d(r, canvas, &cards);
    }

    fn render_nodal_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let (cols, canvas, cards) = self.nodal_layout(body);
        let c = self.panel(r, canvas, "Canvas: agent graph");

        for gy in 0..17 {
            let fy = gy as f32 / 16.0;
            let y = c.y + 34.0 + fy * (c.height - 76.0);
            let row_scale = 0.78 + fy * 0.30;
            let step = 22.0 * row_scale;
            let mut x = c.x + 12.0 + (1.0 - row_scale) * 90.0;
            while x < c.x + c.width - 10.0 {
                r.fill_rect(
                    Rect::new(x, y, 1.6, 1.6),
                    self.rgba(&self.palette.secondary, 0.38),
                );
                x += step;
            }
        }

        let edges = [
            (0, 1),
            (0, 3),
            (1, 2),
            (2, 4),
            (3, 4),
            (0, 2),
            (1, 5),
            (2, 5),
            (4, 5),
        ];
        for &(a, b) in &edges {
            let (ax, ay) = anchor(&cards[a], &cards[b]);
            let (bx, by) = anchor(&cards[b], &cards[a]);
            let mx = (ax + bx) * 0.5;
            let my = (ay + by) * 0.5 - 18.0;
            bezier(
                r,
                [ax, ay],
                [mx, my],
                [mx, my],
                [bx, by],
                self.rgba(&self.palette.text, 0.55),
                1.2,
            );
        }

        for (i, ((name, detail, _, _, _), card)) in
            self.nodal_nodes().iter().zip(cards.iter()).enumerate()
        {
            let inner = Rect::new(
                card.x + 9.0,
                card.y + 9.0,
                card.width - 18.0,
                card.height - 18.0,
            );
            r.fill_rect(inner, self.bg());
            r.draw_line(
                inner.x + 1.0,
                inner.y + 1.0,
                inner.x + inner.width - 1.0,
                inner.y + 1.0,
                if i == 0 { self.accent() } else { self.border() },
                1.5,
            );
            self.label_in(
                r,
                name,
                inner.x + 8.0,
                inner.y + 2.0,
                19.0,
                LABEL,
                self.text(),
            );
            self.label_in(
                r,
                detail,
                inner.x + 8.0,
                inner.y + 21.0,
                19.0,
                LABEL,
                self.text_dim(),
            );
            r.fill_ellipse(
                Rect::new(inner.x + inner.width - 11.0, inner.y + 6.0, 6.0, 6.0),
                self.accent(),
            );
        }

        let stats = Rect::new(c.x + 14.0, c.y + c.height - 34.0, c.width - 28.0, 24.0);
        self.label_in(
            r,
            "Graph: 6 visible nodes  |  9 edges  |  Zoom 100%  |  Ready",
            stats.x + 10.0,
            stats.y,
            24.0,
            LABEL,
            self.text(),
        );

        let l = self.panel(r, cols[0], "Node list");
        for (i, name) in [
            "Architect",
            "Builder",
            "Tester",
            "Inspector",
            "Memory",
            "Router",
        ]
        .iter()
        .enumerate()
        {
            let y = l.y + 12.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0), 6.0);
            if i == 0 {
                r.draw_line(
                    l.x + 7.0,
                    y + 25.0,
                    l.x + l.width - 7.0,
                    y + 25.0,
                    self.accent(),
                    1.5,
                );
            }
            self.label_in(r, name, l.x + 12.0, y, 26.0, LABEL, self.text());
        }
        for (i, (k, v)) in [("Links", "9"), ("Zoom", "100%"), ("Graph", "Live")]
            .iter()
            .enumerate()
        {
            let y = l.y + 228.0 + i as f32 * 30.0;
            self.row_well(r, Rect::new(l.x + 6.0, y, l.width - 12.0, 24.0), 6.0);
            self.label_in(r, k, l.x + 12.0, y, 24.0, LABEL, self.text_dim());
            self.label_in(r, v, l.x + l.width - 46.0, y, 24.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "Active nodes: 6",
            l.x + 8.0,
            l.y + l.height - 24.0,
            22.0,
            LABEL,
            self.text_dim(),
        );

        let ir = self.panel(r, cols[2], "Inspector");
        for (i, (k, v)) in [
            ("Node", "Architect"),
            ("State", "Active"),
            ("Edges", "9 links"),
            ("Zoom", "100%"),
            ("Canvas", "Graph"),
            ("Scope", "Swarm"),
            ("Memory", "Linked"),
            ("Build", "Pass"),
        ]
        .iter()
        .enumerate()
        {
            let y = ir.y + 10.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(ir.x + 6.0, y, ir.width - 12.0, 28.0), 5.0);
            self.label_in(r, k, ir.x + 12.0, y + 2.0, 12.0, LABEL, self.text());
            self.label_in(r, v, ir.x + 12.0, y + 14.0, 12.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "Active nodes: 6",
            ir.x + 8.0,
            ir.y + ir.height - 24.0,
            22.0,
            LABEL,
            self.accent(),
        );
    }
}

// ── 6. ModernTactical: brushed titanium + one amber accent ──────────────────

impl ThemedChrome {
    fn render_tactical_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 180.0, 220.0);
        let _wells = self.three_panel_bases_3d(r, cols);
        let titanium = self.mat_variant([0.44, 0.47, 0.51, 1.0], 0.86, 0.40, [0.0; 3]);
        for c in &cols {
            self.bar3d(
                r,
                Rect::new(c.x + 3.0, c.y + 3.0, c.width - 6.0, 4.0),
                15.0,
                &titanium,
            );
        }
        let deck_rim = self.rim_mat(0.78);
        self.bar3d(
            r,
            Rect::new(cols[2].x + 4.0, cols[2].y + 4.0, cols[2].width - 8.0, 4.0),
            17.0,
            &deck_rim,
        );
        self.bar3d(
            r,
            Rect::new(
                cols[2].x + 4.0,
                cols[2].y + cols[2].height - 8.0,
                cols[2].width - 8.0,
                4.0,
            ),
            17.0,
            &deck_rim,
        );
        let l = self.content_of(cols[0]);
        for i in 0..8 {
            let y = l.y + 40.0 + i as f32 * 34.0;
            self.bar3d(
                r,
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                16.0,
                &titanium,
            );
            self.bar3d(
                r,
                Rect::new(l.x + 7.0, y + 1.0, 3.5, 24.0),
                19.0,
                &self.accent_mat(0.10),
            );
        }
        let m = self.content_of(cols[1]);
        self.plate3d(
            r,
            Rect::new(m.x + 12.0, m.y + 40.0, m.width - 24.0, 136.0),
            17.0,
            12.0,
            5.0,
            &titanium,
        );
        self.plate3d(
            r,
            Rect::new(m.x + 12.0, m.y + 286.0, m.width - 24.0, 78.0),
            17.0,
            12.0,
            5.0,
            &self.glass_mat(0.45),
        );
        let rr = self.content_of(cols[2]);
        for (i, pct) in [0.72_f32, 0.55, 0.38, 0.88, 0.62, 0.80].iter().enumerate() {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            let track = Rect::new(rr.x + 82.0, y + 4.0, rr.width - 94.0, 14.0);
            self.bar3d(r, track, 15.0, &self.rim_mat(0.74));
            self.bar3d(
                r,
                Rect::new(
                    track.x + 3.0,
                    track.y + 3.0,
                    track.width - 6.0,
                    track.height - 6.0,
                ),
                19.0,
                &self.recess_mat(),
            );
            self.bar3d(
                r,
                Rect::new(track.x, track.y, track.width * pct, track.height),
                21.0,
                &self.accent_mat(0.10),
            );
        }
    }

    fn render_tactical_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let cols = self.columns(body, 180.0, 220.0);
        let [l, m, rr] = self.panel_headers(r, cols, ["Sectors", "Command deck", "Deck telemetry"]);
        for (i, (name, state)) in [
            ("Alpha", "Nominal"),
            ("Bravo", "Nominal"),
            ("Charlie", "Standby"),
            ("Delta", "Nominal"),
            ("Echo", "Nominal"),
            ("Foxtrot", "Nominal"),
            ("Golf", "Nominal"),
            ("Hotel", "Standby"),
        ]
        .iter()
        .enumerate()
        {
            let y = l.y + 40.0 + i as f32 * 34.0;
            self.row_well(r, Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0), 8.0);
            self.label_in(r, name, l.x + 14.0, y, 26.0, LABEL, self.text());
            self.label_in(
                r,
                state,
                l.x + l.width - 70.0,
                y,
                26.0,
                LABEL,
                self.text_dim(),
            );
        }
        self.label_in(
            r,
            "Sectors: 6 nominal",
            l.x + 8.0,
            l.y + l.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
        let gx0 = m.x + 12.0;
        let gy0 = m.y + 40.0;
        let gw = m.width - 24.0;
        let gh = 136.0;
        self.row_well(r, Rect::new(gx0, gy0, gw, gh), 0.0);
        let mut gx = gx0 + 24.0;
        while gx < gx0 + gw {
            r.draw_line(
                gx,
                gy0,
                gx,
                gy0 + gh,
                self.rgba(&self.palette.secondary, 0.55),
                1.0,
            );
            gx += 28.0;
        }
        let mut gy = gy0 + 24.0;
        while gy < gy0 + gh {
            r.draw_line(
                gx0,
                gy,
                gx0 + gw,
                gy,
                self.rgba(&self.palette.secondary, 0.55),
                1.0,
            );
            gy += 28.0;
        }
        r.draw_line(
            gx0 + 20.0,
            gy0 + 105.0,
            gx0 + 96.0,
            gy0 + 60.0,
            self.accent(),
            2.0,
        );
        r.draw_line(
            gx0 + 96.0,
            gy0 + 60.0,
            gx0 + 182.0,
            gy0 + 84.0,
            self.accent(),
            2.0,
        );
        for (px, py) in [(20.0, 105.0), (96.0, 60.0), (182.0, 84.0)] {
            r.stroke_ellipse(
                Rect::new(gx0 + px - 5.0, gy0 + py - 5.0, 10.0, 10.0),
                self.accent(),
                1.5,
            );
        }
        for (i, line) in [
            "Vector: alpha to delta",
            "Telemetry: 4/4 linked",
            "Build pass  |  cycle 42",
            "Deck: nominal",
        ]
        .iter()
        .enumerate()
        {
            let y = gy0 + gh + 12.0 + i as f32 * 30.0;
            self.label_in(r, line, gx0 + 8.0, y, 24.0, LABEL, self.text());
        }
        let tray = Rect::new(gx0, m.y + 286.0, gw, 78.0);
        let inner = Rect::new(
            tray.x + 8.0,
            tray.y + 8.0,
            tray.width - 16.0,
            tray.height - 16.0,
        );
        r.fill_rect(inner, self.bg());
        for (i, line) in [
            "Deck log: all sectors synced",
            "Vector hold: alpha to delta",
            "Command link: nominal  |  Ready",
        ]
        .iter()
        .enumerate()
        {
            self.label_in(
                r,
                line,
                inner.x + 8.0,
                inner.y + 4.0 + i as f32 * 20.0,
                20.0,
                LABEL,
                self.text(),
            );
        }
        for (i, name) in ["Tokens", "Cycles", "Latency", "Uptime", "Load", "Relay"]
            .iter()
            .enumerate()
        {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            self.row_well(r, Rect::new(rr.x + 6.0, y, 68.0, 22.0), 0.0);
            self.label_in(r, name, rr.x + 10.0, y, 22.0, LABEL, self.text());
        }
        self.label_in(
            r,
            "Deck nominal  |  Ready",
            rr.x + 10.0,
            rr.y + rr.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
    }
}

/// Pick the closest edge midpoint between two node cards for an edge endpoint.
fn anchor(from: &Rect, to: &Rect) -> (f32, f32) {
    let fc = (from.x + from.width * 0.5, from.y + from.height * 0.5);
    let tc = (to.x + to.width * 0.5, to.y + to.height * 0.5);
    if (tc.0 - fc.0).abs() > (tc.1 - fc.1).abs() {
        if tc.0 > fc.0 {
            (from.x + from.width, fc.1)
        } else {
            (from.x, fc.1)
        }
    } else if tc.1 > fc.1 {
        (fc.0, from.y + from.height)
    } else {
        (fc.0, from.y)
    }
}

/// Cubic bezier approximation via lit 3D beveled micro-plates along the curve.
fn bezier_3d(
    r: &mut dyn Renderer,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    z: f32,
    mat: &cvkg_core::Material3D,
    width: f32,
) {
    let steps = 22;
    let seg = beveled_plate(12.0, width, 2.4, 0.6);
    let mut prev = p0;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0[0]
            + 3.0 * u * u * t * p1[0]
            + 3.0 * u * t * t * p2[0]
            + t * t * t * p3[0];
        let y = u * u * u * p0[1]
            + 3.0 * u * u * t * p1[1]
            + 3.0 * u * t * t * p2[1]
            + t * t * t * p3[1];
        let dx = x - prev[0];
        let dy = y - prev[1];
        let angle = dy.atan2(dx);
        let len = (dx * dx + dy * dy).sqrt() + 1.5;
        r.draw_mesh_3d(
            &seg,
            mat,
            &Transform3D {
                position: Vec3::new((prev[0] + x) * 0.5, (prev[1] + y) * 0.5, z),
                rotation: Quat::from_rotation_z(angle),
                scale: Vec3::new(len / 12.0, 1.0, 1.0),
            },
        );
        prev = [x, y];
    }
}

/// A shaded faceted 3D UV sphere with outward normals, for volumetric energy
/// cores in live shader viewports and holographic projectors.
fn faceted_sphere(radius: f32, stacks: usize, slices: usize) -> cvkg_core::Mesh {
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut tex_coords = Vec::new();
    let mut indices = Vec::new();
    for s in 0..=stacks {
        let phi = s as f32 * std::f32::consts::PI / stacks as f32;
        let (sp, cp) = (phi.sin(), phi.cos());
        for t in 0..=slices {
            let theta = t as f32 * std::f32::consts::TAU / slices as f32;
            let n = [sp * theta.cos(), cp, sp * theta.sin()];
            vertices.push([n[0] * radius, n[1] * radius, n[2] * radius]);
            normals.push(n);
            tex_coords.push([t as f32 / slices as f32, s as f32 / stacks as f32]);
        }
    }
    let stride = (slices + 1) as u32;
    for s in 0..stacks {
        for t in 0..slices {
            let a = (s * stride as usize + t) as u32;
            let b = a + stride;
            indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
        }
    }
    cvkg_core::Mesh {
        vertices,
        normals,
        indices,
        tex_coords,
        ..Default::default()
    }
}

/// Cubic bezier approximation via 12 connected line segments.
fn bezier(
    r: &mut dyn Renderer,
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
    color: [f32; 4],
    width: f32,
) {
    let steps = 12;
    let mut prev = p0;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0[0]
            + 3.0 * u * u * t * p1[0]
            + 3.0 * u * t * t * p2[0]
            + t * t * t * p3[0];
        let y = u * u * u * p0[1]
            + 3.0 * u * u * t * p1[1]
            + 3.0 * u * t * t * p2[1]
            + t * t * t * p3[1];
        r.draw_line(prev[0], prev[1], x, y, color, width);
        prev = [x, y];
    }
}

fn check_flair(name: &str, theme: Theme, flair: ThemeFlair) {
    assert_eq!(theme.flair(), Some(flair));
    let preset = ThemePreset::for_flair(flair);
    assert_eq!(preset.flair, flair);
    // Cyberpunk matches the reference IDE's 1366x768 canvas so the full editor,
    // terminal, live shader viewport, graph and inspector have room at crisp
    // 11-13px type without clipping or invented density compromises.
    let (w, h) = if matches!(flair, ThemeFlair::Cyberpunk | ThemeFlair::PostApocalyptic) {
        (1344.0, 756.0)
    } else {
        (900.0, 520.0)
    };
    let png = if flair == ThemeFlair::Cyberpunk {
        // The Cyberpunk PNG is produced by real cvkg_components views.
        cyberpunk_composed::render_frame(&cyberpunk_composed::CyberpunkIdeView)
    } else if flair == ThemeFlair::PostApocalyptic {
        // Apocalyptic salvage desktop: clay / leather / metal, composed from
        // the shared harness components.
        apocalyptic_composed::render_frame(&apocalyptic_composed::ApocalypticIdeView)
    } else {
        let view = ThemedChrome::new(&theme, w, h);
        ide_visual::render_frame(&view, w as u32, h as u32)
    };
    ide_visual::save_review_png(name, &png);
    ide_visual::assert_legible(&png, 150, 3.0);
    if flair == ThemeFlair::Cyberpunk {
        // Three interior columns: explorer, editor+terminal, right stack.
        ide_visual::assert_region_contrast(&png, Rect::new(60.0, 106.0, 242.0, 590.0), 4.5, 0.03);
        ide_visual::assert_region_contrast(&png, Rect::new(310.0, 106.0, 692.0, 590.0), 4.5, 0.03);
        ide_visual::assert_region_contrast(&png, Rect::new(1008.0, 106.0, 312.0, 590.0), 4.5, 0.03);
    } else if flair == ThemeFlair::PostApocalyptic {
        // Dark inner wells of the left explorer, central editor + terminal, and
        // right copilot + diagnostics stack.
        ide_visual::assert_region_contrast(&png, Rect::new(42.0, 140.0, 244.0, 350.0), 4.5, 0.03);
        ide_visual::assert_region_contrast(&png, Rect::new(324.0, 148.0, 648.0, 370.0), 4.5, 0.03);
        ide_visual::assert_region_contrast(&png, Rect::new(1014.0, 140.0, 288.0, 200.0), 4.5, 0.03);
    } else {
        ide_visual::assert_region_contrast(&png, Rect::new(40.0, 70.0, 520.0, 370.0), 4.5, 0.04);
        ide_visual::assert_region_contrast(&png, Rect::new(40.0, 70.0, 150.0, 370.0), 4.5, 0.04);
        ide_visual::assert_region_contrast(&png, Rect::new(660.0, 70.0, 195.0, 370.0), 4.5, 0.04);
    }
}

#[test]
fn cyberpunk_neon_preset_renders_chrome() {
    check_flair(
        "theme_cyberpunk",
        Theme::cyberpunk_neon(),
        ThemeFlair::Cyberpunk,
    );
}

#[test]
fn fantasy_dark_rune_preset_renders_chrome() {
    check_flair(
        "theme_fantasy_rune",
        Theme::fantasy_dark_rune(),
        ThemeFlair::FantasyRune,
    );
}

#[test]
fn post_apocalyptic_salvage_preset_renders_chrome() {
    check_flair(
        "theme_post_apocalyptic",
        Theme::post_apocalyptic_salvage(),
        ThemeFlair::PostApocalyptic,
    );
}

#[test]
fn futuristic_holographic_preset_renders_chrome() {
    check_flair(
        "theme_holographic",
        Theme::futuristic_holographic(),
        ThemeFlair::Holographic,
    );
}

#[test]
fn nodal_spatial_preset_renders_chrome() {
    check_flair(
        "theme_nodal_spatial",
        Theme::nodal_spatial(),
        ThemeFlair::NodalSpatial,
    );
}

#[test]
fn modern_tactical_preset_renders_chrome() {
    check_flair(
        "theme_modern_tactical",
        Theme::modern_tactical(),
        ThemeFlair::ModernTactical,
    );
}

// ── 2x supersampling wrapper ────────────────────────────────────────────────

/// Scales every logical coordinate, font size, stroke width and transform by
/// `scale` before forwarding to `inner`, letting the entire Cyberpunk IDE be
/// authored in 1366x768 design space while rasterizing at 2x resolution.
struct ScaledRenderer<'a> {
    inner: &'a mut dyn Renderer,
    scale: f32,
}

impl<'a> ScaledRenderer<'a> {
    fn r(&self, rect: Rect) -> Rect {
        Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.width * self.scale,
            rect.height * self.scale,
        )
    }
}

impl cvkg_core::ElapsedTime for ScaledRenderer<'_> {
    fn elapsed_time(&self) -> f32 {
        self.inner.elapsed_time()
    }
    fn delta_time(&self) -> f32 {
        self.inner.delta_time()
    }
}

impl cvkg_core::RendererErrorHandler for ScaledRenderer<'_> {}

impl Renderer for ScaledRenderer<'_> {
    fn fill_rect(&mut self, rect: Rect, color: [f32; 4]) {
        self.inner.fill_rect(self.r(rect), color);
    }
    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4]) {
        self.inner
            .fill_rounded_rect(self.r(rect), radius * self.scale, color);
    }
    fn fill_ellipse(&mut self, rect: Rect, color: [f32; 4]) {
        self.inner.fill_ellipse(self.r(rect), color);
    }
    fn stroke_rect(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        self.inner
            .stroke_rect(self.r(rect), color, stroke_width * self.scale);
    }
    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4], stroke_width: f32) {
        self.inner.stroke_rounded_rect(
            self.r(rect),
            radius * self.scale,
            color,
            stroke_width * self.scale,
        );
    }
    fn stroke_ellipse(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        self.inner
            .stroke_ellipse(self.r(rect), color, stroke_width * self.scale);
    }
    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: [f32; 4], stroke_width: f32) {
        self.inner.draw_line(
            x1 * self.scale,
            y1 * self.scale,
            x2 * self.scale,
            y2 * self.scale,
            color,
            stroke_width * self.scale,
        );
    }
    fn draw_sdf_panel(&mut self, panel: &cvkg_core::SdfPanel) {
        let mut p = panel.clone();
        p.rect = self.r(panel.rect);
        p.radii = CornerRadii {
            tl: panel.radii.tl * self.scale,
            tr: panel.radii.tr * self.scale,
            br: panel.radii.br * self.scale,
            bl: panel.radii.bl * self.scale,
        };
        p.border_width *= self.scale;
        p.shadow_blur *= self.scale;
        p.wave_frequency /= self.scale;
        p.wave_amplitude *= self.scale;
        self.inner.draw_sdf_panel(&p);
    }
    fn draw_linear_gradient(
        &mut self,
        rect: Rect,
        start_color: [f32; 4],
        end_color: [f32; 4],
        angle: f32,
    ) {
        self.inner
            .draw_linear_gradient(self.r(rect), start_color, end_color, angle);
    }
    fn draw_text_raw(&mut self, text: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
        self.inner
            .draw_text_raw(text, x * self.scale, y * self.scale, size * self.scale, color);
    }
    fn draw_text(
        &mut self,
        text: &str,
        rect: &Rect,
        size: f32,
        color: [f32; 4],
        h_align: cvkg_core::TextHAlign,
        v_align: cvkg_core::TextVAlign,
    ) {
        self.inner.draw_text(
            text,
            &self.r(*rect),
            size * self.scale,
            color,
            h_align,
            v_align,
        );
    }
    fn measure_text(&mut self, text: &str, size: f32) -> (f32, f32) {
        let (w, h) = self.inner.measure_text(text, size * self.scale);
        (w / self.scale, h / self.scale)
    }
    fn shape_rich_text(
        &mut self,
        spans: &[cvkg_runic_text::TextSpan],
        max_width: Option<f32>,
        align: cvkg_runic_text::TextAlign,
        overflow: cvkg_runic_text::TextOverflow,
    ) -> Option<cvkg_runic_text::ShapedText> {
        // Scale font sizes in the spans before shaping so the 2x layout has
        // exact glyph metrics, then divide width back to design space.
        let mut scaled: Vec<cvkg_runic_text::TextSpan> = Vec::with_capacity(spans.len());
        for s in spans {
            let mut st = s.style.clone();
            st.font_size *= self.scale;
            scaled.push(cvkg_runic_text::TextSpan::at(&s.text, st, s.byte_offset));
        }
        let mut shaped = self.inner.shape_rich_text(
            &scaled,
            max_width.map(|w| w * self.scale),
            align,
            overflow,
        )?;
        shaped.width /= self.scale;
        Some(shaped)
    }
    fn draw_shaped_text(&mut self, text: &cvkg_runic_text::ShapedText, x: f32, y: f32) {
        // Shaped glyph positions are in scaled design space (since we shaped
        // at 1x above), so draw at 1x through the inner renderer directly and
        // rely on the glyph rasterizer's own scale.
        self.inner.draw_shaped_text(text, x * self.scale, y * self.scale);
    }
    fn measure_text_baseline(&mut self, text: &str, size: f32) -> f32 {
        self.inner.measure_text_baseline(text, size * self.scale) / self.scale
    }
    fn set_camera_3d(&mut self, camera: &Camera3D) {
        // Ortho/perspective projection maps design-space world coordinates to
        // NDC, and SoftwareRenderer::to_screen maps NDC to the 2x framebuffer.
        self.inner.set_camera_3d(camera);
    }
    fn push_transform_3d(&mut self, transform: &Transform3D) {
        self.inner.push_transform_3d(transform);
    }
    fn pop_transform_3d(&mut self) {
        self.inner.pop_transform_3d();
    }
    fn draw_mesh_3d(
        &mut self,
        mesh: &cvkg_core::Mesh,
        material: &cvkg_core::Material3D,
        transform: &Transform3D,
    ) {
        self.inner.draw_mesh_3d(mesh, material, transform);
    }
    fn apply_selective_bloom(&mut self, threshold: f32, radius: u32, strength: f32) {
        self.inner
            .apply_selective_bloom(threshold, (radius as f32 * self.scale) as u32, strength);
    }
    fn draw_volumetric_core(
        &mut self,
        center: [f32; 2],
        radius: f32,
        core_color: [f32; 4],
        rim_color: [f32; 4],
        density: f32,
    ) {
        self.inner.draw_volumetric_core(
            [center[0] * self.scale, center[1] * self.scale],
            radius * self.scale,
            core_color,
            rim_color,
            density,
        );
    }
    fn draw_volumetric_ribbon(
        &mut self,
        rect: [f32; 4],
        amplitude: f32,
        frequency: f32,
        phase: f32,
        core_color: [f32; 3],
        glow_color: [f32; 3],
        intensity: f32,
    ) {
        self.inner.draw_volumetric_ribbon(
            [rect[0] * self.scale, rect[1] * self.scale, rect[2] * self.scale, rect[3] * self.scale],
            amplitude * self.scale,
            frequency,
            phase,
            core_color,
            glow_color,
            intensity,
        );
    }
    fn memoize(&mut self, id: u64, data_hash: u64, render_fn: &dyn Fn(&mut dyn Renderer)) {
        let scale = self.scale;
        self.inner.memoize(id, data_hash, &|r| {
            render_fn(&mut ScaledRenderer { inner: r, scale });
        });
    }
    fn register_handler(
        &mut self,
        event: &str,
        handler: std::sync::Arc<dyn Fn(cvkg_core::Event) + Send + Sync>,
    ) {
        self.inner.register_handler(event, handler);
    }
    fn register_a11y(&mut self, role: &str, label: &str) {
        self.inner.register_a11y(role, label);
    }
}
