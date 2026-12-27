//! Cyberpunk IDE showcase composed from real `cvkg_components::harness` views.
//!
//! Every IDE surface (liquid-glass header, tab strip, activity rail, explorer
//! tree + agents dock, code editor with diff + agent popover, status bar) is
//! instantiated as a reusable component from `cvkg_components` and rendered
//! through its `View::render` implementation. The live 3D shader viewport and
//! relational graph are display-only views composed alongside them.

use cvkg_components::harness::*;
use cvkg_core::{Rect, Renderer, View};

/// Render the composed Cyberpunk IDE at the reference's native 1344x756.
pub fn render_frame(view: &impl View) -> Vec<u8> {
    let (w, h) = (1344u32, 756u32);
    let mut renderer =
        cvkg_render_software::SoftwareRenderer::with_color(w, h, [0.05, 0.07, 0.10, 1.0]);
    view.render(&mut renderer, Rect::new(0.0, 0.0, w as f32, h as f32));
    let rgba: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|&p| [p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8])
        .collect();
    cvkg_export_raster::encode_png(&cvkg_export_raster::CapturedFrame {
        width: w,
        height: h,
        rgba,
    })
    .expect("valid png")
}

const W: f32 = 1344.0;
const H: f32 = 756.0;
const WIN: Rect = Rect {
    x: 14.0,
    y: 14.0,
    width: 1316.0,
    height: 730.0,
};
const HEADER_BOTTOM: f32 = 70.0;
const TABROW_BOTTOM: f32 = 104.0;
const PANEL_TOP: f32 = 112.0;
const FOOTER_TOP: f32 = 715.0;

fn p() -> HarnessPalette {
    let accent = cvkg_components::theme::color("primary");
    let success = cvkg_components::theme::color("success");
    HarnessPalette::cyberpunk_palette(accent, success)
}

fn with_a(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

fn status_chips() -> Vec<StatusRun> {
    vec![
        StatusRun {
            text: "[".into(),
            color: TokenColor::Dim,
        },
        StatusRun {
            text: "SESSION: NETRUNNER_01".into(),
            color: TokenColor::Text,
        },
        StatusRun {
            text: "] ".into(),
            color: TokenColor::Dim,
        },
        StatusRun {
            text: "[THREAT: ".into(),
            color: TokenColor::Dim,
        },
        StatusRun {
            text: "LOW".into(),
            color: TokenColor::Green,
        },
        StatusRun {
            text: "] ".into(),
            color: TokenColor::Dim,
        },
        StatusRun {
            text: "[LATENCY: 8ms] ".into(),
            color: TokenColor::Text,
        },
        StatusRun {
            text: "[SECURE: ".into(),
            color: TokenColor::Dim,
        },
        StatusRun {
            text: "100%]".into(),
            color: TokenColor::Green,
        },
    ]
}

fn tree_items() -> Vec<HarnessTreeItem> {
    vec![
        HarnessTreeItem::folder("NETRUNNER_CORE", 0),
        HarnessTreeItem::folder("src/", 1),
        HarnessTreeItem::folder("shaders/", 2),
        HarnessTreeItem::file("post_fx.glsl", 3),
        HarnessTreeItem::file("ray_tracer.glsl", 3).selected(),
        HarnessTreeItem::file("particle_sim.glsl", 3),
        HarnessTreeItem::folder("modules/", 2),
        HarnessTreeItem::file("ice_breaker.ts", 3),
        HarnessTreeItem::file("decrypt_daemon.ts", 3),
        HarnessTreeItem::file("network_mesh.ts", 3),
        HarnessTreeItem::folder("tests/", 2),
        HarnessTreeItem::file("shader.test.ts", 3),
        HarnessTreeItem::file("config.json", 1),
        HarnessTreeItem::file("package.json", 1),
    ]
}

fn code_lines() -> Vec<CodeLine> {
    let tok = |s: &str, c: TokenColor| (s.to_string(), c);
    let line = |num: u32, runs: Vec<(&str, TokenColor)>, diff: Option<char>| CodeLine {
        number: num,
        runs: runs.into_iter().map(|(s, c)| tok(s, c)).collect(),
        diff,
    };
    let p = |s: &'static str| (s, TokenColor::Punct);
    let id = |s: &'static str| (s, TokenColor::Text);
    let k = |s: &'static str| (s, TokenColor::Keyword);
    let t = |s: &'static str| (s, TokenColor::Type);
    let f = |s: &'static str| (s, TokenColor::Function);
    let n = |s: &'static str| (s, TokenColor::Number);

    // 25 rows matching the reference's dense code window (blank line 24 and 31
    // are collapsed so the tail lands on the editor's bottom rail).
    vec![
        line(12, vec![k("void"), p(" "), f("main"), p("() {")], None),
        line(
            13,
            vec![
                t("  vec2"),
                p(" "),
                id("uv"),
                p(" = "),
                id("gl_FragCoord"),
                p("."),
                id("xy"),
                p(" / "),
                id("u_resolution"),
                p("."),
                id("xy"),
                p(";"),
            ],
            None,
        ),
        line(
            14,
            vec![
                t("  vec3"),
                p(" "),
                id("color"),
                p(" = "),
                f("texture"),
                p("("),
                id("u_texture"),
                p(", "),
                id("uv"),
                p(").rgb;"),
            ],
            Some('-'),
        ),
        line(
            15,
            vec![
                t("  vec3"),
                p(" "),
                id("baseColor"),
                p(" = "),
                f("texture"),
                p("("),
                id("u_texture"),
                p(", "),
                id("uv"),
                p(").rgb;"),
            ],
            Some('+'),
        ),
        line(
            16,
            vec![
                t("  vec3"),
                p(" "),
                id("chromatic"),
                p(" = "),
                t("vec3"),
                p("("),
            ],
            Some('+'),
        ),
        line(
            17,
            vec![
                p("    "),
                f("texture"),
                p("("),
                id("u_texture"),
                p(", "),
                id("uv"),
                p(" + "),
                t("vec2"),
                p("("),
                id("u_aberration"),
                p(" * "),
                n("0.005"),
                p(", "),
                n("0.0"),
                p(")).r,"),
            ],
            Some('+'),
        ),
        line(
            18,
            vec![
                p("    "),
                f("texture"),
                p("("),
                id("u_texture"),
                p(", "),
                id("uv"),
                p(").g,"),
            ],
            Some('+'),
        ),
        line(
            19,
            vec![
                p("    "),
                f("texture"),
                p("("),
                id("u_texture"),
                p(", "),
                id("uv"),
                p(" - "),
                t("vec2"),
                p("("),
                id("u_aberration"),
                p(" * "),
                n("0.005"),
                p(", "),
                n("0.0"),
                p(")).b"),
            ],
            Some('+'),
        ),
        line(20, vec![p("  );")], Some('+')),
        line(
            21,
            vec![
                t("  vec3"),
                p(" "),
                id("finalColor"),
                p(" = "),
                f("mix"),
                p("("),
                id("baseColor"),
                p(", "),
                id("chromatic"),
                p(", "),
                id("u_neon_intensity"),
                p(");"),
            ],
            Some('+'),
        ),
        line(
            22,
            vec![
                id("  fragColor"),
                p(" = "),
                t("vec4"),
                p("("),
                id("finalColor"),
                p(", "),
                n("1.0"),
                p(");"),
            ],
            Some('+'),
        ),
        line(23, vec![p("}")], None),
        line(
            25,
            vec![
                p("  "),
                id("chromatic"),
                p(" = "),
                t("vec4"),
                p("("),
                id("intensity"),
                p(");"),
            ],
            None,
        ),
        line(26, vec![], None),
        line(27, vec![], None),
        line(28, vec![], None),
        line(29, vec![], None),
        line(30, vec![], None),
        line(
            32,
            vec![
                p("  "),
                k("return"),
                p(" "),
                f("result"),
                p("("),
                id("u_texture"),
                p(", "),
                id("finalColor"),
                p(");"),
            ],
            None,
        ),
        line(33, vec![p("}")], None),
        line(34, vec![], None),
        line(
            35,
            vec![
                t("vec3"),
                p(" "),
                f("chromaSplit"),
                p("("),
                t("sampler2D"),
                p(" "),
                id("s"),
                p(", "),
                t("vec2"),
                p(" "),
                id("uv"),
                p(") {"),
            ],
            None,
        ),
        line(
            36,
            vec![
                t("  vec2"),
                p(" "),
                id("shift"),
                p(" = "),
                t("vec2"),
                p("("),
                id("u_aberration"),
                p(" * "),
                n("0.005"),
                p(", "),
                n("0.0"),
                p(");"),
            ],
            None,
        ),
        line(
            37,
            vec![
                p("  "),
                k("return"),
                p(" "),
                t("vec3"),
                p("("),
                f("texture"),
                p("("),
                id("s"),
                p(", "),
                id("uv"),
                p(" + "),
                id("shift"),
                p(").r, "),
                f("texture"),
                p("("),
                id("s"),
                p(", "),
                id("uv"),
                p(").g, "),
                f("texture"),
                p("("),
                id("s"),
                p(", "),
                id("uv"),
                p(" - "),
                id("shift"),
                p(").b);"),
            ],
            None,
        ),
        line(38, vec![p("}")], None),
    ]
}

/// Display-only live shader viewport view (glassy wireframe sphere, orbital
/// ribbons, caustic terrain, glow pools, particles and light streaks).
struct LiveShaderViewport {
    area: Rect,
    palette: HarnessPalette,
}

impl LiveShaderViewport {
    fn draw_scene(&self, r: &mut dyn Renderer, area: Rect) {
        let p = &self.palette;
        let cx = area.x + area.width * 0.5;
        let horizon_y = area.y + area.height * 0.68;
        let bottom_y = area.y + area.height - 2.0;
        let sphere_cy = area.y + area.height * 0.55;
        let sphere_r = 63.0_f32;

        // Scene backdrop: deep navy with soft cyan/magenta nebula glow.
        r.fill_rect(area, p.scene_bg);
        for (gx, gy, gr, col, a) in [
            (cx - 26.0, sphere_cy - 4.0, 118.0, p.cyan, 0.050),
            (cx + 34.0, sphere_cy + 22.0, 100.0, p.magenta, 0.044),
            (cx, horizon_y + 34.0, 150.0, p.cyan, 0.034),
            (cx - 70.0, horizon_y - 20.0, 86.0, p.cyan_hot, 0.026),
        ] {
            for k in 0..4 {
                let rr = gr * (1.0 - k as f32 * 0.22);
                r.fill_ellipse(
                    Rect::new(gx - rr, gy - rr * 0.62, rr * 2.0, rr * 1.24),
                    with_a(col, a * (0.55 + k as f32 * 0.32)),
                );
            }
        }

        // ── Wavy perspective terrain with caustic ridges ──
        let cols = 21usize;
        let rows = 11usize;
        let near_half = area.width * 0.52;
        let far_half = area.width * 0.24;
        let project = |u: f32, v: f32| -> (f32, f32) {
            let persp = 0.16 + v * 0.84;
            let half = far_half + (near_half - far_half) * v;
            let x = cx + u * half;
            let base = horizon_y + (bottom_y - horizon_y) * v;
            let wave = (u * 3.1 + v * 1.6).sin() * 7.6 + (u * 6.2 - v * 2.2).cos() * 3.8;
            let y = base - wave * v * (0.35 + 0.65 * persp);
            (x, y)
        };

        // Horizon glow under the sphere.
        for (w, h, col, a) in [
            (250.0_f32, 24.0_f32, p.cyan, 0.032_f32),
            (190.0, 14.0, p.cyan_hot, 0.036),
            (120.0, 8.0, p.cyan_hot, 0.05),
        ] {
            for k in 0..3 {
                let f = 1.0 - k as f32 * 0.26;
                r.fill_ellipse(
                    Rect::new(
                        cx - w * f * 0.5,
                        horizon_y - h * f * 0.5 + 2.0,
                        w * f,
                        h * f,
                    ),
                    with_a(col, a * (0.6 + k as f32 * 0.35)),
                );
            }
        }

        // Horizontal terrain grid lines (glow + crisp).
        for j in 0..rows {
            let v = j as f32 / (rows - 1) as f32;
            let pts: Vec<(f32, f32)> = (0..=cols)
                .map(|k| {
                    let u = k as f32 / cols as f32 * 2.0 - 1.0;
                    project(u, v)
                })
                .collect();
            let a = 0.08 + 0.24 * v;
            for w in pts.windows(2) {
                r.draw_line(
                    w[0].0,
                    w[0].1,
                    w[1].0,
                    w[1].1,
                    with_a(p.cyan, a * 0.22),
                    2.2,
                );
                r.draw_line(w[0].0, w[0].1, w[1].0, w[1].1, with_a(p.cyan, a), 0.85);
            }
            if j == 3 || j == 5 || j == 8 {
                let ridge = if j == 5 { p.magenta } else { p.cyan };
                for w in pts.windows(2) {
                    r.draw_line(
                        w[0].0,
                        w[0].1,
                        w[1].0,
                        w[1].1,
                        with_a(ridge, 0.07 + 0.08 * v),
                        3.0,
                    );
                    r.draw_line(
                        w[0].0,
                        w[0].1,
                        w[1].0,
                        w[1].1,
                        with_a(ridge, 0.28 + 0.22 * v),
                        1.0,
                    );
                }
            }
        }
        // Perspective column rays.
        for k in 0..cols {
            let u = k as f32 / (cols - 1) as f32 * 2.0 - 1.0;
            let pts: Vec<(f32, f32)> = (0..=rows)
                .map(|j| {
                    let v = j as f32 / (rows - 1) as f32;
                    project(u, v)
                })
                .collect();
            for w in pts.windows(2) {
                r.draw_line(w[0].0, w[0].1, w[1].0, w[1].1, with_a(p.cyan, 0.17), 0.8);
            }
        }

        // Flowing caustic wave bands across the terrain.
        let bands: [(f32, f32, f32, f32, [f32; 4], f32); 5] = [
            (0.24, 0.055, 4.4, 0.4, p.cyan, 0.56),
            (0.38, 0.060, 5.2, 1.7, p.cyan_hot, 0.42),
            (0.52, 0.060, 3.8, 2.9, p.magenta, 0.46),
            (0.68, 0.055, 4.8, 4.1, p.cyan, 0.52),
            (0.84, 0.050, 5.6, 5.4, p.magenta_hot, 0.44),
        ];
        for (v0, amp, freq, phase, col, peak) in bands {
            let n = 52;
            let mut prev: Option<(f32, f32, f32)> = None;
            for i in 0..=n {
                let u = i as f32 / n as f32 * 2.0 - 1.0;
                let v = (v0
                    + amp * (u * freq + phase).sin()
                    + amp * 0.45 * (u * freq * 2.1 - phase).cos())
                .clamp(0.04, 0.98);
                let (x, y) = project(u, v);
                let inten = peak * (0.55 + 0.45 * (1.0 - (u * 0.85).abs()));
                if let Some((px, py, pa)) = prev {
                    r.draw_line(px, py, x, y, with_a(col, pa * 0.06), 6.0);
                    r.draw_line(px, py, x, y, with_a(col, pa * 0.16), 3.0);
                    r.draw_line(px, py, x, y, with_a(col, pa * 0.42), 1.3);
                    r.draw_line(px, py, x, y, with_a(col, pa * 0.72), 0.75);
                }
                prev = Some((x, y, inten));
            }
        }

        // Caustic light pools on the terrain surface.
        for (ox, oy, rx_, ry_, col, a) in [
            (-58.0_f32, 74.0_f32, 50.0_f32, 13.0_f32, p.magenta, 0.20_f32),
            (34.0, 86.0, 56.0, 14.0, p.cyan, 0.16),
            (-8.0, 62.0, 38.0, 10.0, p.cyan_hot, 0.11),
            (64.0, 58.0, 32.0, 9.0, p.magenta_hot, 0.12),
            (-84.0, 48.0, 30.0, 8.0, p.cyan_hot, 0.10),
            (92.0, 70.0, 34.0, 9.0, p.cyan, 0.11),
        ] {
            for k in 0..3 {
                let f = 1.0 - k as f32 * 0.28;
                r.fill_ellipse(
                    Rect::new(
                        cx + ox - rx_ * f,
                        horizon_y + oy - ry_ * f,
                        rx_ * 2.0 * f,
                        ry_ * 2.0 * f,
                    ),
                    with_a(col, a * (0.45 + k as f32 * 0.28)),
                );
            }
        }

        // ── Glassy wireframe sphere ──
        for (rr, a) in [
            (sphere_r + 12.0, 0.022_f32),
            (sphere_r, 0.030),
            (sphere_r * 0.78, 0.026),
            (sphere_r * 0.52, 0.030),
        ] {
            r.fill_ellipse(
                Rect::new(cx - rr, sphere_cy - rr, rr * 2.0, rr * 2.0),
                with_a(p.cyan, a),
            );
        }
        // Glassy interior highlight toward the upper-left.
        r.fill_ellipse(
            Rect::new(
                cx - sphere_r * 0.62,
                sphere_cy - sphere_r * 0.72,
                sphere_r * 0.95,
                sphere_r * 0.85,
            ),
            with_a(p.cyan_hot, 0.038),
        );
        // Latitude rings.
        for i in 0..12 {
            let phi = (i as f32 + 0.5) / 12.0 * std::f32::consts::PI;
            let rx_ = sphere_r * phi.sin();
            let ry_ = (sphere_r * phi.cos() * 0.26).abs().max(1.6);
            let y = sphere_cy - sphere_r * phi.cos() * 0.92;
            let t = i as f32 / 11.0;
            let col = [0.34 + 0.50 * t, 0.90 - 0.30 * t, 1.0, 1.0];
            let rect = Rect::new(cx - rx_, y - ry_, rx_ * 2.0, ry_ * 2.0);
            r.stroke_ellipse(rect, with_a(col, 0.10), 2.4);
            r.stroke_ellipse(rect, with_a(col, 0.62), 0.85);
        }
        // Longitude meridians.
        for i in 0..14 {
            let a = i as f32 * std::f32::consts::PI / 14.0;
            let rx_ = (sphere_r * a.cos().abs()).max(1.6);
            let t = i as f32 / 13.0;
            let col = [0.34 + 0.55 * t, 0.90 - 0.30 * t, 1.0, 1.0];
            let rect = Rect::new(cx - rx_, sphere_cy - sphere_r, rx_ * 2.0, sphere_r * 2.0);
            r.stroke_ellipse(rect, with_a(col, 0.085), 2.2);
            r.stroke_ellipse(rect, with_a(col, 0.56), 0.8);
        }
        // Bright rim arc (cyan top-left, magenta bottom-right).
        let segs = 48;
        for k in 0..segs {
            let a0 = k as f32 * std::f32::consts::TAU / segs as f32;
            let a1 = (k + 1) as f32 * std::f32::consts::TAU / segs as f32;
            let t = k as f32 / (segs - 1) as f32;
            let col = if a0.cos() + a0.sin() * 0.35 < 0.1 {
                p.cyan_hot
            } else {
                p.magenta_hot
            };
            let x0 = cx + a0.cos() * sphere_r;
            let y0 = sphere_cy + a0.sin() * sphere_r;
            let x1 = cx + a1.cos() * sphere_r;
            let y1 = sphere_cy + a1.sin() * sphere_r;
            r.draw_line(x0, y0, x1, y1, with_a(col, 0.12), 3.6);
            r.draw_line(x0, y0, x1, y1, with_a(col, 0.40 + 0.35 * t), 1.3);
        }

        // ── Glowing orbital ribbons ──
        let ribbon =
            |r: &mut dyn Renderer, rx_: f32, ry_: f32, tilt: f32, col: [f32; 4], peak: f32| {
                let n = 72;
                let mut prev: Option<(f32, f32)> = None;
                let ct = tilt.cos();
                let st = tilt.sin();
                for i in 0..=n {
                    let a = i as f32 * std::f32::consts::TAU / n as f32;
                    let ex = rx_ * a.cos();
                    let ey = ry_ * a.sin();
                    let x = cx + ex * ct - ey * st;
                    let y = sphere_cy - 4.0 + ex * st + ey * ct;
                    if let Some((px, py)) = prev {
                        r.draw_line(px, py, x, y, with_a(col, 0.07 * peak), 5.0);
                        r.draw_line(px, py, x, y, with_a(col, 0.20 * peak), 2.6);
                        r.draw_line(px, py, x, y, with_a(col, 0.48 * peak), 1.3);
                        r.draw_line(px, py, x, y, with_a(col, 0.86 * peak), 0.75);
                    }
                    prev = Some((x, y));
                }
            };
        ribbon(r, 116.0, 32.0, -0.38, p.magenta, 0.84);
        ribbon(r, 104.0, 29.0, 0.42, p.cyan, 0.80);
        ribbon(r, 86.0, 21.0, -0.16, p.cyan_hot, 0.42);

        // ── Particles and diagonal light streaks ──
        let dots: [(f32, f32, f32, [f32; 4]); 26] = [
            (-96.0, -38.0, 1.4, p.cyan_hot),
            (86.0, -30.0, 1.3, p.magenta_hot),
            (-70.0, 12.0, 1.1, p.cyan),
            (72.0, 16.0, 1.2, p.magenta),
            (-112.0, -6.0, 1.0, p.cyan),
            (110.0, -14.0, 1.1, p.cyan_hot),
            (-40.0, -62.0, 1.2, p.magenta_hot),
            (48.0, -58.0, 1.0, p.cyan_hot),
            (16.0, 34.0, 1.0, p.magenta),
            (-24.0, 30.0, 1.0, p.cyan),
            (92.0, 40.0, 1.0, p.magenta_hot),
            (-88.0, 44.0, 1.0, p.cyan),
            (60.0, -70.0, 1.0, p.cyan),
            (-62.0, -64.0, 1.0, p.magenta),
            (120.0, 8.0, 1.0, p.magenta),
            (-118.0, 22.0, 1.0, p.cyan),
            (8.0, -74.0, 1.0, p.cyan_hot),
            (-30.0, 52.0, 1.0, p.magenta_hot),
            (40.0, 50.0, 1.0, p.cyan_hot),
            (-102.0, 56.0, 1.0, p.cyan),
            (104.0, 52.0, 1.0, p.magenta),
            (-12.0, 66.0, 1.0, p.cyan_hot),
            (-132.0, -24.0, 0.8, p.magenta),
            (132.0, -36.0, 0.9, p.cyan),
            (-20.0, -48.0, 0.8, p.cyan_hot),
            (34.0, -44.0, 0.8, p.magenta_hot),
        ];
        for (dx, dy, rad, col) in dots {
            r.fill_ellipse(
                Rect::new(
                    cx + dx - rad * 2.8,
                    sphere_cy + dy - rad * 2.8,
                    rad * 5.6,
                    rad * 5.6,
                ),
                with_a(col, 0.10),
            );
            r.fill_ellipse(
                Rect::new(cx + dx - rad, sphere_cy + dy - rad, rad * 2.0, rad * 2.0),
                with_a(col, 0.88),
            );
        }
        for (x0, y0, x1, y1, col) in [
            (
                cx - 124.0,
                sphere_cy - 84.0,
                cx - 96.0,
                sphere_cy - 68.0,
                p.cyan_hot,
            ),
            (
                cx + 92.0,
                sphere_cy - 88.0,
                cx + 132.0,
                sphere_cy - 66.0,
                p.magenta_hot,
            ),
            (
                cx + 116.0,
                sphere_cy - 18.0,
                cx + 144.0,
                sphere_cy - 4.0,
                p.magenta,
            ),
            (
                cx - 136.0,
                sphere_cy + 4.0,
                cx - 108.0,
                sphere_cy + 18.0,
                p.cyan,
            ),
            (
                cx + 74.0,
                sphere_cy + 34.0,
                cx + 102.0,
                sphere_cy + 46.0,
                p.magenta_hot,
            ),
            (
                cx - 96.0,
                sphere_cy - 58.0,
                cx - 70.0,
                sphere_cy - 46.0,
                p.cyan,
            ),
        ] {
            r.draw_line(x0, y0, x1, y1, with_a(col, 0.08), 5.0);
            r.draw_line(x0, y0, x1, y1, with_a(col, 0.20), 2.6);
            r.draw_line(x0, y0, x1, y1, with_a(col, 0.65), 1.0);
        }
    }
}

impl View for LiveShaderViewport {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let p = &self.palette;
        let area = self.area;
        draw_panel(r, area, 24.0, p.panel_deep, p.head_strip, p.border);
        draw_text(
            r,
            "LIVE SHADER VIEWPORT",
            area.x + 12.0,
            area.y + 7.0,
            13.4,
            p.text,
        );

        let scene = Rect::new(
            area.x + 4.0,
            area.y + 25.0,
            area.width - 8.0,
            area.height - 28.0,
        );
        self.draw_scene(r, scene);

        // FPS pill floats over the scene just below the header.
        let pill = Rect::new(area.x + 10.0, area.y + 28.0, 238.0, 21.0);
        r.fill_rounded_rect(
            pill,
            4.0,
            [p.scene_bg[0], p.scene_bg[1], p.scene_bg[2], 0.88],
        );
        r.stroke_rounded_rect(pill, 4.0, with_a(p.cyan, 0.35), 0.8);
        draw_text(
            r,
            "FPS: 144 · RES: 1080p · DRAW_CALLS: 12",
            pill.x + 9.0,
            pill.y + 4.0,
            11.8,
            p.text,
        );
    }
}

/// Display-only relational data-structure graph view.
struct RelationalGraph {
    area: Rect,
    palette: HarnessPalette,
}

impl View for RelationalGraph {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let p = &self.palette;
        let graph = self.area;
        draw_panel(r, graph, 24.0, p.panel, p.head_strip, p.border);
        draw_text(
            r,
            "RELATIONAL DATA STRUCTURE",
            graph.x + 12.0,
            graph.y + 7.0,
            13.2,
            p.text,
        );
        for gx in 0..8 {
            let x = graph.x + 16.0 + gx as f32 * 38.0;
            r.draw_line(
                x,
                graph.y + 27.0,
                x,
                graph.y + graph.height - 6.0,
                with_a(p.cyan, 0.14),
                0.6,
            );
        }
        for gy in 0..5 {
            let y = graph.y + 30.0 + gy as f32 * 34.0;
            r.draw_line(
                graph.x + 6.0,
                y,
                graph.x + graph.width - 6.0,
                y,
                with_a(p.cyan, 0.14),
                0.6,
            );
        }
        let node_fill = [
            (p.panel[0] * 1.35).clamp(0.0, 1.0),
            (p.panel[1] * 1.55).clamp(0.0, 1.0),
            (p.panel[2] * 1.50).clamp(0.0, 1.0),
            1.0,
        ];
        let nodes: [(&str, f32, f32, f32, [f32; 4]); 5] = [
            ("u_texture", graph.x + 14.0, graph.y + 42.0, 66.0, p.cyan),
            ("ray_trace", graph.x + 90.0, graph.y + 42.0, 62.0, p.cyan),
            ("post_fx", graph.x + 172.0, graph.y + 66.0, 56.0, p.cyan),
            (
                "fragColor",
                graph.x + 234.0,
                graph.y + 66.0,
                64.0,
                p.magenta,
            ),
            (
                "chromatic_shift",
                graph.x + 62.0,
                graph.y + 92.0,
                86.0,
                p.magenta,
            ),
        ];
        let pill_h = 22.0;
        let rect = |i: usize| Rect::new(nodes[i].1, nodes[i].2, nodes[i].3, pill_h);
        let arrow = |r: &mut dyn Renderer, from: (f32, f32), to: (f32, f32), col: [f32; 4]| {
            r.draw_line(from.0, from.1, to.0, to.1, with_a(col, 0.8), 1.1);
            r.draw_line(to.0, to.1, to.0 - 4.0, to.1 - 3.0, with_a(col, 0.9), 1.1);
            r.draw_line(to.0, to.1, to.0 - 4.0, to.1 + 3.0, with_a(col, 0.9), 1.1);
        };
        let a = rect(0);
        let b = rect(1);
        let c = rect(2);
        let d = rect(3);
        let e = rect(4);
        let mid = pill_h * 0.5;
        arrow(
            r,
            (a.x + a.width, a.y + mid),
            (b.x - 1.0, b.y + mid),
            p.cyan,
        );
        arrow(
            r,
            (c.x + c.width, c.y + mid),
            (d.x - 1.0, d.y + mid),
            p.magenta,
        );
        for (p0, p1, p2, p3, col) in [
            (
                (b.x + b.width, b.y + mid),
                (b.x + b.width + 14.0, b.y + mid),
                (c.x - 10.0, c.y + mid),
                (c.x - 1.0, c.y + mid),
                p.cyan,
            ),
            (
                (e.x + e.width, e.y + mid),
                (e.x + e.width + 18.0, e.y + mid),
                (c.x - 12.0, c.y + mid),
                (c.x - 1.0, c.y + mid + 2.0),
                p.magenta,
            ),
        ] {
            let mut prev = p0;
            for k in 1..=14 {
                let t = k as f32 / 14.0;
                let u = 1.0 - t;
                let x = u * u * u * p0.0
                    + 3.0 * u * u * t * p1.0
                    + 3.0 * u * t * t * p2.0
                    + t * t * t * p3.0;
                let y = u * u * u * p0.1
                    + 3.0 * u * u * t * p1.1
                    + 3.0 * u * t * t * p2.1
                    + t * t * t * p3.1;
                r.draw_line(prev.0, prev.1, x, y, with_a(col, 0.8), 1.1);
                prev = (x, y);
            }
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 - 3.0, with_a(col, 0.9), 1.1);
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 + 3.0, with_a(col, 0.9), 1.1);
        }
        for (i, (label, _, _, _, col)) in nodes.iter().enumerate() {
            let n = rect(i);
            r.fill_rounded_rect(n, pill_h * 0.5, node_fill);
            r.stroke_rounded_rect(n, pill_h * 0.5, with_a(*col, 0.75), 1.0);
            draw_text_centered(
                r,
                label,
                n.x + n.width * 0.5,
                n.y + pill_h * 0.5,
                12.2,
                if i == 3 { p.magenta_hot } else { p.text },
            );
        }
    }
}

/// Display-only terminal readout view, sized for the right column.
struct TerminalPanel {
    area: Rect,
    palette: HarnessPalette,
}

impl View for TerminalPanel {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let p = &self.palette;
        let term = self.area;
        draw_panel(r, term, 24.0, p.panel_deep, p.head_strip, p.border);
        draw_text(
            r,
            "TERMINAL // TEST RUNNER",
            term.x + 12.0,
            term.y + 7.5,
            13.2,
            p.text,
        );
        let tx = term.x + term.width - 38.0;
        let ty = term.y + 13.0;
        r.draw_line(tx - 4.0, ty - 2.0, tx, ty - 6.0, p.text_dim, 1.1);
        r.draw_line(tx, ty - 6.0, tx + 4.0, ty - 2.0, p.text_dim, 1.1);
        r.draw_line(tx + 14.0, ty - 4.0, tx + 22.0, ty + 4.0, p.text_dim, 1.1);
        r.draw_line(tx + 22.0, ty - 4.0, tx + 14.0, ty + 4.0, p.text_dim, 1.1);
        let log: [&[(&str, [f32; 4])]; 12] = [
            &[("$ ", p.cyan_hot), ("npm run test:shaders", p.text)],
            &[
                ("PASS ", p.green),
                (" tests/shader.test.ts (2.41s)", p.text),
            ],
            &[("  ✓ shader compiles successfully (120ms)", p.green)],
            &[("  ✓ chromatic aberration logic verified (42ms)", p.green)],
            &[("  ✓ fragment output bounds valid (18ms)", p.green)],
            &[
                ("Test Suites:  ", p.text),
                ("1 passed", p.green),
                (", 1 total", p.text),
            ],
            &[
                ("Tests:        ", p.text),
                ("3 passed", p.green),
                (", 3 total", p.text),
            ],
            &[("Time:         ", p.text), ("2.58s", p.text)],
            &[
                ("$ ", p.cyan_hot),
                ("npx netrunner-agent --verify-ast --patch-success", p.text),
            ],
            &[
                ("[DAEMON]: ", p.magenta_hot),
                ("AST validation complete. 0 errors,", p.text_dim),
            ],
            &[("1 warning (unused uniform u_time).", p.text_dim)],
            &[("netrunner_shell", p.cyan_hot), (" > _", p.text)],
        ];
        for (i, runs) in log.iter().enumerate() {
            draw_runs(
                r,
                runs,
                term.x + 12.0,
                term.y + 33.0 + i as f32 * 12.6,
                12.0,
            );
        }
    }
}

/// Display-only composed Cyberpunk IDE harness view.
pub struct CyberpunkIdeView;

impl View for CyberpunkIdeView {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let pal = p();
        // ── Canvas backdrop + window glow ──
        r.fill_rect(Rect::new(0.0, 0.0, W, H), pal.canvas);
        for i in (1..=5).rev() {
            let pad = i as f32 * 3.0;
            r.stroke_rounded_rect(
                Rect::new(
                    WIN.x - pad,
                    WIN.y - pad,
                    WIN.width + pad * 2.0,
                    WIN.height + pad * 2.0,
                ),
                12.0 + pad,
                [0.26, 0.72, 0.84, 0.030 + (5 - i) as f32 * 0.008],
                2.0,
            );
        }
        // Window shell (glass header + dark canvas body).
        r.fill_rounded_rect(WIN, 12.0, pal.window);
        r.fill_rect(
            Rect::new(
                WIN.x,
                TABROW_BOTTOM,
                WIN.width,
                WIN.y + WIN.height - TABROW_BOTTOM,
            ),
            pal.canvas,
        );
        r.fill_rect(
            Rect::new(
                WIN.x + 2.0,
                TABROW_BOTTOM,
                WIN.width - 4.0,
                WIN.y + WIN.height - TABROW_BOTTOM - 2.0,
            ),
            pal.canvas,
        );

        // ── Real component: LiquidGlassHeader ──
        let header_rect = Rect::new(
            WIN.x + 1.0,
            WIN.y + 1.0,
            WIN.width - 2.0,
            HEADER_BOTTOM - WIN.y - 1.0,
        );
        LiquidGlassHeader::new(header_rect, "CYBER_IDE // NETRUNNER_OS v4.82")
            .with_palette(pal.clone())
            .render(r, header_rect);

        // ── Real component: HarnessTabStrip (tabs + status chips) ──
        let tab_rect = Rect::new(
            WIN.x + 1.0,
            HEADER_BOTTOM,
            WIN.width - 2.0,
            TABROW_BOTTOM - HEADER_BOTTOM,
        );
        HarnessTabStrip::new(
            tab_rect,
            vec![
                "renderer.glsl".into(),
                "index.ts".into(),
                "neural_net.glsl".into(),
                "decrypt_daemon.ts".into(),
            ],
            0,
        )
        .with_status(status_chips())
        .with_tab_positions(vec![58.0, 193.0, 288.0, 421.0])
        .with_palette(pal.clone())
        .render(r, tab_rect);

        // Top-left menu glyph on the tab row.
        for k in 0..3 {
            let y = 84.0 + k as f32 * 5.0;
            r.draw_line(30.0, y, 48.0, y, pal.text_dim, 1.6);
        }

        // Outer window border over shell + chrome.
        r.stroke_rounded_rect(WIN, 12.0, pal.window_border, 1.2);

        // ── Real component: HarnessActivityRail ──
        let rail_rect = Rect::new(WIN.x + 8.0, PANEL_TOP, 32.0, FOOTER_TOP - PANEL_TOP);
        HarnessActivityRail {
            rect: rail_rect,
            active: 0,
            palette: pal.clone(),
        }
        .render(r, rail_rect);

        // ── Real component: HarnessTreePanel ──
        let web = Rect::new(WIN.x + 46.0, PANEL_TOP, 242.0, FOOTER_TOP - PANEL_TOP - 2.0);
        HarnessTreePanel {
            rect: web,
            title: "EXPLORER // NETRUNNER MODULES".into(),
            items: tree_items(),
            agents: vec![
                ("ARCHITECT_AI".into(), "[IDLE]".into(), TokenColor::Cyan),
                ("CODER_BOT".into(), "[PATCHING]".into(), TokenColor::Magenta),
                (
                    "SHADER_VERIFIER".into(),
                    "[RUNNING]".into(),
                    TokenColor::Green,
                ),
            ],
            palette: pal.clone(),
        }
        .render(r, web);

        // ── Real component: HarnessCodeEditor + HarnessAgentPopover ──
        let ed = Rect::new(WIN.x + 296.0, PANEL_TOP, 692.0, 380.0);
        let pop = Rect::new(ed.x + 52.0, ed.y + 200.0, 422.0, 57.0);
        HarnessCodeEditor {
            rect: ed,
            title: "src/shaders/ray_tracer.glsl  ·  Modified".into(),
            lines: code_lines(),
            font_size: 15.5,
            line_height: 13.8,
            palette: pal.clone(),
            popover: Some(HarnessAgentPopover {
                rect: pop,
                title: "AI AGENT PATCH: CHROMATIC ABERRATION REFACTOR  ·  CONFIDENCE: 98%".into(),
                chips: vec![
                    "ACCEPT PATCH".into(),
                    "REGENERATE".into(),
                    "EXPLAIN".into(),
                    "LINT: PASSED".into(),
                ],
                palette: pal.clone(),
            }),
        }
        .render(r, ed);

        // ── Real component: HarnessAiChatDock floating below the editor ──
        let chat = Rect::new(ed.x + 8.0, 504.0, ed.width - 16.0, 204.0);
        HarnessAiChatDock {
            rect: chat,
            title: "AI AGENT // NETRUNNER_ASSIST".into(),
            model: "NETRUNNER-7B · LOCAL".into(),
            online: true,
            messages: vec![
                ChatMessage::user("Refactor the ray tracer with chromatic aberration."),
                ChatMessage::agent(
                    "Patched src/shaders/ray_tracer.glsl — split RGB samples with a ±0.005 UV shift, then mix by u_neon_intensity. The diff is ready above.",
                ),
            ],
            status_line: "1 file changed · +9 −1 · shader preview refreshed".into(),
            input_placeholder: "Ask Netrunner AI or describe a patch...".into(),
            palette: pal.clone(),
        }
        .render(r, chat);

        // ── Display-only right-column views ──
        let rc_x = WIN.x + 998.0;
        let vp = Rect::new(rc_x, PANEL_TOP, 308.0, 262.0);
        LiveShaderViewport {
            area: vp,
            palette: pal.clone(),
        }
        .render(r, vp);
        let graph = Rect::new(rc_x, PANEL_TOP + 265.0, 308.0, 135.0);
        RelationalGraph {
            area: graph,
            palette: pal.clone(),
        }
        .render(r, graph);
        let term = Rect::new(rc_x, PANEL_TOP + 404.0, 308.0, 198.0);
        TerminalPanel {
            area: term,
            palette: pal.clone(),
        }
        .render(r, term);

        // ── Real component: HarnessStatusBar ──
        let foot = Rect::new(
            WIN.x + 1.0,
            FOOTER_TOP,
            WIN.width - 2.0,
            WIN.y + WIN.height - FOOTER_TOP - 1.0,
        );
        HarnessStatusBar {
            rect: foot,
            left: vec![
                StatusRun {
                    text: "BRANCH: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "dev/ray_tracer".into(),
                    color: TokenColor::Text,
                },
                StatusRun {
                    text: "  ·  FPS: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "144".into(),
                    color: TokenColor::Text,
                },
                StatusRun {
                    text: "  ·  VRAM: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "4.8 GB / 16 GB".into(),
                    color: TokenColor::Text,
                },
                StatusRun {
                    text: "  ·  TOKEN RATE: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "18.2k/s".into(),
                    color: TokenColor::Text,
                },
                StatusRun {
                    text: "  ·  BUILD: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "SUCCESS".into(),
                    color: TokenColor::Green,
                },
                StatusRun {
                    text: "  ·  AI AGENT: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "READY".into(),
                    color: TokenColor::Green,
                },
            ],
            right: vec![StatusRun {
                text: "UTF-8  ·  GLSL".into(),
                color: TokenColor::Dim,
            }],
            palette: pal,
        }
        .render(r, foot);

        r.apply_selective_bloom(0.80, 2, 0.22);
    }
}
