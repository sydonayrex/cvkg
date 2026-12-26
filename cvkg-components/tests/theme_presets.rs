//! Headless visual integration tests for all six gamified theme presets.
//!
//! Each preset renders a full themed window chrome (title bar, three-column
//! split, footer status bar), asserts WCAG legibility, and saves a review PNG
//! under `<temp_dir>/opencode/ide-review/theme_<flair>.png`.

use cvkg_components::{ThemePreset, apply_frame};
use cvkg_core::{Color, Rect, Renderer, SemanticColors, View};
use cvkg_themes::{Theme, ThemeFlair};

#[path = "common/ide_visual.rs"]
mod ide_visual;

/// A themed agentic harness chrome exercising the full preset surface.
struct ThemedChrome {
    preset: ThemePreset,
    palette: SemanticColors,
}

impl ThemedChrome {
    fn new(theme: &Theme) -> Self {
        Self {
            preset: ThemePreset::for_flair(theme.flair().expect("flair theme")),
            palette: SemanticColors::from(theme.colors.clone()),
        }
    }

    fn rgba(&self, c: &Color, alpha: f32) -> [f32; 4] {
        [c.r, c.g, c.b, alpha]
    }

    fn shade(&self, factor: f32) -> [f32; 4] {
        [
            (self.palette.surface.r * factor).min(1.0),
            (self.palette.surface.g * factor).min(1.0),
            (self.palette.surface.b * factor).min(1.0),
            1.0,
        ]
    }

    /// Render a labeled panel header with a slim accent rule.
    fn panel_header(&self, renderer: &mut dyn Renderer, col: Rect, heading: &str) {
        let p = &self.palette;
        renderer.fill_rect(col, self.shade(0.80));
        renderer.stroke_rect(col, self.rgba(&p.primary, 0.65), 1.0);
        renderer.fill_rect(Rect::new(col.x + 1.0, col.y + 1.0, col.width - 2.0, 22.0), self.shade(0.95));
        renderer.draw_text_raw(
            heading,
            col.x + 9.0,
            col.y + 15.0,
            10.0,
            self.rgba(&p.accent, 1.0),
        );
        renderer.fill_rect(
            Rect::new(col.x + 1.0, col.y + 23.0, col.width - 2.0, 1.0),
            self.rgba(&p.primary, 0.55),
        );
    }
}

impl View for ThemedChrome {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let preset = &self.preset;
        let frame = Rect::new(20.0, 18.0, rect.width - 40.0, rect.height - 36.0);
        apply_frame(renderer, frame, preset, p);

        // Title bar label sits on the left third, clear of header ornaments.
        renderer.draw_text_raw(
            preset.name,
            frame.x + 30.0,
            frame.y + 21.0,
            11.0,
            self.rgba(&p.text, 1.0),
        );

        let content_y = frame.y + 38.0;
        let content_h = frame.height - 70.0;
        let gap = 10.0;
        let col_w = (frame.width - 28.0 - gap * 2.0) / 3.0;
        let cols: Vec<Rect> = (0..3)
            .map(|i| Rect::new(frame.x + 14.0 + i as f32 * (col_w + gap), content_y, col_w, content_h))
            .collect();

        // ── Column 1: agent roster chips ──
        self.panel_header(renderer, cols[0], "SWARM AGENTS");
        let agents = [
            ("ARCHITECT_V1", true),
            ("BUILD_REXI", false),
            ("DIADEM_CORE", false),
            ("RECON_TEST", false),
            ("FORGE_LINT", false),
        ];
        for (i, (name, active)) in agents.iter().enumerate() {
            let chip = Rect::new(cols[0].x + 8.0, cols[0].y + 32.0 + i as f32 * 28.0, col_w - 16.0, 22.0);
            let tint = if *active { 0.12 } else { 0.16 };
            renderer.fill_rect(chip, [
                p.surface.r + (p.accent.r * tint),
                p.surface.g + (p.accent.g * tint),
                p.surface.b + (p.accent.b * tint),
                1.0,
            ]);
            renderer.stroke_rect(
                chip,
                self.rgba(if *active { &p.accent } else { &p.primary }, 0.75),
                1.0,
            );
            renderer.fill_rect(
                Rect::new(chip.x, chip.y, 3.0, chip.height),
                self.rgba(if *active { &p.accent } else { &p.primary }, 1.0),
            );
            renderer.draw_text_raw(
                name,
                chip.x + 9.0,
                chip.y + 15.0,
                9.0,
                self.rgba(&p.text, 1.0),
            );
        }
        // Active task queue in middle of column 1.
        let queue_y = cols[0].y + 190.0;
        renderer.draw_text_raw(
            "ACTIVE QUEUE",
            cols[0].x + 10.0,
            queue_y,
            9.0,
            self.rgba(&p.accent, 1.0),
        );
        for i in 0..4 {
            let y = queue_y + 12.0 + i as f32 * 22.0;
            renderer.fill_rect(
                Rect::new(cols[0].x + 10.0, y, col_w - 20.0, 16.0),
                self.shade(0.90),
            );
            renderer.fill_rect(
                Rect::new(cols[0].x + 10.0, y, 16.0, 16.0),
                self.rgba(if i == 0 { &p.success } else { &p.secondary }, 0.75),
            );
            renderer.draw_text_raw(
                ["TASK 01 · SYNC", "TASK 02 · PLAN", "TASK 03 · PATCH", "TASK 04 · TEST"][i],
                cols[0].x + 32.0,
                y + 12.0,
                9.0,
                self.rgba(&p.text, 0.95),
            );
        }

        // Tool ledger at bottom of column 1.
        let ledger_y = cols[0].y + cols[0].height - 56.0;
        renderer.fill_rect(
            Rect::new(cols[0].x + 8.0, ledger_y, col_w - 16.0, 46.0),
            self.shade(0.92),
        );
        renderer.stroke_rect(
            Rect::new(cols[0].x + 8.0, ledger_y, col_w - 16.0, 46.0),
            self.rgba(&p.secondary, 0.55),
            1.0,
        );
        renderer.draw_text_raw("TOOL LEDGER", cols[0].x + 14.0, ledger_y + 14.0, 9.0, self.rgba(&p.accent, 1.0));
        renderer.draw_text_raw(
            "INDEX · SYNC · PATCH 04",
            cols[0].x + 14.0,
            ledger_y + 32.0,
            9.0,
            self.rgba(&p.text_dim, 1.0),
        );

        // ── Column 2: agent cycle code with gutter + active line ──
        self.panel_header(renderer, cols[1], "AGENT CYCLE");
        let code = [
            ("01", "def run(ctx):", true),
            ("02", "  plan = swarm.plan()", false),
            ("03", "  for node in plan:", false),
            ("04", "    node.execute(ctx)", true),
            ("05", "  return verify_all()", false),
            ("06", "", false),
            ("07", "# loop active · 04/04", false),
            ("08", "  emit(telemetry)", false),
        ];
        let code_x = cols[1].x + 38.0;
        for (i, (num, line, highlighted)) in code.iter().enumerate() {
            let y = cols[1].y + 30.0 + i as f32 * 18.0;
            if *highlighted {
                renderer.fill_rect(
                    Rect::new(cols[1].x + 2.0, y - 2.0, col_w - 4.0, 16.0),
                    self.rgba(&p.primary, 0.16),
                );
                renderer.fill_rect(
                    Rect::new(cols[1].x + 2.0, y - 2.0, 2.0, 16.0),
                    self.rgba(&p.accent, 1.0),
                );
            }
            renderer.draw_text_raw(*num, cols[1].x + 8.0, y + 10.0, 9.0, self.rgba(&p.text_dim, 0.85));
            renderer.draw_text_raw(
                line,
                code_x,
                y + 10.0,
                9.0,
                self.rgba(if *highlighted { &p.accent } else { &p.text }, 1.0),
            );
        }
        // Code footer status strip.
        let strip = Rect::new(cols[1].x + 8.0, cols[1].y + cols[1].height - 32.0, col_w - 16.0, 22.0);
        renderer.fill_rect(strip, self.shade(0.90));
        renderer.draw_text_raw(
            "BUILD PASS · CYCLE 42",
            strip.x + 8.0,
            strip.y + 15.0,
            9.0,
            self.rgba(&p.success, 1.0),
        );

        // ── Column 3: gauges, meters, sparkline ──
        self.panel_header(renderer, cols[2], "LIVE TELEMETRY");
        let gauge_y = cols[2].y + 36.0;
        for i in 0..2 {
            let cx = cols[2].x + 44.0 + i as f32 * 100.0;
            let cy = gauge_y + 24.0;
            renderer.stroke_ellipse(
                Rect::new(cx - 22.0, cy - 22.0, 44.0, 44.0),
                self.rgba(&p.primary, 0.85),
                2.0,
            );
            renderer.stroke_ellipse(
                Rect::new(cx - 17.0, cy - 17.0, 34.0, 34.0),
                self.rgba(&p.accent, 0.35),
                1.0,
            );
            let angle: f32 = if i == 0 { -0.8 } else { 0.6 };
            renderer.draw_line(
                cx,
                cy,
                cx + 16.0 * angle.sin(),
                cy - 16.0 * angle.cos(),
                self.rgba(&p.accent, 1.0),
                2.0,
            );
            renderer.fill_ellipse(Rect::new(cx - 2.5, cy - 2.5, 5.0, 5.0), self.rgba(&p.primary, 1.0));
            renderer.draw_text_raw(
                if i == 0 { "LOAD" } else { "SIGNAL" },
                cx - 16.0,
                cy + 36.0,
                9.0,
                self.rgba(&p.text_dim, 1.0),
            );
        }
        // Meter rows.
        for i in 0..4 {
            let y = cols[2].y + 132.0 + i as f32 * 24.0;
            renderer.draw_text_raw(
                ["TOKENS", "CYCLES", "LATENCY", "UPTIME"][i],
                cols[2].x + 10.0,
                y + 10.0,
                9.0,
                self.rgba(&p.text_dim, 1.0),
            );
            let bar = Rect::new(cols[2].x + 66.0, y + 2.0, col_w - 78.0, 8.0);
            renderer.fill_rect(bar, self.shade(0.65));
            let fill = [0.72, 0.55, 0.38, 0.88][i];
            renderer.fill_rect(
                Rect::new(bar.x, bar.y, bar.width * fill, bar.height),
                self.rgba(if i == 2 { &p.warning } else { &p.primary }, 0.85),
            );
        }
        // Node health grid in middle of column 3.
        let grid_y = cols[2].y + 232.0;
        renderer.draw_text_raw(
            "NODE GRID",
            cols[2].x + 10.0,
            grid_y,
            9.0,
            self.rgba(&p.accent, 1.0),
        );
        for i in 0..12 {
            let bx = cols[2].x + 10.0 + (i % 6) as f32 * ((col_w - 20.0) / 6.0);
            let by = grid_y + 10.0 + (i / 6) as f32 * 20.0;
            let c = if i == 4 { &p.warning } else { &p.success };
            renderer.fill_rect(
                Rect::new(bx, by, (col_w - 20.0) / 6.0 - 4.0, 12.0),
                self.rgba(c, if i % 3 == 0 { 0.85 } else { 0.50 }),
            );
        }

        // Sparkline.
        let sy = cols[2].y + cols[2].height - 62.0;
        renderer.fill_rect(
            Rect::new(cols[2].x + 8.0, sy - 8.0, col_w - 16.0, 52.0),
            self.shade(0.88),
        );
        renderer.draw_text_raw("THROUGHPUT", cols[2].x + 14.0, sy + 3.0, 9.0, self.rgba(&p.accent, 1.0));
        let samples = [0.20, 0.42, 0.35, 0.68, 0.55, 0.78, 0.62, 0.90, 0.72];
        for i in 1..samples.len() {
            let x0 = cols[2].x + 14.0 + (i - 1) as f32 * ((col_w - 28.0) / (samples.len() - 1) as f32);
            let x1 = cols[2].x + 14.0 + i as f32 * ((col_w - 28.0) / (samples.len() - 1) as f32);
            let y0 = sy + 40.0 - samples[i - 1] * 26.0;
            let y1 = sy + 40.0 - samples[i] * 26.0;
            renderer.draw_line(x0, y0, x1, y1, self.rgba(&p.accent, 0.95), 1.5);
        }

        // Footer status bar content (baseline centered in the 26px rail).
        renderer.draw_text_raw(
            &format!("{}  |  {}  |  BUILD PASS  |  READY", preset.typography_family, preset.name),
            frame.x + 18.0,
            frame.y + frame.height - 17.0,
            9.0,
            self.rgba(&p.text, 0.92),
        );
    }
}

fn check_flair(name: &str, theme: Theme, flair: ThemeFlair) {
    assert_eq!(theme.flair(), Some(flair));
    let preset = ThemePreset::for_flair(flair);
    assert_eq!(preset.flair, flair);
    let view = ThemedChrome::new(&theme);
    let png = ide_visual::render_frame(&view, 900, 520);
    ide_visual::assert_legible(&png, 150, 3.0);
    ide_visual::save_review_png(name, &png);
}

#[test]
fn cyberpunk_neon_preset_renders_chrome() {
    check_flair("theme_cyberpunk", Theme::cyberpunk_neon(), ThemeFlair::Cyberpunk);
}

#[test]
fn fantasy_dark_rune_preset_renders_chrome() {
    check_flair("theme_fantasy_rune", Theme::fantasy_dark_rune(), ThemeFlair::FantasyRune);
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
    check_flair("theme_nodal_spatial", Theme::nodal_spatial(), ThemeFlair::NodalSpatial);
}

#[test]
fn modern_tactical_preset_renders_chrome() {
    check_flair(
        "theme_modern_tactical",
        Theme::modern_tactical(),
        ThemeFlair::ModernTactical,
    );
}
