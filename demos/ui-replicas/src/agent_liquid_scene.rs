#![allow(clippy::too_many_arguments)]
//! Liquid-metal agentic coding workspace demo.
//!
//! Combines chat inbox, conversation, kanban, and agent orchestration.
//! Visual language follows Apple's Liquid Glass layering guidance adapted to a
//! metallic CVKG aesthetic: controls/navigation on a functional metal layer,
//! content on a darker work surface.

use cvkg::core::{Never, Rect, Renderer, View};
use cvkg::prelude::*;
use cvkg_components::agent_run::{ApprovalRequest, RiskLevel, ToolRun, ToolRunState};
use cvkg_components::approval_card::ApprovalCard;
use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};
use cvkg_components::tool_call_card::ToolCallCard;
use serde_json::json;

use crate::scenes::SceneSpec;
use crate::ui::{alpha, gi_strong, hex, icon, t, text_width};

pub fn scene_spec() -> SceneSpec {
    SceneSpec {
        name: "cvkg_agent_liquid",
        width: 1680,
        height: 980,
        render: render_liquid_agent,
    }
}

fn render_liquid_agent(renderer: &mut dyn Renderer, rect: Rect) {
    LiquidAgentScene.render(renderer, rect);
}

#[derive(Clone)]
struct LiquidAgentScene;

impl View for LiquidAgentScene {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let ox = rect.x;
        let oy = rect.y;

        // Base: dark machined metal.
        r.fill_rect(rect, hex(0x111418));
        // Liquid metal blobs.
        metal_blob(r, ox + 80.0, oy + 60.0, 520.0, 300.0, alpha(hex(0xcfd8e3), 0.10), alpha(hex(0x6f879b), 0.08));
        metal_blob(r, ox + 1120.0, oy + 90.0, 420.0, 280.0, alpha(hex(0xd8c08a), 0.10), alpha(hex(0x7f6a45), 0.06));
        metal_blob(r, ox + 700.0, oy + 640.0, 560.0, 260.0, alpha(hex(0x9fd3ff), 0.08), alpha(hex(0x4f6f8a), 0.06));

        let pad = 28.0;
        let top_h = 76.0;
        metal_panel(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h, 18.0, true);
        draw_topbar(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h);

        let gap = 20.0;
        let body_y = oy + pad + top_h + gap;
        let body_h = rect.height - (body_y - oy) - pad;
        let left_w = 340.0;
        let right_w = 420.0;
        let mid_w = rect.width - pad * 2.0 - left_w - right_w - gap * 2.0;
        let left_x = ox + pad;
        let mid_x = left_x + left_w + gap;
        let right_x = mid_x + mid_w + gap;

        // Navigation/control layer (metal) on left/right; content surface in middle.
        metal_panel(r, left_x, body_y, left_w, body_h, 22.0, true);
        content_surface(r, mid_x, body_y, mid_w, body_h, 22.0);
        metal_panel(r, right_x, body_y, right_w, body_h, 22.0, true);

        draw_inbox(r, left_x, body_y, left_w, body_h);
        draw_chat(r, mid_x, body_y, mid_w, body_h);
        draw_orchestration(r, right_x, body_y, right_w, body_h);
    }
}

fn metal_blob(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, light: [f32; 4], dark: [f32; 4]) {
    // Layered "mercury" blob.
    r.fill_rounded_rect(Rect::new(x, y, w, h), w.min(h) * 0.42, dark);
    r.fill_rounded_rect(Rect::new(x + 24.0, y + 18.0, w * 0.72, h * 0.55), w.min(h) * 0.35, light);
    r.fill_rounded_rect(Rect::new(x + 40.0, y + 28.0, w * 0.42, h * 0.18), w.min(h) * 0.20, alpha(hex(0xffffff), 0.10));
    r.stroke_rounded_rect(Rect::new(x, y, w, h), w.min(h) * 0.42, alpha(hex(0xe8eef5), 0.10), 1.0);
}

fn metal_panel(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32, strong: bool) {
    let rect = Rect::new(x, y, w, h);
    let base = if strong { hex(0x20262c) } else { hex(0x181d22) };
    r.fill_rounded_rect(rect, radius, base);
    // brushed/reflective bands
    r.fill_rounded_rect(Rect::new(x + 1.0, y + 1.0, w - 2.0, 26.0), radius - 1.0, alpha(hex(0xffffff), 0.11));
    r.fill_rounded_rect(Rect::new(x + 1.0, y + 30.0, w - 2.0, 10.0), 0.0, alpha(hex(0xffffff), 0.03));
    r.fill_rounded_rect(Rect::new(x + 1.0, y + h * 0.55, w - 2.0, 14.0), 0.0, alpha(hex(0xffffff), 0.015));
    // bottom shadow
    r.fill_rounded_rect(Rect::new(x + 1.0, y + h - 24.0, w - 2.0, 22.0), 0.0, alpha(hex(0x000000), 0.22));
    // chrome edge
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xe7edf3), 0.18), 1.0);
    r.stroke_rounded_rect(Rect::new(x + 1.0, y + 1.0, w - 2.0, h - 2.0), radius - 1.0, alpha(hex(0x000000), 0.55), 1.0);
}

fn content_surface(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, hex(0x14181c));
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xc8d4de), 0.10), 1.0);
}

fn metal_chip(r: &mut dyn Renderer, x: f32, y: f32, label: &str, color: [f32; 4]) -> f32 {
    let tw = text_width(label, 12.0, false);
    let w = tw + 26.0;
    r.fill_rounded_rect(Rect::new(x, y, w, 28.0), 14.0, alpha(color, 0.10));
    r.stroke_rounded_rect(Rect::new(x, y, w, 28.0), 14.0, alpha(color, 0.28), 1.0);
    r.fill_rounded_rect(Rect::new(x + 10.0, y + 11.0, 6.0, 6.0), 3.0, color);
    t(label, 12.0, hex(0xe7eef5)).render(r, Rect::new(x + 21.0, y + 7.0, tw + 2.0, 14.0));
    w
}

fn draw_topbar(r: &mut dyn Renderer, x: f32, y: f32, w: f32, _h: f32) {
    gi_strong("CVKG Agent Workspace", 26.0, hex(0xf2f6fa)).render(r, Rect::new(x + 24.0, y + 18.0, 420.0, 30.0));
    t("Liquid metal controls. Content stays clear.", 13.0, alpha(hex(0xd5dde5), 0.68))
        .render(r, Rect::new(x + 24.0, y + 48.0, 420.0, 16.0));

    let mut cx = x + w - 24.0;
    for (label, color) in [("3 agents live", hex(0x7fd0a6)), ("12 tasks", hex(0x9bc7ff)), ("v0.5.4", hex(0xd7b06a))] {
        let tw = text_width(label, 12.0, false);
        let cw = tw + 18.0;
        cx -= cw;
        r.fill_rounded_rect(Rect::new(cx, y + 24.0, cw, 30.0), 15.0, alpha(hex(0x000000), 0.18));
        r.stroke_rounded_rect(Rect::new(cx, y + 24.0, cw, 30.0), 15.0, alpha(color, 0.24), 1.0);
        t(label, 12.0, hex(0xe7eef5)).render(r, Rect::new(cx + 9.0, y + 31.0, tw + 2.0, 14.0));
        cx -= 10.0;
    }
}

fn section_title(r: &mut dyn Renderer, x: f32, y: f32, title: &str, subtitle: &str) {
    gi_strong(title, 20.0, hex(0xf2f6fa)).render(r, Rect::new(x, y, 280.0, 24.0));
    t(subtitle, 12.0, alpha(hex(0xd5dde5), 0.62)).render(r, Rect::new(x, y + 24.0, 320.0, 16.0));
}

fn draw_inbox(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    section_title(r, x + 22.0, y + 22.0, "Inbox", "Threads and agent runs");

    // Search control on metal layer.
    r.fill_rounded_rect(Rect::new(x + 20.0, y + 74.0, w - 40.0, 42.0), 12.0, alpha(hex(0x000000), 0.22));
    r.stroke_rounded_rect(Rect::new(x + 20.0, y + 74.0, w - 40.0, 42.0), 12.0, alpha(hex(0xffffff), 0.10), 1.0);
    icon("search", 14.0, alpha(hex(0xd5dde5), 0.60)).render(r, Rect::new(x + 34.0, y + 88.0, 14.0, 14.0));
    t("Search chats, tasks, agents...", 12.5, alpha(hex(0xd5dde5), 0.55)).render(r, Rect::new(x + 56.0, y + 87.0, 220.0, 16.0));

    let entries = vec![
        SessionEntry { id:"s1".into(), title:"Build diff review UI".into(), status:SessionStatus::Running, updated_label:"now".into(), unread:true },
        SessionEntry { id:"s2".into(), title:"Fix parser edge cases".into(), status:SessionStatus::WaitingApproval, updated_label:"2m".into(), unread:true },
        SessionEntry { id:"s3".into(), title:"Workspace polish".into(), status:SessionStatus::Done, updated_label:"18m".into(), unread:false },
        SessionEntry { id:"s4".into(), title:"Release checklist".into(), status:SessionStatus::Idle, updated_label:"1h".into(), unread:false },
    ];
    SessionList::new(entries).render(r, Rect::new(x + 20.0, y + 132.0, w - 40.0, 260.0));

    gi_strong("Agents", 15.0, hex(0xf2f6fa)).render(r, Rect::new(x + 22.0, y + 418.0, 80.0, 20.0));
    let agents = [
        ("Planner", "mapping tasks", hex(0x9bc7ff), 0.92),
        ("Builder", "editing components", hex(0x7fd0a6), 0.68),
        ("Reviewer", "checking diff", hex(0xd7b06a), 0.44),
    ];
    let mut ay = y + 448.0;
    for (name, detail, color, pct) in agents {
        r.fill_rounded_rect(Rect::new(x + 20.0, ay, w - 40.0, 56.0), 14.0, alpha(hex(0x000000), 0.18));
        r.stroke_rounded_rect(Rect::new(x + 20.0, ay, w - 40.0, 56.0), 14.0, alpha(hex(0xffffff), 0.08), 1.0);
        r.fill_rounded_rect(Rect::new(x + 34.0, ay + 22.0, 8.0, 8.0), 4.0, color);
        t(name, 13.0, hex(0xf1f6fa)).render(r, Rect::new(x + 50.0, ay + 10.0, 90.0, 16.0));
        t(detail, 11.0, alpha(hex(0xd5dde5), 0.60)).render(r, Rect::new(x + 50.0, ay + 30.0, 150.0, 14.0));
        let bar_x = x + w - 132.0;
        r.fill_rounded_rect(Rect::new(bar_x, ay + 25.0, 92.0, 6.0), 3.0, alpha(hex(0xffffff), 0.10));
        r.fill_rounded_rect(Rect::new(bar_x, ay + 25.0, 92.0 * pct, 6.0), 3.0, color);
        ay += 66.0;
        if ay + 56.0 > y + h - 24.0 { break; }
    }

    t("Shift+Enter queue  •  /plan  •  @files", 11.0, alpha(hex(0xd5dde5), 0.42)).render(r, Rect::new(x + 22.0, y + h - 28.0, w - 44.0, 14.0));
}

fn draw_chat(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    section_title(r, x + 24.0, y + 22.0, "Agent chat", "cvkg / feature-ui / thread #24");
    let _ = metal_chip(r, x + w - 220.0, y + 24.0, "Live", hex(0x7fd0a6));
    r.fill_rounded_rect(Rect::new(x + w - 118.0, y + 24.0, 94.0, 30.0), 15.0, alpha(hex(0x000000), 0.22));
    r.stroke_rounded_rect(Rect::new(x + w - 118.0, y + 24.0, 94.0, 30.0), 15.0, alpha(hex(0xffffff), 0.10), 1.0);
    t("Share", 12.0, hex(0xe7eef5)).render(r, Rect::new(x + w - 86.0, y + 31.0, 40.0, 14.0));

    let tx = x + 24.0;
    let tw = w - 48.0;
    let mut ty = y + 84.0;

    // User message (content bubble).
    let user = "Make the diff review and approval flow feel calm, but keep power-user controls visible.";
    let ub_w = (tw * 0.62).min(560.0);
    let ub_h = 62.0;
    let ub_x = tx + tw - ub_w;
    r.fill_rounded_rect(Rect::new(ub_x, ty, ub_w, ub_h), 18.0, alpha(hex(0x7fa7d8), 0.16));
    r.stroke_rounded_rect(Rect::new(ub_x, ty, ub_w, ub_h), 18.0, alpha(hex(0x9bc7ff), 0.22), 1.0);
    t("You", 11.0, alpha(hex(0xd5dde5), 0.62)).render(r, Rect::new(ub_x + 18.0, ty + 10.0, 30.0, 12.0));
    t(user, 13.0, hex(0xf2f6fa)).render(r, Rect::new(ub_x + 18.0, ty + 30.0, ub_w - 36.0, 18.0));
    ty += ub_h + 22.0;

    // Assistant intro.
    t("CVKG Agent", 12.0, alpha(hex(0xd5dde5), 0.72)).render(r, Rect::new(tx, ty, 90.0, 14.0));
    t("planned  •  3 files", 11.0, alpha(hex(0xd5dde5), 0.50)).render(r, Rect::new(tx + 84.0, ty + 1.0, 120.0, 12.0));
    ty += 20.0;
    r.fill_rounded_rect(Rect::new(tx, ty, 600.0, 58.0), 16.0, alpha(hex(0xffffff), 0.04));
    r.stroke_rounded_rect(Rect::new(tx, ty, 600.0, 58.0), 16.0, alpha(hex(0xffffff), 0.08), 1.0);
    t("Split into parser/state, diff view, and approval card. Actions stay explicit; the surface stays calm.", 13.0, hex(0xe6edf4))
        .render(r, Rect::new(tx + 18.0, ty + 20.0, 564.0, 18.0));
    ty += 76.0;

    // Tool card.
    let run = ToolRun {
        id: "t1".into(),
        name: "shell".into(),
        args: json!({"cmd":"cargo test -p cvkg-components --lib"}),
        state: ToolRunState::Succeeded,
        output: Some("152 passed; 0 failed".into()),
        exit_code: Some(0),
        approval_id: None,
    };
    ToolCallCard::new(run).collapsed(false).render(r, Rect::new(tx, ty, 620.0, 150.0));
    ty += 166.0;

    // Approval card.
    let req = ApprovalRequest {
        id: "a1".into(),
        title: "Apply diff view patch".into(),
        command_preview: Some("git apply --cached diff_view.patch".into()),
        reason: "Updates line-number layout and keeps the approval action explicit.".into(),
        risk: RiskLevel::Low,
    };
    ApprovalCard::new(req).render(r, Rect::new(tx, ty, 620.0, 184.0));
    ty += 200.0;

    // Follow-up.
    r.fill_rounded_rect(Rect::new(tx, ty, 430.0, 46.0), 14.0, alpha(hex(0x7fd0a6), 0.08));
    r.stroke_rounded_rect(Rect::new(tx, ty, 430.0, 46.0), 14.0, alpha(hex(0x7fd0a6), 0.20), 1.0);
    t("Ready when you approve. I can queue the next task.", 13.0, hex(0xdaf3e8)).render(r, Rect::new(tx + 16.0, ty + 15.0, 398.0, 16.0));

    // Composer (metal control layer).
    let composer_y = y + h - 112.0;
    metal_panel(r, tx, composer_y, tw, 88.0, 18.0, false);
    t("Ask the agents to build, review, or ship...", 14.0, alpha(hex(0xd5dde5), 0.52)).render(r, Rect::new(tx + 20.0, composer_y + 18.0, 420.0, 18.0));

    let actions = ["@file", "/plan", "Attach diff"];
    let mut ax = tx + 20.0;
    for a in actions {
        let aw = text_width(a, 11.5, false) + 20.0;
        r.fill_rounded_rect(Rect::new(ax, composer_y + 48.0, aw, 24.0), 12.0, alpha(hex(0x000000), 0.18));
        r.stroke_rounded_rect(Rect::new(ax, composer_y + 48.0, aw, 24.0), 12.0, alpha(hex(0xffffff), 0.10), 1.0);
        t(a, 11.5, alpha(hex(0xe7eef5), 0.82)).render(r, Rect::new(ax + 10.0, composer_y + 53.0, aw - 20.0, 14.0));
        ax += aw + 8.0;
    }
    r.fill_rounded_rect(Rect::new(tx + tw - 92.0, composer_y + 44.0, 72.0, 30.0), 15.0, alpha(hex(0xd7b06a), 0.18));
    r.stroke_rounded_rect(Rect::new(tx + tw - 92.0, composer_y + 44.0, 72.0, 30.0), 15.0, alpha(hex(0xd7b06a), 0.34), 1.0);
    t("Send", 12.5, hex(0xf6f1e8)).render(r, Rect::new(tx + tw - 70.0, composer_y + 52.0, 40.0, 14.0));
}

fn draw_orchestration(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    section_title(r, x + 22.0, y + 22.0, "Kanban + Orchestration", "Visible plan, explicit ownership");

    let cols = [("Todo", hex(0x9bc7ff)), ("Running", hex(0x7fd0a6)), ("Review", hex(0xd7b06a))];
    let gap = 12.0;
    let col_w = (w - 44.0 - gap * 2.0) / 3.0;
    let col_y = y + 78.0;
    let col_h = 320.0;
    for (i, (name, color)) in cols.iter().enumerate() {
        let cx = x + 22.0 + i as f32 * (col_w + gap);
        r.fill_rounded_rect(Rect::new(cx, col_y, col_w, col_h), 16.0, alpha(hex(0x000000), 0.16));
        r.stroke_rounded_rect(Rect::new(cx, col_y, col_w, col_h), 16.0, alpha(hex(0xffffff), 0.08), 1.0);
        r.fill_rounded_rect(Rect::new(cx + 14.0, col_y + 16.0, 8.0, 8.0), 4.0, *color);
        t(*name, 13.0, hex(0xf0f6fa)).render(r, Rect::new(cx + 28.0, col_y + 12.0, 80.0, 16.0));
    }

    kanban_card(r, x + 32.0, col_y + 46.0, col_w - 20.0, "Parse diff hunks", "Parser state machine", "P1", hex(0x9bc7ff));
    kanban_card(r, x + 32.0, col_y + 132.0, col_w - 20.0, "Design approval copy", "UX writing pass", "P2", hex(0x9bc7ff));
    kanban_card(r, x + 32.0 + col_w + gap, col_y + 46.0, col_w - 20.0, "Wire ToolCallCard", "Render args + output", "Live", hex(0x7fd0a6));
    kanban_card(r, x + 32.0 + col_w + gap, col_y + 132.0, col_w - 20.0, "Approval handlers", "Click -> decision", "Live", hex(0x7fd0a6));
    kanban_card(r, x + 32.0 + (col_w + gap) * 2.0, col_y + 46.0, col_w - 20.0, "Review diff layout", "Narrow-width clamp", "QA", hex(0xd7b06a));

    let lane_y = y + 418.0;
    gi_strong("Orchestration lane", 15.0, hex(0xf2f6fa)).render(r, Rect::new(x + 22.0, lane_y, 180.0, 20.0));
    r.fill_rounded_rect(Rect::new(x + 20.0, lane_y + 28.0, w - 40.0, h - (lane_y - y) - 48.0), 18.0, alpha(hex(0x000000), 0.16));
    r.stroke_rounded_rect(Rect::new(x + 20.0, lane_y + 28.0, w - 40.0, h - (lane_y - y) - 48.0), 18.0, alpha(hex(0xffffff), 0.08), 1.0);

    let steps = [
        ("1. Plan", "split into parser/view/approval", true, hex(0x9bc7ff)),
        ("2. Build", "components wired to UI state", true, hex(0x7fd0a6)),
        ("3. Review", "diff + tests + narrow rows", false, hex(0xd7b06a)),
        ("4. Ship", "tag, push, report", false, hex(0xc8d4de)),
    ];
    let mut sy = lane_y + 48.0;
    for (title, detail, done, color) in steps {
        let row = Rect::new(x + 34.0, sy, w - 68.0, 44.0);
        r.fill_rounded_rect(row, 12.0, alpha(hex(0xffffff), if done { 0.05 } else { 0.02 }));
        r.stroke_rounded_rect(row, 12.0, alpha(color, if done { 0.26 } else { 0.12 }), 1.0);
        let dot = Rect::new(x + 46.0, sy + 16.0, 12.0, 12.0);
        r.fill_rounded_rect(dot, 6.0, if done { color } else { alpha(hex(0xffffff), 0.10) });
        if done {
            t("✓", 10.0, hex(0x111418)).render(r, Rect::new(x + 49.0, sy + 16.0, 10.0, 10.0));
        }
        t(title, 13.0, hex(0xf2f6fa)).render(r, Rect::new(x + 68.0, sy + 8.0, 80.0, 14.0));
        t(detail, 11.5, alpha(hex(0xd5dde5), 0.62)).render(r, Rect::new(x + 68.0, sy + 25.0, 240.0, 14.0));
        let pill = if done { "done" } else { "next" };
        let pw = text_width(pill, 10.5, false) + 16.0;
        r.fill_rounded_rect(Rect::new(x + w - 52.0 - pw, sy + 12.0, pw, 20.0), 10.0, alpha(color, 0.12));
        r.stroke_rounded_rect(Rect::new(x + w - 52.0 - pw, sy + 12.0, pw, 20.0), 10.0, alpha(color, 0.22), 1.0);
        t(pill, 10.5, hex(0xe7eef5)).render(r, Rect::new(x + w - 44.0 - pw, sy + 16.0, pw - 16.0, 12.0));
        sy += 54.0;
    }
}

fn kanban_card(r: &mut dyn Renderer, x: f32, y: f32, w: f32, title: &str, detail: &str, tag: &str, color: [f32; 4]) {
    r.fill_rounded_rect(Rect::new(x, y, w, 74.0), 14.0, alpha(hex(0xffffff), 0.04));
    r.stroke_rounded_rect(Rect::new(x, y, w, 74.0), 14.0, alpha(hex(0xffffff), 0.08), 1.0);
    t(title, 13.0, hex(0xf1f6fa)).render(r, Rect::new(x + 12.0, y + 12.0, w - 24.0, 16.0));
    t(detail, 11.0, alpha(hex(0xd5dde5), 0.60)).render(r, Rect::new(x + 12.0, y + 32.0, w - 24.0, 14.0));
    let tw = text_width(tag, 10.0, false) + 16.0;
    r.fill_rounded_rect(Rect::new(x + 12.0, y + 50.0, tw, 18.0), 9.0, alpha(color, 0.12));
    r.stroke_rounded_rect(Rect::new(x + 12.0, y + 50.0, tw, 18.0), 9.0, alpha(color, 0.24), 1.0);
    t(tag, 10.0, hex(0xe7eef5)).render(r, Rect::new(x + 20.0, y + 54.0, tw - 16.0, 10.0));
}
