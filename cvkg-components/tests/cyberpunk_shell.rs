//! Reference-matched Cyberpunk Netrunner IDE frame (1344x756 design space).
//!
//! Composes the full harness in the reference image's structure: 56px liquid
//! glass header (emblem, title, cyan/magenta accent bars, search field with
//! keycap, window controls), integrated tab/status row, activity rail,
//! explorer tree with active agents dock, code editor with inline diff and a
//! floating AI-agent patch popover, terminal test runner, a 3D live shader
//! viewport (wireframe sphere, orbital ribbons, wavy terrain with caustics),
//! relational data-structure graph, AST/uniform inspector, and status footer.

use super::{hud_layout, ThemedChrome};
use cvkg_core::{Rect, Renderer};

// ── Reference palette tokens (sRGB floats) ────────────────────────────────
const C_CANVAS: [f32; 4] = [0.039, 0.094, 0.137, 1.0]; // #0a1823 outer backdrop
const C_WINDOW: [f32; 4] = [0.090, 0.220, 0.247, 1.0]; // #17383f header glass
const C_TABROW: [f32; 4] = [0.098, 0.247, 0.278, 1.0]; // #193f47 tab strip
const C_PANEL: [f32; 4] = [0.070, 0.118, 0.157, 1.0]; // #121e28 panel body
const C_PANEL_DEEP: [f32; 4] = [0.065, 0.110, 0.148, 1.0]; // terminal / ast body
const C_HEAD_STRIP: [f32; 4] = [0.118, 0.176, 0.232, 1.0]; // #1e2d3b panel header
const C_BORDER: [f32; 4] = [0.165, 0.302, 0.365, 1.0]; // #2a4d5d panel hairline
const C_BORDER_HI: [f32; 4] = [0.29, 0.62, 0.70, 1.0];
const C_CYAN: [f32; 4] = [0.34, 0.86, 0.92, 1.0]; // #57dceb primary accent
const C_CYAN_HOT: [f32; 4] = [0.64, 0.97, 1.0, 1.0];
const C_MAGENTA: [f32; 4] = [0.82, 0.38, 0.86, 1.0]; // #d161db secondary accent
const C_MAGENTA_HOT: [f32; 4] = [0.97, 0.56, 1.0, 1.0];
const C_GREEN: [f32; 4] = [0.46, 0.86, 0.58, 1.0];
const C_AMBER: [f32; 4] = [0.95, 0.76, 0.46, 1.0];
const C_TEXT: [f32; 4] = [0.90, 0.94, 0.96, 1.0];
const C_TEXT_DIM: [f32; 4] = [0.58, 0.70, 0.74, 1.0];
const C_MUTED: [f32; 4] = [0.42, 0.54, 0.59, 1.0];
const C_FOOTER: [f32; 4] = [0.116, 0.300, 0.342, 1.0]; // #1d4d57 footer rail

const DIFF_ADD_BG: [f32; 4] = [0.106, 0.247, 0.204, 1.0]; // dark green wash
const DIFF_DEL_BG: [f32; 4] = [0.235, 0.130, 0.157, 1.0]; // dark red wash
const DIFF_ADD_TXT: [f32; 4] = [0.72, 0.94, 0.80, 1.0];
const DIFF_DEL_TXT: [f32; 4] = [0.94, 0.72, 0.74, 1.0];
const DIFF_ADD_GUTTER: [f32; 4] = [0.24, 0.72, 0.46, 1.0];
const DIFF_DEL_GUTTER: [f32; 4] = [0.82, 0.36, 0.40, 1.0];
const LINE_NUM: [f32; 4] = [0.42, 0.56, 0.60, 1.0];

const KW: [f32; 4] = [0.42, 0.86, 0.92, 1.0]; // void / return / function
const TYP: [f32; 4] = [0.55, 0.90, 0.96, 1.0]; // vec2 / vec3 / vec4 / float
const FN: [f32; 4] = [0.62, 0.84, 0.98, 1.0]; // function calls
const NUM: [f32; 4] = [0.93, 0.78, 0.52, 1.0]; // numeric literals
const PUNCT: [f32; 4] = [0.60, 0.72, 0.76, 1.0]; // punctuation

// Geometry (design space = reference image 1344x756).
const WIN: Rect = Rect { x: 14.0, y: 14.0, width: 1316.0, height: 730.0 };
const HEADER_BOTTOM: f32 = 70.0;
const TABROW_BOTTOM: f32 = 104.0;
const PANEL_TOP: f32 = 106.0;
const FOOTER_TOP: f32 = 722.0;

fn rx(r: Rect) -> Rect {
    r
}

/// Shape text runs (each with its own color) into one exact-width layout.
fn shape_runs(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    size: f32,
) -> Option<cvkg_runic_text::ShapedText> {
    let family = cvkg_runic_text::effective_default_family();
    let mut spans = Vec::with_capacity(runs.len());
    let mut offset = 0usize;
    for (text, col) in runs {
        if text.is_empty() {
            continue;
        }
        let mut st = cvkg_runic_text::TextStyle::new(&family, size);
        st.color = [
            (col[0].clamp(0.0, 1.0) * 255.0) as u8,
            (col[1].clamp(0.0, 1.0) * 255.0) as u8,
            (col[2].clamp(0.0, 1.0) * 255.0) as u8,
            (col[3].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        spans.push(cvkg_runic_text::TextSpan::at(text, st, offset));
        offset += text.len();
    }
    r.shape_rich_text(
        &spans,
        None,
        cvkg_runic_text::TextAlign::Start,
        cvkg_runic_text::TextOverflow::Visible,
    )
}

impl ThemedChrome {
    // ── text helpers: shaped text with exact measured widths ─────────────
    fn c_runs(
        &self,
        r: &mut dyn Renderer,
        runs: &[(&str, [f32; 4])],
        x: f32,
        top: f32,
        size: f32,
    ) -> f32 {
        if let Some(shaped) = shape_runs(r, runs, size) {
            let w = shaped.width;
            r.draw_shaped_text(&shaped, x.round(), hud_layout::baseline(top, size).round());
            w
        } else {
            0.0
        }
    }

    fn c_text(
        &self,
        r: &mut dyn Renderer,
        s: &str,
        x: f32,
        top: f32,
        size: f32,
        color: [f32; 4],
    ) -> f32 {
        self.c_runs(r, &[(s, color)], x, top, size)
    }

    fn c_text_c(
        &self,
        r: &mut dyn Renderer,
        s: &str,
        cx: f32,
        cy: f32,
        size: f32,
        color: [f32; 4],
    ) {
        if let Some(shaped) = shape_runs(r, &[(s, color)], size) {
            let w = shaped.width;
            let top = cy - size * 0.5;
            r.draw_shaped_text(&shaped, (cx - w * 0.5).round(), hud_layout::baseline(top, size).round());
        }
    }

    fn c_text_r(
        &self,
        r: &mut dyn Renderer,
        s: &str,
        right: f32,
        top: f32,
        size: f32,
        color: [f32; 4],
    ) {
        if let Some(shaped) = shape_runs(r, &[(s, color)], size) {
            let w = shaped.width;
            r.draw_shaped_text(&shaped, (right - w).round(), hud_layout::baseline(top, size).round());
        }
    }

    /// Panel body with hairline border and optional header strip.
    fn c_panel(&self, r: &mut dyn Renderer, rect: Rect, header_h: f32, body: [f32; 4]) {
        r.fill_rounded_rect(rect, 6.0, body);
        if header_h > 0.0 {
            let head = Rect::new(rect.x, rect.y, rect.width, header_h);
            r.fill_rounded_rect(head, 6.0, C_HEAD_STRIP);
            r.fill_rect(
                Rect::new(rect.x, rect.y + header_h - 6.0, rect.width, 6.0),
                C_HEAD_STRIP,
            );
            r.fill_rect(
                Rect::new(rect.x + 1.0, rect.y + header_h, rect.width - 2.0, 1.0),
                C_BORDER,
            );
        }
        r.stroke_rounded_rect(rect, 6.0, C_BORDER, 1.0);
    }

    /// Small file icon (document glyph) for tabs / tree rows.
    fn c_doc_icon(&self, r: &mut dyn Renderer, x: f32, cy: f32, color: [f32; 4]) {
        let body = Rect::new(x, cy - 5.0, 8.0, 10.0);
        r.stroke_rect(body, color, 1.0);
        r.fill_rect(Rect::new(x + 2.0, cy - 2.5, 4.0, 0.9), color);
        r.fill_rect(Rect::new(x + 2.0, cy + 0.5, 4.0, 0.9), color);
    }

    fn c_folder_icon(&self, r: &mut dyn Renderer, x: f32, cy: f32, color: [f32; 4]) {
        r.fill_rect(Rect::new(x, cy - 4.0, 8.0, 2.0), color);
        r.fill_rect(Rect::new(x, cy - 3.0, 9.0, 7.0), color);
        r.fill_rect(Rect::new(x + 1.0, cy - 1.0, 7.0, 1.0), [0.070, 0.118, 0.157, 1.0]);
    }

    fn c_chevron_down(&self, r: &mut dyn Renderer, cx: f32, cy: f32, color: [f32; 4]) {
        r.draw_line(cx - 3.0, cy - 1.5, cx, cy + 1.5, color, 1.1);
        r.draw_line(cx, cy + 1.5, cx + 3.0, cy - 1.5, color, 1.1);
    }

    /// Draw a syntax-colored code line using one shaped layout so token
    /// spacing matches the proportional font exactly.
    fn c_code_line(
        &self,
        r: &mut dyn Renderer,
        line: &str,
        x: f32,
        top: f32,
        size: f32,
        kind: CodeKind,
    ) {
        // Tokenize into (owned text, color) runs.
        let mut runs: Vec<(String, [f32; 4])> = Vec::new();
        let mut word = String::new();
        let chars: Vec<char> = line.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            let ch = chars[i];
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
                word.push(ch);
                i += 1;
                continue;
            }
            if !word.is_empty() {
                let w = std::mem::take(&mut word);
                let col = match kind {
                    CodeKind::Plain => {
                        let next_is_call = i < chars.len() && chars[i] == '(';
                        classify_token(&w, next_is_call)
                    }
                    CodeKind::Add => DIFF_ADD_TXT,
                    CodeKind::Del => DIFF_DEL_TXT,
                };
                runs.push((w, col));
            }
            // Punctuation / whitespace run.
            let start = i;
            while i < chars.len() {
                let c = chars[i];
                if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
                    break;
                }
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let col = match kind {
                CodeKind::Plain => PUNCT,
                CodeKind::Add => DIFF_ADD_TXT,
                CodeKind::Del => DIFF_DEL_TXT,
            };
            // Split whitespace (keeps its own run color irrelevant) from punctuation
            // so numbers/identifiers get proper colors; everything shares PUNCT here.
            runs.push((s, col));
        }
        if !word.is_empty() {
            let col = match kind {
                CodeKind::Plain => C_TEXT,
                CodeKind::Add => DIFF_ADD_TXT,
                CodeKind::Del => DIFF_DEL_TXT,
            };
            runs.push((word, col));
        }
        // Numeric literals inside punctuation runs: split digits out.
        let mut final_owned: Vec<(String, [f32; 4])> = Vec::new();
        for (text, col) in &runs {
            if kind == CodeKind::Plain && col == &PUNCT && text.chars().any(|c| c.is_ascii_digit()) {
                let mut acc = String::new();
                let mut cur_digit = false;
                let f: Vec<char> = text.chars().collect();
                for (idx, c) in f.iter().enumerate() {
                    let is_d = c.is_ascii_digit() || (cur_digit && *c == '.');
                    if idx == 0 {
                        cur_digit = is_d;
                        acc.push(*c);
                        continue;
                    }
                    if is_d != cur_digit {
                        final_owned.push((std::mem::take(&mut acc), if cur_digit { NUM } else { PUNCT }));
                        cur_digit = is_d;
                    }
                    acc.push(*c);
                }
                if !acc.is_empty() {
                    final_owned.push((acc, if cur_digit { NUM } else { PUNCT }));
                }
            } else {
                final_owned.push((text.clone(), *col));
            }
        }
        let final_runs: Vec<(&str, [f32; 4])> =
            final_owned.iter().map(|(s, c)| (s.as_str(), *c)).collect();
        self.c_runs(r, &final_runs, x, top, size);
    }

    /// Draw the 3D live-shader viewport scene (sphere lattice, orbital
    /// ribbons, wavy caustic terrain, particles, light streaks).
    fn c_viewport_scene(&self, r: &mut dyn Renderer, area: Rect) {
        let cx = area.x + area.width * 0.5;
        let horizon_y = area.y + area.height * 0.52;
        let bottom_y = area.y + area.height - 4.0;
        let sphere_cy = area.y + area.height * 0.40;
        let sphere_r = 61.0;

        // Scene backdrop: deep navy with soft cyan/magenta nebula glow.
        r.fill_rect(area, [0.075, 0.145, 0.215, 1.0]);
        for (gx, gy, gr, col, a) in [
            (cx - 30.0, sphere_cy - 6.0, 96.0, C_CYAN, 0.055),
            (cx + 34.0, sphere_cy + 20.0, 84.0, C_MAGENTA, 0.05),
            (cx, horizon_y + 30.0, 120.0, C_CYAN, 0.035),
        ] {
            for k in 0..3 {
                let rr = gr * (1.0 - k as f32 * 0.24);
                r.fill_ellipse(
                    Rect::new(gx - rr, gy - rr * 0.66, rr * 2.0, rr * 1.32),
                    [col[0], col[1], col[2], a * (0.6 + k as f32 * 0.35)],
                );
            }
        }

        // ── Wavy perspective terrain grid with caustic ridges ──
        let cols = 19usize;
        let rows = 10usize;
        let near_half = 152.0_f32;
        let far_half = 66.0_f32;
        let project = |u: f32, v: f32| -> (f32, f32) {
            // u in [-1,1], v in [0,1] (0 far/horizon, 1 near/bottom)
            let persp = 0.16 + v * 0.84;
            let half = far_half + (near_half - far_half) * v;
            let x = cx + u * half;
            let base = horizon_y + (bottom_y - horizon_y) * v;
            // Undulating wave surface, amplitude grows toward the viewer.
            let wave = (u * 3.1 + v * 1.6).sin() * 7.6 + (u * 6.2 - v * 2.2).cos() * 3.8;
            let y = base - wave * v * (0.35 + 0.65 * persp);
            (x, y)
        };

        // Luminous horizon glow under the sphere.
        for k in 0..4 {
            let hh = 26.0 - k as f32 * 5.0;
            r.fill_ellipse(
                Rect::new(cx - 118.0, horizon_y - hh * 0.5 + 4.0, 236.0, hh),
                [0.22, 0.62, 0.78, 0.035 + k as f32 * 0.020],
            );
        }
        // Row grid lines (horizontal curves).
        for j in 0..rows {
            let v = j as f32 / (rows - 1) as f32;
            let pts: Vec<(f32, f32)> = (0..=cols)
                .map(|k| {
                    let u = k as f32 / cols as f32 * 2.0 - 1.0;
                    project(u, v)
                })
                .collect();
            let base_a = 0.16 + 0.30 * v;
            for w in pts.windows(2) {
                r.draw_line(w[0].0, w[0].1, w[1].0, w[1].1, [0.30, 0.80, 0.94, base_a], 0.9);
            }
            // Caustic ridge highlight on some rows.
            if j == 2 || j == 5 || j == 7 {
                let ridge_col = if j == 5 { C_MAGENTA } else { C_CYAN };
                for w in pts.windows(2) {
                    r.draw_line(
                        w[0].0,
                        w[0].1,
                        w[1].0,
                        w[1].1,
                        [ridge_col[0], ridge_col[1], ridge_col[2], 0.24 + 0.16 * v],
                        2.0,
                    );
                }
            }
        }
        // Column grid lines (perspective rays with wave displacement).
        for k in 0..cols {
            let u = k as f32 / (cols - 1) as f32 * 2.0 - 1.0;
            let pts: Vec<(f32, f32)> = (0..=rows)
                .map(|j| {
                    let v = j as f32 / (rows - 1) as f32;
                    project(u, v)
                })
                .collect();
            for w in pts.windows(2) {
                r.draw_line(w[0].0, w[0].1, w[1].0, w[1].1, [0.28, 0.74, 0.88, 0.26], 0.85);
            }
        }
        // Caustic light pools on the terrain surface.
        for (ox, oy, rx_, ry_, col, a) in [
            (-58.0, 74.0, 46.0, 12.0, C_MAGENTA, 0.28),
            (34.0, 86.0, 52.0, 13.0, C_CYAN, 0.24),
            (-8.0, 62.0, 36.0, 9.0, C_CYAN_HOT, 0.16),
            (64.0, 58.0, 30.0, 8.0, C_MAGENTA_HOT, 0.18),
        ] {
            for k in 0..3 {
                let f = 1.0 - k as f32 * 0.28;
                r.fill_ellipse(
                    Rect::new(cx + ox - rx_ * f, horizon_y + oy - ry_ * f, rx_ * 2.0 * f, ry_ * 2.0 * f),
                    [col[0], col[1], col[2], a * (0.45 + 0.28 * k as f32)],
                );
            }
        }

        // ── Transparent wireframe sphere lattice ──
        // Soft inner glow (transparent so lattice lines stay visible).
        for (rr, a) in [(46.0_f32, 0.05_f32), (30.0, 0.06), (16.0, 0.07)] {
            r.fill_ellipse(
                Rect::new(cx - rr, sphere_cy - rr, rr * 2.0, rr * 2.0),
                [0.45, 0.86, 1.0, a],
            );
        }
        // Latitude rings.
        for i in 0..11 {
            let phi = (i as f32 + 0.6) / 11.6 * std::f32::consts::PI;
            let rx_ = sphere_r * phi.sin();
            let ry_ = (sphere_r * phi.cos() * 0.26).abs().max(1.6);
            let y = sphere_cy - sphere_r * phi.cos() * 0.92;
            let t = i as f32 / 10.0;
            let col = [
                0.30 + 0.52 * t,
                0.92 - 0.42 * t,
                1.0,
            ];
            r.stroke_ellipse(Rect::new(cx - rx_, y - ry_, rx_ * 2.0, ry_ * 2.0), [col[0], col[1], col[2], 0.22], 3.0);
            r.stroke_ellipse(Rect::new(cx - rx_, y - ry_, rx_ * 2.0, ry_ * 2.0), [col[0], col[1], col[2], 0.78], 0.85);
        }
        // Longitude meridians.
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::PI / 12.0;
            let rx_ = (sphere_r * a.cos().abs()).max(1.6);
            let t = i as f32 / 11.0;
            let col = [0.34 + 0.52 * t, 0.92 - 0.42 * t, 1.0];
            let rect = Rect::new(cx - rx_, sphere_cy - sphere_r, rx_ * 2.0, sphere_r * 2.0);
            r.stroke_ellipse(rect, [col[0], col[1], col[2], 0.18], 2.6);
            r.stroke_ellipse(rect, [col[0], col[1], col[2], 0.74], 0.8);
        }
        // Bright rim arc (top-left cyan, bottom-right magenta).
        for k in 0..24 {
            let a0 = k as f32 * std::f32::consts::TAU / 24.0;
            let a1 = (k + 1) as f32 * std::f32::consts::TAU / 24.0;
            let t = k as f32 / 23.0;
            let col = if a0.cos() < 0.0 { C_CYAN_HOT } else { C_MAGENTA_HOT };
            r.draw_line(
                cx + a0.cos() * sphere_r,
                sphere_cy + a0.sin() * sphere_r,
                cx + a1.cos() * sphere_r,
                sphere_cy + a1.sin() * sphere_r,
                [col[0], col[1], col[2], 0.55 + 0.3 * t],
                1.0,
            );
        }

        // ── Glowing orbital ribbons (rotated ellipses as polylines) ──
        let ribbon = |r: &mut dyn Renderer, rx_: f32, ry_: f32, tilt: f32, col: [f32; 4]| {
            let n = 64;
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
                    r.draw_line(px, py, x, y, [col[0], col[1], col[2], 0.15], 4.6);
                    r.draw_line(px, py, x, y, [col[0], col[1], col[2], 0.52], 1.7);
                    r.draw_line(px, py, x, y, [col[0], col[1], col[2], 0.96], 0.85);
                }
                prev = Some((x, y));
            }
        };
        ribbon(r, 104.0, 30.0, -0.38, C_MAGENTA);
        ribbon(r, 96.0, 28.0, 0.42, C_CYAN);

        // ── Particles and diagonal light streaks ──
        let dots: [(f32, f32, f32, [f32; 4]); 22] = [
            (-96.0, -38.0, 1.4, C_CYAN_HOT), (86.0, -30.0, 1.3, C_MAGENTA_HOT),
            (-70.0, 12.0, 1.1, C_CYAN), (72.0, 16.0, 1.2, C_MAGENTA),
            (-112.0, -6.0, 1.0, C_CYAN), (110.0, -14.0, 1.1, C_CYAN_HOT),
            (-40.0, -62.0, 1.2, C_MAGENTA_HOT), (48.0, -58.0, 1.0, C_CYAN_HOT),
            (16.0, 34.0, 1.0, C_MAGENTA), (-24.0, 30.0, 1.0, C_CYAN),
            (92.0, 40.0, 1.0, C_MAGENTA_HOT), (-88.0, 44.0, 1.0, C_CYAN),
            (60.0, -70.0, 1.0, C_CYAN), (-62.0, -64.0, 1.0, C_MAGENTA),
            (120.0, 8.0, 1.0, C_MAGENTA), (-118.0, 22.0, 1.0, C_CYAN),
            (8.0, -74.0, 1.0, C_CYAN_HOT), (-30.0, 52.0, 1.0, C_MAGENTA_HOT),
            (40.0, 50.0, 1.0, C_CYAN_HOT), (-102.0, 56.0, 1.0, C_CYAN),
            (104.0, 52.0, 1.0, C_MAGENTA), (-12.0, 66.0, 1.0, C_CYAN_HOT),
        ];
        for (dx, dy, rad, col) in dots {
            r.fill_ellipse(
                Rect::new(cx + dx - rad, sphere_cy + dy - rad, rad * 2.0, rad * 2.0),
                [col[0], col[1], col[2], 0.85],
            );
            r.fill_ellipse(
                Rect::new(cx + dx - rad * 2.6, sphere_cy + dy - rad * 2.6, rad * 5.2, rad * 5.2),
                [col[0], col[1], col[2], 0.12],
            );
        }
        for (x0, y0, x1, y1, col) in [
            (cx - 108.0, sphere_cy - 78.0, cx - 66.0, sphere_cy - 54.0, C_CYAN_HOT),
            (cx + 70.0, sphere_cy - 84.0, cx + 112.0, sphere_cy - 62.0, C_MAGENTA_HOT),
            (cx + 96.0, sphere_cy - 26.0, cx + 128.0, sphere_cy - 12.0, C_MAGENTA),
            (cx - 126.0, sphere_cy + 14.0, cx - 96.0, sphere_cy + 28.0, C_CYAN),
        ] {
            r.draw_line(x0, y0, x1, y1, [col[0], col[1], col[2], 0.35], 4.0);
            r.draw_line(x0, y0, x1, y1, [col[0], col[1], col[2], 0.9], 1.2);
        }
    }

    /// Whole Cyberpunk IDE frame in 1344x756 design space.
    pub(super) fn render_cyberpunk_ide(&self, r: &mut dyn Renderer, _rect: Rect) {
        // ── 0. Canvas backdrop + window glow ──
        r.fill_rect(Rect::new(0.0, 0.0, 1344.0, 756.0), C_CANVAS);
        for i in (1..=5).rev() {
            let pad = i as f32 * 3.0;
            r.stroke_rounded_rect(
                Rect::new(WIN.x - pad, WIN.y - pad, WIN.width + pad * 2.0, WIN.height + pad * 2.0),
                12.0 + pad,
                [0.26, 0.72, 0.84, 0.030 + (5 - i) as f32 * 0.008],
                2.0,
            );
        }
        // ── 1. Window shell (glass header gradient + body) ──
        r.fill_rounded_rect(WIN, 12.0, C_WINDOW);
        // Body below tab row = dark canvas.
        r.fill_rect(
            Rect::new(WIN.x, TABROW_BOTTOM, WIN.width, WIN.y + WIN.height - TABROW_BOTTOM),
            C_CANVAS,
        );
        // Round the bottom corners back in.
        r.fill_rounded_rect(WIN, 12.0, [0.0, 0.0, 0.0, 0.0]);
        r.fill_rect(
            Rect::new(WIN.x + 2.0, TABROW_BOTTOM, WIN.width - 4.0, WIN.height - (TABROW_BOTTOM - WIN.y) - 2.0),
            C_CANVAS,
        );
        // Header glass gradient (lighter at top, deep teal at bottom).
        r.draw_linear_gradient(
            Rect::new(WIN.x + 1.0, WIN.y + 1.0, WIN.width - 2.0, HEADER_BOTTOM - WIN.y - 1.0),
            [0.118, 0.278, 0.310, 1.0],
            [0.075, 0.190, 0.220, 1.0],
            std::f32::consts::FRAC_PI_2,
        );
        // Liquid-ceramic glass: per-pixel raymarched volumetric caustic
        // ribbons strictly clipped inside the header interior (smooth fluid
        // bands, no segmented strokes, nothing escaping the title bar).
        let hx = WIN.x + 12.0;
        // Waves flow across the glass and fade out before the window controls,
        // which sit on calm dark teal like the reference.
        let hw = WIN.width - 24.0 - 84.0;
        let header_top = WIN.y + 2.0;
        let header_h = HEADER_BOTTOM - header_top - 2.0;
        // Visible flowing liquid-ceramic waves: inversely curved ribbons with
        // varying amplitude/frequency so the surface reads as moving glass.
        // Primary cyan ribbon sweeping across the full header.
        r.draw_volumetric_ribbon(
            [hx, header_top, hw, header_h],
            11.0,
            7.0,
            0.5,
            [0.82, 1.0, 1.0],
            [0.18, 0.62, 0.72],
            0.85,
        );
        // Counter-flowing second cyan ribbon (different phase/wavelength).
        r.draw_volumetric_ribbon(
            [hx, header_top, hw, header_h],
            8.0,
            4.6,
            5.2,
            [0.55, 0.95, 1.0],
            [0.08, 0.36, 0.48],
            0.70,
        );
        // Magenta caustic ribbon across the right half of the wave field.
        r.draw_volumetric_ribbon(
            [hx + hw * 0.42, header_top, hw * 0.58, header_h],
            7.0,
            6.2,
            2.2,
            [0.97, 0.62, 1.0],
            [0.42, 0.14, 0.50],
            0.55,
        );
        // Subtle violet-blue ribbon behind the title (left third).
        r.draw_volumetric_ribbon(
            [hx, header_top, hw * 0.40, header_h],
            6.0,
            4.4,
            3.3,
            [0.58, 0.76, 1.0],
            [0.10, 0.16, 0.34],
            0.42,
        );
        // Tab-row strip.
        r.fill_rect(
            Rect::new(WIN.x + 1.0, HEADER_BOTTOM, WIN.width - 2.0, TABROW_BOTTOM - HEADER_BOTTOM),
            [0.092, 0.234, 0.266, 1.0],
        );
        r.fill_rect(Rect::new(WIN.x + 1.0, TABROW_BOTTOM, WIN.width - 2.0, 1.0), C_BORDER);
        r.stroke_rounded_rect(WIN, 12.0, [0.28, 0.68, 0.78, 0.55], 1.2);

        // ── 2. Header content (y 14..70) ──
        // Emblem: CPU chip glyph — square body outline with four pins per
        // side and a luminous cyan die, drawn directly on the header glass.
        {
            let cx = WIN.x + 34.0;
            let cy = WIN.y + 29.0;
            let pin = [0.68, 0.68, 0.96, 0.95];
            let body_half = 8.0_f32;
            // Four pins per side (outside the body outline).
            for k in 0..4 {
                let off = -6.0 + k as f32 * 4.0;
                // left / right horizontal pins
                r.draw_line(cx - body_half - 3.5, cy + off, cx - body_half, cy + off, pin, 1.3);
                r.draw_line(cx + body_half, cy + off, cx + body_half + 3.5, cy + off, pin, 1.3);
                // top / bottom vertical pins
                r.draw_line(cx + off, cy - body_half - 3.5, cx + off, cy - body_half, pin, 1.3);
                r.draw_line(cx + off, cy + body_half, cx + off, cy + body_half + 3.5, pin, 1.3);
            }
            // Chip body outline.
            r.stroke_rounded_rect(Rect::new(cx - body_half, cy - body_half, body_half * 2.0, body_half * 2.0), 1.5, [0.72, 0.72, 0.98, 1.0], 1.5);
            // Luminous cyan die (bright, subtle top sheen).
            r.fill_rounded_rect(Rect::new(cx - 5.2, cy - 5.2, 10.4, 10.4), 1.2, [0.48, 0.88, 1.0, 1.0]);
            r.fill_rect(Rect::new(cx - 4.2, cy - 4.2, 8.4, 3.2), [0.80, 0.98, 1.0, 0.95]);
        }
        // Title.
        let title_x = WIN.x + 56.0;
        self.c_text(r, "CYBER_IDE // NETRUNNER_OS v4.82", title_x, WIN.y + 12.0, 17.5, C_TEXT);
        // Accent bars under the title (cyan, magenta, muted).
        r.fill_rounded_rect(Rect::new(title_x, WIN.y + 36.0, 74.0, 4.0), 2.0, C_CYAN);
        r.fill_rounded_rect(Rect::new(title_x + 80.0, WIN.y + 36.0, 68.0, 4.0), 2.0, C_MAGENTA);
        r.fill_rounded_rect(Rect::new(title_x + 154.0, WIN.y + 36.0, 42.0, 4.0), 2.0, [0.30, 0.52, 0.58, 1.0]);

        // Search field (centered) with ⌘K keycap.
        let search = Rect::new(WIN.x + 444.0, WIN.y + 13.0, 438.0, 34.0);
        r.fill_rounded_rect(search, 8.0, [0.070, 0.160, 0.190, 0.92]);
        r.stroke_rounded_rect(search, 8.0, [0.26, 0.62, 0.70, 0.9], 1.1);
        r.fill_rounded_rect(Rect::new(search.x + 12.0, search.y + 8.0, 32.0, 18.0), 4.0, [0.16, 0.34, 0.38, 1.0]);
        // Vector command symbol (looped square) + K inside the keycap.
        {
            let gx = search.x + 17.0;
            let gy = search.y + 12.0;
            r.stroke_rect(Rect::new(gx, gy, 6.0, 6.0), C_TEXT_DIM, 0.9);
            for (ox, oy) in [(0.0, 0.0), (6.0, 0.0), (0.0, 6.0), (6.0, 6.0)] {
                r.stroke_ellipse(Rect::new(gx + ox - 1.5, gy + oy - 1.5, 3.0, 3.0), C_TEXT_DIM, 0.9);
            }
        }
        self.c_text_c(r, "K", search.x + 35.0, search.y + 17.0, 10.0, C_TEXT_DIM);
        self.c_text(r, "Search Netrunner modules...", search.x + 54.0, search.y + 9.0, 12.5, C_TEXT_DIM);

        // Window controls: minimize / maximize / close, evenly spaced with
        // crisp high-contrast ink over a subtle dark plate so the bright
        // liquid glaze behind never washes them out.
        let wy = WIN.y + 28.0;
        let row_right = WIN.x + WIN.width - 18.0;
        let centers = [row_right - 48.0, row_right - 24.0, row_right];
        let ink = [0.90, 0.95, 0.97, 1.0];
        for (i, cx) in centers.iter().enumerate() {
            match i {
                0 => r.draw_line(cx - 5.0, wy, cx + 5.0, wy, ink, 1.6),
                1 => r.stroke_rect(Rect::new(cx - 4.5, wy - 4.5, 9.0, 9.0), ink, 1.5),
                _ => {
                    r.draw_line(cx - 4.5, wy - 4.5, cx + 4.5, wy + 4.5, ink, 1.6);
                    r.draw_line(cx + 4.5, wy - 4.5, cx - 4.5, wy + 4.5, ink, 1.6);
                }
            }
        }

        // ── 3. Tab row (y 70..104) ──
        let ty = HEADER_BOTTOM + 17.0; // vertical center of tab row
        let tabs: [(&str, f32, bool); 4] = [
            ("renderer.glsl", 44.0, true),
            ("index.ts", 212.0, false),
            ("neural_net.glsl", 300.0, false),
            ("decrypt_daemon.ts", 452.0, false),
        ];
        // Active tab (lit glass pill with cyan underline).
        let active = Rect::new(WIN.x + 32.0, HEADER_BOTTOM + 4.0, 166.0, 26.0);
        r.fill_rounded_rect(active, 5.0, [0.12, 0.32, 0.36, 1.0]);
        r.fill_rect(Rect::new(active.x + 2.0, active.y + active.height - 2.0, active.width - 4.0, 2.0), C_CYAN);
        self.c_doc_icon(r, active.x + 10.0, ty, C_CYAN);
        let active_tw = self.c_text(r, "renderer.glsl", active.x + 24.0, ty - 6.5, 12.5, C_TEXT);
        // modified star on active tab, measured right after the tab label
        {
            let sx = active.x + 24.0 + active_tw + 9.0;
            let sy = ty;
            r.draw_line(sx - 4.0, sy, sx + 4.0, sy, C_CYAN, 1.2);
            r.draw_line(sx, sy - 4.0, sx, sy + 4.0, C_CYAN, 1.2);
            r.draw_line(sx - 2.0, sy - 2.0, sx + 2.0, sy + 2.0, C_CYAN, 0.9);
            r.draw_line(sx + 2.0, sy - 2.0, sx - 2.0, sy + 2.0, C_CYAN, 0.9);
        }
        for (name, tx, is_active) in tabs {
            if is_active {
                continue;
            }
            let x = WIN.x + tx;
            self.c_doc_icon(r, x, ty, C_TEXT_DIM);
            self.c_text(r, name, x + 14.0, ty - 6.5, 12.5, [0.74, 0.82, 0.86, 1.0]);
        }
        // Status readouts right-aligned on the tab row, green values.
        {
            let size = 11.4;
            let sy = ty - size * 0.5;
            let segs: [(&str, [f32; 4]); 9] = [
                ("[", C_TEXT_DIM), ("SESSION: NETRUNNER_01", C_TEXT), ("] ", C_TEXT_DIM),
                ("[THREAT: ", C_TEXT_DIM), ("LOW", C_GREEN), ("] ", C_TEXT_DIM),
                ("[LATENCY: 8ms] ", C_TEXT),
                ("[SECURE: ", C_TEXT_DIM), ("100%]", C_GREEN),
            ];
            if let Some(sh) = shape_runs(r, &segs, size) {
                let x = WIN.x + WIN.width - 22.0 - sh.width;
                r.draw_shaped_text(&sh, x.round(), hud_layout::baseline(sy, size).round());
            }
        }

        // ── 4. Activity rail (centered on one shared vertical axis) ──
        let rail = Rect::new(WIN.x + 8.0, PANEL_TOP, 32.0, FOOTER_TOP - PANEL_TOP);
        let rcx = rail.x + rail.width * 0.5;
        for (i, active) in [(0usize, true), (1, false), (2, false), (3, false), (4, false)] {
            let iy = PANEL_TOP + 24.0 + i as f32 * 34.0;
            let col = if active { C_TEXT } else { C_TEXT_DIM };
            match i {
                0 => {
                    // Files: three centered horizontal rules.
                    for k in 0..3 {
                        let yy = iy - 6.0 + k as f32 * 6.0;
                        r.draw_line(rcx - 8.0, yy, rcx + 8.0, yy, col, 1.5);
                    }
                }
                1 => {
                    // Search: lens + handle, centered.
                    r.stroke_ellipse(Rect::new(rcx - 7.0, iy - 7.0, 11.0, 11.0), col, 1.4);
                    r.draw_line(rcx + 3.0, iy + 3.0, rcx + 8.0, iy + 8.0, col, 1.4);
                }
                2 => {
                    // Git branch: three nodes with symmetric connectors.
                    r.draw_line(rcx - 2.0, iy - 7.0, rcx - 2.0, iy + 7.0, col, 1.3);
                    r.draw_line(rcx - 2.0, iy, rcx + 6.0, iy - 5.5, col, 1.3);
                    for (dx, dy) in [(-2.0, -7.5), (-2.0, 7.5), (6.0, -6.0)] {
                        r.fill_ellipse(Rect::new(rcx + dx - 2.4, iy + dy - 2.4, 4.8, 4.8), col);
                    }
                }
                3 => {
                    // Debug: rounded bug body + 4 symmetric legs.
                    r.stroke_rounded_rect(Rect::new(rcx - 6.0, iy - 6.0, 12.0, 12.0), 3.0, col, 1.3);
                    r.fill_ellipse(Rect::new(rcx - 2.5, iy - 2.5, 5.0, 5.0), col);
                    r.draw_line(rcx - 6.0, iy - 4.0, rcx - 10.0, iy - 6.0, col, 1.2);
                    r.draw_line(rcx - 6.0, iy + 4.0, rcx - 10.0, iy + 6.0, col, 1.2);
                    r.draw_line(rcx + 6.0, iy - 4.0, rcx + 10.0, iy - 6.0, col, 1.2);
                    r.draw_line(rcx + 6.0, iy + 4.0, rcx + 10.0, iy + 6.0, col, 1.2);
                }
                _ => {
                    // Extensions: 2x2 tile grid centered on the axis.
                    for (dx, dy) in [(-8.0, -8.0), (2.0, -8.0), (-8.0, 2.0), (2.0, 2.0)] {
                        r.stroke_rect(Rect::new(rcx + dx, iy + dy, 6.0, 6.0), col, 1.3);
                    }
                }
            }
        }
        // Bottom rail icons: account + settings, same axis.
        let acc_y = FOOTER_TOP - 44.0;
        let rail_quiet = [0.38, 0.48, 0.53, 1.0];
        r.stroke_ellipse(Rect::new(rcx - 7.0, acc_y - 7.0, 14.0, 14.0), rail_quiet, 1.2);
        r.fill_ellipse(Rect::new(rcx - 2.5, acc_y - 4.5, 5.0, 5.0), rail_quiet);
        let gear_y = FOOTER_TOP - 18.0;
        r.stroke_ellipse(Rect::new(rcx - 5.0, gear_y - 5.0, 10.0, 10.0), rail_quiet, 1.2);
        r.fill_ellipse(Rect::new(rcx - 1.8, gear_y - 1.8, 3.6, 3.6), rail_quiet);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            r.draw_line(
                rcx + a.cos() * 5.5,
                gear_y + a.sin() * 5.5,
                rcx + a.cos() * 8.5,
                gear_y + a.sin() * 8.5,
                rail_quiet,
                1.2,
            );
        }

        // ── 5. Explorer panel (x 60..302) ──
        let web = Rect::new(WIN.x + 46.0, PANEL_TOP, 242.0, FOOTER_TOP - PANEL_TOP - 2.0);
        self.c_panel(r, web, 26.0, C_PANEL);
        self.c_text(r, "EXPLORER // NETRUNNER MODULES", web.x + 10.0, web.y + 6.0, 12.4, C_TEXT);

        // Tree rows (name, depth, kind: 0=dir expanded, 1=file).
        let tree: [(&str, u8, u8); 14] = [
            ("NETRUNNER_CORE", 0, 0),
            ("src/", 1, 0),
            ("shaders/", 2, 0),
            ("post_fx.glsl", 3, 1),
            ("ray_tracer.glsl", 3, 1),
            ("particle_sim.glsl", 3, 1),
            ("modules/", 2, 0),
            ("ice_breaker.ts", 3, 1),
            ("decrypt_daemon.ts", 3, 1),
            ("network_mesh.ts", 3, 1),
            ("tests/", 2, 0),
            ("shader.test.ts", 3, 1),
            ("config.json", 1, 1),
            ("package.json", 1, 1),
        ];
        let row0_y = web.y + 40.0;
        let row_h = 20.4;
        for (i, (name, depth, kind)) in tree.iter().enumerate() {
            let cy = row0_y + i as f32 * row_h;
            let indent = *depth as f32 * 20.0;
            let row = Rect::new(web.x + 4.0, cy - row_h * 0.5, web.width - 8.0, row_h);
            let selected = *name == "ray_tracer.glsl";
            if selected {
                r.fill_rounded_rect(row, 3.0, [0.157, 0.38, 0.431, 1.0]);
                r.fill_rect(Rect::new(row.x, row.y + 1.0, 2.0, row.height - 2.0), C_CYAN);
            }
            let ix = row.x + 10.0 + indent;
            if *kind == 0 {
                self.c_chevron_down(r, ix, cy, C_TEXT_DIM);
                self.c_folder_icon(r, ix + 8.0, cy, if selected { C_CYAN } else { [0.55, 0.72, 0.78, 1.0] });
            } else {
                self.c_doc_icon(r, ix + 8.0, cy, if selected { C_CYAN } else { C_TEXT_DIM });
            }
            let text_col = if selected { [0.88, 0.98, 1.0, 1.0] } else { C_TEXT };
            self.c_text(r, name, ix + 24.0, cy - 6.0, 12.2, text_col);
        }

        // ACTIVE AGENTS dock.
        let dock = Rect::new(web.x + 4.0, web.y + web.height - 86.0, web.width - 8.0, 82.0);
        r.fill_rounded_rect(dock, 5.0, [0.078, 0.133, 0.180, 1.0]);
        r.stroke_rounded_rect(dock, 5.0, C_BORDER, 1.0);
        self.c_text(r, "ACTIVE AGENTS", dock.x + 10.0, dock.y + 7.0, 11.8, C_TEXT);
        r.fill_rect(Rect::new(dock.x + 8.0, dock.y + 26.0, dock.width - 16.0, 1.0), C_BORDER);
        let agents: [(&str, &str, [f32; 4]); 3] = [
            ("ARCHITECT_AI", "[IDLE]", C_CYAN),
            ("CODER_BOT", "[PATCHING]", C_MAGENTA_HOT),
            ("SHADER_VERIFIER", "[RUNNING]", C_GREEN),
        ];
        for (i, (name, state, col)) in agents.iter().enumerate() {
            let cy = dock.y + 40.0 + i as f32 * 16.0;
            r.fill_ellipse(Rect::new(dock.x + 10.0, cy - 3.0, 5.0, 5.0), *col);
            self.c_text(r, name, dock.x + 22.0, cy - 5.5, 11.2, C_TEXT);
            self.c_text_r(r, state, dock.x + dock.width - 8.0, cy - 5.5, 11.0, *col);
        }

        // ── 6. Editor panel (x 310..1002, y 106..496) ──
        let ed = Rect::new(WIN.x + 296.0, PANEL_TOP, 692.0, 390.0);
        self.c_panel(r, ed, 28.0, C_PANEL);
        self.c_text(r, "src/shaders/ray_tracer.glsl  ·  Modified", ed.x + 12.0, ed.y + 7.0, 12.4, [0.80, 0.88, 0.92, 1.0]);
        // expand glyph top-right
        {
            let ex = ed.x + ed.width - 22.0;
            let ey = ed.y + 14.0;
            r.draw_line(ex, ey, ex + 8.0, ey - 6.0, C_TEXT_DIM, 1.1);
            r.draw_line(ex + 4.0, ey - 6.0, ex + 8.0, ey - 6.0, C_TEXT_DIM, 1.1);
            r.draw_line(ex + 8.0, ey - 2.0, ex + 8.0, ey - 6.0, C_TEXT_DIM, 1.1);
        }

        // Code rows 12..38.
        let code_size = 11.8_f32;
        let code_top0 = ed.y + 38.0; // glyph top of line 12
        let line_h = 12.44_f32;
        let code_x = ed.x + 36.0;
        let num_right = ed.x + 30.0;
        // (line number, text, diff kind)
        let code: [(&str, &str, CodeKind); 27] = [
            ("12", "void main() {", CodeKind::Plain),
            ("13", "  vec2 uv = gl_FragCoord.xy / u_resolution.xy;", CodeKind::Plain),
            ("14", "  vec3 color = texture(u_texture, uv).rgb;", CodeKind::Del),
            ("15", "  vec3 baseColor = texture(u_texture, uv).rgb;", CodeKind::Add),
            ("16", "  vec3 chromatic = vec3(", CodeKind::Add),
            ("17", "    texture(u_texture, uv + vec2(u_aberration * 0.005, 0.0)).r,", CodeKind::Add),
            ("18", "    texture(u_texture, uv).g,", CodeKind::Add),
            ("19", "    texture(u_texture, uv - vec2(u_aberration * 0.005, 0.0)).b", CodeKind::Add),
            ("20", "  );", CodeKind::Add),
            ("21", "  vec3 finalColor = mix(baseColor, chromatic, u_neon_intensity);", CodeKind::Add),
            ("22", "  fragColor = vec4(finalColor, 1.0);", CodeKind::Add),
            ("23", "}", CodeKind::Plain),
            ("24", "", CodeKind::Plain),
            ("25", "  chromatic = vec4(intensity);", CodeKind::Plain),
            ("26", "", CodeKind::Plain),
            ("27", "", CodeKind::Plain),
            ("28", "", CodeKind::Plain),
            ("29", "", CodeKind::Plain),
            ("30", "", CodeKind::Plain),
            ("31", "", CodeKind::Plain),
            ("32", "  return result(u_texture, finalColor);", CodeKind::Plain),
            ("33", "}", CodeKind::Plain),
            ("34", "", CodeKind::Plain),
            ("35", "vec3 chromaSplit(sampler2D s, vec2 uv) {", CodeKind::Plain),
            ("36", "  vec2 shift = vec2(u_aberration * 0.005, 0.0);", CodeKind::Plain),
            ("37", "  return vec3(texture(s, uv + shift).r, texture(s, uv).g, texture(s, uv - shift).b);", CodeKind::Plain),
            ("38", "}", CodeKind::Plain),
        ];
        for (i, (num, text, kind)) in code.iter().enumerate() {
            let top = code_top0 + i as f32 * line_h;
            let row = Rect::new(ed.x + 2.0, top - 2.2, ed.width - 4.0, line_h);
            match kind {
                CodeKind::Add => {
                    r.fill_rect(row, DIFF_ADD_BG);
                    r.fill_rect(Rect::new(row.x, row.y, 2.0, row.height), DIFF_ADD_GUTTER);
                }
                CodeKind::Del => {
                    r.fill_rect(row, DIFF_DEL_BG);
                    r.fill_rect(Rect::new(row.x, row.y, 2.0, row.height), DIFF_DEL_GUTTER);
                }
                CodeKind::Plain => {}
            }
            // line number
            self.c_text_r(r, num, num_right, top, code_size, LINE_NUM);
            // diff gutter symbol
            match kind {
                CodeKind::Add => self.c_text(r, "+", ed.x + 14.0, top, code_size, DIFF_ADD_GUTTER),
                CodeKind::Del => self.c_text(r, "-", ed.x + 14.0, top, code_size, DIFF_DEL_GUTTER),
                CodeKind::Plain => 0.0,
            };
            if !text.is_empty() {
                self.c_code_line(r, text, code_x, top, code_size, *kind);
            }
        }

        // ── AI AGENT PATCH floating popover (below diff hunk, over lines 26-29) ──
        let pop = Rect::new(ed.x + 58.0, ed.y + 213.0, 418.0, 72.0);
        for k in 0..4 {
            r.fill_rounded_rect(
                Rect::new(pop.x - k as f32, pop.y - k as f32, pop.width + k as f32 * 2.0, pop.height + k as f32 * 2.0),
                10.0 + k as f32,
                [0.20, 0.66, 0.74, 0.035],
            );
        }
        r.fill_rounded_rect(pop, 8.0, [0.075, 0.176, 0.216, 1.0]);
        r.stroke_rounded_rect(pop, 8.0, [0.30, 0.74, 0.82, 0.95], 1.2);
        // Title with 4-point star (magenta/cyan).
        {
            // Star centered on the title's optical ink center (title top
            // pop.y+9, size 11 -> ink center ~ pop.y+13).
            let sx = pop.x + 18.0;
            let sy = pop.y + 13.4;
            for (dx, dy) in [(5.0, 0.0), (0.0, 5.0), (3.2, 3.2), (3.2, -3.2)] {
                r.draw_line(sx - dx, sy - dy, sx + dx, sy + dy, C_CYAN_HOT, 1.1);
            }
            r.draw_line(sx - 2.0, sy - 2.0, sx + 2.0, sy + 2.0, C_CYAN_HOT, 0.9);
            r.draw_line(sx + 2.0, sy - 2.0, sx - 2.0, sy + 2.0, C_CYAN_HOT, 0.9);
        }
        self.c_text(
            r,
            "AI AGENT PATCH: CHROMATIC ABERRATION REFACTOR  ·  CONFIDENCE: 98%",
            pop.x + 32.0,
            pop.y + 9.0,
            11.0,
            C_CYAN_HOT,
        );
        // Chips row.
        let chip_y = pop.y + 36.0;
        let chip_h = 26.0;
        let mut chip_x = pop.x + 12.0;
        let chips: [(&str, [f32; 4], [f32; 4], bool); 4] = [
            ("ACCEPT PATCH", C_CYAN, [0.12, 0.30, 0.32, 1.0], false),
            ("REGENERATE", C_CYAN, [0.10, 0.22, 0.27, 1.0], false),
            ("EXPLAIN", C_CYAN, [0.10, 0.22, 0.27, 1.0], false),
            ("LINT: PASSED", C_GREEN, [0.12, 0.34, 0.22, 1.0], true),
        ];
        for (i, (label, col, fill, green)) in chips.iter().enumerate() {
            let ink = if *green { C_GREEN } else { C_TEXT };
            let shaped = shape_runs(r, &[(label, ink)], 10.6);
            let tw = shaped.as_ref().map(|s| s.width).unwrap_or(60.0);
            let cw = tw + 30.0;
            let chip = Rect::new(chip_x, chip_y, cw, chip_h);
            r.fill_rounded_rect(chip, 5.0, *fill);
            r.stroke_rounded_rect(chip, 5.0, [col[0], col[1], col[2], 0.9], 1.0);
            // Vector icon (avoids missing-glyph tofu): check / refresh / diamond.
            let ix = chip.x + 11.0;
            let iy = chip_y + chip_h * 0.5;
            match i {
                0 | 3 => {
                    r.draw_line(ix - 3.0, iy, ix - 0.5, iy + 3.0, ink, 1.4);
                    r.draw_line(ix - 0.5, iy + 3.0, ix + 4.0, iy - 3.0, ink, 1.4);
                }
                1 => {
                    r.stroke_ellipse(Rect::new(ix - 4.0, iy - 4.0, 8.0, 8.0), ink, 1.2);
                    r.draw_line(ix + 1.0, iy - 5.0, ix + 4.6, iy - 3.4, ink, 1.2);
                    r.draw_line(ix + 4.6, iy - 3.4, ix + 1.4, iy - 1.2, ink, 1.2);
                }
                _ => {
                    r.draw_line(ix, iy - 4.0, ix + 4.0, iy, ink, 1.3);
                    r.draw_line(ix + 4.0, iy, ix, iy + 4.0, ink, 1.3);
                    r.draw_line(ix, iy + 4.0, ix - 4.0, iy, ink, 1.3);
                    r.draw_line(ix - 4.0, iy, ix, iy - 4.0, ink, 1.3);
                }
            }
            let ty = chip_y + chip_h * 0.5 - 5.3;
            if let Some(sh) = shaped {
                r.draw_shaped_text(&sh, (chip.x + 22.0).floor(), hud_layout::baseline(ty, 10.6).floor());
            }
            chip_x += cw + 8.0;
        }

        // ── 7. Terminal (x 310..1002, y 500..718) ──
        let term = Rect::new(ed.x, 500.0, ed.width, 218.0);
        self.c_panel(r, term, 26.0, C_PANEL_DEEP);
        self.c_text(r, "TERMINAL // TEST RUNNER", term.x + 12.0, term.y + 6.0, 12.4, C_TEXT);
        // collapse/close glyphs
        {
            let tx = term.x + term.width - 40.0;
            let ty = term.y + 13.0;
            r.draw_line(tx - 4.0, ty - 2.0, tx, ty - 6.0, C_TEXT_DIM, 1.1);
            r.draw_line(tx, ty - 6.0, tx + 4.0, ty - 2.0, C_TEXT_DIM, 1.1);
            r.draw_line(tx + 16.0, ty - 4.0, tx + 24.0, ty + 4.0, C_TEXT_DIM, 1.1);
            r.draw_line(tx + 24.0, ty - 4.0, tx + 16.0, ty + 4.0, C_TEXT_DIM, 1.1);
        }
        type TermLine = (&'static str, [f32; 4]);
        let log: [&[TermLine]; 11] = [
            &[("$ ", C_CYAN_HOT), ("npm run test:shaders", C_TEXT)],
            &[("PASS ", C_GREEN), (" tests/shader.test.ts (2.41s)", C_TEXT)],
            &[("   ✓ shader compiles successfully (120ms)", C_GREEN)],
            &[("   ✓ chromatic aberration logic verified (42ms)", C_GREEN)],
            &[("   ✓ fragment output bounds valid (18ms)", C_GREEN)],
            &[("Test Suites:  ", C_TEXT), ("1 passed", C_GREEN), (", 1 total", C_TEXT)],
            &[("Tests:        ", C_TEXT), ("3 passed", C_GREEN), (", 3 total", C_TEXT)],
            &[("Time:         ", C_TEXT), ("2.58s", C_TEXT)],
            &[("$ ", C_CYAN_HOT), ("npx netrunner-agent --verify-ast --patch-success", C_TEXT)],
            &[("[DAEMON]: ", C_MAGENTA_HOT), ("AST validation complete. 0 errors, 1 warning (unused uniform u_time).", C_TEXT_DIM)],
            &[("netrunner_shell", C_CYAN_HOT), (" > _", C_TEXT)],
        ];
        for (i, runs) in log.iter().enumerate() {
            let top = term.y + 35.0 + i as f32 * 13.7;
            self.c_runs(r, runs, term.x + 12.0, top, 11.2);
        }

        // ── 8. Right column (x 1008..1320) ──
        let rc = Rect::new(WIN.x + 994.0, PANEL_TOP, 312.0, FOOTER_TOP - PANEL_TOP - 2.0);

        // 8a. Live shader viewport panel.
        let vp = Rect::new(rc.x, rc.y, rc.width, 266.0);
        self.c_panel(r, vp, 26.0, C_PANEL_DEEP);
        self.c_text(r, "LIVE SHADER VIEWPORT", vp.x + 12.0, vp.y + 6.0, 12.4, C_TEXT);
        // FPS pill
        let pill = Rect::new(vp.x + 10.0, vp.y + 29.0, 214.0, 19.0);
        r.fill_rounded_rect(pill, 4.0, [0.06, 0.13, 0.18, 0.9]);
        r.stroke_rounded_rect(pill, 4.0, [0.24, 0.50, 0.58, 0.8], 0.8);
        self.c_text(r, "FPS: 144 · RES: 1080p · DRAW_CALLS: 12", pill.x + 8.0, pill.y + 3.0, 10.0, [0.78, 0.88, 0.92, 1.0]);
        // Scene area.
        let scene = Rect::new(vp.x + 4.0, vp.y + 50.0, vp.width - 8.0, vp.height - 54.0);
        self.c_viewport_scene(r, scene);

        // 8b. Relational data structure graph.
        let graph = Rect::new(rc.x, rc.y + 272.0, rc.width, 190.0);
        self.c_panel(r, graph, 26.0, C_PANEL);
        self.c_text(r, "RELATIONAL DATA STRUCTURE", graph.x + 12.0, graph.y + 6.0, 12.4, C_TEXT);
        // faint grid
        for gx in 0..8 {
            let x = graph.x + 16.0 + gx as f32 * 38.0;
            r.draw_line(x, graph.y + 28.0, x, graph.y + graph.height - 6.0, [0.18, 0.30, 0.36, 0.5], 0.6);
        }
        for gy in 0..5 {
            let y = graph.y + 30.0 + gy as f32 * 34.0;
            r.draw_line(graph.x + 6.0, y, graph.x + graph.width - 6.0, y, [0.18, 0.30, 0.36, 0.5], 0.6);
        }
        // nodes: (label, x, y, w, border)
        let nodes: [(&str, f32, f32, f32, [f32; 4]); 5] = [
            ("u_texture", graph.x + 20.0, graph.y + 58.0, 66.0, C_CYAN),
            ("ray_trace", graph.x + 96.0, graph.y + 58.0, 62.0, C_CYAN),
            ("post_fx", graph.x + 180.0, graph.y + 86.0, 56.0, C_CYAN),
            ("fragColor", graph.x + 242.0, graph.y + 86.0, 62.0, C_MAGENTA),
            ("chromatic_shift", graph.x + 68.0, graph.y + 118.0, 86.0, C_MAGENTA),
        ];
        let pill_h = 24.0;
        let pill_rect = |i: usize| Rect::new(nodes[i].1, nodes[i].2, nodes[i].3, pill_h);
        // edges with arrowheads
        let arrow = |r: &mut dyn Renderer, from: (f32, f32), to: (f32, f32), col: [f32; 4]| {
            // horizontal-ish arrow
            r.draw_line(from.0, from.1, to.0, to.1, [col[0], col[1], col[2], 0.8], 1.1);
            r.draw_line(to.0, to.1, to.0 - 4.0, to.1 - 3.0, [col[0], col[1], col[2], 0.9], 1.1);
            r.draw_line(to.0, to.1, to.0 - 4.0, to.1 + 3.0, [col[0], col[1], col[2], 0.9], 1.1);
        };
        let a = pill_rect(0);
        let b = pill_rect(1);
        let c = pill_rect(2);
        let d = pill_rect(3);
        let e = pill_rect(4);
        arrow(r, (a.x + a.width, a.y + 12.0), (b.x - 1.0, b.y + 12.0), C_CYAN);
        // ray_trace → post_fx (curve)
        {
            let p0 = (b.x + b.width, b.y + 12.0);
            let p1 = (b.x + b.width + 14.0, b.y + 12.0);
            let p2 = (c.x - 10.0, c.y + 12.0);
            let p3 = (c.x - 1.0, c.y + 12.0);
            let mut prev = p0;
            for k in 1..=14 {
                let t = k as f32 / 14.0;
                let u = 1.0 - t;
                let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
                let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
                r.draw_line(prev.0, prev.1, x, y, [C_CYAN[0], C_CYAN[1], C_CYAN[2], 0.8], 1.1);
                prev = (x, y);
            }
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 - 3.0, [C_CYAN[0], C_CYAN[1], C_CYAN[2], 0.9], 1.1);
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 + 3.0, [C_CYAN[0], C_CYAN[1], C_CYAN[2], 0.9], 1.1);
        }
        // chromatic_shift → post_fx (curve up)
        {
            let p0 = (e.x + e.width, e.y + 12.0);
            let p1 = (e.x + e.width + 18.0, e.y + 12.0);
            let p2 = (c.x - 12.0, c.y + 12.0);
            let p3 = (c.x - 1.0, c.y + 14.0);
            let mut prev = p0;
            for k in 1..=14 {
                let t = k as f32 / 14.0;
                let u = 1.0 - t;
                let x = u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
                let y = u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
                r.draw_line(prev.0, prev.1, x, y, [C_MAGENTA[0], C_MAGENTA[1], C_MAGENTA[2], 0.8], 1.1);
                prev = (x, y);
            }
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 - 3.0, [C_MAGENTA[0], C_MAGENTA[1], C_MAGENTA[2], 0.9], 1.1);
            r.draw_line(p3.0, p3.1, p3.0 - 4.0, p3.1 + 3.0, [C_MAGENTA[0], C_MAGENTA[1], C_MAGENTA[2], 0.9], 1.1);
        }
        arrow(r, (c.x + c.width, c.y + 12.0), (d.x - 1.0, d.y + 12.0), C_MAGENTA);
        for (i, (label, _, _, _, col)) in nodes.iter().enumerate() {
            let node = pill_rect(i);
            r.fill_rounded_rect(node, pill_h * 0.5, [0.09, 0.18, 0.23, 1.0]);
            r.stroke_rounded_rect(node, pill_h * 0.5, [col[0], col[1], col[2], 0.75], 1.0);
            self.c_text_c(
                r,
                label,
                node.x + node.width * 0.5,
                node.y + pill_h * 0.5,
                10.6,
                if i == 3 { C_MAGENTA_HOT } else { C_TEXT },
            );
        }

        // 8c. AST / uniform inspector.
        let ast = Rect::new(rc.x, rc.y + 468.0, rc.width, 144.0);
        self.c_panel(r, ast, 26.0, C_PANEL_DEEP);
        self.c_text(r, "AST / UNIFORM INSPECTOR", ast.x + 12.0, ast.y + 6.0, 12.4, C_TEXT);
        let rows: [(&str, &str, &str); 4] = [
            ("uniform ", "sampler2D", " u_texture"),
            ("uniform ", "float", " u_aberration"),
            ("uniform ", "float", " u_neon_intensity"),
            ("out ", "vec4", " fragColor"),
        ];
        for (i, (kw_part, ty_part, id_part)) in rows.iter().enumerate() {
            let top = ast.y + 38.0 + i as f32 * 21.0;
            let cy = top + 5.0;
            // filled magenta diamond bullet
            let bx = ast.x + 18.0;
            let mut dy = -4.0_f32;
            while dy <= 4.0 {
                let half = 4.0 - dy.abs();
                r.draw_line(bx - half, cy + dy, bx + half, cy + dy, C_MAGENTA_HOT, 1.0);
                dy += 1.0;
            }
            let mut x = ast.x + 32.0;
            x += self.c_text(r, kw_part, x, top, 11.2, KW);
            x += self.c_text(r, ty_part, x, top, 11.2, TYP);
            self.c_text(r, id_part, x, top, 11.2, C_TEXT);
        }

        // ── 9. Footer (y 722..744) ──
        let foot = Rect::new(WIN.x + 1.0, FOOTER_TOP, WIN.width - 2.0, WIN.y + WIN.height - FOOTER_TOP - 1.0);
        r.fill_rect(foot, C_FOOTER);
        r.fill_rect(Rect::new(foot.x, foot.y, foot.width, 1.0), [0.30, 0.62, 0.68, 0.55]);
        // Footer segments shaped as one multi-color run with green statuses.
        let fy = FOOTER_TOP + 7.5;
        let fsegs: [(&str, [f32; 4]); 12] = [
            ("BRANCH: ", C_TEXT_DIM), ("dev/ray_tracer", C_TEXT),
            ("  ·  FPS: ", C_TEXT_DIM), ("144", C_TEXT),
            ("  ·  VRAM: ", C_TEXT_DIM), ("4.8 GB / 16 GB", C_TEXT),
            ("  ·  TOKEN RATE: ", C_TEXT_DIM), ("18.2k/s", C_TEXT),
            ("  ·  BUILD: ", C_TEXT_DIM), ("SUCCESS", C_GREEN),
            ("  ·  AI AGENT: ", C_TEXT_DIM), ("READY", C_GREEN),
        ];
        let _ = self.c_runs(r, &fsegs, foot.x + 12.0, fy, 10.9);
        // right-aligned encoding label
        self.c_text_r(r, "UTF-8  ·  GLSL", foot.x + foot.width - 12.0, fy, 10.9, C_TEXT_DIM);

        // ── 10. Subtle selective bloom on bright accents ──
        r.apply_selective_bloom(0.80, 2, 0.22);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CodeKind {
    Plain,
    Add,
    Del,
}

fn classify_token(word: &str, call: bool) -> [f32; 4] {
    match word {
        "void" | "return" | "function" | "in" | "out" | "uniform" => KW,
        "vec2" | "vec3" | "vec4" | "float" | "sampler2D" | "int" | "bool" => TYP,
        _ => {
            if word.chars().all(|c| c.is_ascii_digit() || c == '.') {
                NUM
            } else if call {
                FN
            } else {
                C_TEXT
            }
        }
    }
}
