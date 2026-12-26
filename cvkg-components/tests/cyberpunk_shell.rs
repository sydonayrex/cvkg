//! Cyberpunk Netrunner IDE shell: reusable 3D cyan-glass chassis, measured
//! non-overlapping row bands, and a real 3D live-shader viewport.
//!
//! This module establishes the shell/alignment/material patterns intended to be
//! abstracted across the other five gamified theme harnesses:
//! - [`ThemedChrome::measured_bands`] derives every row band from `hud_layout`.
//! - 3D beveled backings are drawn in Pass 1; Pass 2 paints opaque calm wells
//!   and places text on `hud_layout::center_y` rails inside those exact bands.
//! - [`ThemedChrome::cyan_glass_mat`] derives thick beveled glass chassis from
//!   `material_3d` physical constants rather than 1px 2D neon outlines.

use super::{beveled_plate, ThemedChrome};
use cvkg_core::{Rect, Renderer, Transform3D};
use glam::{Quat, Vec3};

/// Slightly larger glyph size for the Cyberpunk IDE (~10.2px crisp cap height).
const CYBER_SMALL: f32 = 15.5;

impl ThemedChrome {
    /// Three-column Cyberpunk IDE workspace derived from `body`.
    fn cyber_columns(&self, body: Rect) -> (Rect, Rect, Rect, Rect) {
        let rail = Rect::new(body.x, body.y, 24.0, body.height);
        let explorer = Rect::new(body.x + 28.0, body.y, 142.0, body.height);
        let editor = Rect::new(body.x + 176.0, body.y, 422.0, body.height);
        let right = Rect::new(body.x + 604.0, body.y, 232.0, body.height);
        (rail, explorer, editor, right)
    }

    /// Thick beveled cyan-glass shell with dark recessed well. Both passes
    /// anchor to these identical rects so no 3D bevel can cross a text line.
    fn cyber_shell_3d(&self, r: &mut dyn Renderer, rect: Rect, z: f32, bevel: f32) -> Rect {
        let shadow = self.mat_variant([0.004, 0.010, 0.016, 1.0], 0.0, 0.95, [0.0; 3]);
        self.plate3d(
            r,
            Rect::new(rect.x + 3.0, rect.y + 4.0, rect.width, rect.height),
            z - 6.0,
            5.0,
            2.0,
            &shadow,
        );
        let glass = self.cyan_glass_mat(1.42, 0.06);
        let recess = self.mat_variant([0.025, 0.045, 0.065, 1.0], 0.10, 0.60, [0.0; 3]);
        // Distinct, strictly increasing front Z per layer (outer 14, recess 15.5,
        // caustic 19) prevents z-fighting moire on overlapping bevel plates.
        self.plate3d(r, rect, z, 14.0, bevel, &glass);
        let inset = Rect::new(
            rect.x + bevel,
            rect.y + bevel,
            rect.width - bevel * 2.0,
            rect.height - bevel * 2.0,
        );
        self.plate3d(r, inset, z + 5.5, 6.0, 2.5, &recess);
        // Soft caustic sweep along the upper glass rim, never over content.
        let sweep = self.cyan_glass_mat(1.70, 0.10);
        self.bar3d(
            r,
            Rect::new(rect.x + bevel, rect.y + 2.0, rect.width - bevel * 2.0, 2.5),
            z + 12.0,
            &sweep,
        );
        inset
    }

    /// Soft volumetric cyan glow along the top chassis edge, matching the
    /// reference's luminous glass header without hard 1px pink outlines.
    pub(super) fn cyber_top_glow_2d(&self, r: &mut dyn Renderer, frame: Rect) {
        let c = self.chrome_accent();
        let p = &self.palette.primary;
        // Wide, soft low-alpha caustic halo sweeping down from the top chassis
        // edge: overlapping ellipses give smooth volumetric falloff instead of
        // hard-edged horizontal scan stripes.
        for i in 0..7 {
            let inset = 6.0 + i as f32 * 14.0;
            let alpha = 0.012 + (6 - i) as f32 * 0.004;
            r.fill_ellipse(
                Rect::new(
                    frame.x + inset,
                    frame.y - 16.0 + i as f32 * 4.0,
                    frame.width - inset * 2.0,
                    44.0 + i as f32 * 7.0,
                ),
                [c[0], c[1], c[2], alpha],
            );
        }
        // Soft elliptical top sweep and corner glass bloom (volumetric falloff).
        r.fill_ellipse(
            Rect::new(frame.x - 30.0, frame.y - 26.0, frame.width + 60.0, 62.0),
            [c[0], c[1], c[2], 0.030],
        );
        r.fill_ellipse(
            Rect::new(frame.x + frame.width * 0.16, frame.y - 18.0, frame.width * 0.68, 40.0),
            [c[0], c[1], c[2], 0.035],
        );
        for (cx, cy) in [
            (frame.x + 6.0, frame.y + 6.0),
            (frame.x + frame.width - 6.0, frame.y + 6.0),
            (frame.x + 6.0, frame.y + frame.height - 6.0),
            (frame.x + frame.width - 6.0, frame.y + frame.height - 6.0),
        ] {
            for (rad, alpha) in [(34.0_f32, 0.018_f32), (22.0, 0.026), (12.0, 0.040)] {
                r.fill_ellipse(
                    Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0),
                    [c[0], c[1], c[2], alpha],
                );
            }
        }
        r.fill_rect(
            Rect::new(frame.x + 12.0, frame.y + 2.0, frame.width - 24.0, 1.5),
            [c[0], c[1], c[2], 0.55],
        );
        // A restrained magenta highlight confined to the header accent mark.
        r.fill_rect(
            Rect::new(frame.x + 160.0, frame.y + 6.0, 54.0, 2.0),
            [p.r, p.g, p.b, 0.55],
        );
    }

    /// Dark opaque label backing inside a measured band with a subtle cyan rail.
    fn cyber_row_backing(&self, r: &mut dyn Renderer, rect: Rect, active: bool) {
        r.fill_rect(rect, self.bg());
        if active {
            let c = self.chrome_accent();
            r.fill_rect(Rect::new(rect.x, rect.y, 2.0, rect.height), [c[0], c[1], c[2], 0.95]);
        }
    }

    fn cyber_label(&self, r: &mut dyn Renderer, text: &str, rect: Rect, color: [f32; 4], size: f32) {
        let baseline = super::hud_layout::center_y(rect, size);
        r.draw_text_raw(text, rect.x, baseline, size, color);
    }

    // ── Pass 1: 3D shells and live shader viewport ───────────────────────────

    pub(super) fn render_cyberpunk_3d(&self, r: &mut dyn Renderer, body: Rect) {
        let (_rail, explorer, editor, right) = self.cyber_columns(body);
        // Panel heights are reserved so the terminal/footer never overlap code.
        let explorer_panel = Rect::new(explorer.x, body.y + 26.0, explorer.width, body.height - 26.0);
        let editor_panel = Rect::new(editor.x, body.y + 26.0, editor.width, body.height - 26.0);
        let vp_panel = Rect::new(right.x, body.y + 26.0, right.width, 178.0);
        let graph_panel = Rect::new(right.x, body.y + 208.0, right.width, 100.0);
        let insp_panel = Rect::new(
            right.x,
            body.y + 312.0,
            right.width,
            body.height - 312.0,
        );

        let e = self.cyber_shell_3d(r, explorer_panel, 7.0, 5.0);
        let c = self.cyber_shell_3d(r, editor_panel, 7.0, 5.0);
        let v = self.cyber_shell_3d(r, vp_panel, 7.0, 5.0);
        let g = self.cyber_shell_3d(r, graph_panel, 7.0, 4.0);
        let i = self.cyber_shell_3d(r, insp_panel, 7.0, 4.0);

        // Reserved 3D row backings for the explorer tree (exact measured bands).
        let tree_y = ThemedChrome::measured_bands(e.y + 28.0, 18.0, 20.0, 13);
        let key = self.cyan_glass_mat(0.52, 0.015);
        for (idx, y) in tree_y.iter().enumerate() {
            if idx == 4 {
                // Selected file gets a lit cyan-glass backing.
                self.bar3d(
                    r,
                    Rect::new(e.x + 4.0, *y, e.width - 8.0, 18.0),
                    19.0,
                    &self.cyan_glass_mat(0.95, 0.06),
                );
            } else {
                self.bar3d(r, Rect::new(e.x + 4.0, *y, e.width - 8.0, 18.0), 17.0, &key);
            }
        }

        // Active code line diff highlight and floating AI patch card backing.
        let code_y = ThemedChrome::measured_bands(c.y + 26.0, 18.0, 20.0, 10);
        for idx in [1, 2, 3, 4] {
            self.bar3d(
                r,
                Rect::new(c.x + 30.0, code_y[idx], c.width - 34.0, 18.0),
                17.0,
                &self.cyan_glass_mat(0.48, 0.015),
            );
        }
        // AI agent patch card: its own measured band below code, not overlapping it.
        let patch = Rect::new(c.x + 28.0, c.y + 228.0, c.width - 34.0, 54.0);
        self.plate3d(r, patch, 20.0, 9.0, 4.0, &self.cyan_glass_mat(1.25, 0.08));
        self.plate3d(
            r,
            Rect::new(patch.x + 2.0, patch.y + 2.0, patch.width - 4.0, patch.height - 4.0),
            24.0,
            4.0,
            2.0,
            &self.mat_variant([0.030, 0.060, 0.085, 1.0], 0.10, 0.58, [0.0; 3]),
        );

        // Terminal well backing.
        self.plate3d(
            r,
            Rect::new(c.x + 6.0, c.y + 296.0, c.width - 12.0, c.height - 302.0),
            16.0,
            8.0,
            3.0,
            &self.cyan_glass_mat(0.62, 0.02),
        );

        // Right column 3D node graph tiles and inspector rails.
        let node = self.cyan_glass_mat(0.90, 0.04);
        for (dx, dy) in [(14.0, 18.0), (96.0, 40.0), (150.0, 18.0), (54.0, 62.0)] {
            self.plate3d(
                r,
                Rect::new(g.x + dx, g.y + dy, 58.0, 16.0),
                18.0,
                5.0,
                2.0,
                &node,
            );
        }
        let insp_y = ThemedChrome::measured_bands(i.y + 24.0, 16.0, 18.0, 4);
        for y in &insp_y {
            self.bar3d(r, Rect::new(i.x + 4.0, *y, i.width - 8.0, 16.0), 17.0, &key);
        }

        self.cyber_shader_viewport_3d(r, v);
    }

    /// 3D live-shader viewport: foreshortened perspective wireframe terrain plus
    /// two luminous orbiting ribbons, drawn in the shared orthographic Z-space
    /// so the headless depth buffer stays coherent with the surrounding shells.
    fn cyber_shader_viewport_3d(&self, r: &mut dyn Renderer, v: Rect) {
        let cx = v.x + v.width * 0.5;
        let cy = v.y + v.height * 0.5;
        let grid_cyan = self.mat_variant([0.16, 0.62, 0.78, 1.0], 0.12, 0.22, [0.03, 0.16, 0.22]);
        let ribbon_cyan = self.mat_variant([0.22, 0.92, 1.0, 1.0], 0.18, 0.12, [0.12, 0.55, 0.68]);
        let ribbon_magenta = self.accent_mat(0.95);

        // Projective homography for a receding terrain plane: far rows compress
        // toward the horizon while near rows spread out and sit closer in Z.
        let project = |u: f32, vv: f32| -> (f32, f32, f32) {
            let persp = 1.0 / (1.0 + vv * 1.15);
            let horizon = cy - 34.0;
            let bottom = cy + 64.0;
            let sx = cx + u * 105.0 * persp;
            let sy = horizon + (bottom - horizon) * persp;
            let wave = 6.0 * (u * 3.4).sin() * (vv * 4.2).cos();
            (sx, sy + wave * persp, 42.0 - vv * 16.0 + wave * 0.12)
        };
        let cols = 8;
        let rows = 6;
        for j in 0..rows {
            let vv = j as f32 / (rows - 1) as f32;
            let persp = 1.0 / (1.0 + vv * 1.15);
            for k in 1..cols {
                let ua = (k - 1) as f32 / (cols - 1) as f32 * 2.0 - 1.0;
                let ub = k as f32 / (cols - 1) as f32 * 2.0 - 1.0;
                let (xa, ya, za) = project(ua, vv);
                let (xb, yb, zb) = project(ub, vv);
                let len = ((xb - xa).powi(2) + (yb - ya).powi(2)).sqrt() + 1.0;
                let seg = beveled_plate(len, 1.6 * persp, 1.4, 0.4);
                r.draw_mesh_3d(
                    &seg,
                    &grid_cyan,
                    &Transform3D {
                        position: Vec3::new((xa + xb) * 0.5, (ya + yb) * 0.5, (za + zb) * 0.5),
                        rotation: Quat::from_rotation_z((yb - ya).atan2(xb - xa)),
                        scale: Vec3::ONE,
                    },
                );
            }
        }
        for k in 0..cols {
            let uu = k as f32 / (cols - 1) as f32 * 2.0 - 1.0;
            for j in 1..rows {
                let va = (j - 1) as f32 / (rows - 1) as f32;
                let vb = j as f32 / (rows - 1) as f32;
                let persp = 1.0 / (1.0 + vb * 1.15);
                let (xa, ya, za) = project(uu, va);
                let (xb, yb, zb) = project(uu, vb);
                let len = ((xb - xa).powi(2) + (yb - ya).powi(2)).sqrt() + 1.0;
                let seg = beveled_plate(len, 1.6 * persp, 1.4, 0.4);
                r.draw_mesh_3d(
                    &seg,
                    &grid_cyan,
                    &Transform3D {
                        position: Vec3::new((xa + xb) * 0.5, (ya + yb) * 0.5, (za + zb) * 0.5),
                        rotation: Quat::from_rotation_z((yb - ya).atan2(xb - xa)),
                        scale: Vec3::ONE,
                    },
                );
            }
        }

        // Two luminous orbiting ribbons with real front/back Z ordering and
        // soft bloom underlays; cyan is structural, magenta is accent.
        for (rx, ry, tilt, core, bloom_gain) in [
            (76.0_f32, 36.0_f32, 0.32_f32, &ribbon_cyan, 0.28_f32),
            (58.0, 26.0, -0.42, &ribbon_magenta, 0.20),
        ] {
            let segments = 28;
            let step = std::f32::consts::TAU / segments as f32;
            for i in 0..segments {
                let a = i as f32 * step;
                let b = a + step;
                let ax = rx * a.cos() * tilt.cos() - ry * a.sin() * tilt.sin();
                let ay = rx * a.cos() * tilt.sin() + ry * a.sin() * tilt.cos();
                let bx = rx * b.cos() * tilt.cos() - ry * b.sin() * tilt.sin();
                let by = rx * b.cos() * tilt.sin() + ry * b.sin() * tilt.cos();
                // Elliptical tilt compresses vertical extent and gives depth.
                let ay = ay * 0.72;
                let by = by * 0.72;
                let az = 66.0 + 26.0 * a.sin();
                let bz = 66.0 + 26.0 * b.sin();
                let len = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt() + 2.0;
                let angle = (by - ay).atan2(bx - ax);
                let seg = beveled_plate(len, 3.4, 2.4, 1.0);
                let pos = Vec3::new(cx + (ax + bx) * 0.5, cy - 10.0 + (ay + by) * 0.5, (az + bz) * 0.5);
                r.draw_mesh_3d(
                    &seg,
                    &self.fresnel_glass(bloom_gain, 0.06),
                    &Transform3D {
                        position: pos - Vec3::new(0.0, 0.0, 2.0),
                        rotation: Quat::from_rotation_z(angle),
                        scale: Vec3::new(1.05, 3.0, 1.0),
                    },
                );
                r.draw_mesh_3d(
                    &seg,
                    core,
                    &Transform3D {
                        position: pos,
                        rotation: Quat::from_rotation_z(angle),
                        scale: Vec3::ONE,
                    },
                );
            }
        }
    }

    // ── Pass 2: opaque text rails and restrained 2D accents ──────────────────

    pub(super) fn render_cyberpunk_2d(&self, r: &mut dyn Renderer, body: Rect) {
        let (rail, explorer, editor, right) = self.cyber_columns(body);
        let c = self.chrome_accent();
        let dim = self.text_dim();
        let p = &self.palette.primary;

        // Activity rail: five evenly spaced, measured icon cells with centered
        // vector glyphs (font-independent) instead of stray floating characters.
        r.fill_rect(rail, self.bg());
        let cell_h = 34.0;
        let cell_y = ThemedChrome::measured_bands(body.y + 32.0, 26.0, cell_h, 5);
        let rail_cx = rail.x + rail.width * 0.5;
        for (i, y) in cell_y.iter().enumerate() {
            let cell = Rect::new(rail.x + 2.0, *y, rail.width - 4.0, 26.0);
            let col = if i == 0 { c } else { dim };
            if i == 0 {
                r.fill_rect(cell, [c[0], c[1], c[2], 0.14]);
                r.fill_rect(Rect::new(cell.x, cell.y, 2.0, cell.height), [c[0], c[1], c[2], 0.95]);
            }
            let cy = cell.y + cell.height * 0.5;
            match i {
                // Files / menu: three horizontal rules.
                0 => {
                    for dy in [-5.0, 0.0, 5.0] {
                        r.draw_line(rail_cx - 6.0, cy + dy, rail_cx + 6.0, cy + dy, col, 1.5);
                    }
                }
                // Search: lens + handle.
                1 => {
                    r.stroke_ellipse(
                        Rect::new(rail_cx - 5.5, cy - 5.5, 11.0, 11.0),
                        col,
                        1.4,
                    );
                    r.draw_line(rail_cx + 3.5, cy + 3.5, rail_cx + 7.0, cy + 7.0, col, 1.4);
                }
                // Branch: three nodes with connectors.
                2 => {
                    r.draw_line(rail_cx, cy - 5.0, rail_cx, cy + 5.0, col, 1.2);
                    r.draw_line(rail_cx, cy - 2.0, rail_cx + 5.0, cy - 5.0, col, 1.2);
                    for (dx, dy) in [(0.0, -6.0), (0.0, 6.0), (6.0, -6.0)] {
                        r.fill_ellipse(
                            Rect::new(rail_cx + dx - 1.8, cy + dy - 1.8, 3.6, 3.6),
                            col,
                        );
                    }
                }
                // Split panes: 2x2 grid.
                3 => {
                    for (dx, dy) in [(-6.0, -5.0), (1.0, -5.0), (-6.0, 2.0), (1.0, 2.0)] {
                        r.stroke_rect(
                            Rect::new(rail_cx + dx, cy + dy, 5.0, 5.0),
                            col,
                            1.2,
                        );
                    }
                }
                // Settings: nested gear rings.
                _ => {
                    r.stroke_ellipse(
                        Rect::new(rail_cx - 6.0, cy - 6.0, 12.0, 12.0),
                        col,
                        1.3,
                    );
                    r.fill_ellipse(
                        Rect::new(rail_cx - 2.0, cy - 2.0, 4.0, 4.0),
                        col,
                    );
                }
            }
        }

        // Tab row above the three columns.
        let tabs = ["renderer.glsl", "index.ts", "neuro_net.glsl"];
        for (i, tab) in tabs.iter().enumerate() {
            let x = editor.x + 4.0 + i as f32 * 116.0;
            let rect = Rect::new(x, body.y + 2.0, 110.0, 20.0);
            r.fill_rect(rect, self.bg());
            r.fill_rect(
                Rect::new(rect.x, rect.y + rect.height - 1.0, rect.width, 1.0),
                if i == 0 { c } else { self.border() },
            );
            self.cyber_label(r, tab, Rect::new(rect.x + 6.0, rect.y, rect.width - 10.0, 19.0), self.text(), CYBER_SMALL);
        }

        // ── Explorer / file tree ──
        let ew = explorer.width;
        let eh = body.height - 26.0;
        let e = Rect::new(explorer.x + 5.0, body.y + 31.0, ew - 10.0, eh - 10.0);
        let ex = e.x;
        let ew_in = e.width;
        self.cyber_label(
            r,
            "EXPLORER / MODULES",
            Rect::new(ex + 6.0, e.y + 2.0, ew_in - 12.0, 20.0),
            c,
            CYBER_SMALL,
        );
        r.fill_rect(Rect::new(ex + 4.0, e.y + 24.0, ew_in - 8.0, 1.0), self.border());
        let tree = [
            "NETRUNNER_CORE",
            "  src/",
            "    shaders/",
            "      post_fx.glsl",
            "      ray_tracer.glsl",
            "      particle_sim.glsl",
            "  modules/",
            "    ice_breaker.ts",
            "    decrypt_daemon.ts",
            "  tests/",
            "    shader.test.ts",
            "  config.json",
            "  package.json",
        ];
        let tree_y = ThemedChrome::measured_bands(e.y + 28.0, 18.0, 20.0, tree.len());
        for (i, (name, y)) in tree.iter().zip(tree_y.iter()).enumerate() {
            let row = Rect::new(ex + 4.0, *y, ew_in - 8.0, 18.0);
            self.cyber_row_backing(r, row, i == 4);
            self.cyber_label(
                r,
                name,
                Rect::new(row.x + 6.0, row.y, row.width - 10.0, 18.0),
                if i == 4 { c } else { self.text() },
                CYBER_SMALL,
            );
        }
        let agents_y = e.y + e.height - 72.0;
        r.fill_rect(Rect::new(ex + 4.0, agents_y, ew_in - 8.0, 1.0), self.border());
        self.cyber_label(
            r,
            "ACTIVE AGENTS",
            Rect::new(ex + 6.0, agents_y + 4.0, ew_in - 12.0, 18.0),
            c,
            CYBER_SMALL,
        );
        for (i, (name, state)) in [
            ("ARCH_AI", "IDLE"),
            ("CODER_BOT", "PATCH"),
            ("VERIFIER", "RUN"),
        ]
        .iter()
        .enumerate()
        {
            let y = agents_y + 24.0 + i as f32 * 16.0;
            let row = Rect::new(ex + 4.0, y, ew_in - 8.0, 15.0);
            self.cyber_row_backing(r, row, false);
            // Right-align the state inside a measured cell, then shrink the
            // name to fit the remaining width with a 6px gutter.
            let state_cell = Rect::new(row.x + row.width - 52.0, row.y, 48.0, row.height);
            let state_size = 12.5;
            let sx = super::hud_layout::right_x(r, state_cell, state, state_size, 4.0);
            r.draw_text_raw(
                state,
                sx,
                super::hud_layout::center_y(state_cell, state_size),
                state_size,
                if i == 1 { [p.r, p.g, p.b, 1.0] } else { dim },
            );
            let name_size = 12.5;
            let max_name = state_cell.x - (row.x + 6.0) - 6.0;
            let mut display = *name;
            while r.measure_text(display, name_size).0 > max_name && display.len() > 3 {
                display = &display[..display.len() - 1];
            }
            self.cyber_label(
                r,
                display,
                Rect::new(row.x + 6.0, row.y, max_name, row.height),
                self.text(),
                name_size,
            );
        }

        // ── Code editor + terminal ──
        let cw = editor.width;
        let ch = body.height - 26.0;
        let ed = Rect::new(editor.x + 5.0, body.y + 31.0, cw - 10.0, ch - 10.0);
        let cx0 = ed.x;
        let cw_in = ed.width;
        self.cyber_label(
            r,
            "src/shaders/ray_tracer.glsl  [Modified]",
            Rect::new(cx0 + 6.0, ed.y + 2.0, cw_in - 12.0, 20.0),
            c,
            CYBER_SMALL,
        );
        r.fill_rect(Rect::new(cx0 + 4.0, ed.y + 24.0, cw_in - 8.0, 1.0), self.border());

        let code = [
            ("12", "void main() {", ""),
            ("13", "  vec2 uv = gl_FragCoord.xy / u_resolution.xy;", ""),
            ("14", "  vec3 baseColor = texture(u_texture, uv).rgb;", "-"),
            ("15", "  vec3 chromatic = vec3(", "+"),
            ("16", "    texture(u_tex, uv + vec2(u_shift, 0.0)).r,", "+"),
            ("17", "    texture(u_tex, uv).g,", "+"),
            ("18", "    texture(u_tex, uv - vec2(u_shift, 0.0)).b", "+"),
            ("25", "  return result(u_tex, fragColor.prequest);", ""),
            ("26", "}", ""),
            ("27", "", ""),
        ];
        let code_y = ThemedChrome::measured_bands(ed.y + 26.0, 18.0, 20.0, code.len());
        for (i, ((num, line, diff), y)) in code.iter().zip(code_y.iter()).enumerate() {
            let row = Rect::new(cx0 + 4.0, *y, cw_in - 8.0, 18.0);
            if !diff.is_empty() {
                self.cyber_row_backing(r, row, true);
                let sign = Rect::new(row.x + 28.0, row.y, 12.0, 18.0);
                self.cyber_label(
                    r,
                    diff,
                    sign,
                    if *diff == "+" { self.rgba(&self.palette.success, 1.0) } else { self.rgba(&self.palette.error, 1.0) },
                    CYBER_SMALL,
                );
            } else {
                r.fill_rect(row, self.bg());
            }
            self.cyber_label(r, num, Rect::new(row.x + 4.0, row.y, 22.0, 18.0), dim, CYBER_SMALL);
            self.cyber_label(
                r,
                line,
                Rect::new(row.x + 40.0, row.y, row.width - 44.0, 18.0),
                if *diff == "+" { c } else { self.text() },
                CYBER_SMALL,
            );
            let _ = i;
        }

        // AI AGENT PATCH card in its own band between code and terminal.
        let patch = Rect::new(cx0 + 32.0, ed.y + 228.0, cw_in - 38.0, 54.0);
        self.cyber_label(
            r,
            "AI AGENT PATCH: CHROMATIC ABERRATION  |  CONFIDENCE 98%",
            Rect::new(patch.x + 10.0, patch.y + 4.0, patch.width - 20.0, 20.0),
            c,
            CYBER_SMALL,
        );
        for (i, action) in ["ACCEPT PATCH", "REGENERATE", "LINT PASSED"].iter().enumerate() {
            let chip = Rect::new(patch.x + 10.0 + i as f32 * 118.0, patch.y + 28.0, 110.0, 20.0);
            r.fill_rect(chip, self.bg());
            r.fill_rect(
                Rect::new(chip.x, chip.y, chip.width, 1.0),
                if i == 2 { self.rgba(&self.palette.success, 0.9) } else { c },
            );
            self.cyber_label(
                r,
                action,
                Rect::new(chip.x + 4.0, chip.y, chip.width - 8.0, 20.0),
                if i == 2 { self.rgba(&self.palette.success, 1.0) } else { self.text() },
                CYBER_SMALL,
            );
        }

        // Terminal // Test runner.
        let term_y = ed.y + 296.0;
        let term_h = ed.height - 302.0;
        r.fill_rect(Rect::new(cx0 + 6.0, term_y + 4.0, cw_in - 12.0, term_h - 8.0), self.bg());
        self.cyber_label(
            r,
            "TERMINAL // TEST RUNNER",
            Rect::new(cx0 + 14.0, term_y + 2.0, cw_in - 28.0, 20.0),
            c,
            CYBER_SMALL,
        );
        r.fill_rect(Rect::new(cx0 + 8.0, term_y + 24.0, cw_in - 16.0, 1.0), self.border());
        for (i, line) in [
            "$ npm run test:shaders",
            "PASS  src/shaders/ray_tracer.test.ts  (2.41s)",
            "Tests: 3 passed, 3 total  |  BUILD SUCCESS",
        ]
        .iter()
        .enumerate()
        {
            self.cyber_label(
                r,
                line,
                Rect::new(cx0 + 14.0, term_y + 28.0 + i as f32 * 18.0, cw_in - 28.0, 18.0),
                if i == 0 { c } else { self.text() },
                CYBER_SMALL,
            );
        }

        // ── Right column: shader viewport overlay, graph, inspector ──
        let rw = right.width;
        let rx = right.x + 5.0;
        let rw_in = rw - 10.0;
        let vy = body.y + 31.0;
        self.cyber_label(
            r,
            "LIVE SHADER VIEWPORT",
            Rect::new(rx + 6.0, vy + 2.0, rw_in - 12.0, 20.0),
            c,
            CYBER_SMALL,
        );
        // Volumetric cyan glow falloff around the orbiting ribbons.
        let vp = Rect::new(rx + 4.0, vy + 24.0, rw_in - 8.0, 148.0);
        let cx = vp.x + vp.width * 0.5;
        let cy = vp.y + vp.height * 0.5;
        for (rad_x, rad_y, alpha) in [
            (78.0_f32, 56.0_f32, 0.05_f32),
            (60.0, 44.0, 0.06),
            (42.0, 30.0, 0.08),
        ] {
            r.fill_ellipse(
                Rect::new(cx - rad_x, cy - rad_y, rad_x * 2.0, rad_y * 2.0),
                [c[0], c[1], c[2], alpha],
            );
        }
        r.fill_rect(Rect::new(vp.x + 6.0, vp.y + 4.0, 134.0, 16.0), self.bg());
        self.cyber_label(
            r,
            "FPS: 144  RES: 1080p  DRAW: 12",
            Rect::new(vp.x + 10.0, vp.y + 4.0, 130.0, 16.0),
            self.text(),
            CYBER_SMALL,
        );

        // Relational data structure graph.
        let gy = body.y + 213.0;
        self.cyber_label(
            r,
            "RELATIONAL DATA STRUCTURE",
            Rect::new(rx + 6.0, gy + 2.0, rw_in - 12.0, 18.0),
            c,
            CYBER_SMALL,
        );
        // Measured non-overlapping node bands (2 rows x 2 columns).
        for (dx, dy, label) in [
            (8.0, 24.0, "u_texture"),
            (120.0, 24.0, "fragColor"),
            (8.0, 52.0, "chromatic_shift"),
            (120.0, 52.0, "post_fx.glsl"),
        ] {
            let node = Rect::new(rx + dx, gy + dy, 90.0, 18.0);
            r.fill_rect(node, self.bg());
            r.fill_rect(Rect::new(node.x, node.y, 2.0, node.height), [p.r, p.g, p.b, 0.85]);
            self.cyber_label(r, label, Rect::new(node.x + 5.0, node.y, node.width - 8.0, 18.0), self.text(), CYBER_SMALL);
        }
        r.draw_line(rx + 98.0, gy + 33.0, rx + 120.0, gy + 33.0, c, 1.0);
        r.draw_line(rx + 98.0, gy + 61.0, rx + 120.0, gy + 61.0, c, 1.0);

        // AST / uniform inspector.
        let iy = body.y + 317.0;
        self.cyber_label(
            r,
            "AST / UNIFORM INSPECTOR",
            Rect::new(rx + 6.0, iy + 2.0, rw_in - 12.0, 18.0),
            c,
            CYBER_SMALL,
        );
        for (i, uniform) in [
            "uniform sampler2D u_texture",
            "uniform float u_aberration",
            "uniform float u_intensity",
            "out vec4 fragColor",
        ]
        .iter()
        .enumerate()
        {
            let y = iy + 24.0 + i as f32 * 18.0;
            let row = Rect::new(rx + 4.0, y, rw_in - 8.0, 17.0);
            r.fill_rect(row, self.bg());
            self.cyber_label(r, uniform, Rect::new(row.x + 6.0, row.y, row.width - 10.0, 17.0), self.text(), CYBER_SMALL);
        }
    }
}
