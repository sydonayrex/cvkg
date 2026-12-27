//! Apocalyptic salvage IDE showcase composed from `cvkg_components::harness`.
//!
//! Material language: a hand-worked CLAY desktop, a large central LEATHER
//! workspace card, and RIVETED METAL cards sitting on their own stitched
//! leather backings (left explorer + agents, right copilot + graph + problems).

use cvkg_components::harness::*;
use cvkg_core::{Rect, Renderer, View};

pub fn render_frame(view: &impl View) -> Vec<u8> {
    let (w, h) = (1344u32, 756u32);
    let mut renderer =
        cvkg_render_software::SoftwareRenderer::with_color(w, h, [0.45, 0.29, 0.19, 1.0]);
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

fn p() -> HarnessPalette {
    let accent = cvkg_components::theme::color("primary");
    let success = cvkg_components::theme::color("success");
    HarnessPalette::apocalyptic_palette(accent, success)
}

fn with_a(c: [f32; 4], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

fn tree_items() -> Vec<HarnessTreeItem> {
    vec![
        HarnessTreeItem::folder("RECOVERY_CORE", 0),
        HarnessTreeItem::folder("src/", 1),
        HarnessTreeItem::folder("power/", 2),
        HarnessTreeItem::file("generator_patch.py", 3).selected(),
        HarnessTreeItem::file("relay_logic.py", 3),
        HarnessTreeItem::folder("sensors/", 2),
        HarnessTreeItem::file("radiation_mod.py", 3),
        HarnessTreeItem::file("geiger_counter.py", 3),
        HarnessTreeItem::folder("tests/", 2),
        HarnessTreeItem::file("power.test.py", 3),
        HarnessTreeItem::file("hardware_manifest.txt", 1),
    ]
}

fn code_lines() -> Vec<CodeLine> {
    let tok = |s: &str, c: TokenColor| (s.to_string(), c);
    let line = |num: u32, runs: Vec<(&str, TokenColor)>, diff: Option<char>| CodeLine {
        number: num,
        runs: runs.into_iter().map(|(s, c)| tok(s, c)).collect(),
        diff,
    };
    let _ = tok;
    let n = |s: &'static str| (s, TokenColor::Number);
    let p = |s: &'static str| (s, TokenColor::Punct);
    let t = |s: &'static str| (s, TokenColor::Text);
    let k = |s: &'static str| (s, TokenColor::Keyword);
    let ty = |s: &'static str| (s, TokenColor::Type);
    let dim = |s: &'static str| (s, TokenColor::Dim);

    vec![
        line(
            12,
            vec![
                k("def"),
                p(" "),
                t("regulate_output"),
                p("("),
                t("grid_load"),
                p(", "),
                t("fuel_res"),
                p("):"),
            ],
            None,
        ),
        line(
            13,
            vec![
                p("    "),
                k("if"),
                p(" "),
                t("fuel_res"),
                p(" < "),
                ty("CRITICAL_RESERVE"),
                p(":"),
            ],
            None,
        ),
        line(
            14,
            vec![p("        "), t("shutdown_grid"), p("()")],
            Some('-'),
        ),
        line(
            15,
            vec![
                p("        "),
                t("load_shedding"),
                p("("),
                t("grid_load"),
                p(" * "),
                n("0.4"),
                p(")"),
            ],
            Some('+'),
        ),
        line(
            16,
            vec![
                p("        "),
                t("activate_backup_relay"),
                p("("),
                ty("RESERVE_B"),
                p(")"),
            ],
            Some('+'),
        ),
        line(
            17,
            vec![
                p("        "),
                t("log_warning"),
                p("("),
                n("\"EMERGENCY POWER REGULATION: FUEL LOW\""),
                p(")"),
            ],
            Some('+'),
        ),
        line(
            18,
            vec![p("        "), k("return"), p(" "), ty("True")],
            Some('+'),
        ),
        line(19, vec![], None),
        line(20, vec![], None),
        line(21, vec![], None),
        line(22, vec![], None),
        line(23, vec![], None),
        line(24, vec![], None),
        line(25, vec![], None),
        line(
            26,
            vec![
                k("def"),
                p(" "),
                t("regulate_output"),
                p("("),
                t("grid_load"),
                p(", "),
                t("fuel_res"),
                p("):"),
            ],
            None,
        ),
        line(
            27,
            vec![
                p("    "),
                k("if"),
                p(" "),
                t("fuel_res"),
                p(" < "),
                ty("CRITICAL_RESERVE_B"),
                p(":"),
            ],
            None,
        ),
        line(
            28,
            vec![
                p("        "),
                t("log_warning"),
                p("("),
                n("\"EMERGENCY OR REGULATION LUE\""),
                p(")"),
            ],
            None,
        ),
        line(
            29,
            vec![dim("        "), k("return"), p(" "), ty("True")],
            None,
        ),
        line(30, vec![], None),
        line(
            31,
            vec![
                k("def"),
                p(" "),
                t("load_shedding"),
                p("("),
                t("grid_load"),
                p(" * "),
                n("0.4"),
                p("):"),
            ],
            None,
        ),
        line(
            32,
            vec![
                p("    "),
                t("activate_backup_relay"),
                p("("),
                ty("RESB_MS"),
                p(")"),
            ],
            None,
        ),
        line(
            33,
            vec![
                p("    "),
                k("return"),
                p(" "),
                ty("State"),
                p(" = "),
                ty("False"),
            ],
            None,
        ),
        line(34, vec![], None),
        line(
            35,
            vec![
                k("def"),
                p(" "),
                t("activate_backup_relay"),
                p(" ("),
                t("oscifionction"),
                p("):"),
            ],
            None,
        ),
        line(
            36,
            vec![
                p("    "),
                k("if"),
                p(" "),
                t("noot_requireds"),
                p("("),
                t("lind_set_petrerolation"),
                p("):"),
            ],
            None,
        ),
        line(
            37,
            vec![p("        "), k("return"), p(" "), t("backmated_function")],
            None,
        ),
        line(38, vec![p("}")], None),
    ]
}

/// Terminal / test-runner dock under the main leather card's editor pane.
struct TerminalView {
    area: Rect,
    palette: HarnessPalette,
}

impl View for TerminalView {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let p = &self.palette;
        let area = self.area;
        // Dark inset screen with clay/leather trim.
        r.fill_rounded_rect(
            Rect::new(area.x + 2.0, area.y + 3.0, area.width, area.height),
            5.0,
            [0.04, 0.03, 0.02, 0.45],
        );
        r.fill_rounded_rect(area, 5.0, p.panel_inset);
        r.fill_rounded_rect(
            Rect::new(
                area.x + 2.0,
                area.y + 2.0,
                area.width - 4.0,
                area.height - 4.0,
            ),
            4.0,
            p.panel_inset,
        );
        r.stroke_rounded_rect(
            area,
            5.0,
            [
                p.leather_dark[0],
                p.leather_dark[1],
                p.leather_dark[2],
                0.95,
            ],
            2.0,
        );
        r.stroke_rounded_rect(
            Rect::new(
                area.x + 2.0,
                area.y + 2.0,
                area.width - 4.0,
                area.height - 4.0,
            ),
            4.0,
            [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.45],
            1.0,
        );

        // Tab strip.
        let tabs_h = 27.0;
        r.fill_rect(
            Rect::new(area.x + 2.0, area.y + 2.0, area.width - 4.0, tabs_h),
            p.panel_dark,
        );
        r.fill_rect(
            Rect::new(area.x + 2.0, area.y + 2.0 + tabs_h, area.width - 4.0, 1.0),
            [0.06, 0.06, 0.05, 0.9],
        );
        let tabs: [(&str, f32, f32, bool); 5] = [
            ("Terminal", 316.0, 88.0, true),
            ("Problems (8)", 406.0, 102.0, false),
            ("Output", 514.0, 74.0, false),
            ("Debug Console", 592.0, 120.0, false),
            ("Test Runner (3/3 Pass)", 720.0, 156.0, false),
        ];
        for (label, tx, tw, active) in tabs {
            let tab = Rect::new(area.x + (tx - 321.0), area.y + 2.0, tw, tabs_h + 1.0);
            if active {
                r.fill_rounded_rect(
                    Rect::new(tab.x + 2.0, tab.y + 1.0, tab.width - 4.0, tab.height - 1.0),
                    3.0,
                    p.panel_card,
                );
            } else if label.starts_with("Test Runner") {
                r.fill_rounded_rect(
                    Rect::new(tab.x + 2.0, tab.y + 1.0, tab.width - 4.0, tab.height - 1.0),
                    3.0,
                    [0.24, 0.24, 0.23, 1.0],
                );
            }
            draw_text_font(
                r,
                label,
                tab.x + 10.0,
                tab.y + 8.5,
                10.4,
                if active { p.selected_text } else { p.warm_dim },
                MONO_FAMILY,
            );
        }

        // Log content.
        let size = 12.0_f32;
        let lh = 14.9_f32;
        let x0 = area.x + 12.0;
        let mut y = area.y + 35.0;
        #[allow(clippy::type_complexity)] // Test-only rich-text line fixture.
        let lines: Vec<(Vec<(&str, [f32; 4])>, f32)> = vec![
            (
                vec![
                    ("$ ", p.gold),
                    ("python3 -m pytest tests/power.test.py", p.warm_text),
                ],
                0.0,
            ),
            (
                vec![(
                    "==================== test session starts ====================",
                    p.warm_dim,
                )],
                0.0,
            ),
            (
                vec![(
                    "platform linux -- Python 3.12.4, pytest-8.2.1, pluggy-1.5.0",
                    p.warm_text,
                )],
                0.0,
            ),
            (vec![("collected 3 items", p.warm_text)], 8.0),
            (
                vec![
                    ("tests/power.test.py ...", p.warm_text),
                    ("                              [100%]", p.code_green),
                ],
                0.0,
            ),
            (
                vec![(
                    "==================== 3 passed in 1.42s ====================",
                    p.code_green,
                )],
                8.0,
            ),
            (
                vec![
                    ("$ ", p.gold),
                    ("npx salvage-verify --dry-run", p.warm_text),
                ],
                0.0,
            ),
            (
                vec![
                    ("[SALVAGE-AGENT]: ", p.gold),
                    (
                        "Patch verified against generator hardware. Ready to execute.",
                        p.warm_text,
                    ),
                ],
                0.0,
            ),
            (vec![("recovery_shell > _", p.warm_text)], 4.0),
        ];
        for (runs, extra) in lines {
            y += extra;
            draw_runs_font(r, &runs, x0, y, size, MONO_FAMILY, 0.0);
            y += lh;
        }
        // Scrollbar thumb.
        let track = Rect::new(
            area.x + area.width - 13.0,
            area.y + tabs_h + 8.0,
            8.0,
            area.height - tabs_h - 16.0,
        );
        r.fill_rounded_rect(track, 4.0, [0.10, 0.10, 0.095, 1.0]);
        r.fill_rounded_rect(
            Rect::new(
                track.x + 1.0,
                track.y + track.height * 0.40,
                track.width - 2.0,
                track.height * 0.32,
            ),
            3.0,
            [0.34, 0.34, 0.31, 1.0],
        );
    }
}

/// Right-middle relational schema graph (metal card + entity boxes + links).
struct SchemaGraphView {
    area: Rect,
    palette: HarnessPalette,
}

fn draw_edge(r: &mut dyn Renderer, pts: &[(f32, f32)], col: [f32; 4], arrow_end: bool) {
    for w in pts.windows(2) {
        r.draw_line(w[0].0, w[0].1, w[1].0, w[1].1, col, 1.2);
    }
    if arrow_end && pts.len() >= 2 {
        let a = pts[pts.len() - 2];
        let b = pts[pts.len() - 1];
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let len = (dx * dx + dy * dy).sqrt().max(1.0);
        let ux = dx / len;
        let uy = dy / len;
        r.draw_line(
            b.0,
            b.1,
            b.0 - ux * 5.0 - uy * 3.0,
            b.1 - uy * 5.0 + ux * 3.0,
            col,
            1.2,
        );
        r.draw_line(
            b.0,
            b.1,
            b.0 - ux * 5.0 + uy * 3.0,
            b.1 - uy * 5.0 - ux * 3.0,
            col,
            1.2,
        );
    }
}

impl View for SchemaGraphView {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let p = &self.palette;
        let well = draw_metal_panel(r, self.area, p, "RELATIONAL DATA STRUCTURE", 30.0, 13.2);
        let card_col = [0.175, 0.175, 0.168, 1.0];
        let border = [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.85];
        let title_col = p.warm_text;
        let field_col = [0.80, 0.78, 0.71, 1.0];
        let dim_col = p.warm_dim;

        let node = Rect::new(well.x + 6.0, well.y + 5.0, 88.0, 58.0);
        let conn = Rect::new(well.x + 118.0, well.y + 5.0, 106.0, 58.0);
        let tele = Rect::new(well.x + 56.0, well.y + 68.0, 96.0, 58.0);
        let relay = Rect::new(well.x + 200.0, well.y + 68.0, 84.0, 58.0);

        // Links (behind cards).
        let line = with_a(p.warm_dim, 0.75);
        draw_edge(
            r,
            &[
                (node.x + node.width, node.y + 30.0),
                (conn.x, conn.y + 30.0),
            ],
            line,
            false,
        );
        draw_line_arrow_both(
            r,
            (node.x + node.width, node.y + 29.0),
            (conn.x, conn.y + 29.0),
            line,
        );
        let mut pts = vec![
            (node.x + 42.0, node.y + node.height),
            (node.x + 42.0, node.y + 63.0),
            (tele.x + 24.0, node.y + 63.0),
            (tele.x + 24.0, tele.y),
        ];
        draw_edge(r, &pts, line, true);
        pts = vec![
            (conn.x + 48.0, conn.y + conn.height),
            (conn.x + 48.0, tele.y + 8.0),
            (tele.x + tele.width, tele.y + 8.0),
        ];
        draw_edge(r, &pts, line, true);
        pts = vec![
            (conn.x + 92.0, conn.y + conn.height),
            (conn.x + 92.0, conn.y + 63.0),
            (relay.x + 40.0, conn.y + 63.0),
            (relay.x + 40.0, relay.y),
        ];
        draw_edge(r, &pts, line, true);
        pts = vec![
            (tele.x + tele.width, tele.y + 40.0),
            (relay.x, relay.y + 40.0),
        ];
        draw_edge(r, &pts, line, true);
        // Small tick marks on the links.
        for (x, y) in [
            (node.x + node.width + 18.0, node.y + 22.0),
            (node.x + 38.0, node.y + 62.0),
            (relay.x - 16.0, relay.y + 36.0),
        ] {
            r.draw_line(x, y - 4.0, x, y + 4.0, line, 1.1);
        }

        #[allow(clippy::type_complexity)] // Test-only card fixture.
        let cards: [(&str, Rect, &[(&str, [f32; 4])]); 4] = [
            (
                "Node",
                node,
                &[
                    ("id [PK]", title_col),
                    ("name: str", field_col),
                    ("state: int", field_col),
                    ("capacity: float", field_col),
                ],
            ),
            (
                "Connection",
                conn,
                &[
                    ("id [PK]", title_col),
                    ("from_node [FK]", field_col),
                    ("to_node [FK]", field_col),
                    ("load: float", field_col),
                ],
            ),
            (
                "Telemetry",
                tele,
                &[
                    ("id [FK]", field_col),
                    ("node_id [FK]", field_col),
                    ("fuel_res: float", field_col),
                    ("ts: int", field_col),
                ],
            ),
            (
                "RelayConfig",
                relay,
                &[
                    ("id [PK]", field_col),
                    ("relay_id: str", field_col),
                    ("priority: int", field_col),
                ],
            ),
        ];
        for (title, card, fields) in cards {
            r.fill_rounded_rect(
                Rect::new(card.x + 1.0, card.y + 2.0, card.width, card.height),
                4.0,
                [0.03, 0.03, 0.03, 0.5],
            );
            r.fill_rounded_rect(card, 4.0, card_col);
            r.stroke_rounded_rect(card, 4.0, border, 1.2);
            r.fill_rect(
                Rect::new(card.x + 2.0, card.y + 16.0, card.width - 4.0, 1.0),
                [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.55],
            );
            draw_text_centered_font(
                r,
                title,
                card.x + card.width * 0.5,
                card.y + 8.5,
                9.6,
                title_col,
                MONO_FAMILY,
            );
            for (i, (text, col)) in fields.iter().enumerate() {
                draw_text_font(
                    r,
                    text,
                    card.x + 5.0,
                    card.y + 19.0 + i as f32 * 9.0,
                    8.0,
                    *col,
                    MONO_FAMILY,
                );
            }
        }
        let _ = dim_col;
    }
}

fn draw_line_arrow_both(r: &mut dyn Renderer, a: (f32, f32), b: (f32, f32), col: [f32; 4]) {
    let dx = b.0 - a.0;
    let len = dx.abs().max(1.0);
    let ux = dx / len;
    for (x, dir) in [(a.0, ux), (b.0, -ux)] {
        r.draw_line(x, a.1, x + dir * 5.0, a.1 - 3.0, col, 1.2);
        r.draw_line(x, a.1, x + dir * 5.0, a.1 + 3.0, col, 1.2);
    }
}

/// Complete Apocalyptic IDE showcase.
pub struct ApocalypticIdeView;

impl View for ApocalypticIdeView {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, _rect: Rect) {
        let pal = p();
        // 0. Textured CLAY desktop.
        draw_clay_background(r, Rect::new(0.0, 0.0, W, H), &pal);

        // 1. Leather title bar with metal file menu + search + controls.
        HarnessMenuBar {
            rect: Rect::new(8.0, 6.0, 1328.0, 78.0),
            menus: vec![
                "File".into(),
                "Edit".into(),
                "View".into(),
                "Navigate".into(),
                "Tools".into(),
                "Agent".into(),
                "Help".into(),
            ],
            search_placeholder: "Search code, modules, or agent tasks...".into(),
            palette: pal.clone(),
        }
        .render(r, Rect::new(8.0, 6.0, 1328.0, 78.0));

        // 2. Large central LEATHER card (primary workspace).
        let center_card = Rect::new(314.0, 88.0, 670.0, 646.0);
        draw_leather_card(r, center_card, &pal, 12.0);
        // Stitched seam accents on the leather card around the dark panes.
        r.stroke_rounded_rect(
            Rect::new(320.0, 93.0, 658.0, 440.0),
            6.0,
            [
                pal.leather_deep[0],
                pal.leather_deep[1],
                pal.leather_deep[2],
                0.85,
            ],
            1.6,
        );
        r.stroke_rounded_rect(
            Rect::new(320.0, 537.0, 658.0, 194.0),
            6.0,
            [
                pal.leather_deep[0],
                pal.leather_deep[1],
                pal.leather_deep[2],
                0.85,
            ],
            1.6,
        );

        // File tabs (real HarnessTabStrip, apocalyptic style).
        let tab_rect = Rect::new(321.0, 94.0, 656.0, 32.0);
        HarnessTabStrip::new(
            tab_rect,
            vec![
                "generator_patch.py".into(),
                "relay_logic.py".into(),
                "radiation_mod.py".into(),
                "geo_scan.py".into(),
            ],
            0,
        )
        .with_tab_positions(vec![14.0, 188.0, 342.0, 509.0])
        .with_palette(pal.clone())
        .render(r, tab_rect);

        // Editor (real HarnessCodeEditor, apocalyptic style) + popover.
        let ed = Rect::new(321.0, 126.0, 656.0, 404.0);
        let pop = Rect::new(372.0, 264.0, 516.0, 67.0);
        HarnessCodeEditor {
            rect: ed,
            title: "src › power › generator_patch.py".into(),
            lines: code_lines(),
            font_size: 11.6,
            line_height: 13.2,
            palette: pal.clone(),
            popover: Some(HarnessAgentPopover {
                rect: pop,
                title: "AI AGENT PATCH: LOAD-SHEDDING & BACKUP RELAY REFACTOR  ·  CONFIDENCE: 94%"
                    .into(),
                chips: vec![
                    "ACCEPT PATCH".into(),
                    "REWRITE".into(),
                    "EXPLAIN".into(),
                    "TESTS: PASSED".into(),
                ],
                palette: pal.clone(),
            }),
        }
        .render(r, ed);

        // Terminal dock in the lower part of the leather card.
        let term = Rect::new(321.0, 538.0, 656.0, 192.0);
        TerminalView {
            area: term,
            palette: pal.clone(),
        }
        .render(r, term);

        // 3. Left column: metal cards each backed by a stitched leather card.
        // Explorer backing + metal card.
        draw_leather_card(r, Rect::new(22.0, 102.0, 284.0, 408.0), &pal, 10.0);
        let web = Rect::new(30.0, 108.0, 268.0, 396.0);
        HarnessTreePanel {
            rect: web,
            title: "EXPLORER // PROJECT".into(),
            items: tree_items(),
            agents: vec![],
            palette: pal.clone(),
        }
        .render(r, web);

        // Active Agents backing + metal card.
        draw_leather_card(r, Rect::new(22.0, 520.0, 284.0, 224.0), &pal, 10.0);
        let agents = Rect::new(30.0, 526.0, 268.0, 212.0);
        HarnessAgentsPanel {
            rect: agents,
            title: "ACTIVE AGENTS".into(),
            agents: vec![
                SalvageAgent {
                    name: "SCAVENGER_AI".into(),
                    state: "[PLANNING]".into(),
                    detail: "CPU: 53.8%, State: Telemetry".into(),
                },
                SalvageAgent {
                    name: "REPAIR_BOT".into(),
                    state: "[PATCHING]".into(),
                    detail: "DPU: 123%, State: Performance".into(),
                },
                SalvageAgent {
                    name: "SECTOR_SCOUT".into(),
                    state: "[MONITORING]".into(),
                    detail: "CPU: 79%, State: Telemetry".into(),
                },
            ],
            buttons: vec![
                "Settings".into(),
                "Git Actions".into(),
                "Project Folder".into(),
            ],
            palette: pal.clone(),
        }
        .render(r, agents);

        // 4. Right column: metal cards backed by leather cards.
        // Copilot backing + metal card.
        draw_leather_card(r, Rect::new(993.0, 102.0, 330.0, 258.0), &pal, 10.0);
        let copilot = Rect::new(1001.0, 108.0, 314.0, 246.0);
        HarnessCopilotPanel {
            rect: copilot,
            title: "AI AGENT COPILOT".into(),
            lines: vec![
                (
                    "Agent: \"Refactoring generator_patch.py to handle".into(),
                    pal.warm_text,
                ),
                (
                    "emergency load-shedding when fuel_res <".into(),
                    pal.warm_text,
                ),
                ("CRITICAL_RESERVE.\"".into(), pal.warm_text),
                (String::new(), pal.warm_text),
                (
                    "• Analysis: Replaced hard shutdown_grid() at".into(),
                    pal.warm_text,
                ),
                (
                    "line 14 with 40% load shedding and fallback".into(),
                    pal.warm_text,
                ),
                ("to RESERVE_B.".into(), pal.warm_text),
                (String::new(), pal.warm_text),
                ("• Recommendation: Verification in".into(), pal.warm_text),
                ("tests/power.test.py.".into(), pal.warm_text),
            ],
            input_text: "Input: \"Verify backup relay fallback logic\"".into(),
            send_label: "Send".into(),
            context_label: "Context: src/power/".into(),
            palette: pal.clone(),
        }
        .render(r, copilot);

        // Graph backing + metal card.
        draw_leather_card(r, Rect::new(993.0, 370.0, 330.0, 192.0), &pal, 10.0);
        let graph = Rect::new(1001.0, 376.0, 314.0, 180.0);
        SchemaGraphView {
            area: graph,
            palette: pal.clone(),
        }
        .render(r, graph);

        // Problems backing + metal card.
        draw_leather_card(r, Rect::new(993.0, 571.0, 330.0, 170.0), &pal, 10.0);
        let problems = Rect::new(1001.0, 577.0, 314.0, 158.0);
        HarnessProblemsPanel {
            rect: problems,
            title: "PROBLEMS & DIAGNOSTICS".into(),
            errors: 0,
            warnings: 2,
            infos: 1,
            rows: vec![
                DiagnosticRow {
                    kind: 1,
                    text: "Line 17: Unused import \"sys\"".into(),
                },
                DiagnosticRow {
                    kind: 1,
                    text: "Line 29: \"grid_load_res\" may be undefined".into(),
                },
                DiagnosticRow {
                    kind: 2,
                    text: "Line 35: Function \"activate_backup_relay\" is asynchronous".into(),
                },
            ],
            status_parts: vec![
                ("[Typecheck: OK]".into(), pal.code_green),
                (" [Linters: 2 warnings]".into(), pal.gold),
                (" [Code Quality: 96%]".into(), pal.code_green),
            ],
            palette: pal.clone(),
        }
        .render(r, problems);

        // 5. Full-width leather footer status strip.
        let foot = Rect::new(0.0, 735.0, W, 21.0);
        HarnessStatusBar {
            rect: foot,
            left: vec![
                StatusRun {
                    text: "BRANCH: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "master-patch".into(),
                    color: TokenColor::Text,
                },
                StatusRun {
                    text: "  ·  PYTHON 3.12  ·  BUILD: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "PASS".into(),
                    color: TokenColor::Green,
                },
                StatusRun {
                    text: "  ·  AGENT: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "READY".into(),
                    color: TokenColor::Green,
                },
                StatusRun {
                    text: "  ·  UTF-8  ·  GIT: ".into(),
                    color: TokenColor::Dim,
                },
                StatusRun {
                    text: "CLEAN".into(),
                    color: TokenColor::Green,
                },
            ],
            right: vec![],
            palette: pal,
        }
        .render(r, foot);
    }
}
