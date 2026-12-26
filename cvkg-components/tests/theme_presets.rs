//! Headless visual integration tests for all six gamified theme presets.
//!
//! Each preset renders a composition expressing its flair's actual material
//! promise (liquid-glass netrunner chassis, leather rune tome, machined-metal
//! salvage gauges, holographic projection, nodal agent-graph canvas, tactical
//! command deck), asserts WCAG legibility including regional interior contrast,
//! and saves a review PNG under `<temp_dir>/opencode/ide-review/theme_<flair>.png`.

use cvkg_components::{ThemePreset, apply_frame, footer_status_baseline};
use cvkg_core::{Color, Rect, Renderer, SemanticColors, View};
use cvkg_themes::{Theme, ThemeFlair};

#[path = "common/ide_visual.rs"]
mod ide_visual;

/// Nominal label size; the runic shaper renders ~0.64x cap height, so 13px
/// gives ~8.3px crisp glyphs with ≥12.5:1 contrast on the dark neutral well.
const LABEL: f32 = 13.0;

/// Shared token-driven palette and drawing helpers for themed showcases.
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

    fn bg(&self) -> [f32; 4] {
        self.rgba(&self.palette.background, 1.0)
    }

    fn surface(&self) -> [f32; 4] {
        self.rgba(&self.palette.surface, 1.0)
    }

    fn elevated(&self) -> [f32; 4] {
        self.rgba(&self.palette.secondary, 1.0)
    }

    /// Crisp UI boundary derived from the elevated neutral rung (≥3:1 on surface).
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

    /// Draw sentence-case label vertically centered in a measured box.
    ///
    /// `cvkg_runic_text` adds a half-leading offset of ~0.32×size below the
    /// supplied baseline; subtracting it centers the glyph cap height in `h`.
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
        let cap = size * 0.64;
        let baseline = y + (h - cap) * 0.5 - size * 0.32;
        r.draw_text_raw(text, x, baseline, size, color);
    }

    /// Draw the flair's physical material in `rect` with an opaque calm inner
    /// well, so caustics/grain/specular are visible at the rim while body text
    /// sits on a stable ≥4.5:1 dark neutral surface.
    fn material_panel(&self, renderer: &mut dyn Renderer, rect: Rect, rim: f32) -> Rect {
        self.preset.draw_material(renderer, rect, &self.palette);
        let well = Rect::new(
            rect.x + rim,
            rect.y + rim,
            (rect.width - rim * 2.0).max(1.0),
            (rect.height - rim * 2.0).max(1.0),
        );
        renderer.fill_rect(well, self.bg());
        renderer.stroke_rect(well, self.border(), 1.0);
        well
    }

    /// A calm opaque panel with a crisp boundary and a one-line sentence-case header.
    fn panel(&self, renderer: &mut dyn Renderer, rect: Rect, heading: &str) -> Rect {
        renderer.fill_rect(rect, self.bg());
        renderer.stroke_rect(rect, self.border(), 1.0);
        renderer.fill_rect(
            Rect::new(rect.x + 1.0, rect.y + 1.0, rect.width - 2.0, 24.0),
            self.surface(),
        );
        self.label_in(
            renderer,
            heading,
            rect.x + 10.0,
            rect.y + 1.0,
            24.0,
            LABEL,
            self.text(),
        );
        renderer.fill_rect(
            Rect::new(rect.x + 1.0, rect.y + 25.0, rect.width - 2.0, 1.0),
            self.border(),
        );
        Rect::new(
            rect.x + 1.0,
            rect.y + 26.0,
            rect.width - 2.0,
            rect.height - 27.0,
        )
    }

    /// Footer status text placed on the dedicated opaque status row using the
    /// measured baseline, clear of the bottom embellishment band and corners.
    fn footer_status(&self, renderer: &mut dyn Renderer, frame: Rect, text: &str) {
        let (x, y) = footer_status_baseline(frame, &self.preset);
        renderer.draw_text_raw(text, x, y, LABEL, self.text());
    }
}

impl View for ThemedChrome {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let frame = Rect::new(20.0, 18.0, rect.width - 40.0, rect.height - 36.0);
        apply_frame(renderer, frame, &self.preset, &self.palette);

        self.label_in(
            renderer,
            self.preset.name,
            frame.x + 26.0,
            frame.y + 1.0,
            32.0,
            LABEL,
            self.text(),
        );

        let body = Rect::new(
            frame.x + 12.0,
            frame.y + 38.0,
            frame.width - 24.0,
            frame.height - 70.0,
        );
        match self.preset.flair {
            ThemeFlair::Cyberpunk => self.render_cyberpunk(renderer, body),
            ThemeFlair::FantasyRune => self.render_fantasy(renderer, body),
            ThemeFlair::PostApocalyptic => self.render_salvage(renderer, body),
            ThemeFlair::Holographic => self.render_holographic(renderer, body),
            ThemeFlair::NodalSpatial => self.render_nodal(renderer, body),
            ThemeFlair::ModernTactical => self.render_tactical(renderer, body),
        }

        let footer_line = match self.preset.flair {
            ThemeFlair::NodalSpatial => {
                "Canvas: agent graph  |  Active nodes: 6  |  Zoom 100%  |  Ready"
            }
            ThemeFlair::Cyberpunk => "Netlink: active  |  Mesh: 3 nodes  |  Build pass  |  Ready",
            ThemeFlair::FantasyRune => "Codex: open  |  Runes: 12 bound  |  Build pass  |  Ready",
            ThemeFlair::PostApocalyptic => {
                "Salvage: sorted  |  Gauges: nominal  |  Build pass  |  Ready"
            }
            ThemeFlair::Holographic => "Projection: locked  |  Layers: 4  |  Build pass  |  Ready",
            ThemeFlair::ModernTactical => "Deck: nominal  |  Sectors: 8  |  Build pass  |  Ready",
        };
        self.footer_status(renderer, frame, footer_line);
    }
}

// ── 1. Cyberpunk: chamfered cyan+magenta liquid-glass netrunner ──────────────

impl ThemedChrome {
    fn render_cyberpunk(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let left_w = 180.0;
        let right_w = 220.0;
        let mid_x = body.x + left_w + gap;
        let mid_w = body.width - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;
        let left = Rect::new(body.x, body.y, left_w, body.height);
        let mid = Rect::new(mid_x, body.y, mid_w, body.height);
        let right = Rect::new(right_x, body.y, right_w, body.height);
        let left_well = self.material_panel(r, left, 9.0);
        let mid_well = self.material_panel(r, mid, 9.0);
        let right_well = self.material_panel(r, right, 9.0);

        // Geometric chamfer cuts over the glass rims.
        for p in [left, mid, right] {
            let c = 9.0;
            r.draw_line(p.x, p.y + c, p.x + c, p.y, self.accent(), 1.5);
            r.draw_line(
                p.x + p.width - c,
                p.y,
                p.x + p.width,
                p.y + c,
                self.accent(),
                1.5,
            );
            r.draw_line(
                p.x,
                p.y + p.height - c,
                p.x + c,
                p.y + p.height,
                self.accent(),
                1.5,
            );
            r.draw_line(
                p.x + p.width - c,
                p.y + p.height,
                p.x + p.width,
                p.y + p.height - c,
                self.accent(),
                1.5,
            );
        }

        // Left: netrunner mesh nodes connected by circuit traces.
        let l = self.panel(r, left_well, "Mesh nodes");
        let nodes = [
            "Architect",
            "Builder",
            "Tester",
            "Sentinel",
            "Mirror",
            "Cipher",
        ];
        for (i, name) in nodes.iter().enumerate() {
            let y = l.y + 14.0 + i as f32 * 34.0;
            r.fill_rect(
                Rect::new(l.x + 8.0, y, l.width - 16.0, 26.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(l.x + 8.0, y, l.width - 16.0, 26.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
            r.fill_rect(Rect::new(l.x + 8.0, y, 3.0, 26.0), self.accent());
            self.label_in(r, name, l.x + 18.0, y, 26.0, LABEL, self.text());
            self.label_in(
                r,
                if i % 2 == 0 { "LIVE" } else { "IDLE" },
                l.x + l.width - 48.0,
                y,
                26.0,
                LABEL,
                self.text_dim(),
            );
        }
        self.label_in(
            r,
            "Netlink active",
            l.x + 8.0,
            l.y + l.height - 24.0,
            22.0,
            LABEL,
            self.text_dim(),
        );

        // Middle: neon code trace with gutter and active line.
        let m = self.panel(r, mid_well, "Netrunner trace");
        let code = [
            ("01", "def breach(mesh):", true),
            ("02", "  route = mesh.scan()", false),
            ("03", "  for node in route:", false),
            ("04", "    node.handshake()", true),
            ("05", "  return verify_all()", false),
            ("06", "", false),
            ("07", "# netlink: 4/4 live", false),
            ("08", "  emit(telemetry)", false),
            ("09", "  commit(shard)", false),
            ("10", "  release(graph)", false),
        ];
        for (i, (num, line, active)) in code.iter().enumerate() {
            let y = m.y + 14.0 + i as f32 * 24.0;
            if *active {
                r.fill_rect(
                    Rect::new(m.x + 1.0, y, m.width - 2.0, 20.0),
                    self.elevated(),
                );
                r.fill_rect(Rect::new(m.x + 1.0, y, 3.0, 20.0), self.accent());
            }
            self.label_in(r, num, m.x + 10.0, y, 20.0, LABEL, self.text_dim());
            self.label_in(
                r,
                line,
                m.x + 38.0,
                y,
                20.0,
                LABEL,
                if *active { self.accent() } else { self.text() },
            );
        }
        // Chamfered liquid-glass shard tray below the trace, showing cyan
        // caustics and geometric corner cuts beside the magenta UI accent.
        let shard = Rect::new(m.x + 8.0, m.y + m.height - 106.0, m.width - 16.0, 64.0);
        self.preset.draw_material(r, shard, &self.palette);
        r.fill_rect(
            Rect::new(
                shard.x + 10.0,
                shard.y + 10.0,
                shard.width - 20.0,
                shard.height - 20.0,
            ),
            self.bg(),
        );
        r.stroke_rect(
            Rect::new(
                shard.x + 10.0,
                shard.y + 10.0,
                shard.width - 20.0,
                shard.height - 20.0,
            ),
            self.border(),
            1.0,
        );
        let cut = 10.0;
        r.draw_line(
            shard.x,
            shard.y + cut,
            shard.x + cut,
            shard.y,
            self.accent(),
            1.5,
        );
        r.draw_line(
            shard.x + shard.width - cut,
            shard.y,
            shard.x + shard.width,
            shard.y + cut,
            self.accent(),
            1.5,
        );
        self.label_in(
            r,
            "Mesh sync: 3 nodes linked",
            shard.x + 18.0,
            shard.y + 14.0,
            20.0,
            LABEL,
            self.text(),
        );
        self.label_in(
            r,
            "[OK] Build pass  |  cycle 42",
            shard.x + 18.0,
            shard.y + 36.0,
            20.0,
            LABEL,
            self.text_dim(),
        );

        // Right: geometric signal lattice + spectrum readouts.
        let rr = self.panel(r, right_well, "Signal lattice");
        let cx = rr.x + rr.width * 0.5;
        let cy = rr.y + 64.0;
        for rad in [20.0, 34.0, 48.0] {
            r.stroke_ellipse(
                Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0),
                self.rgba(&self.palette.secondary, 0.9),
                1.0,
            );
        }
        for i in 0..6 {
            let a = i as f32 * std::f32::consts::TAU / 6.0;
            r.draw_line(
                cx,
                cy,
                cx + 48.0 * a.cos(),
                cy + 48.0 * a.sin(),
                self.accent(),
                1.0,
            );
        }
        r.fill_ellipse(Rect::new(cx - 3.0, cy - 3.0, 6.0, 6.0), self.accent());
        for (i, (label, pct)) in [
            ("Tokens", 0.72),
            ("Cycles", 0.55),
            ("Latency", 0.38),
            ("Uptime", 0.88),
        ]
        .iter()
        .enumerate()
        {
            let y = rr.y + 132.0 + i as f32 * 30.0;
            self.label_in(r, label, rr.x + 10.0, y, 22.0, LABEL, self.text_dim());
            let bar = Rect::new(rr.x + 80.0, y + 5.0, rr.width - 92.0, 12.0);
            r.fill_rect(bar, self.elevated());
            r.fill_rect(
                Rect::new(bar.x, bar.y, bar.width * pct, bar.height),
                self.accent(),
            );
        }
        self.label_in(
            r,
            "Mesh: 3 nodes  |  Ready",
            rr.x + 10.0,
            rr.y + rr.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
    }

    // ── 2. FantasyRune: leather rune tome with gilded crest ──────────────────

    fn render_fantasy(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let spine_w = 150.0;
        let right_w = 210.0;
        let folio_x = body.x + spine_w + gap;
        let folio_w = body.width - spine_w - right_w - gap * 2.0;
        let right_x = folio_x + folio_w + gap;
        let spine = Rect::new(body.x, body.y, spine_w, body.height);
        let folio = Rect::new(folio_x, body.y, folio_w, body.height);
        let seal = Rect::new(right_x, body.y, right_w, body.height);

        // Stitched full-grain leather spine and gilded seal plate.
        let spine_well = self.material_panel(r, spine, 8.0);
        let seal_well = self.material_panel(r, seal, 8.0);
        let f = self.panel(r, folio, "Rune codex");

        // Gilded crest at the center of the folio header.
        let ccx = folio.x + folio.width * 0.5;
        let ccy = folio.y + 13.0;
        for (dx, dy) in [(0.0, 6.0), (6.0, 0.0), (0.0, -6.0), (-6.0, 0.0)] {
            r.draw_line(ccx, ccy, ccx + dx, ccy + dy, self.accent(), 1.5);
        }

        let s = self.panel(r, spine_well, "Grimoire");
        for (i, name) in ["Architect", "Scribe", "Warden", "Seer", "Smith", "Oracle"]
            .iter()
            .enumerate()
        {
            let y = s.y + 12.0 + i as f32 * 34.0;
            r.fill_rect(
                Rect::new(s.x + 6.0, y, s.width - 12.0, 26.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(s.x + 6.0, y, s.width - 12.0, 26.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
            r.fill_rect(Rect::new(s.x + 6.0, y, 3.0, 26.0), self.accent());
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

        // Folio: illuminated two-column verse ledger.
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
                r.fill_rect(Rect::new(cx, y, col_w - 4.0, 24.0), self.surface());
                r.stroke_rect(
                    Rect::new(cx, y, col_w - 4.0, 24.0),
                    self.rgba(&self.palette.secondary, 0.8),
                    1.0,
                );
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
        // Lower folio: illuminated marginalia ledger over a leather bookmark band.
        let note_y = f.y + 266.0;
        let note = Rect::new(f.x + 4.0, note_y, f.width - 8.0, 76.0);
        self.preset.draw_material(
            r,
            Rect::new(note.x, note.y, 20.0, note.height),
            &self.palette,
        );
        r.fill_rect(
            Rect::new(note.x + 20.0, note.y, note.width - 20.0, note.height),
            self.bg(),
        );
        r.stroke_rect(note, self.border(), 1.0);
        self.label_in(
            r,
            "Marginalia",
            note.x + 28.0,
            note.y + 6.0,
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
                note.x + 28.0,
                note.y + 28.0 + i as f32 * 16.0,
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

        let sr = self.panel(r, seal_well, "Gilded seal");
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
            r.fill_rect(
                Rect::new(sr.x + 6.0, y, sr.width - 12.0, 23.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(sr.x + 6.0, y, sr.width - 12.0, 23.0),
                self.rgba(&self.palette.secondary, 0.75),
                1.0,
            );
            self.label_in(r, label, sr.x + 12.0, y, 23.0, LABEL, self.text_dim());
            self.label_in(r, val, sr.x + sr.width - 56.0, y, 23.0, LABEL, self.text());
        }
    }

    // ── 3. PostApocalyptic: cool charcoal salvage + machined gauges ──────────

    fn render_salvage(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let left_w = 185.0;
        let right_w = 225.0;
        let mid_x = body.x + left_w + gap;
        let mid_w = body.width - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;
        let left = Rect::new(body.x, body.y, left_w, body.height);
        let mid = Rect::new(mid_x, body.y, mid_w, body.height);
        let right = Rect::new(right_x, body.y, right_w, body.height);

        let left_well = self.material_panel(r, left, 8.0);
        let right_well = self.material_panel(r, right, 8.0);
        let m = self.panel(r, mid, "Salvage manifest");

        let l = self.panel(r, left_well, "Scrap roster");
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
            let y = l.y + 12.0 + i as f32 * 34.0;
            r.fill_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
            r.fill_rect(Rect::new(l.x + 6.0, y, 3.0, 26.0), self.accent());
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

        // Middle: neutral framed manifest rows with restrained amber accent only.
        for i in 0..8 {
            let y = m.y + 12.0 + i as f32 * 34.0;
            let row = Rect::new(m.x + 8.0, y, m.width - 16.0, 26.0);
            r.fill_rect(row, self.surface());
            r.stroke_rect(row, self.rgba(&self.palette.secondary, 0.8), 1.0);
            r.fill_rect(
                Rect::new(row.x, row.y, 3.0, row.height),
                if i == 0 {
                    self.accent()
                } else {
                    self.elevated()
                },
            );
            self.label_in(
                r,
                [
                    "Sync coil",
                    "Fuel cell",
                    "Signal mast",
                    "Plate rivets",
                    "Gauge glass",
                    "Relay bus",
                    "Tool ledger",
                    "Filter core",
                ][i],
                row.x + 10.0,
                y,
                26.0,
                LABEL,
                self.text(),
            );
            self.label_in(
                r,
                ["OK", "OK", "OK", "LOW", "OK", "OK", "OK", "OK"][i],
                row.x + row.width - 40.0,
                y,
                26.0,
                LABEL,
                self.text_dim(),
            );
        }
        // Machined calibration plate under the manifest: brushed steel rim,
        // ochre ticks, and a calm dark readout well.
        let plate = Rect::new(m.x + 8.0, m.y + 280.0, m.width - 16.0, 50.0);
        self.preset.draw_material(r, plate, &self.palette);
        r.fill_rect(
            Rect::new(
                plate.x + 10.0,
                plate.y + 8.0,
                plate.width - 20.0,
                plate.height - 16.0,
            ),
            self.bg(),
        );
        r.stroke_rect(
            Rect::new(
                plate.x + 10.0,
                plate.y + 8.0,
                plate.width - 20.0,
                plate.height - 16.0,
            ),
            self.border(),
            1.0,
        );
        self.label_in(
            r,
            "Calibration: pressure 84%  |  Voltage nominal",
            plate.x + 18.0,
            plate.y + 10.0,
            20.0,
            LABEL,
            self.text(),
        );
        for i in 0..16 {
            let tx = plate.x + 18.0 + i as f32 * 18.0;
            r.draw_line(
                tx,
                plate.y + 34.0,
                tx,
                plate.y + (if i % 4 == 0 { 43.0 } else { 39.0 }),
                self.accent(),
                1.0,
            );
        }
        self.label_in(
            r,
            "[OK] Build pass  |  cycle 42",
            m.x + 16.0,
            m.y + m.height - 34.0,
            26.0,
            LABEL,
            self.text(),
        );

        // Right: machined salvage gauges and muted neutral meter bars.
        let rr = self.panel(r, right_well, "Salvage gauges");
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
        for (i, (name, fill)) in [
            ("Tokens", 0.72),
            ("Cycles", 0.55),
            ("Latency", 0.38),
            ("Uptime", 0.88),
        ]
        .iter()
        .enumerate()
        {
            let y = rr.y + 136.0 + i as f32 * 30.0;
            self.label_in(r, name, rr.x + 10.0, y, 22.0, LABEL, self.text_dim());
            let bar = Rect::new(rr.x + 80.0, y + 5.0, rr.width - 92.0, 12.0);
            r.fill_rect(bar, self.elevated());
            r.fill_rect(
                Rect::new(bar.x, bar.y, bar.width * fill, bar.height),
                self.accent(),
            );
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

    // ── 4. Holographic: cyan liquid-glass projection ─────────────────────────

    fn render_holographic(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let left_w = 185.0;
        let right_w = 225.0;
        let mid_x = body.x + left_w + gap;
        let mid_w = body.width - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;
        let left = Rect::new(body.x, body.y, left_w, body.height);
        let mid = Rect::new(mid_x, body.y, mid_w, body.height);
        let right = Rect::new(right_x, body.y, right_w, body.height);

        let left_well = self.material_panel(r, left, 10.0);
        let mid_well = self.material_panel(r, mid, 10.0);
        let right_well = self.material_panel(r, right, 10.0);
        for p in [left, mid, right] {
            let b = 14.0;
            r.draw_line(p.x, p.y + 5.0, p.x, p.y + b, self.accent(), 2.0);
            r.draw_line(p.x + 5.0, p.y, p.x + b, p.y, self.accent(), 2.0);
            r.draw_line(
                p.x + p.width,
                p.y + p.height - 5.0,
                p.x + p.width,
                p.y + p.height - b,
                self.accent(),
                2.0,
            );
            r.draw_line(
                p.x + p.width - 5.0,
                p.y + p.height,
                p.x + p.width - b,
                p.y + p.height,
                self.accent(),
                2.0,
            );
        }

        let l = self.panel(r, left_well, "Projection stack");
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
            r.fill_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.rgba(&self.palette.secondary, 0.85),
                1.0,
            );
            r.fill_rect(Rect::new(l.x + 6.0, y, 3.0, 26.0), self.accent());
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

        let m = self.panel(r, mid_well, "Holographic reticle");
        let cx = m.x + m.width * 0.5;
        let cy = m.y + 112.0;
        for rad in [26.0, 52.0, 78.0] {
            r.stroke_ellipse(
                Rect::new(cx - rad, cy - rad, rad * 2.0, rad * 2.0),
                self.rgba(&self.palette.secondary, 0.85),
                1.0,
            );
        }
        r.draw_line(cx - 90.0, cy, cx + 90.0, cy, self.accent(), 1.0);
        r.draw_line(cx, cy - 90.0, cx, cy + 90.0, self.accent(), 1.0);
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            r.draw_line(
                cx + 60.0 * a.cos(),
                cy + 60.0 * a.sin(),
                cx + 76.0 * a.cos(),
                cy + 76.0 * a.sin(),
                self.accent(),
                1.5,
            );
        }
        // Lower projection log: glass-rimmed diagnostic tray with crisp rows.
        let log_y = cy + 106.0;
        self.preset.draw_material(
            r,
            Rect::new(m.x + 8.0, log_y, m.width - 16.0, 76.0),
            &self.palette,
        );
        r.fill_rect(
            Rect::new(m.x + 18.0, log_y + 10.0, m.width - 36.0, 56.0),
            self.bg(),
        );
        r.stroke_rect(
            Rect::new(m.x + 18.0, log_y + 10.0, m.width - 36.0, 56.0),
            self.border(),
            1.0,
        );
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
                m.x + 28.0,
                log_y + 14.0 + i as f32 * 18.0,
                18.0,
                LABEL,
                self.text(),
            );
        }

        let rr = self.panel(r, right_well, "Emission spectrum");
        for (i, (name, fill)) in [
            ("Lumen", 0.82),
            ("Coherence", 0.64),
            ("Phase", 0.48),
            ("Depth", 0.76),
        ]
        .iter()
        .enumerate()
        {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            self.label_in(r, name, rr.x + 10.0, y, 22.0, LABEL, self.text_dim());
            let bar = Rect::new(rr.x + 90.0, y + 5.0, rr.width - 102.0, 12.0);
            r.fill_rect(bar, self.elevated());
            r.fill_rect(
                Rect::new(bar.x, bar.y, bar.width * fill, bar.height),
                self.accent(),
            );
        }
        let wy = rr.y + 156.0;
        let pts = [0.35, 0.62, 0.44, 0.80, 0.55, 0.72, 0.48, 0.85, 0.60];
        for i in 1..pts.len() {
            let x0 = rr.x + 10.0 + (i - 1) as f32 * ((rr.width - 20.0) / (pts.len() - 1) as f32);
            let x1 = rr.x + 10.0 + i as f32 * ((rr.width - 20.0) / (pts.len() - 1) as f32);
            r.draw_line(
                x0,
                wy + 40.0 - pts[i - 1] * 30.0,
                x1,
                wy + 40.0 - pts[i] * 30.0,
                self.accent(),
                1.5,
            );
        }
        self.label_in(
            r,
            "Signal: nominal  |  Ready",
            rr.x + 10.0,
            rr.y + rr.height - 24.0,
            22.0,
            LABEL,
            self.text(),
        );
    }

    // ── 5. NodalSpatial: floating node canvas with bezier edges ──────────────

    fn render_nodal(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let list_w = 148.0;
        let inspector_w = 180.0;
        let canvas_x = body.x + list_w + gap;
        let canvas_w = body.width - list_w - inspector_w - gap * 2.0;
        let inspector_x = canvas_x + canvas_w + gap;
        let list = Rect::new(body.x, body.y, list_w, body.height);
        let canvas = Rect::new(canvas_x, body.y, canvas_w, body.height);
        let inspector = Rect::new(inspector_x, body.y, inspector_w, body.height);

        // Dot-grid coordinate canvas with crisp neutral framing.
        let c = self.panel(r, canvas, "Canvas: agent graph");
        let mut gy = c.y + 10.0;
        while gy < c.y + c.height - 8.0 {
            let mut gx = c.x + 10.0;
            while gx < c.x + c.width - 8.0 {
                r.fill_rect(
                    Rect::new(gx, gy, 2.0, 2.0),
                    self.rgba(&self.palette.secondary, 0.85),
                );
                gx += 20.0;
            }
            gy += 20.0;
        }

        // Six floating node cards in graph positions.
        let card_w = 136.0;
        let card_h = 62.0;
        let nodes = [
            ("Architect", "Plans the graph", 24.0, 42.0),
            ("Builder", "Applies patches", 214.0, 32.0),
            ("Tester", "Verifies output", 214.0, 166.0),
            ("Inspector", "Reviews state", 24.0, 194.0),
            ("Memory", "Stores context", 114.0, 284.0),
            ("Router", "Routes signals", 254.0, 274.0),
        ];
        let cards: Vec<Rect> = nodes
            .iter()
            .map(|(_, _, dx, dy)| Rect::new(c.x + dx, c.y + dy, card_w, card_h))
            .collect();

        // Curved bezier approximation edges between node anchors, drawn first.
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
                self.rgba(&self.palette.secondary, 0.95),
                1.5,
            );
        }

        // Node cards: full-card prismatic-metal bevel with a 10px forged rim
        // around an opaque calm well, so iridescent facets frame the card on
        // all four sides rather than appearing as a one-pixel rainbow strip.
        for (i, ((name, detail, _, _), card)) in nodes.iter().zip(cards.iter()).enumerate() {
            r.fill_rounded_rect(
                Rect::new(card.x + 3.0, card.y + 4.0, card.width, card.height),
                5.0,
                self.rgba(&self.palette.background, 0.85),
            );
            self.preset.draw_material(r, *card, &self.palette);
            let inner = Rect::new(
                card.x + 10.0,
                card.y + 10.0,
                card.width - 20.0,
                card.height - 20.0,
            );
            r.fill_rounded_rect(inner, 3.0, self.bg());
            r.stroke_rounded_rect(
                inner,
                3.0,
                if i == 0 { self.accent() } else { self.border() },
                1.0,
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
            // Status glyph paired with textual cue in the footer status line.
            r.fill_ellipse(
                Rect::new(inner.x + inner.width - 11.0, inner.y + 6.0, 6.0, 6.0),
                self.accent(),
            );
        }

        // Graph stats strip below the node canvas.
        let stats = Rect::new(c.x + 14.0, c.y + c.height - 34.0, c.width - 28.0, 24.0);
        r.fill_rect(stats, self.surface());
        r.stroke_rect(stats, self.border(), 1.0);
        self.label_in(
            r,
            "Graph: 6 visible nodes  |  9 edges  |  Zoom 100%  |  Ready",
            stats.x + 10.0,
            stats.y,
            24.0,
            LABEL,
            self.text(),
        );

        // Left mini node list.
        let list_well = self.material_panel(r, list, 7.0);
        let l = self.panel(r, list_well, "Node list");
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
            r.fill_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                if i == 0 {
                    self.elevated()
                } else {
                    self.surface()
                },
            );
            r.stroke_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
            self.label_in(r, name, l.x + 12.0, y, 26.0, LABEL, self.text());
        }
        for (i, (k, v)) in [("Links", "9"), ("Zoom", "100%"), ("Graph", "Live")]
            .iter()
            .enumerate()
        {
            let y = l.y + 228.0 + i as f32 * 30.0;
            r.fill_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 24.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 24.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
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

        // Right inspector panel.
        let insp_well = self.material_panel(r, inspector, 7.0);
        let ir = self.panel(r, insp_well, "Inspector");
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
            r.fill_rect(
                Rect::new(ir.x + 6.0, y, ir.width - 12.0, 28.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(ir.x + 6.0, y, ir.width - 12.0, 28.0),
                self.rgba(&self.palette.secondary, 0.75),
                1.0,
            );
            self.label_in(r, k, ir.x + 12.0, y + 2.0, 12.0, LABEL, self.text_dim());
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

    // ── 6. ModernTactical: cool-slate command deck, one amber accent ─────────

    fn render_tactical(&self, r: &mut dyn Renderer, body: Rect) {
        let gap = 10.0;
        let left_w = 180.0;
        let right_w = 220.0;
        let mid_x = body.x + left_w + gap;
        let mid_w = body.width - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;
        let left = Rect::new(body.x, body.y, left_w, body.height);
        let mid = Rect::new(mid_x, body.y, mid_w, body.height);
        let right = Rect::new(right_x, body.y, right_w, body.height);

        let left_well = self.material_panel(r, left, 8.0);
        let right_well = self.material_panel(r, right, 8.0);
        let m = self.panel(r, mid, "Command deck");

        let l = self.panel(r, left_well, "Sectors");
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
            let y = l.y + 12.0 + i as f32 * 34.0;
            r.fill_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.surface(),
            );
            r.stroke_rect(
                Rect::new(l.x + 6.0, y, l.width - 12.0, 26.0),
                self.rgba(&self.palette.secondary, 0.8),
                1.0,
            );
            r.fill_rect(Rect::new(l.x + 6.0, y, 3.0, 26.0), self.accent());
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

        // Middle: tactical coordinate grid + ordered situation readout.
        let gx0 = m.x + 12.0;
        let gy0 = m.y + 12.0;
        let gw = m.width - 24.0;
        let gh = 136.0;
        r.fill_rect(Rect::new(gx0, gy0, gw, gh), self.surface());
        r.stroke_rect(Rect::new(gx0, gy0, gw, gh), self.border(), 1.0);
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
        // Crisp amber vectors on the grid; no green data bars.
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
            r.fill_rect(Rect::new(gx0, y, gw, 24.0), self.surface());
            self.label_in(r, line, gx0 + 8.0, y, 24.0, LABEL, self.text());
        }
        // Machined deck log plate with three crisp operational readouts.
        let tray = Rect::new(gx0, m.y + 286.0, gw, 78.0);
        self.preset.draw_material(r, tray, &self.palette);
        r.fill_rect(
            Rect::new(
                tray.x + 8.0,
                tray.y + 8.0,
                tray.width - 16.0,
                tray.height - 16.0,
            ),
            self.bg(),
        );
        r.stroke_rect(
            Rect::new(
                tray.x + 8.0,
                tray.y + 8.0,
                tray.width - 16.0,
                tray.height - 16.0,
            ),
            self.border(),
            1.0,
        );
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
                tray.x + 16.0,
                tray.y + 12.0 + i as f32 * 20.0,
                20.0,
                LABEL,
                self.text(),
            );
        }

        // Right: amber-only meter bars with numeric readouts.
        let rr = self.panel(r, right_well, "Deck telemetry");
        for (i, (name, fill)) in [
            ("Tokens", 0.72),
            ("Cycles", 0.55),
            ("Latency", 0.38),
            ("Uptime", 0.88),
            ("Load", 0.62),
            ("Relay", 0.80),
        ]
        .iter()
        .enumerate()
        {
            let y = rr.y + 12.0 + i as f32 * 32.0;
            self.label_in(r, name, rr.x + 10.0, y, 22.0, LABEL, self.text_dim());
            let bar = Rect::new(rr.x + 82.0, y + 5.0, rr.width - 94.0, 12.0);
            r.fill_rect(bar, self.elevated());
            r.fill_rect(
                Rect::new(bar.x, bar.y, bar.width * fill, bar.height),
                self.accent(),
            );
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
    let view = ThemedChrome::new(&theme);
    let png = ide_visual::render_frame(&view, 900, 520);
    ide_visual::save_review_png(name, &png);
    ide_visual::assert_legible(&png, 150, 3.0);
    // Regional contrast on the main interior body and both side columns ensures
    // interior text is legible on its own surface, not just against IDE_BACKGROUND.
    ide_visual::assert_region_contrast(&png, Rect::new(40.0, 70.0, 520.0, 370.0), 4.5, 0.04);
    ide_visual::assert_region_contrast(&png, Rect::new(40.0, 70.0, 150.0, 370.0), 4.5, 0.04);
    ide_visual::assert_region_contrast(&png, Rect::new(660.0, 70.0, 195.0, 370.0), 4.5, 0.04);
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
