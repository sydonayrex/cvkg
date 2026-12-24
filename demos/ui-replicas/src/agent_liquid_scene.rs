#![allow(clippy::too_many_arguments)]
//! Liquid-glass agentic coding workspace demo.
//!
//! Combines chat inbox, conversation, kanban, and agent orchestration.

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
        width: 1600,
        height: 960,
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

        // Background gradient-like layers.
        r.fill_rect(rect, hex(0x0a1020));
        r.fill_rect(Rect::new(ox + 40.0, oy + 60.0, 520.0, 520.0), alpha(hex(0x2b5ea8), 0.18));
        r.fill_rect(Rect::new(ox + 980.0, oy + 120.0, 520.0, 420.0), alpha(hex(0x7a4bd6), 0.16));
        r.fill_rect(Rect::new(ox + 520.0, oy + 520.0, 560.0, 360.0), alpha(hex(0x2bb6a8), 0.10));

        glass_panel(r, ox + 24.0, oy + 24.0, rect.width - 48.0, 72.0, 20.0);
        draw_topbar(r, ox + 24.0, oy + 24.0, rect.width - 48.0);

        // Main columns.
        let left_x = ox + 24.0;
        let left_y = oy + 112.0;
        let left_w = 340.0;
        let mid_x = left_x + left_w + 20.0;
        let mid_w = 760.0;
        let right_x = mid_x + mid_w + 20.0;
        let right_w = rect.width - (right_x - ox) - 24.0;
        let body_h = rect.height - 136.0;

        glass_panel(r, left_x, left_y, left_w, body_h, 24.0);
        glass_panel(r, mid_x, left_y, mid_w, body_h, 24.0);
        glass_panel(r, right_x, left_y, right_w, body_h, 24.0);

        draw_inbox(r, left_x, left_y, left_w, body_h);
        draw_chat(r, mid_x, left_y, mid_w, body_h);
        draw_orchestration(r, right_x, left_y, right_w, body_h);
    }
}

fn glass_panel(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.07));
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.18), 1.0);
    r.stroke_rounded_rect(Rect::new(x + 1.0, y + 1.0, w - 2.0, h - 2.0), radius - 1.0, alpha(hex(0x9fd7ff), 0.10), 1.0);
}

fn glass_chip(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, fill: [f32; 4], stroke: [f32; 4]) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, h / 2.0, fill);
    r.stroke_rounded_rect(rect, h / 2.0, stroke, 1.0);
}

fn draw_topbar(r: &mut dyn Renderer, x: f32, y: f32, w: f32) {
    let title = gi_strong("CVKG Agent Workspace", 24.0, hex(0xf3f8ff));
    title.render(r, Rect::new(x + 24.0, y + 20.0, 400.0, 32.0));
    let sub = t("Chat inbox • Kanban • Agent orchestration", 13.0, alpha(hex(0xd7e8ff), 0.72));
    sub.render(r, Rect::new(x + 26.0, y + 46.0, 400.0, 20.0));

    let chips = [
        ("3 agents live", hex(0x63d6a6)),
        ("12 tasks", hex(0x8cc7ff)),
        ("Liquid Glass", hex(0xc7a6ff)),
    ];
    let mut cx = x + w - 24.0;
    for (label, color) in chips.iter().rev() {
        let tw = text_width(label, 12.0, false);
        let cw = tw + 28.0;
        cx -= cw;
        glass_chip(r, cx, y + 24.0, cw, 28.0, alpha(*color, 0.14), alpha(*color, 0.35));
        r.fill_rounded_rect(Rect::new(cx + 10.0, y + 35.0, 6.0, 6.0), 3.0, *color);
        t(*label, 12.0, hex(0xeaf4ff)).render(r, Rect::new(cx + 22.0, y + 30.0, tw + 4.0, 16.0));
        cx -= 10.0;
    }
}

fn draw_inbox(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    gi_strong("Inbox", 18.0, hex(0xf2f7ff)).render(r, Rect::new(x + 20.0, y + 20.0, 120.0, 24.0));
    t("Threads and agent runs", 12.0, alpha(hex(0xd7e8ff), 0.65)).render(r, Rect::new(x + 20.0, y + 42.0, 200.0, 16.0));

    glass_chip(r, x + w - 86.0, y + 20.0, 66.0, 26.0, alpha(hex(0x8cc7ff), 0.14), alpha(hex(0x8cc7ff), 0.28));
    t("+ New", 12.0, hex(0xeaf4ff)).render(r, Rect::new(x + w - 70.0, y + 26.0, 50.0, 14.0));

    // search
    glass_panel(r, x + 18.0, y + 72.0, w - 36.0, 40.0, 12.0);
    icon("search", 14.0, alpha(hex(0xd7e8ff), 0.6)).render(r, Rect::new(x + 30.0, y + 85.0, 14.0, 14.0));
    t("Search chats, tasks, agents...", 12.5, alpha(hex(0xd7e8ff), 0.55)).render(r, Rect::new(x + 52.0, y + 84.0, 240.0, 16.0));

    let entries = vec![
        SessionEntry { id:"s1".into(), title:"Build diff review UI".into(), status:SessionStatus::Running, updated_label:"now".into(), unread:true },
        SessionEntry { id:"s2".into(), title:"Fix parser edge cases".into(), status:SessionStatus::WaitingApproval, updated_label:"2m".into(), unread:true },
        SessionEntry { id:"s3".into(), title:"Workspace polish".into(), status:SessionStatus::Done, updated_label:"18m".into(), unread:false },
        SessionEntry { id:"s4".into(), title:"Release checklist".into(), status:SessionStatus::Idle, updated_label:"1h".into(), unread:false },
    ];
    let list = SessionList::new(entries);
    list.render(r, Rect::new(x + 18.0, y + 128.0, w - 36.0, 280.0));

    // Orchestration mini status.
    gi_strong("Agents", 14.0, hex(0xf2f7ff)).render(r, Rect::new(x + 20.0, y + 430.0, 80.0, 20.0));
    let agents = [
        ("Planner", "mapping tasks", hex(0x8cc7ff), 0.92),
        ("Builder", "editing components", hex(0x63d6a6), 0.68),
        ("Reviewer", "checking diff", hex(0xc7a6ff), 0.44),
    ];
    let mut ay = y + 458.0;
    for (name, detail, color, pct) in agents {
        glass_panel(r, x + 18.0, ay, w - 36.0, 56.0, 14.0);
        r.fill_rounded_rect(Rect::new(x + 32.0, ay + 20.0, 10.0, 10.0), 5.0, color);
        t(name, 13.0, hex(0xf0f6ff)).render(r, Rect::new(x + 50.0, ay + 12.0, 120.0, 16.0));
        t(detail, 11.5, alpha(hex(0xd7e8ff), 0.62)).render(r, Rect::new(x + 50.0, ay + 30.0, 170.0, 14.0));
        let bar_x = x + w - 126.0;
        r.fill_rounded_rect(Rect::new(bar_x, ay + 24.0, 90.0, 6.0), 3.0, alpha(hex(0xffffff), 0.10));
        r.fill_rounded_rect(Rect::new(bar_x, ay + 24.0, 90.0 * pct, 6.0), 3.0, color);
        ay += 66.0;
    }

    // inbox footer
    t("Shift+Enter queue • / commands • @ files", 11.0, alpha(hex(0xd7e8ff), 0.45)).render(r, Rect::new(x + 22.0, y + h - 28.0, w - 44.0, 14.0));
}

fn draw_chat(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    gi_strong("Agent chat", 18.0, hex(0xf2f7ff)).render(r, Rect::new(x + 22.0, y + 20.0, 120.0, 24.0));
    t("cvkg / feature-ui / thread #24", 12.0, alpha(hex(0xd7e8ff), 0.65)).render(r, Rect::new(x + 22.0, y + 42.0, 260.0, 16.0));

    glass_chip(r, x + w - 210.0, y + 20.0, 84.0, 26.0, alpha(hex(0x63d6a6), 0.14), alpha(hex(0x63d6a6), 0.30));
    t("Live", 12.0, hex(0xeaf4ff)).render(r, Rect::new(x + w - 186.0, y + 26.0, 40.0, 14.0));
    glass_chip(r, x + w - 116.0, y + 20.0, 92.0, 26.0, alpha(hex(0xffffff), 0.08), alpha(hex(0xffffff), 0.18));
    t("Share", 12.0, hex(0xeaf4ff)).render(r, Rect::new(x + w - 90.0, y + 26.0, 40.0, 14.0));

    // Chat transcript area
    let tx = x + 20.0;
    let tw = w - 40.0;
    let mut ty = y + 78.0;

    // user bubble
    let user = "Make the diff review and approval flow feel calm, but keep the power-user controls visible.";
    let ub_w = 470.0;
    let ub_h = 56.0;
    let ub_x = tx + tw - ub_w;
    r.fill_rounded_rect(Rect::new(ub_x, ty, ub_w, ub_h), 18.0, alpha(hex(0x6ea8ff), 0.22));
    r.stroke_rounded_rect(Rect::new(ub_x, ty, ub_w, ub_h), 18.0, alpha(hex(0xaed0ff), 0.28), 1.0);
    t("You", 11.0, alpha(hex(0xd7e8ff), 0.62)).render(r, Rect::new(ub_x + 16.0, ty + 10.0, 40.0, 12.0));
    t(user, 13.0, hex(0xf2f8ff)).render(r, Rect::new(ub_x + 16.0, ty + 28.0, ub_w - 32.0, 18.0));
    ty += ub_h + 18.0;

    // assistant message
    gi_strong("CVKG Agent", 13.0, hex(0xf2f7ff)).render(r, Rect::new(tx, ty, 100.0, 16.0));
    t("planned • 3 files", 11.0, alpha(hex(0xd7e8ff), 0.55)).render(r, Rect::new(tx + 92.0, ty + 2.0, 100.0, 12.0));
    ty += 22.0;
    let msg = "I’ll split the work into parser/state, diff view, and approval card. The UI stays glassy; actions remain explicit.";
    r.fill_rounded_rect(Rect::new(tx, ty, 560.0, 52.0), 16.0, alpha(hex(0xffffff), 0.06));
    r.stroke_rounded_rect(Rect::new(tx, ty, 560.0, 52.0), 16.0, alpha(hex(0xffffff), 0.12), 1.0);
    t(msg, 13.0, hex(0xeaf2ff)).render(r, Rect::new(tx + 16.0, ty + 18.0, 528.0, 18.0));
    ty += 66.0;

    // Tool call card
    let run = ToolRun {
        id: "t1".into(),
        name: "shell".into(),
        args: json!({"cmd":"cargo test -p cvkg-components --lib"}),
        state: ToolRunState::Succeeded,
        output: Some("152 passed; 0 failed".into()),
        exit_code: Some(0),
        approval_id: None,
    };
    ToolCallCard::new(run).collapsed(false).render(r, Rect::new(tx, ty, 560.0, 156.0));
    ty += 172.0;

    // Approval card
    let req = ApprovalRequest {
        id: "a1".into(),
        title: "Apply patch to diff view".into(),
        command_preview: Some("git apply --cached diff_view.patch".into()),
        reason: "The change updates line-number layout and keeps the approval action explicit.".into(),
        risk: RiskLevel::Low,
    };
    ApprovalCard::new(req).render(r, Rect::new(tx, ty, 560.0, 188.0));
    ty += 204.0;

    // assistant follow-up
    r.fill_rounded_rect(Rect::new(tx, ty, 420.0, 44.0), 14.0, alpha(hex(0x63d6a6), 0.10));
    r.stroke_rounded_rect(Rect::new(tx, ty, 420.0, 44.0), 14.0, alpha(hex(0x63d6a6), 0.22), 1.0);
    t("Ready when you approve. I can also queue the next task.", 13.0, hex(0xdcf8ee)).render(r, Rect::new(tx + 14.0, ty + 14.0, 392.0, 16.0));

    // Composer
    let composer_y = y + h - 110.0;
    glass_panel(r, tx, composer_y, tw, 86.0, 18.0);
    t("Ask the agents to build, review, or ship...", 14.0, alpha(hex(0xd7e8ff), 0.52)).render(r, Rect::new(tx + 18.0, composer_y + 18.0, 420.0, 18.0));
    let actions = ["@file", "/plan", "Attach diff"];
    let mut ax = tx + 18.0;
    for a in actions {
        let aw = text_width(a, 11.5, false) + 20.0;
        glass_chip(r, ax, composer_y + 48.0, aw, 24.0, alpha(hex(0xffffff), 0.06), alpha(hex(0xffffff), 0.14));
        t(a, 11.5, alpha(hex(0xeaf4ff), 0.82)).render(r, Rect::new(ax + 10.0, composer_y + 53.0, aw - 20.0, 14.0));
        ax += aw + 8.0;
    }
    glass_chip(r, tx + tw - 88.0, composer_y + 44.0, 70.0, 30.0, alpha(hex(0x7cc6ff), 0.22), alpha(hex(0x7cc6ff), 0.34));
    t("Send", 12.5, hex(0xf2f9ff)).render(r, Rect::new(tx + tw - 66.0, composer_y + 52.0, 40.0, 14.0));
}

fn draw_orchestration(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    gi_strong("Kanban + Orchestration", 18.0, hex(0xf2f7ff)).render(r, Rect::new(x + 20.0, y + 20.0, 260.0, 24.0));
    t("Visible plan, explicit ownership", 12.0, alpha(hex(0xd7e8ff), 0.65)).render(r, Rect::new(x + 20.0, y + 42.0, 240.0, 16.0));

    let cols = [
        ("Todo", hex(0x8cc7ff)),
        ("Running", hex(0x63d6a6)),
        ("Review", hex(0xc7a6ff)),
    ];
    let gap = 12.0;
    let col_w = (w - 40.0 - gap * 2.0) / 3.0;
    let col_y = y + 76.0;
    let col_h = 320.0;
    for (i, (name, color)) in cols.iter().enumerate() {
        let cx = x + 20.0 + i as f32 * (col_w + gap);
        glass_panel(r, cx, col_y, col_w, col_h, 18.0);
        r.fill_rounded_rect(Rect::new(cx + 14.0, col_y + 16.0, 8.0, 8.0), 4.0, *color);
        t(*name, 13.0, hex(0xf0f6ff)).render(r, Rect::new(cx + 28.0, col_y + 12.0, 80.0, 16.0));
    }

    // cards
    kanban_card(r, x + 20.0 + 10.0, col_y + 46.0, col_w - 20.0, "Parse diff hunks", "Parser state machine", "P1", hex(0x8cc7ff));
    kanban_card(r, x + 20.0 + 10.0, col_y + 132.0, col_w - 20.0, "Design approval copy", "UX writing pass", "P2", hex(0x8cc7ff));

    kanban_card(r, x + 20.0 + col_w + gap + 10.0, col_y + 46.0, col_w - 20.0, "Wire ToolCallCard", "Render args + output", "Live", hex(0x63d6a6));
    kanban_card(r, x + 20.0 + col_w + gap + 10.0, col_y + 132.0, col_w - 20.0, "Approval handlers", "Click -> decision", "Live", hex(0x63d6a6));

    kanban_card(r, x + 20.0 + (col_w + gap) * 2.0 + 10.0, col_y + 46.0, col_w - 20.0, "Review diff layout", "Narrow-width clamp", "QA", hex(0xc7a6ff));

    // Agent orchestration lane
    let lane_y = y + 418.0;
    gi_strong("Orchestration lane", 14.0, hex(0xf2f7ff)).render(r, Rect::new(x + 20.0, lane_y, 180.0, 20.0));
    glass_panel(r, x + 18.0, lane_y + 28.0, w - 36.0, h - (lane_y - y) - 48.0, 18.0);

    let steps = [
        ("1. Plan", "split into parser/view/approval", true, hex(0x8cc7ff)),
        ("2. Build", "components wired to UI state", true, hex(0x63d6a6)),
        ("3. Review", "diff + tests + narrow rows", false, hex(0xc7a6ff)),
        ("4. Ship", "tag, push, report", false, hex(0xffcf7a)),
    ];
    let mut sy = lane_y + 48.0;
    for (title, detail, done, color) in steps {
        let row = Rect::new(x + 34.0, sy, w - 68.0, 44.0);
        r.fill_rounded_rect(row, 12.0, alpha(hex(0xffffff), if done { 0.08 } else { 0.04 }));
        r.stroke_rounded_rect(row, 12.0, alpha(color, if done { 0.30 } else { 0.16 }), 1.0);
        let dot = Rect::new(x + 46.0, sy + 16.0, 12.0, 12.0);
        r.fill_rounded_rect(dot, 6.0, if done { color } else { alpha(hex(0xffffff), 0.10) });
        if done {
            t("✓", 10.0, hex(0x08131f)).render(r, Rect::new(x + 49.0, sy + 16.0, 10.0, 10.0));
        }
        t(title, 13.0, hex(0xf2f7ff)).render(r, Rect::new(x + 68.0, sy + 8.0, 80.0, 14.0));
        t(detail, 11.5, alpha(hex(0xd7e8ff), 0.65)).render(r, Rect::new(x + 68.0, sy + 25.0, 240.0, 14.0));
        let pill = if done { "done" } else { "next" };
        let pw = text_width(pill, 10.5, false) + 16.0;
        glass_chip(r, x + w - 52.0 - pw, sy + 12.0, pw, 20.0, alpha(color, 0.14), alpha(color, 0.26));
        t(pill, 10.5, hex(0xeaf4ff)).render(r, Rect::new(x + w - 44.0 - pw, sy + 16.0, pw - 16.0, 12.0));
        sy += 54.0;
    }
}

fn kanban_card(r: &mut dyn Renderer, x: f32, y: f32, w: f32, title: &str, detail: &str, tag: &str, color: [f32; 4]) {
    glass_panel(r, x, y, w, 74.0, 14.0);
    t(title, 13.0, hex(0xf1f7ff)).render(r, Rect::new(x + 12.0, y + 12.0, w - 24.0, 16.0));
    t(detail, 11.0, alpha(hex(0xd7e8ff), 0.62)).render(r, Rect::new(x + 12.0, y + 32.0, w - 24.0, 14.0));
    let tw = text_width(tag, 10.0, false) + 16.0;
    glass_chip(r, x + 12.0, y + 50.0, tw, 18.0, alpha(color, 0.14), alpha(color, 0.28));
    t(tag, 10.0, hex(0xeaf4ff)).render(r, Rect::new(x + 20.0, y + 54.0, tw - 16.0, 10.0));
}
