#![allow(clippy::too_many_arguments)]
//! Liquid-metal agentic coding workspace demo.
//!
//! Combines a chat inbox, conversation, kanban board, and agent orchestration
//! lane. The visual language follows the liquid-metal/mercury reference:
//! near-black backdrop, polished chrome pills with a bright horizon band and
//! faint iridescent rim glints, while working content sits on calm, solid,
//! high-contrast surfaces. The demo installs a dedicated theme context so the
//! shared `ApprovalCard`, `ToolCallCard`, and `SessionList` components inherit
//! the same calm palette.

use cvkg::core::{
    Never, Rect, Renderer, SemanticColors, View, clear_current_theme, set_current_theme,
};
use cvkg::prelude::*;
use cvkg_components::agent_run::{ApprovalRequest, RiskLevel, ToolRun, ToolRunState};
use cvkg_components::approval_card::ApprovalCard;
use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};
use cvkg_components::tool_call_card::ToolCallCard;
use serde_json::json;

use crate::scenes::SceneSpec;
use crate::ui::{alpha, gi_strong, hex, icon, para, strong, t, text_width, view_at};

const TEXT: u32 = 0xf1f6fb;
const MUTED: u32 = 0xa7b6c5;
const DIM: u32 = 0x8494a4;
const ACCENT: u32 = 0xbfdcf2;
const GREEN: u32 = 0x9be3c0;
const GOLD: u32 = 0xf0cd82;
const RED: u32 = 0xff9f98;
const CARD: u32 = 0x161d25;

pub fn scene_spec() -> SceneSpec {
    SceneSpec {
        name: "cvkg_agent_liquid",
        width: 1680,
        height: 980,
        render: render_liquid_agent,
    }
}

fn render_liquid_agent(renderer: &mut dyn Renderer, rect: Rect) {
    install_liquid_theme();
    LiquidAgentScene.render(renderer, rect);
    clear_current_theme();
}

/// Theme context consumed by the shared component library so cards, lists,
/// badges, and decision buttons match the liquid-metal workspace palette.
pub(crate) fn install_liquid_theme() {
    let color = |value: u32| {
        let [r, g, b, _] = hex(value);
        Color::new(r, g, b, 1.0)
    };
    set_current_theme(SemanticColors {
        primary: color(0xdbe8f4),
        secondary: color(0x93a6b8),
        accent: color(ACCENT),
        background: color(0x07090c),
        surface: color(0x121a22),
        error: color(RED),
        warning: color(GOLD),
        success: color(GREEN),
        text: color(TEXT),
        text_dim: color(DIM),
    });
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

        draw_backdrop(r, rect);

        let pad = 24.0;
        let top_h = 64.0;
        let gap = 16.0;
        let body_y = oy + pad + top_h + gap;
        let body_h = rect.height - (body_y - oy) - pad;

        metal_frame(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h, 18.0);
        draw_topbar(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h);

        let left_w = 316.0;
        let right_w = 496.0;
        let left_x = ox + pad;
        let mid_x = left_x + left_w + gap;
        let mid_w = rect.width - pad * 2.0 - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;

        // Control frame (metal) on left/right; reading content on a calm surface.
        metal_frame(r, left_x, body_y, left_w, body_h, 22.0);
        content_surface(r, mid_x, body_y, mid_w, body_h, 22.0);
        metal_frame(r, right_x, body_y, right_w, body_h, 22.0);

        draw_inbox(r, left_x, body_y, left_w, body_h);
        draw_chat(r, mid_x, body_y, mid_w, body_h);
        draw_board(r, right_x, body_y, right_w, body_h);
    }
}

// ============================================================================
// Liquid-metal visual primitives
// ============================================================================

fn draw_backdrop(r: &mut dyn Renderer, rect: Rect) {
    let ox = rect.x;
    let oy = rect.y;
    r.fill_rect(rect, hex(0x06080b));
    // Two-tone studio reflection: cool sky above, warmer ground below.
    r.fill_ellipse(
        Rect::new(ox + 140.0, oy - 120.0, 760.0, 360.0),
        alpha(hex(0x6f93b3), 0.16),
    );
    r.fill_ellipse(
        Rect::new(ox + 1180.0, oy + 40.0, 560.0, 340.0),
        alpha(hex(0xc9a56c), 0.10),
    );
    r.fill_ellipse(
        Rect::new(ox + 520.0, oy + 720.0, 760.0, 320.0),
        alpha(hex(0x4f8b93), 0.12),
    );
    r.fill_rounded_rect(
        Rect::new(ox + 80.0, oy + 14.0, rect.width - 160.0, 1.0),
        0.5,
        alpha(hex(0xdfeaf5), 0.07),
    );
}

/// Brushed-metal panel: reflective top band, bright horizon glint, dark ground.
fn metal_frame(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, hex(0x141a21));
    let sheen_h = (h * 0.16).clamp(26.0, 74.0);
    // Lit sky band.
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, sheen_h),
        radius - 1.0,
        alpha(hex(0x6c7e91), 0.42),
    );
    // Specular top strip.
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + 3.0, w - 6.0, (sheen_h * 0.36).max(8.0)),
        (radius - 3.0).max(1.0),
        alpha(hex(0xe7f0f8), 0.12),
    );
    // Bright horizon line at the edge of the sheen.
    r.fill_rounded_rect(
        Rect::new(x + 14.0, y + sheen_h.min(h - 4.0), w - 28.0, 1.5),
        0.75,
        alpha(hex(0xe9f2fb), 0.34),
    );
    // Ground shade toward the bottom.
    let shade_h = (h * 0.14).clamp(20.0, 64.0);
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + h - shade_h - 1.0, w - 2.0, shade_h),
        radius - 1.0,
        alpha(hex(0x02040a), 0.32),
    );
    // Rim: cool outer edge plus dark inner keyline for depth.
    r.stroke_rounded_rect(rect, radius, alpha(hex(0x4c5b69), 0.9), 1.2);
    r.stroke_rounded_rect(
        Rect::new(x + 1.5, y + 1.5, w - 3.0, h - 3.0),
        radius - 1.5,
        alpha(hex(0xb7c9da), 0.18),
        1.0,
    );
}

/// Calm, solid reading surface for the conversation column.
fn content_surface(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, hex(0x0c1116));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, 40.0),
        radius - 1.0,
        alpha(hex(0x8ea6bb), 0.06),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0x33404d), 0.9), 1.2);
}

fn card(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32, fill: [f32; 4]) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, fill);
    r.stroke_rounded_rect(rect, radius, alpha(hex(0x3b4957), 0.85), 1.0);
}

/// Polished chrome pill: five-stop matcap-inspired vertical ramp, bright
/// horizon line, and faint cyan/rose rim glints. Dark text for WCAG contrast.
fn chrome_pill(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, label: &str, font_size: f32) {
    let rect = Rect::new(x, y, w, h);
    let radius = h * 0.5;
    r.fill_rounded_rect(rect, radius, hex(0x4e5c69));
    // Sky / horizon light.
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, (h - 2.0) * 0.58),
        (radius - 1.0).max(1.0),
        hex(0xb4c4d3),
    );
    // Compressed specular highlight.
    r.fill_rounded_rect(
        Rect::new(x + 6.0, y + 2.0, w - 12.0, (h * 0.26).clamp(4.0, h - 8.0)),
        (h * 0.13).max(2.0),
        alpha(hex(0xf6fbff), 0.88),
    );
    // Dark horizon band and bright glint.
    r.fill_rounded_rect(
        Rect::new(x + 4.0, y + h * 0.56, w - 8.0, 1.5),
        0.75,
        alpha(hex(0x27313b), 0.6),
    );
    r.fill_rounded_rect(
        Rect::new(x + h * 0.55, y + h * 0.47, (w - h * 1.1).max(2.0), 1.5),
        0.75,
        alpha(hex(0xffffff), 0.9),
    );
    // Iridescent rim hints.
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + h * 0.6, 2.5, h * 0.22),
        1.25,
        alpha(hex(0xffb4d6), 0.7),
    );
    r.fill_rounded_rect(
        Rect::new(x + w - 5.5, y + h * 0.2, 2.5, h * 0.22),
        1.25,
        alpha(hex(0xa9e4ff), 0.7),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xf0f7ff), 0.55), 1.0);
    r.stroke_rounded_rect(
        Rect::new(x + 1.5, y + 1.5, w - 3.0, h - 3.0),
        (radius - 1.5).max(1.0),
        alpha(hex(0x1b232c), 0.35),
        1.0,
    );

    let tw = text_width(label, font_size, true);
    let text_top = y + (h - font_size * 1.2) * 0.5;
    view_at(
        r,
        strong(label, font_size, hex(0x0a0f14)),
        Rect::new(x + (w - tw) * 0.5, text_top, tw + 2.0, font_size * 1.3),
    );
}

fn chrome_mark(r: &mut dyn Renderer, x: f32, y: f32, size: f32, glyph: &str) {
    let rect = Rect::new(x, y, size, size);
    let radius = size * 0.3;
    r.fill_rounded_rect(rect, radius, hex(0x4e5c69));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, size - 2.0, (size - 2.0) * 0.58),
        radius - 1.0,
        hex(0xb4c4d3),
    );
    r.fill_rounded_rect(
        Rect::new(x + 4.0, y + 2.5, size - 8.0, (size * 0.26).max(4.0)),
        size * 0.12,
        alpha(hex(0xf6fbff), 0.88),
    );
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + size * 0.56, size - 6.0, 1.5),
        0.75,
        alpha(hex(0x27313b), 0.6),
    );
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + size * 0.62, 2.5, size * 0.22),
        1.25,
        alpha(hex(0xffb4d6), 0.7),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xf0f7ff), 0.55), 1.0);
    let tw = text_width(glyph, 15.0, true);
    view_at(
        r,
        strong(glyph, 15.0, hex(0x0a0f14)),
        Rect::new(
            x + (size - tw) * 0.5,
            y + (size - 15.0 * 1.2) * 0.5,
            tw + 2.0,
            20.0,
        ),
    );
}

/// Small labeled status pill with a dot for non-color-only state.
fn status_pill(
    r: &mut dyn Renderer,
    x: f32,
    y: f32,
    label: &str,
    color: [f32; 4],
    size: f32,
) -> f32 {
    let tw = text_width(label, size, false);
    let w = tw + 30.0;
    let h = 26.0;
    r.fill_rounded_rect(Rect::new(x, y, w, h), h * 0.5, alpha(color, 0.14));
    r.stroke_rounded_rect(Rect::new(x, y, w, h), h * 0.5, alpha(color, 0.5), 1.0);
    r.fill_rounded_rect(Rect::new(x + 10.0, y + 10.0, 6.0, 6.0), 3.0, color);
    view_at(
        r,
        t(label, size, hex(TEXT)),
        Rect::new(x + 21.0, y + (h - size * 1.2) * 0.5, tw + 2.0, size * 1.3),
    );
    w
}

/// Truncate a single-line label so it always stays inside `max_width`.
fn fit_label(text: &str, size: f32, bold: bool, max_width: f32) -> String {
    if text_width(text, size, bold) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push('…');
        if text_width(&candidate, size, bold) > max_width {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("{out}…")
    }
}

fn section_title(r: &mut dyn Renderer, x: f32, y: f32, title: &str, subtitle: &str) {
    view_at(
        r,
        gi_strong(title, 21.0, hex(TEXT)),
        Rect::new(x, y, 260.0, 28.0),
    );
    view_at(
        r,
        t(subtitle, 12.0, hex(MUTED)),
        Rect::new(x, y + 28.0, 360.0, 16.0),
    );
}

// ============================================================================
// Top bar
// ============================================================================

fn draw_topbar(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let cy = y + (h - 34.0) * 0.5;
    chrome_mark(r, x + 20.0, cy, 34.0, "C");
    view_at(
        r,
        gi_strong("CVKG Agent Workspace", 20.0, hex(TEXT)),
        Rect::new(x + 66.0, y + 11.0, 360.0, 26.0),
    );
    view_at(
        r,
        t(
            "Liquid-metal control layer for building, reviewing, and shipping.",
            12.0,
            hex(MUTED),
        ),
        Rect::new(x + 66.0, y + 38.0, 520.0, 16.0),
    );

    let mut cx = x + w - 20.0;
    for (label, color) in [
        ("v0.5.4", hex(0xe4c27a)),
        ("12 tasks", hex(0xa9cdf0)),
        ("3 agents live", hex(GREEN)),
    ] {
        let tw = text_width(label, 12.0, false);
        let cw = tw + 32.0;
        cx -= cw;
        let chip = Rect::new(cx, y + (h - 28.0) * 0.5, cw, 28.0);
        r.fill_rounded_rect(chip, 14.0, alpha(hex(0x0b1016), 0.85));
        r.stroke_rounded_rect(chip, 14.0, alpha(hex(0x6b7d8f), 0.55), 1.0);
        r.fill_rounded_rect(Rect::new(cx + 11.0, chip.y + 11.0, 6.0, 6.0), 3.0, color);
        view_at(
            r,
            t(label, 12.0, hex(0xdce7f1)),
            Rect::new(cx + 23.0, chip.y + 6.5, tw + 2.0, 15.0),
        );
        cx -= 8.0;
    }
}

// ============================================================================
// Left column: Inbox + agent roster
// ============================================================================

fn draw_inbox(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 18.0;
    let iw = w - 36.0;
    section_title(r, ix, y + 20.0, "Inbox", "Threads and agent runs");

    // Search field (solid dark well).
    let search_y = y + 78.0;
    card(r, ix, search_y, iw, 38.0, 12.0, hex(0x0c1116));
    view_at(
        r,
        icon("search", 15.0, hex(MUTED)),
        Rect::new(ix + 13.0, search_y + 11.5, 15.0, 15.0),
    );
    view_at(
        r,
        t("Search threads and tasks", 12.5, hex(MUTED)),
        Rect::new(ix + 36.0, search_y + 10.0, iw - 48.0, 17.0),
    );

    let entries = vec![
        SessionEntry {
            id: "s1".into(),
            title: "Diff review UI".into(),
            status: SessionStatus::Running,
            updated_label: "now".into(),
            unread: true,
        },
        SessionEntry {
            id: "s2".into(),
            title: "Parser edge cases".into(),
            status: SessionStatus::WaitingApproval,
            updated_label: "2m".into(),
            unread: true,
        },
        SessionEntry {
            id: "s3".into(),
            title: "Workspace polish".into(),
            status: SessionStatus::Done,
            updated_label: "18m".into(),
            unread: false,
        },
        SessionEntry {
            id: "s4".into(),
            title: "Release checklist".into(),
            status: SessionStatus::Idle,
            updated_label: "1h".into(),
            unread: false,
        },
        SessionEntry {
            id: "s5".into(),
            title: "Docs sync".into(),
            status: SessionStatus::Done,
            updated_label: "3h".into(),
            unread: false,
        },
    ];
    let list_y = y + 128.0;
    let list_h = 16.0 + 5.0 * 56.0 + 4.0 * 6.0;
    view_at(
        r,
        SessionList::new(entries).selected("s1"),
        Rect::new(ix, list_y, iw, list_h),
    );

    // Agent roster.
    let agents_y = list_y + list_h + 24.0;
    view_at(
        r,
        gi_strong("Agents", 15.5, hex(TEXT)),
        Rect::new(ix, agents_y, 120.0, 20.0),
    );
    let live_w = text_width("3 live", 11.5, false) + 30.0;
    status_pill(
        r,
        ix + iw - live_w,
        agents_y - 4.0,
        "3 live",
        hex(GREEN),
        11.5,
    );

    let agents = [
        ("Planner", "Mapped plan · 4 steps", hex(GREEN), "4/4", 1.0),
        (
            "Builder",
            "Building approval flow",
            hex(ACCENT),
            "3/4",
            0.75,
        ),
        (
            "Reviewer",
            "Queued after approval",
            hex(GOLD),
            "Queued",
            0.0,
        ),
    ];
    let mut ay = agents_y + 30.0;
    for (name, detail, color, progress_label, pct) in agents {
        let row = Rect::new(ix, ay, iw, 62.0);
        card(r, row.x, row.y, row.width, row.height, 12.0, hex(CARD));
        r.fill_rounded_rect(Rect::new(row.x + 14.0, row.y + 17.0, 8.0, 8.0), 4.0, color);
        view_at(
            r,
            strong(name, 13.0, hex(TEXT)),
            Rect::new(row.x + 30.0, row.y + 10.0, 110.0, 17.0),
        );
        let detail_fit = fit_label(detail, 11.5, false, row.width - 44.0);
        view_at(
            r,
            t(detail_fit, 11.5, hex(MUTED)),
            Rect::new(row.x + 30.0, row.y + 29.0, row.width - 40.0, 15.0),
        );
        // Explicit progress value plus labeled bar.
        let pl_w = text_width(progress_label, 11.0, false);
        view_at(
            r,
            t(progress_label, 11.0, hex(MUTED)),
            Rect::new(
                row.x + row.width - 14.0 - pl_w,
                row.y + 12.0,
                pl_w + 2.0,
                14.0,
            ),
        );
        let bar_w = 76.0;
        let bar_x = row.x + row.width - 14.0 - bar_w;
        let bar_y = row.y + 38.0;
        r.fill_rounded_rect(
            Rect::new(bar_x, bar_y, bar_w, 5.0),
            2.5,
            alpha(hex(TEXT), 0.12),
        );
        if pct > 0.0 {
            r.fill_rounded_rect(Rect::new(bar_x, bar_y, bar_w * pct, 5.0), 2.5, color);
        }
        ay += 62.0 + 8.0;
    }

    // Footer shortcut hints.
    view_at(
        r,
        t("Enter send  ·  /plan  ·  @files", 12.0, hex(DIM)),
        Rect::new(ix, y + h - 34.0, iw, 15.0),
    );
}

// ============================================================================
// Center column: conversation + composer
// ============================================================================

fn draw_chat(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 24.0;
    let iw = w - 48.0;
    section_title(
        r,
        ix,
        y + 20.0,
        "Agent chat",
        "cvkg / feature-ui / thread #24",
    );

    // Header controls: live status + quiet share action.
    let share_w = 72.0;
    let share_x = x + w - 24.0 - share_w;
    let share_y = y + 24.0;
    r.fill_rounded_rect(
        Rect::new(share_x, share_y, share_w, 30.0),
        15.0,
        hex(0x161d25),
    );
    r.stroke_rounded_rect(
        Rect::new(share_x, share_y, share_w, 30.0),
        15.0,
        alpha(hex(0x5a6b7c), 0.8),
        1.0,
    );
    let share_tw = text_width("Share", 12.0, false);
    view_at(
        r,
        t("Share", 12.0, hex(TEXT)),
        Rect::new(
            share_x + (share_w - share_tw) * 0.5,
            share_y + 7.0,
            share_tw + 2.0,
            15.0,
        ),
    );
    let live_w = text_width("Live", 12.0, false) + 30.0;
    status_pill(
        r,
        share_x - live_w - 8.0,
        share_y + 2.0,
        "Live",
        hex(GREEN),
        12.0,
    );

    // 1. User message (right aligned bubble).
    let mut ty = y + 92.0;
    let user_w = 520.0;
    let user_x = ix + iw - user_w;
    let user_h = 78.0;
    let user_bubble = Rect::new(user_x, ty, user_w, user_h);
    r.fill_rounded_rect(user_bubble, 16.0, hex(0x1a2836));
    r.stroke_rounded_rect(user_bubble, 16.0, alpha(hex(0x5e7d99), 0.85), 1.0);
    view_at(
        r,
        t("You", 11.0, hex(MUTED)),
        Rect::new(user_x + 18.0, ty + 11.0, 60.0, 14.0),
    );
    view_at(
        r,
        para(
            "Make the diff review and approval flow feel calm, but keep power-user controls visible.",
            13.5,
            hex(TEXT),
        ),
        Rect::new(user_x + 18.0, ty + 30.0, user_w - 36.0, 40.0),
    );
    ty += user_h + 18.0;

    // 2. Assistant identity row + message bubble.
    r.fill_rounded_rect(Rect::new(ix, ty + 2.0, 18.0, 18.0), 9.0, hex(0x5f7387));
    r.fill_rounded_rect(
        Rect::new(ix + 4.0, ty + 5.0, 10.0, 6.0),
        3.0,
        alpha(hex(0xf2f8fe), 0.7),
    );
    view_at(
        r,
        strong("CVKG Agent", 12.5, hex(TEXT)),
        Rect::new(ix + 26.0, ty + 2.0, 120.0, 16.0),
    );
    let plan_label = "Planned 3 files · awaiting approval";
    let plan_w = text_width(plan_label, 11.5, false);
    view_at(
        r,
        t(plan_label, 11.5, hex(MUTED)),
        Rect::new(ix + iw - plan_w, ty + 3.0, plan_w + 2.0, 15.0),
    );
    ty += 24.0;

    let agent_bubble = Rect::new(ix, ty, 640.0, 48.0);
    r.fill_rounded_rect(agent_bubble, 14.0, hex(0x161e27));
    r.stroke_rounded_rect(agent_bubble, 14.0, alpha(hex(0x44566a), 0.8), 1.0);
    view_at(
        r,
        t(
            "Split work into parser state, diff view, and approval. Actions stay explicit.",
            13.5,
            hex(TEXT),
        ),
        Rect::new(ix + 18.0, ty + 14.0, 640.0 - 36.0, 20.0),
    );
    ty += 48.0 + 14.0;

    // 3. Tool call (collapsed summary row; details available on expand).
    let run = ToolRun {
        id: "t1".into(),
        name: "shell".into(),
        args: json!({"cmd":"cargo test -p cvkg-components --lib"}),
        state: ToolRunState::Succeeded,
        output: Some("152 passed; 0 failed".into()),
        exit_code: Some(0),
        approval_id: None,
    };
    let tool_h = 90.0;
    view_at(
        r,
        ToolCallCard::new(run).collapsed(true),
        Rect::new(ix, ty, iw, tool_h),
    );
    ty += tool_h + 12.0;

    // 4. Approval card — the focal action of this screen.
    let req = ApprovalRequest {
        id: "a1".into(),
        title: "Apply diff view patch".into(),
        command_preview: Some("git apply --cached diff_view.patch".into()),
        reason: "Updates line-number layout and keeps the approval action explicit.".into(),
        risk: RiskLevel::Low,
    };
    let approval_h = 218.0;
    view_at(r, ApprovalCard::new(req), Rect::new(ix, ty, iw, approval_h));
    ty += approval_h + 14.0;

    // 5. Follow-up confirmation.
    let follow_w = 430.0;
    let follow = Rect::new(ix, ty, follow_w, 42.0);
    r.fill_rounded_rect(follow, 14.0, alpha(hex(GREEN), 0.10));
    r.stroke_rounded_rect(follow, 14.0, alpha(hex(GREEN), 0.45), 1.0);
    view_at(
        r,
        t(
            "Ready when you approve. I can queue the next task.",
            12.5,
            hex(0xd9f3e7),
        ),
        Rect::new(ix + 16.0, ty + 12.0, follow_w - 32.0, 18.0),
    );

    // Composer (metal control layer, pinned to panel bottom).
    let composer_h = 88.0;
    let composer_y = y + h - composer_h - 20.0;
    let composer = Rect::new(ix, composer_y, iw, composer_h);
    r.fill_rounded_rect(composer, 18.0, hex(0x151d26));
    r.fill_rounded_rect(
        Rect::new(ix + 1.0, composer_y + 1.0, iw - 2.0, 24.0),
        17.0,
        alpha(hex(0x9db2c6), 0.10),
    );
    r.stroke_rounded_rect(composer, 18.0, alpha(hex(0x4d6073), 0.9), 1.2);
    view_at(
        r,
        t(
            "Ask the agents to build, review, or ship...",
            14.0,
            hex(MUTED),
        ),
        Rect::new(ix + 20.0, composer_y + 16.0, iw - 140.0, 18.0),
    );

    // Attach chips.
    let mut ax = ix + 20.0;
    let chip_y = composer_y + 50.0;
    for label in ["@ file", "/ plan", "Attach diff"] {
        let tw = text_width(label, 11.5, false);
        let cw = tw + 22.0;
        r.fill_rounded_rect(Rect::new(ax, chip_y, cw, 26.0), 13.0, hex(0x0e141a));
        r.stroke_rounded_rect(
            Rect::new(ax, chip_y, cw, 26.0),
            13.0,
            alpha(hex(0x5b6c7d), 0.7),
            1.0,
        );
        view_at(
            r,
            t(label, 11.5, hex(0xd7e3ee)),
            Rect::new(ax + 11.0, chip_y + 6.5, tw + 2.0, 15.0),
        );
        ax += cw + 8.0;
    }

    // Primary chrome CTA.
    let send_w = 96.0;
    let send_x = ix + iw - 16.0 - send_w;
    chrome_pill(r, send_x, composer_y + 44.0, send_w, 34.0, "Send", 13.0);
}

// ============================================================================
// Right column: Kanban board + orchestration lane
// ============================================================================

fn draw_board(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 18.0;
    let iw = w - 36.0;
    section_title(
        r,
        ix,
        y + 20.0,
        "Kanban & Agents",
        "Visible plan, explicit ownership",
    );

    // Kanban columns.
    let columns = [
        ("Todo", hex(0x9cc4e8), "2"),
        ("Running", hex(ACCENT), "2"),
        ("Review", hex(GOLD), "2"),
    ];
    let gap = 10.0;
    let col_w = (iw - gap * 2.0) / 3.0;
    let col_y = y + 78.0;
    let col_h = 272.0;
    type BoardCard<'a> = (&'a str, &'a str, &'a str, [f32; 4]);
    let cards: [&[BoardCard]; 3] = [
        &[
            ("Parser state", "Split fenced diff", "P1", hex(0x9cc4e8)),
            ("Diff view", "Line-number layout", "P1", hex(0x9cc4e8)),
        ],
        &[
            ("Wire tool card", "Args + output view", "Live", hex(ACCENT)),
            ("Approval UI", "Explicit decisions", "Live", hex(ACCENT)),
        ],
        &[
            ("Narrow layout", "320px column check", "QA", hex(GOLD)),
            ("Docs sync", "Docs + changelog", "QA", hex(GOLD)),
        ],
    ];

    for (i, (name, color, count)) in columns.iter().enumerate() {
        let cx = ix + i as f32 * (col_w + gap);
        r.fill_rounded_rect(Rect::new(cx, col_y, col_w, col_h), 14.0, hex(0x0f141a));
        r.stroke_rounded_rect(
            Rect::new(cx, col_y, col_w, col_h),
            14.0,
            alpha(hex(0x34414f), 0.85),
            1.0,
        );
        // Column header: dot + name + explicit count.
        r.fill_rounded_rect(Rect::new(cx + 12.0, col_y + 15.0, 7.0, 7.0), 3.5, *color);
        view_at(
            r,
            strong(*name, 12.5, hex(TEXT)),
            Rect::new(cx + 25.0, col_y + 11.0, col_w - 50.0, 16.0),
        );
        let cw = text_width(count, 11.0, false);
        view_at(
            r,
            t(*count, 11.0, hex(MUTED)),
            Rect::new(cx + col_w - 12.0 - cw, col_y + 12.0, cw + 2.0, 14.0),
        );

        let mut card_y = col_y + 38.0;
        for (title, detail, tag, tag_color) in cards[i] {
            kanban_card(
                r,
                cx + 8.0,
                card_y,
                col_w - 16.0,
                title,
                detail,
                tag,
                *tag_color,
            );
            card_y += 68.0 + 8.0;
        }
    }

    // Orchestration lane.
    let lane_header_y = col_y + col_h + 20.0;
    view_at(
        r,
        gi_strong("Orchestration", 15.5, hex(TEXT)),
        Rect::new(ix, lane_header_y, 140.0, 20.0),
    );
    let summary = "2 done · 1 running · 1 queued";
    let sum_w = text_width(summary, 11.5, false);
    view_at(
        r,
        t(summary, 11.5, hex(MUTED)),
        Rect::new(ix + iw - sum_w, lane_header_y + 2.0, sum_w + 2.0, 15.0),
    );

    let lane_y = lane_header_y + 28.0;
    let lane_h = 16.0 + 4.0 * 50.0 + 3.0 * 6.0;
    r.fill_rounded_rect(Rect::new(ix, lane_y, iw, lane_h), 16.0, hex(0x0f141a));
    r.stroke_rounded_rect(
        Rect::new(ix, lane_y, iw, lane_h),
        16.0,
        alpha(hex(0x34414f), 0.85),
        1.0,
    );

    let steps = [
        (
            "1",
            "Plan",
            "Planner mapped parser, view, and approval",
            "Done",
            hex(GREEN),
        ),
        (
            "2",
            "Build",
            "Builder · 3 of 4 tasks complete",
            "Running",
            hex(ACCENT),
        ),
        (
            "3",
            "Review",
            "Reviewer starts after patch approval",
            "Queued",
            hex(GOLD),
        ),
        (
            "4",
            "Ship",
            "Tag, push, and write the report",
            "Queued",
            hex(0x8296a9),
        ),
    ];
    let mut sy = lane_y + 8.0;
    for (num, title, detail, state, color) in steps {
        let row = Rect::new(ix + 8.0, sy, iw - 16.0, 50.0);
        let running = state == "Running";
        let fill = if running {
            alpha(hex(ACCENT), 0.10)
        } else {
            alpha(hex(TEXT), 0.035)
        };
        r.fill_rounded_rect(row, 12.0, fill);
        r.stroke_rounded_rect(
            row,
            12.0,
            if running {
                alpha(hex(ACCENT), 0.55)
            } else {
                alpha(hex(0x354250), 0.85)
            },
            1.0,
        );

        // Step badge.
        let badge = Rect::new(row.x + 12.0, row.y + 13.0, 24.0, 24.0);
        let done = state == "Done";
        r.fill_rounded_rect(badge, 12.0, if done { color } else { alpha(color, 0.18) });
        if done {
            view_at(
                r,
                strong("✓", 12.0, hex(0x0a0f14)),
                Rect::new(row.x + 18.0, row.y + 16.0, 16.0, 16.0),
            );
        } else {
            let nw = text_width(num, 12.0, true);
            view_at(
                r,
                strong(num, 12.0, color),
                Rect::new(badge.x + (24.0 - nw) * 0.5, row.y + 16.5, nw + 2.0, 16.0),
            );
        }

        view_at(
            r,
            strong(title, 13.0, hex(TEXT)),
            Rect::new(row.x + 46.0, row.y + 7.0, 120.0, 17.0),
        );
        let detail_fit = fit_label(detail, 11.5, false, row.width - 170.0);
        view_at(
            r,
            t(detail_fit, 11.5, hex(MUTED)),
            Rect::new(row.x + 46.0, row.y + 26.0, row.width - 150.0, 15.0),
        );

        // Text state pill (non-color-only feedback).
        let sw = text_width(state, 10.5, false) + 26.0;
        let pill_x = row.x + row.width - 12.0 - sw;
        let pill_y = row.y + 15.0;
        r.fill_rounded_rect(
            Rect::new(pill_x, pill_y, sw, 20.0),
            10.0,
            alpha(color, 0.16),
        );
        r.stroke_rounded_rect(
            Rect::new(pill_x, pill_y, sw, 20.0),
            10.0,
            alpha(color, 0.55),
            1.0,
        );
        view_at(
            r,
            t(state, 10.5, color),
            Rect::new(pill_x + 13.0, pill_y + 3.5, sw - 20.0, 14.0),
        );

        sy += 50.0 + 6.0;
    }

    // "Waiting on you" callout tells the user the next action.
    let callout_y = lane_y + lane_h + 16.0;
    let callout_h = 88.0;
    let callout = Rect::new(ix, callout_y, iw, callout_h);
    r.fill_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.08));
    r.stroke_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.45), 1.0);
    view_at(
        r,
        strong("WAITING ON YOU", 11.0, hex(GOLD)),
        Rect::new(ix + 16.0, callout_y + 12.0, 200.0, 14.0),
    );
    view_at(
        r,
        para(
            "Approve or deny the diff patch in Agent chat to start the Review step.",
            12.5,
            hex(TEXT),
        ),
        Rect::new(ix + 16.0, callout_y + 34.0, iw - 32.0, 42.0),
    );

    // Footer hint.
    view_at(
        r,
        t("Click a card to inspect · drag to re-plan", 12.0, hex(DIM)),
        Rect::new(ix, y + h - 34.0, iw, 15.0),
    );
}

fn kanban_card(
    r: &mut dyn Renderer,
    x: f32,
    y: f32,
    w: f32,
    title: &str,
    detail: &str,
    tag: &str,
    color: [f32; 4],
) {
    let h = 68.0;
    card(r, x, y, w, h, 12.0, hex(CARD));
    let title_fit = fit_label(title, 12.5, true, w - 20.0);
    view_at(
        r,
        strong(title_fit, 12.5, hex(TEXT)),
        Rect::new(x + 10.0, y + 9.0, w - 20.0, 16.0),
    );
    let detail_fit = fit_label(detail, 11.5, false, w - 20.0);
    view_at(
        r,
        t(detail_fit, 11.5, hex(MUTED)),
        Rect::new(x + 10.0, y + 26.0, w - 20.0, 14.0),
    );

    // Tag pill with dot + text.
    let tw = text_width(tag, 10.5, false);
    let pw = tw + 24.0;
    let tag_rect = Rect::new(x + 10.0, y + 44.0, pw, 18.0);
    r.fill_rounded_rect(tag_rect, 9.0, alpha(color, 0.14));
    r.stroke_rounded_rect(tag_rect, 9.0, alpha(color, 0.5), 1.0);
    r.fill_rounded_rect(
        Rect::new(tag_rect.x + 7.0, tag_rect.y + 6.5, 5.0, 5.0),
        2.5,
        color,
    );
    view_at(
        r,
        t(tag, 10.5, hex(TEXT)),
        Rect::new(tag_rect.x + 16.0, tag_rect.y + 3.0, tw + 2.0, 13.0),
    );
}
