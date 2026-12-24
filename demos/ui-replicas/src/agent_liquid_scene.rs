#![allow(clippy::too_many_arguments)]
//! Liquid-metal agentic coding workspace demo.
//!
//! Combines a chat inbox, conversation, a single fused plan surface (workflow
//! chain + kanban board + selected-task inspector), and a bottom-left dock for
//! settings, git branch, issues, usage, and theme. The visual language follows
//! the liquid-metal references: polished chrome pills with a bright horizon
//! band and faint iridescent rim glints, fused dock surfaces, and calm solid
//! content surfaces for readable work.

use cvkg::core::{
    Never, Rect, Renderer, SemanticColors, View, clear_current_theme, set_current_theme,
};
use cvkg::prelude::*;
use cvkg_components::agent_run::{ApprovalRequest, RiskLevel};
use cvkg_components::approval_card::ApprovalCard;
use cvkg_components::code_block_view::CodeBlockView;
use cvkg_components::diff::parse_unified_diff;
use cvkg_components::diff_view::DiffView;
use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};

use crate::scenes::SceneSpec;
use crate::ui::{alpha, gi_strong, hex, icon, para, strong, t, text_width, view_at};

const TEXT: u32 = 0xf1f6fb;
const MUTED: u32 = 0xa7b6c5;
const DIM: u32 = 0x8a9bab;
const ACCENT: u32 = 0xbfdcf2;
const GREEN: u32 = 0x9be3c0;
const GOLD: u32 = 0xf0cd82;
const RED: u32 = 0xff9f98;
const CARD: u32 = 0x161d25;
const WELL: u32 = 0x0f141a;

/// Action policy selected in the comfort toggle.
const COMFORT_OPTIONS: [&str; 3] = [
    "Review All",
    "Review only Destructive Commands",
    "Autopilot",
];
const COMFORT_SELECTED: usize = 0;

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

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] * (1.0 - t) + b[0] * t,
        a[1] * (1.0 - t) + b[1] * t,
        a[2] * (1.0 - t) + b[2] * t,
        a[3],
    ]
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
        Rect::new(x, y + 28.0, 380.0, 16.0),
    );
}

/// Draw a small stroke icon from raw SVG path markup (24x24 grid).
fn svg_icon(r: &mut dyn Renderer, body: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
    let rr = (color[0].clamp(0.0, 1.0) * 255.0).round() as u8;
    let gg = (color[1].clamp(0.0, 1.0) * 255.0).round() as u8;
    let bb = (color[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    let aa = color[3].clamp(0.0, 1.0);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><g fill="none" stroke="#{rr:02x}{gg:02x}{bb:02x}" stroke-opacity="{aa}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"##
    );
    r.draw_svg_with_offset(&svg, Rect::new(x, y, size, size), 0.0);
}

const ICON_BRANCH: &str = r#"<path d="M6 3v12"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/>"#;
const ICON_ISSUE: &str = r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.4"/>"#;
const ICON_USAGE: &str =
    r#"<path d="M4 20V11"/><path d="M10 20V5"/><path d="M16 20v-7"/><path d="M21 20H3"/>"#;
const ICON_GEAR: &str = r#"<path d="M12.2 2h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.5a2 2 0 0 1-1 1.8l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7V20a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.8v-.5a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#;
const ICON_IMAGE: &str = r#"<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="m21 15-4.5-4.5L9 18"/><path d="m13 14-2-2-5 5"/>"#;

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
        ("7 tasks", hex(0xa9cdf0)),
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
// Left column: Inbox + bottom-left dock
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
        SessionEntry {
            id: "s6".into(),
            title: "Theme audit".into(),
            status: SessionStatus::Idle,
            updated_label: "5h".into(),
            unread: false,
        },
        SessionEntry {
            id: "s7".into(),
            title: "API contract check".into(),
            status: SessionStatus::Done,
            updated_label: "yesterday".into(),
            unread: false,
        },
        SessionEntry {
            id: "s8".into(),
            title: "Telemetry dashboard".into(),
            status: SessionStatus::Running,
            updated_label: "1d".into(),
            unread: false,
        },
        SessionEntry {
            id: "s9".into(),
            title: "Settings cleanup".into(),
            status: SessionStatus::Idle,
            updated_label: "2d".into(),
            unread: false,
        },
    ];
    let list_y = y + 128.0;
    let list_h = 16.0 + 9.0 * 56.0 + 8.0 * 6.0;
    view_at(
        r,
        SessionList::new(entries).selected("s1"),
        Rect::new(ix, list_y, iw, list_h),
    );

    // Shortcut hint above the dock.
    view_at(
        r,
        t("Enter send  ·  /plan  ·  @files", 11.5, hex(DIM)),
        Rect::new(ix, y + h - 18.0 - 60.0 - 24.0, iw, 15.0),
    );

    draw_dock(r, ix, y + h - 18.0 - 60.0, iw, 60.0);
}

/// Bottom-left dock fused onto the inbox frame: settings, git branch, issues,
/// usage/telemetry, and dark/light theme toggle.
fn draw_dock(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let rect = Rect::new(x, y, w, h);
    // Fused metal dock surface with the same horizon language as the frames.
    r.fill_rounded_rect(rect, 16.0, hex(0x111821));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, 26.0),
        15.0,
        alpha(hex(0x7f95ab), 0.26),
    );
    r.fill_rounded_rect(
        Rect::new(x + 10.0, y + 26.0, w - 20.0, 1.2),
        0.6,
        alpha(hex(0xe9f2fb), 0.22),
    );
    r.stroke_rounded_rect(rect, 16.0, alpha(hex(0x5f7387), 0.9), 1.1);
    r.stroke_rounded_rect(
        Rect::new(x + 1.4, y + 1.4, w - 2.8, h - 2.8),
        14.8,
        alpha(hex(0xdfeaf5), 0.12),
        1.0,
    );

    let slots = 5.0;
    let slot_w = (w - 8.0) / slots;
    let icon_y = y + 8.0;
    let label_y = y + 37.0;
    let label_color = hex(0xd3dfea);

    // 1. Settings
    let s1x = x + 4.0 + slot_w * 0.5;
    svg_icon(r, ICON_GEAR, s1x - 8.5, icon_y, 17.0, hex(0xc8d7e5));
    centered_label(r, "Settings", s1x, label_y, 10.0, label_color);

    // 2. Git branch
    let s2x = x + 4.0 + slot_w * 1.5;
    svg_icon(r, ICON_BRANCH, s2x - 8.5, icon_y, 17.0, hex(GREEN));
    centered_label(r, "main", s2x, label_y, 10.0, label_color);

    // 3. Issues with count badge
    let s3x = x + 4.0 + slot_w * 2.5;
    svg_icon(r, ICON_ISSUE, s3x - 10.0, icon_y + 1.0, 15.0, hex(GOLD));
    r.fill_rounded_rect(
        Rect::new(s3x + 1.0, icon_y - 4.0, 14.0, 14.0),
        7.0,
        hex(0x111821),
    );
    r.fill_rounded_rect(
        Rect::new(s3x + 2.0, icon_y - 3.0, 12.0, 12.0),
        6.0,
        hex(GOLD),
    );
    view_at(
        r,
        strong("3", 9.0, hex(0x0a0f14)),
        Rect::new(s3x + 5.6, icon_y - 0.5, 8.0, 11.0),
    );
    centered_label(r, "Issues", s3x, label_y, 10.0, label_color);

    // 4. Usage / telemetry
    let s4x = x + 4.0 + slot_w * 3.5;
    svg_icon(r, ICON_USAGE, s4x - 8.5, icon_y, 17.0, hex(ACCENT));
    centered_label(r, "Usage 72%", s4x, label_y, 9.5, label_color);

    // 5. Dark / light mode toggle
    let s5x = x + 4.0 + slot_w * 4.5;
    draw_theme_toggle(r, s5x - 15.0, icon_y + 1.0, 30.0, 15.0);
    centered_label(r, "Theme", s5x, label_y, 10.0, label_color);
}

fn centered_label(r: &mut dyn Renderer, text: &str, cx: f32, y: f32, size: f32, color: [f32; 4]) {
    let tw = text_width(text, size, false);
    view_at(
        r,
        t(text, size, color),
        Rect::new(cx - tw * 0.5, y, tw + 2.0, size * 1.35),
    );
}

/// Mini sun/moon switch showing the active dark mode (knob on the moon side).
fn draw_theme_toggle(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, h * 0.5, alpha(hex(0x0a0f14), 0.9));
    r.stroke_rounded_rect(rect, h * 0.5, alpha(hex(ACCENT), 0.55), 1.0);
    // Sun hint on the left.
    let sun = Rect::new(x + 4.0, y + h * 0.5 - 3.0, 6.0, 6.0);
    r.fill_rounded_rect(sun, 3.0, alpha(hex(GOLD), 0.85));
    // Moon-side knob (dark mode active).
    let knob = Rect::new(x + w - h + 1.5, y + 1.5, h - 3.0, h - 3.0);
    r.fill_rounded_rect(knob, knob.width * 0.5, hex(ACCENT));
    r.fill_rounded_rect(
        Rect::new(knob.x + 2.5, knob.y + 2.0, knob.width - 6.0, 2.2),
        1.1,
        alpha(hex(0xffffff), 0.65),
    );
}

// ============================================================================
// Center column: conversation, toolbar, composer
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

    // Toolbar: model/provider selector on the left, comfort toggle on the right.
    draw_chat_toolbar(r, ix, y + 84.0, iw);

    // 1. User message (right aligned bubble).
    let mut ty = y + 134.0;
    let user_w = 520.0;
    let user_x = ix + iw - user_w;
    let user_h = 60.0;
    let user_bubble = Rect::new(user_x, ty, user_w, user_h);
    r.fill_rounded_rect(user_bubble, 16.0, hex(0x1a2836));
    r.stroke_rounded_rect(user_bubble, 16.0, alpha(hex(0x5e7d99), 0.85), 1.0);
    view_at(
        r,
        t("You", 11.0, hex(MUTED)),
        Rect::new(user_x + 18.0, ty + 10.0, 60.0, 14.0),
    );
    view_at(
        r,
        t(
            "Keep the diff review calm, but leave power controls visible.",
            13.5,
            hex(TEXT),
        ),
        Rect::new(user_x + 18.0, ty + 29.0, user_w - 36.0, 18.0),
    );
    ty += user_h + 14.0;

    // 2. Assistant identity row + message bubble.
    r.fill_rounded_rect(Rect::new(ix, ty + 1.0, 18.0, 18.0), 9.0, hex(0x5f7387));
    r.fill_rounded_rect(
        Rect::new(ix + 4.0, ty + 4.0, 10.0, 6.0),
        3.0,
        alpha(hex(0xf2f8fe), 0.7),
    );
    view_at(
        r,
        strong("CVKG Agent", 12.5, hex(TEXT)),
        Rect::new(ix + 26.0, ty + 1.0, 120.0, 16.0),
    );
    let plan_label = "Planned 3 files · awaiting approval";
    let plan_w = text_width(plan_label, 11.5, false);
    view_at(
        r,
        t(plan_label, 11.5, hex(MUTED)),
        Rect::new(ix + iw - plan_w, ty + 2.0, plan_w + 2.0, 15.0),
    );
    ty += 20.0 + 8.0;

    let agent_bubble = Rect::new(ix, ty, iw, 42.0);
    r.fill_rounded_rect(agent_bubble, 14.0, hex(0x161e27));
    r.stroke_rounded_rect(agent_bubble, 14.0, alpha(hex(0x44566a), 0.8), 1.0);
    view_at(
        r,
        t(
            "Split work into parser state, diff view, and approval. Here is the pending patch:",
            13.5,
            hex(TEXT),
        ),
        Rect::new(ix + 18.0, ty + 11.0, iw - 36.0, 20.0),
    );
    ty += 42.0 + 10.0;

    // 3. Compact diff review: the patch the approval below will apply.
    let diff_src = r#"diff --git a/cvkg-components/src/approval_card.rs b/cvkg-components/src/approval_card.rs
--- a/cvkg-components/src/approval_card.rs
+++ b/cvkg-components/src/approval_card.rs
@@ -124,3 +124,2 @@
     let gap = 10.0;
-    let button_h = 32.0;
+    let button_h = 34.0;
"#;
    let diff_doc = parse_unified_diff(diff_src);
    let diff_h = 128.0;
    view_at(r, DiffView::new(diff_doc), Rect::new(ix, ty, iw, diff_h));
    ty += diff_h + 12.0;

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
    ty += approval_h + 10.0;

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
    let composer_h = 114.0;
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
        Rect::new(ix + 20.0, composer_y + 11.0, iw - 140.0, 18.0),
    );

    // Attached media chip + explicit attach-media button.
    let att_y = composer_y + 36.0;
    let file_name = "diff-preview.png";
    let file_meta = "PNG · 248 KB";
    let name_w = text_width(file_name, 12.0, true);
    let meta_w = text_width(file_meta, 10.5, false);
    let chip_w = 6.0 + 22.0 + 8.0 + name_w + 6.0 + meta_w + 6.0 + 14.0 + 8.0;
    let chip = Rect::new(ix + 16.0, att_y, chip_w, 30.0);
    r.fill_rounded_rect(chip, 10.0, hex(0x10171f));
    r.stroke_rounded_rect(chip, 10.0, alpha(hex(0x566b80), 0.8), 1.0);
    // Thumbnail tile with image glyph.
    let thumb = Rect::new(chip.x + 6.0, att_y + 4.0, 22.0, 22.0);
    r.fill_rounded_rect(thumb, 5.0, hex(0x243544));
    r.fill_rounded_rect(
        Rect::new(thumb.x + 1.0, thumb.y + 1.0, thumb.width - 2.0, 10.0),
        4.0,
        alpha(hex(0x6e94b3), 0.45),
    );
    svg_icon(
        r,
        ICON_IMAGE,
        thumb.x + 4.0,
        thumb.y + 4.0,
        14.0,
        hex(0xdce8f3),
    );
    view_at(
        r,
        strong(file_name, 12.0, hex(TEXT)),
        Rect::new(thumb.x + 30.0, att_y + 7.0, name_w + 2.0, 15.0),
    );
    view_at(
        r,
        t(file_meta, 10.5, hex(MUTED)),
        Rect::new(
            thumb.x + 30.0 + name_w + 6.0,
            att_y + 8.5,
            meta_w + 2.0,
            14.0,
        ),
    );
    svg_icon(
        r,
        r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        chip.x + chip_w - 24.0,
        att_y + 8.0,
        14.0,
        hex(MUTED),
    );

    // Attach media button next to the chip.
    let attach_label = "Attach media";
    let attach_tw = text_width(attach_label, 11.5, true);
    let attach_w = 12.0 + 14.0 + 6.0 + attach_tw + 12.0;
    let attach_x = chip.x + chip_w + 8.0;
    let attach = Rect::new(attach_x, att_y, attach_w, 30.0);
    r.fill_rounded_rect(attach, 10.0, hex(0x10171f));
    r.stroke_rounded_rect(attach, 10.0, alpha(hex(0x6a7f93), 0.85), 1.0);
    svg_icon(
        r,
        ICON_IMAGE,
        attach_x + 12.0,
        att_y + 8.0,
        14.0,
        hex(ACCENT),
    );
    view_at(
        r,
        strong(attach_label, 11.5, hex(TEXT)),
        Rect::new(attach_x + 32.0, att_y + 7.5, attach_tw + 2.0, 15.0),
    );

    // Bottom row: context chips on the left, chrome Send CTA on the right.
    let chip_y = composer_y + 76.0;
    let mut ax = ix + 20.0;
    for label in ["@ file", "/ plan"] {
        let tw = text_width(label, 11.5, false);
        let cw = tw + 22.0;
        r.fill_rounded_rect(Rect::new(ax, chip_y, cw, 28.0), 14.0, hex(0x0e141a));
        r.stroke_rounded_rect(
            Rect::new(ax, chip_y, cw, 28.0),
            14.0,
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

    let send_w = 96.0;
    let send_x = ix + iw - 16.0 - send_w;
    chrome_pill(r, send_x, composer_y + 72.0, send_w, 34.0, "Send", 13.0);
}

/// Model/provider chip on the left and the three-state comfort toggle on the
/// right, sharing one toolbar row under the chat header.
fn draw_chat_toolbar(r: &mut dyn Renderer, x: f32, y: f32, w: f32) {
    let model_name = "CVKG Forge 2";
    let provider_name = "CVKG Cloud";
    let model_size = 11.5;
    let label_size = 10.0;

    let w_model_label = text_width("Model", label_size, false);
    let w_model = text_width(model_name, model_size, true);
    let w_prov_label = text_width("Provider", label_size, false);
    let w_prov = text_width(provider_name, model_size, false);
    let chip_w = 11.0
        + 14.0
        + 6.0
        + w_model_label
        + 5.0
        + w_model
        + 8.0
        + w_prov_label
        + 5.0
        + w_prov
        + 14.0
        + 10.0;

    // Model / provider chip.
    let chip = Rect::new(x, y, chip_w, 34.0);
    r.fill_rounded_rect(chip, 11.0, hex(0x10171f));
    r.stroke_rounded_rect(chip, 11.0, alpha(hex(0x4a5d70), 0.9), 1.0);
    view_at(
        r,
        icon("sparkles", 14.0, hex(ACCENT)),
        Rect::new(x + 11.0, y + 10.0, 14.0, 14.0),
    );
    let mut tx = x + 11.0 + 14.0 + 6.0;
    let top = y + (34.0 - model_size * 1.25) * 0.5;
    view_at(
        r,
        t("Model", label_size, hex(MUTED)),
        Rect::new(tx, y + 10.0, w_model_label + 2.0, 14.0),
    );
    tx += w_model_label + 5.0;
    view_at(
        r,
        strong(model_name, model_size, hex(TEXT)),
        Rect::new(tx, top, w_model + 2.0, 16.0),
    );
    tx += w_model + 8.0;
    view_at(
        r,
        t("Provider", label_size, hex(MUTED)),
        Rect::new(tx, y + 10.0, w_prov_label + 2.0, 14.0),
    );
    tx += w_prov_label + 5.0;
    view_at(
        r,
        t(provider_name, model_size, hex(TEXT)),
        Rect::new(tx, top, w_prov + 2.0, 16.0),
    );
    view_at(
        r,
        icon("chevron-down", 12.0, hex(MUTED)),
        Rect::new(x + chip_w - 22.0, y + 11.0, 12.0, 12.0),
    );

    // Comfort / autonomy segmented control, right aligned.
    let seg_font = 10.5;
    let seg_pad = 10.0;
    let seg_widths: Vec<f32> = COMFORT_OPTIONS
        .iter()
        .map(|label| text_width(label, seg_font, false) + seg_pad * 2.0)
        .collect();
    let seg_total: f32 = seg_widths.iter().sum::<f32>() + 6.0;
    let policy_w = 13.0 + 5.0 + text_width("Policy", 11.0, false);
    let group_x = x + w - seg_total;
    let policy_x = group_x - 10.0 - policy_w;

    view_at(
        r,
        icon("shield", 13.0, hex(MUTED)),
        Rect::new(policy_x, y + 10.5, 13.0, 13.0),
    );
    view_at(
        r,
        t("Policy", 11.0, hex(MUTED)),
        Rect::new(policy_x + 18.0, y + 10.0, 60.0, 14.0),
    );

    let seg_rect = Rect::new(group_x, y, seg_total, 34.0);
    r.fill_rounded_rect(seg_rect, 11.0, hex(0x0e141a));
    r.stroke_rounded_rect(seg_rect, 11.0, alpha(hex(0x4a5d70), 0.9), 1.0);
    let mut sx = group_x + 3.0;
    for (i, label) in COMFORT_OPTIONS.iter().enumerate() {
        let sw = seg_widths[i];
        let seg = Rect::new(sx, y + 3.0, sw, 28.0);
        let selected = i == COMFORT_SELECTED;
        if selected {
            r.fill_rounded_rect(seg, 8.0, hex(ACCENT));
            r.fill_rounded_rect(
                Rect::new(seg.x + 1.0, seg.y + 1.0, seg.width - 2.0, 11.0),
                7.0,
                alpha(hex(0xffffff), 0.45),
            );
            let tw = text_width(label, seg_font, false);
            view_at(
                r,
                strong(*label, seg_font, hex(0x0a0f14)),
                Rect::new(
                    seg.x + (sw - tw) * 0.5,
                    seg.y + (28.0 - seg_font * 1.2) * 0.5,
                    tw + 2.0,
                    14.0,
                ),
            );
        } else {
            let tw = text_width(label, seg_font, false);
            view_at(
                r,
                t(*label, seg_font, hex(0xc2d0dd)),
                Rect::new(
                    seg.x + (sw - tw) * 0.5,
                    seg.y + (28.0 - seg_font * 1.2) * 0.5,
                    tw + 2.0,
                    14.0,
                ),
            );
        }
        sx += sw;
    }
}

// ============================================================================
// Right column: fused plan surface (workflow chain + board + inspector)
// ============================================================================

fn draw_board(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 18.0;
    let iw = w - 36.0;
    section_title(
        r,
        ix,
        y + 20.0,
        "Plan",
        "Workflow, board, and owners in one place",
    );

    // Compact workflow chain replaces the separate orchestration lane.
    let chain_y = y + 82.0;
    let chain_h = 58.0;
    let chain_gap = 8.0;
    let tile_w = (iw - chain_gap * 3.0) / 4.0;
    let stages = [
        ("Plan", "Planner · done", "✓", hex(GREEN), false),
        ("Build", "Builder · running", "2", hex(ACCENT), true),
        ("Review", "Reviewer · queued", "3", hex(GOLD), false),
        ("Ship", "Release · queued", "4", hex(DIM), false),
    ];
    for (i, (title, owner, badge, color, running)) in stages.into_iter().enumerate() {
        let tx = ix + i as f32 * (tile_w + chain_gap);
        if i > 0 {
            r.fill_rounded_rect(
                Rect::new(
                    tx - chain_gap,
                    chain_y + chain_h * 0.5 - 0.75,
                    chain_gap,
                    1.5,
                ),
                0.75,
                alpha(hex(0x66798b), 0.7),
            );
        }
        chain_tile(
            r, tx, chain_y, tile_w, chain_h, title, owner, badge, color, running,
        );
    }

    // Kanban board: task columns only, so it no longer repeats the workflow.
    let columns = [
        ("Todo", hex(0x9cc4e8), "2"),
        ("Doing", hex(ACCENT), "2"),
        ("Review", hex(GOLD), "2"),
    ];
    let gap = 10.0;
    let col_w = (iw - gap * 2.0) / 3.0;
    let col_y = y + 154.0;
    let col_h = 212.0;
    type BoardCard = (
        &'static str,
        &'static str,
        &'static str,
        [f32; 4],
        &'static str,
    );
    let cards: [&[BoardCard]; 3] = [
        &[
            (
                "Parser state",
                "Split fenced diff",
                "P1",
                hex(0x9cc4e8),
                "PL",
            ),
            ("Diff view", "Line-number layout", "P1", hex(0x9cc4e8), "PL"),
        ],
        &[
            (
                "Wire tool card",
                "Args + output view",
                "Live",
                hex(ACCENT),
                "BU",
            ),
            (
                "Approval UI",
                "Explicit decisions",
                "Live",
                hex(ACCENT),
                "BU",
            ),
        ],
        &[
            ("Narrow layout", "320px column check", "QA", hex(GOLD), "RE"),
            ("Docs sync", "Docs + changelog", "QA", hex(GOLD), "RE"),
        ],
    ];

    for (i, (name, color, count)) in columns.iter().enumerate() {
        let cx = ix + i as f32 * (col_w + gap);
        r.fill_rounded_rect(Rect::new(cx, col_y, col_w, col_h), 14.0, hex(WELL));
        r.stroke_rounded_rect(
            Rect::new(cx, col_y, col_w, col_h),
            14.0,
            alpha(hex(0x34414f), 0.85),
            1.0,
        );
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
        for (title, detail, tag, tag_color, owner) in cards[i] {
            let selected = *title == "Approval UI";
            kanban_card(
                r,
                cx + 8.0,
                card_y,
                col_w - 16.0,
                title,
                detail,
                tag,
                *tag_color,
                owner,
                selected,
            );
            card_y += 76.0 + 8.0;
        }
    }

    // "Waiting on you" callout tells the user the next action.
    let callout_y = y + 380.0;
    let callout_h = 50.0;
    let callout = Rect::new(ix, callout_y, iw, callout_h);
    r.fill_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.08));
    r.stroke_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.45), 1.0);
    view_at(
        r,
        strong("WAITING ON YOU", 11.0, hex(GOLD)),
        Rect::new(ix + 16.0, callout_y + 10.0, 200.0, 14.0),
    );
    view_at(
        r,
        para(
            "Approve or deny the diff patch in Agent chat to start the Review stage.",
            12.5,
            hex(TEXT),
        ),
        Rect::new(ix + 16.0, callout_y + 28.0, iw - 32.0, 32.0),
    );

    // Selected task inspector gives the board detail (with its code preview)
    // without adding another panel.
    draw_task_inspector(r, ix, y + 444.0, iw, 304.0);

    view_at(
        r,
        t("Click a card to inspect · drag to re-plan", 12.0, hex(DIM)),
        Rect::new(ix, y + h - 32.0, iw, 15.0),
    );
}

fn chain_tile(
    r: &mut dyn Renderer,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    title: &str,
    owner: &str,
    badge: &str,
    color: [f32; 4],
    running: bool,
) {
    let rect = Rect::new(x, y, w, h);
    let fill = if running {
        mix(hex(WELL), hex(ACCENT), 0.10)
    } else {
        hex(WELL)
    };
    r.fill_rounded_rect(rect, 13.0, fill);
    r.stroke_rounded_rect(
        rect,
        13.0,
        if running {
            alpha(hex(ACCENT), 0.7)
        } else {
            alpha(hex(0x34414f), 0.85)
        },
        if running { 1.2 } else { 1.0 },
    );

    // Step badge: check for done, number for pending/active.
    let b = Rect::new(x + 10.0, y + 10.0, 18.0, 18.0);
    let done = badge == "✓";
    if done {
        r.fill_rounded_rect(b, 9.0, color);
        let tw = text_width("✓", 10.0, true);
        view_at(
            r,
            strong("✓", 10.0, hex(0x0a0f14)),
            Rect::new(b.x + (18.0 - tw) * 0.5, b.y + 2.0, tw + 2.0, 12.0),
        );
    } else {
        r.fill_rounded_rect(b, 9.0, alpha(color, 0.16));
        r.stroke_rounded_rect(b, 9.0, alpha(color, 0.7), 1.0);
        let tw = text_width(badge, 10.0, true);
        view_at(
            r,
            strong(badge, 10.0, color),
            Rect::new(b.x + (18.0 - tw) * 0.5, b.y + 2.0, tw + 2.0, 12.0),
        );
    }

    view_at(
        r,
        strong(title, 12.5, hex(TEXT)),
        Rect::new(x + 34.0, y + 12.0, w - 40.0, 16.0),
    );
    let owner_fit = fit_label(owner, 10.0, false, w - 18.0);
    view_at(
        r,
        t(
            owner_fit,
            10.0,
            if running { hex(ACCENT) } else { hex(MUTED) },
        ),
        Rect::new(x + 10.0, y + 36.0, w - 18.0, 13.0),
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
    owner: &str,
    selected: bool,
) {
    let h = 76.0;
    let rect = Rect::new(x, y, w, h);
    if selected {
        r.fill_rounded_rect(rect, 12.0, mix(hex(CARD), hex(ACCENT), 0.10));
        r.stroke_rounded_rect(rect, 12.0, alpha(hex(ACCENT), 0.85), 1.3);
    } else {
        card(r, x, y, w, h, 12.0, hex(CARD));
    }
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
        Rect::new(x + 10.0, y + 28.0, w - 20.0, 14.0),
    );

    // Tag pill with dot + text.
    let tw = text_width(tag, 10.5, false);
    let pw = tw + 24.0;
    let tag_rect = Rect::new(x + 10.0, y + 50.0, pw, 18.0);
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
        Rect::new(tag_rect.x + 16.0, tag_rect.y + 2.5, tw + 2.0, 13.0),
    );

    // Owner avatar with initials.
    let av = Rect::new(x + w - 26.0, y + 51.0, 16.0, 16.0);
    r.fill_rounded_rect(av, 8.0, alpha(color, 0.20));
    r.stroke_rounded_rect(av, 8.0, alpha(color, 0.6), 1.0);
    let ow = text_width(owner, 7.5, true);
    view_at(
        r,
        strong(owner, 7.5, hex(TEXT)),
        Rect::new(av.x + (16.0 - ow) * 0.5, av.y + 4.0, ow + 2.0, 10.0),
    );
}

fn draw_task_inspector(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, 16.0, hex(WELL));
    r.stroke_rounded_rect(rect, 16.0, alpha(hex(0x34414f), 0.85), 1.0);

    let px = x + 16.0;
    let right = x + w - 16.0;
    view_at(
        r,
        strong("SELECTED TASK", 10.5, hex(ACCENT)),
        Rect::new(px, y + 12.0, 160.0, 14.0),
    );
    let pill_text = "Running";
    let pill_w = text_width(pill_text, 11.0, false) + 30.0;
    status_pill(r, right - pill_w, y + 8.0, pill_text, hex(ACCENT), 11.0);

    view_at(
        r,
        strong("Approval UI", 15.0, hex(TEXT)),
        Rect::new(px, y + 32.0, 180.0, 20.0),
    );
    let tag_x = px + text_width("Approval UI", 15.0, true) + 10.0;
    let tag_w = text_width("Live", 10.5, false) + 24.0;
    let tag = Rect::new(tag_x, y + 34.0, tag_w, 18.0);
    r.fill_rounded_rect(tag, 9.0, alpha(hex(ACCENT), 0.14));
    r.stroke_rounded_rect(tag, 9.0, alpha(hex(ACCENT), 0.5), 1.0);
    r.fill_rounded_rect(
        Rect::new(tag.x + 7.0, tag.y + 6.5, 5.0, 5.0),
        2.5,
        hex(ACCENT),
    );
    view_at(
        r,
        t("Live", 10.5, hex(TEXT)),
        Rect::new(tag.x + 16.0, tag.y + 2.5, 30.0, 13.0),
    );

    // Meta columns: owner, branch, changes.
    let meta = [
        ("OWNER", "Builder"),
        ("BRANCH", "feature/diff-review"),
        ("CHANGES", "3 files"),
    ];
    let meta_y = y + 58.0;
    let col_w = (w - 32.0) / 3.0;
    for (i, (label, value)) in meta.into_iter().enumerate() {
        let mx = px + i as f32 * col_w;
        view_at(
            r,
            t(label, 9.5, hex(DIM)),
            Rect::new(mx, meta_y, col_w - 8.0, 12.0),
        );
        let v = fit_label(value, 11.5, false, col_w - 10.0);
        view_at(
            r,
            t(v, 11.5, hex(TEXT)),
            Rect::new(mx, meta_y + 14.0, col_w - 8.0, 14.0),
        );
    }

    // Code preview: shows the snippet this task is editing.
    let code = "match decision {\n    AllowOnce => theme::accent(),\n    AlwaysAllow => theme::success(),\n    Deny => theme::error_color(),\n};";
    view_at(
        r,
        CodeBlockView::new(code, Some("rust")),
        Rect::new(px, y + 94.0, w - 32.0, 138.0),
    );

    // Secondary actions.
    let actions = ["Open diff", "Pause agent"];
    let mut bx = px;
    let by = y + h - 44.0;
    for (i, label) in actions.into_iter().enumerate() {
        let tw = text_width(label, 11.5, true);
        let bw = tw + 28.0;
        let b = Rect::new(bx, by, bw, 30.0);
        r.fill_rounded_rect(b, 9.0, hex(if i == 0 { 0x18222d } else { 0x121922 }));
        r.stroke_rounded_rect(b, 9.0, alpha(hex(0x55697d), 0.9), 1.0);
        view_at(
            r,
            strong(label, 11.5, hex(TEXT)),
            Rect::new(bx + 14.0, by + 8.0, tw + 2.0, 14.0),
        );
        bx += bw + 8.0;
    }
}
