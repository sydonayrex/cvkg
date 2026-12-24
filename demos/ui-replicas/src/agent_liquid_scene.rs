#![allow(clippy::too_many_arguments)]
//! Liquid-glass agentic coding workspace demo over a dark backdrop.
//!
//! Combines a chat inbox, conversation, a single kanban plan surface with a
//! selected-task inspector, and a bottom-left utility dock for settings, git
//! branch, issues, usage, and theme. Translucent glass panels pick up soft
//! colored light from the dark backdrop; bright glass pills carry primary
//! actions and every icon sits on the same surface as its label.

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

/// Policy dropdown shows the active policy for now (opening it reveals
/// Review All, Review only Destructive Commands, and Autopilot).
const POLICY_SELECTED: &str = "Autopilot";
const MODEL_NAME: &str = "CVKG Forge 2";
const SERVICE_NAME: &str = "via CVKG Cloud";
/// Context window figures shown by hovering the context ring icon.
const CONTEXT_USED_K: f32 = 48.0;
const CONTEXT_AVAILABLE_K: f32 = 80.0;
const CONTEXT_TOTAL_K: f32 = 128.0;
/// Idle screenshots keep the hover card hidden; enable to preview the hover state.
const SHOW_CONTEXT_TOOLTIP: bool = false;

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
/// badges, and decision buttons match the liquid-glass workspace palette.
pub(crate) fn install_liquid_theme() {
    let color = |value: u32| {
        let [r, g, b, _] = hex(value);
        Color::new(r, g, b, 1.0)
    };
    let surface = Color::new(
        0x10 as f32 / 255.0,
        0x19 as f32 / 255.0,
        0x23 as f32 / 255.0,
        0.92,
    );
    set_current_theme(SemanticColors {
        primary: color(0xdbe8f4),
        secondary: color(0x93a6b8),
        accent: color(ACCENT),
        background: color(0x05070b),
        surface,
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

        glass_panel(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h, 18.0);
        draw_topbar(r, ox + pad, oy + pad, rect.width - pad * 2.0, top_h);

        let left_w = 316.0;
        let right_w = 496.0;
        let left_x = ox + pad;
        let mid_x = left_x + left_w + gap;
        let mid_w = rect.width - pad * 2.0 - left_w - right_w - gap * 2.0;
        let right_x = mid_x + mid_w + gap;

        // Glass control frames on left/right; calmer dark glass in the middle.
        glass_panel(r, left_x, body_y, left_w, body_h, 22.0);
        content_surface(r, mid_x, body_y, mid_w, body_h, 22.0);
        glass_panel(r, right_x, body_y, right_w, body_h, 22.0);

        draw_inbox(r, left_x, body_y, left_w, body_h);
        draw_chat(r, mid_x, body_y, mid_w, body_h);
        draw_board(r, right_x, body_y, right_w, body_h);
    }
}

// ============================================================================
// Liquid-glass visual primitives over a dark backdrop
// ============================================================================

fn draw_backdrop(r: &mut dyn Renderer, rect: Rect) {
    let ox = rect.x;
    let oy = rect.y;
    let w = rect.width;
    let h = rect.height;
    // Smooth vertical studio falloff: slightly lit at the top, darker below.
    // Per-row interpolation keeps the gradient free of visible bands, and
    // there are no blobs or radial glows to show through the glass.
    let top = [
        0x10 as f32 / 255.0,
        0x17 as f32 / 255.0,
        0x22 as f32 / 255.0,
    ];
    let mid = [
        0x0a as f32 / 255.0,
        0x0e as f32 / 255.0,
        0x15 as f32 / 255.0,
    ];
    let bot = [
        0x05 as f32 / 255.0,
        0x07 as f32 / 255.0,
        0x0b as f32 / 255.0,
    ];
    let rows = h.max(1.0) as u32;
    for row in 0..rows {
        let t = row as f32 / (rows - 1).max(1) as f32;
        let (from, to, k) = if t < 0.5 {
            (top, mid, t * 2.0)
        } else {
            (mid, bot, (t - 0.5) * 2.0)
        };
        let color = [
            from[0] + (to[0] - from[0]) * k,
            from[1] + (to[1] - from[1]) * k,
            from[2] + (to[2] - from[2]) * k,
            1.0,
        ];
        r.fill_rect(Rect::new(ox, oy + row as f32, w, 1.0), color);
    }
    r.fill_rect(Rect::new(ox, oy, w, 1.0), alpha(hex(0xbfdcf2), 0.06));
}

/// Frosted dark-glass panel with rim highlights and faint prismatic glints.
fn glass_panel(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    // Smoked glass over the dark backdrop.
    r.fill_rounded_rect(rect, radius, alpha(hex(0x0e1622), 0.78));
    // Broad top reflection (soft, not a separate band).
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, (h * 0.26).clamp(40.0, 130.0)),
        radius - 1.0,
        alpha(hex(0xffffff), 0.05),
    );
    // Bottom inner bounce light.
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + h - 32.0, w - 2.0, 31.0),
        radius - 1.0,
        alpha(hex(0xbfdcf2), 0.03),
    );
    // Left inner glass thickness highlight.
    r.fill_rounded_rect(
        Rect::new(x + 1.4, y + radius, 1.2, (h - radius * 2.0).max(0.0)),
        0.6,
        alpha(hex(0xffffff), 0.08),
    );
    // Glass thickness: bright top rim, dark underside.
    r.fill_rounded_rect(
        Rect::new(x + radius, y, w - radius * 2.0, 1.4),
        0.7,
        alpha(hex(0xffffff), 0.52),
    );
    r.fill_rounded_rect(
        Rect::new(x + radius, y + h - 1.2, w - radius * 2.0, 1.2),
        0.6,
        alpha(hex(0x000000), 0.35),
    );
    // Edge glints stay in one accent hue (ice blue) plus white.
    r.fill_rounded_rect(
        Rect::new(x + radius + 6.0, y, 54.0, 1.5),
        0.75,
        alpha(hex(0x8fd8ff), 0.45),
    );
    r.fill_rounded_rect(
        Rect::new(x + w - radius - 60.0, y, 54.0, 1.5),
        0.75,
        alpha(hex(0xbfdcf2), 0.35),
    );
    // Outer hairline and inner edge.
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.15), 1.0);
    r.stroke_rounded_rect(
        Rect::new(x + 1.2, y + 1.2, w - 2.4, h - 2.4),
        radius - 1.2,
        alpha(hex(0xffffff), 0.08),
        1.0,
    );
}

/// Calmer, darker glass reading surface for the conversation column.
fn content_surface(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, alpha(hex(0x090e15), 0.82));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, 56.0),
        radius - 1.0,
        alpha(hex(0xffffff), 0.045),
    );
    r.fill_rounded_rect(
        Rect::new(x + radius, y, w - radius * 2.0, 1.2),
        0.6,
        alpha(hex(0xffffff), 0.32),
    );
    r.fill_rounded_rect(
        Rect::new(x + radius + 6.0, y, 62.0, 1.5),
        0.75,
        alpha(hex(0x8fd8ff), 0.45),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.11), 1.0);
}

/// Light glass card elevated over a panel.
fn glass_card(
    r: &mut dyn Renderer,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    fill: [f32; 4],
    border: [f32; 4],
) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, fill);
    r.stroke_rounded_rect(rect, radius, border, 1.0);
    r.fill_rounded_rect(
        Rect::new(x + radius * 0.8, y, (w - radius * 1.6).max(0.0), 1.0),
        0.5,
        alpha(hex(0xffffff), 0.16),
    );
}

/// Recessed dark-glass well (board columns, inspector, callout).
fn glass_well(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, alpha(hex(0x070c13), 0.42));
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.11), 1.0);
    r.fill_rounded_rect(
        Rect::new(
            x + radius * 0.8,
            y + h - 1.0,
            (w - radius * 1.6).max(0.0),
            1.0,
        ),
        0.5,
        alpha(hex(0xffffff), 0.06),
    );
}

/// Bright frosted-glass pill: icy vertical ramp, horizon glint, prismatic rim.
fn chrome_pill(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32, label: &str, font_size: f32) {
    let rect = Rect::new(x, y, w, h);
    let radius = h * 0.5;
    r.fill_rounded_rect(rect, radius, hex(0x6d8195));
    // Sky / horizon light.
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, (h - 2.0) * 0.58),
        (radius - 1.0).max(1.0),
        hex(0xc9deee),
    );
    // Compressed specular highlight.
    r.fill_rounded_rect(
        Rect::new(x + 6.0, y + 2.0, w - 12.0, (h * 0.26).clamp(4.0, h - 8.0)),
        (h * 0.13).max(2.0),
        alpha(hex(0xf8fcff), 0.9),
    );
    // Dark horizon band and bright glint.
    r.fill_rounded_rect(
        Rect::new(x + 4.0, y + h * 0.56, w - 8.0, 1.5),
        0.75,
        alpha(hex(0x27313b), 0.5),
    );
    r.fill_rounded_rect(
        Rect::new(x + h * 0.55, y + h * 0.47, (w - h * 1.1).max(2.0), 1.5),
        0.75,
        alpha(hex(0xffffff), 0.92),
    );
    // Cool ice-blue rim hints (single accent hue).
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + h * 0.6, 2.5, h * 0.22),
        1.25,
        alpha(hex(0xa9e4ff), 0.7),
    );
    r.fill_rounded_rect(
        Rect::new(x + w - 5.5, y + h * 0.2, 2.5, h * 0.22),
        1.25,
        alpha(hex(0xffffff), 0.55),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.6), 1.0);
    r.stroke_rounded_rect(
        Rect::new(x + 1.5, y + 1.5, w - 3.0, h - 3.0),
        (radius - 1.5).max(1.0),
        alpha(hex(0x1b232c), 0.28),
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
    r.fill_rounded_rect(rect, radius, hex(0x6d8195));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, size - 2.0, (size - 2.0) * 0.58),
        radius - 1.0,
        hex(0xc9deee),
    );
    r.fill_rounded_rect(
        Rect::new(x + 4.0, y + 2.5, size - 8.0, (size * 0.26).max(4.0)),
        size * 0.12,
        alpha(hex(0xf8fcff), 0.9),
    );
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + size * 0.56, size - 6.0, 1.5),
        0.75,
        alpha(hex(0x27313b), 0.5),
    );
    r.fill_rounded_rect(
        Rect::new(x + 3.0, y + size * 0.62, 2.5, size * 0.22),
        1.25,
        alpha(hex(0xa9e4ff), 0.7),
    );
    r.stroke_rounded_rect(rect, radius, alpha(hex(0xffffff), 0.6), 1.0);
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

const ICON_GEAR: &str = r#"<path d="M12.2 2h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.5a2 2 0 0 1-1 1.8l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7V20a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.8v-.5a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#;
const ICON_BRANCH: &str = r#"<path d="M6 3v12"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/>"#;
const ICON_ISSUE: &str = r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.4"/>"#;
const ICON_USAGE: &str =
    r#"<path d="M4 20V11"/><path d="M10 20V5"/><path d="M16 20v-7"/><path d="M21 20H3"/>"#;
const ICON_IMAGE: &str = r#"<rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.6"/><path d="m21 15-4.5-4.5L9 18"/><path d="m13 14-2-2-5 5"/>"#;
const ICON_SHIELD: &str = r#"<path d="M12 3 5 6v6c0 4.5 3 7.5 7 9 4-1.5 7-4.5 7-9V6z"/>"#;
const ICON_MOON: &str = r#"<path d="M20 14.5A8 8 0 1 1 9.5 4 6.5 6.5 0 0 0 20 14.5z"/>"#;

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
            "Liquid-glass control layer for building, reviewing, and shipping.",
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
        r.fill_rounded_rect(chip, 14.0, alpha(hex(0x05090f), 0.55));
        r.stroke_rounded_rect(chip, 14.0, alpha(hex(0xffffff), 0.16), 1.0);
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
// Left column: Inbox + bottom-left utility dock
// ============================================================================

fn draw_inbox(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 18.0;
    let iw = w - 36.0;
    section_title(r, ix, y + 20.0, "Inbox", "Threads and agent runs");

    // Search field (dark glass well).
    let search_y = y + 78.0;
    glass_well(r, ix, search_y, iw, 38.0, 12.0);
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
    ];
    let list_y = y + 128.0;
    let list_h = 16.0 + 8.0 * 56.0 + 7.0 * 6.0;
    view_at(
        r,
        SessionList::new(entries).selected("s1"),
        Rect::new(ix, list_y, iw, list_h),
    );

    draw_dock(r, ix, y + h - 18.0 - 174.0, iw, 174.0);
}

/// Bottom-left utility dock. One uniform glass surface; every row keeps its
/// icon and label together on the same surface, with values aligned right.
fn draw_dock(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, 16.0, alpha(hex(0x0b131d), 0.74));
    r.fill_rounded_rect(
        Rect::new(x + 1.0, y + 1.0, w - 2.0, 20.0),
        15.0,
        alpha(hex(0xffffff), 0.045),
    );
    r.fill_rounded_rect(
        Rect::new(x + 16.0, y, w - 32.0, 1.2),
        0.6,
        alpha(hex(0xffffff), 0.40),
    );
    r.fill_rounded_rect(
        Rect::new(x + 22.0, y, 50.0, 1.4),
        0.7,
        alpha(hex(0x8fd8ff), 0.45),
    );
    r.stroke_rounded_rect(rect, 16.0, alpha(hex(0xffffff), 0.14), 1.0);

    let row_h = 30.0;
    let row_gap = 2.0;
    let mut ry = y + 8.0;
    let icon_x = x + 14.0;
    let label_x = x + 40.0;
    let right = x + w - 14.0;

    // 1. Settings
    svg_icon(r, ICON_GEAR, icon_x, ry + 7.0, 16.0, hex(0xc8d7e5));
    row_label(r, "Settings", label_x, ry, row_h, 11.5, hex(TEXT));
    view_at(
        r,
        icon("chevron-right", 12.0, hex(DIM)),
        Rect::new(right - 12.0, ry + 9.0, 12.0, 12.0),
    );
    ry += row_h + row_gap;

    // 2. Git branch with working-tree status
    svg_icon(r, ICON_BRANCH, icon_x, ry + 7.0, 16.0, hex(GREEN));
    row_label(r, "main", label_x, ry, row_h, 11.5, hex(TEXT));
    let clean_w = text_width("clean", 10.5, false);
    view_at(
        r,
        t("clean", 10.5, hex(GREEN)),
        Rect::new(right - clean_w, ry + 8.5, clean_w + 2.0, 14.0),
    );
    ry += row_h + row_gap;

    // 3. Issues with count badge
    svg_icon(r, ICON_ISSUE, icon_x, ry + 7.0, 16.0, hex(GOLD));
    row_label(r, "Issues", label_x, ry, row_h, 11.5, hex(TEXT));
    let badge = Rect::new(right - 24.0, ry + 6.0, 24.0, 18.0);
    r.fill_rounded_rect(badge, 9.0, alpha(hex(GOLD), 0.18));
    r.stroke_rounded_rect(badge, 9.0, alpha(hex(GOLD), 0.55), 1.0);
    let bw = text_width("3", 10.5, false);
    view_at(
        r,
        strong("3", 10.5, hex(GOLD)),
        Rect::new(badge.x + (24.0 - bw) * 0.5, ry + 9.0, bw + 2.0, 13.0),
    );
    ry += row_h + row_gap;

    // 4. Usage / telemetry with inline meter and value
    svg_icon(r, ICON_USAGE, icon_x, ry + 7.0, 16.0, hex(ACCENT));
    row_label(r, "Usage", label_x, ry, row_h, 11.5, hex(TEXT));
    let pct_w = text_width("72%", 10.5, false);
    view_at(
        r,
        t("72%", 10.5, hex(MUTED)),
        Rect::new(right - pct_w, ry + 8.5, pct_w + 2.0, 14.0),
    );
    let bar_w = 54.0;
    let bar_x = right - pct_w - 8.0 - bar_w;
    r.fill_rounded_rect(
        Rect::new(bar_x, ry + 13.5, bar_w, 5.0),
        2.5,
        alpha(hex(0xffffff), 0.12),
    );
    r.fill_rounded_rect(
        Rect::new(bar_x, ry + 13.5, bar_w * 0.72, 5.0),
        2.5,
        hex(ACCENT),
    );
    ry += row_h + row_gap;

    // 5. Dark / light mode toggle
    svg_icon(r, ICON_MOON, icon_x, ry + 7.0, 16.0, hex(ACCENT));
    row_label(r, "Theme", label_x, ry, row_h, 11.5, hex(TEXT));
    draw_theme_toggle(r, right - 32.0, ry + 7.0, 32.0, 16.0);
}

fn row_label(
    r: &mut dyn Renderer,
    text: &str,
    x: f32,
    row_y: f32,
    row_h: f32,
    size: f32,
    color: [f32; 4],
) {
    view_at(
        r,
        t(text, size, color),
        Rect::new(x, row_y + (row_h - size * 1.2) * 0.5, 160.0, size * 1.3),
    );
}

/// Mini sun/moon switch showing the active dark mode (knob on the moon side).
fn draw_theme_toggle(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, h * 0.5, alpha(hex(0x05090f), 0.75));
    r.stroke_rounded_rect(rect, h * 0.5, alpha(hex(ACCENT), 0.55), 1.0);
    // Sun hint on the left.
    let sun = Rect::new(x + 4.5, y + h * 0.5 - 3.0, 6.0, 6.0);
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
// Center column: conversation, composer with integrated controls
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
        alpha(hex(0x0b131d), 0.55),
    );
    r.stroke_rounded_rect(
        Rect::new(share_x, share_y, share_w, 30.0),
        15.0,
        alpha(hex(0xffffff), 0.16),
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

    // 1. User message (right aligned glass bubble).
    let mut ty = y + 92.0;
    let user_w = 520.0;
    let user_x = ix + iw - user_w;
    let user_h = 60.0;
    let user_bubble = Rect::new(user_x, ty, user_w, user_h);
    r.fill_rounded_rect(user_bubble, 16.0, alpha(hex(0x7fb2e8), 0.14));
    r.stroke_rounded_rect(user_bubble, 16.0, alpha(hex(0xbfdcf2), 0.42), 1.0);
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
    r.fill_rounded_rect(Rect::new(ix, ty + 1.0, 18.0, 18.0), 9.0, hex(0x7b8fa3));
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
    r.fill_rounded_rect(agent_bubble, 14.0, alpha(hex(0xffffff), 0.055));
    r.stroke_rounded_rect(agent_bubble, 14.0, alpha(hex(0xffffff), 0.13), 1.0);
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

    // Composer: one obvious focused text box with send/attach controls inside
    // it, plus a quiet model/service/policy row underneath.
    let composer_h = 112.0;
    let composer_y = y + h - composer_h - 20.0;
    let composer = Rect::new(ix, composer_y, iw, composer_h);
    r.fill_rounded_rect(composer, 18.0, alpha(hex(0x0e1620), 0.80));
    r.fill_rounded_rect(
        Rect::new(ix + 1.0, composer_y + 1.0, iw - 2.0, 22.0),
        17.0,
        alpha(hex(0xffffff), 0.045),
    );
    r.fill_rounded_rect(
        Rect::new(ix + 20.0, composer_y, iw - 40.0, 1.2),
        0.6,
        alpha(hex(0xffffff), 0.34),
    );
    r.stroke_rounded_rect(composer, 18.0, alpha(hex(0xffffff), 0.16), 1.0);

    // Chat input field: clearly bounded, focused, with a visible caret.
    let input_x = ix + 12.0;
    let input_y = composer_y + 12.0;
    let input_w = iw - 24.0;
    let input_h = 52.0;
    let input = Rect::new(input_x, input_y, input_w, input_h);
    // Soft focus halo.
    r.stroke_rounded_rect(
        Rect::new(
            input.x - 2.5,
            input.y - 2.5,
            input.width + 5.0,
            input.height + 5.0,
        ),
        15.5,
        alpha(hex(ACCENT), 0.18),
        2.0,
    );
    r.fill_rounded_rect(input, 13.0, alpha(hex(0x05090f), 0.72));
    r.fill_rounded_rect(
        Rect::new(input.x + 1.0, input.y + 1.0, input.width - 2.0, 16.0),
        12.0,
        alpha(hex(0xffffff), 0.035),
    );
    r.stroke_rounded_rect(input, 13.0, alpha(hex(ACCENT), 0.72), 1.3);

    // Draft message + caret make the entry field unmistakable.
    let draft = "Review the diff and queue the next task.";
    let draft_size = 14.5;
    let draft_top = input_y + (input_h - draft_size * 1.2) * 0.5;
    view_at(
        r,
        t(draft, draft_size, hex(TEXT)),
        Rect::new(input_x + 16.0, draft_top, 360.0, 20.0),
    );
    let draft_w = text_width(draft, draft_size, false);
    r.fill_rounded_rect(
        Rect::new(input_x + 16.0 + draft_w + 4.0, input_y + 16.0, 2.0, 20.0),
        1.0,
        alpha(hex(ACCENT), 0.95),
    );

    // Controls inside the input bar: secondary attach button + primary send.
    let send_w = 84.0;
    let send_x = input_x + input_w - 8.0 - send_w;
    let send_y = input_y + (input_h - 34.0) * 0.5;
    chrome_pill(r, send_x, send_y, send_w, 34.0, "Send", 12.5);

    let attach_label = "Attach media";
    let attach_tw = text_width(attach_label, 11.5, true);
    let attach_w = 10.0 + 14.0 + 6.0 + attach_tw + 10.0;
    let attach_x = send_x - 8.0 - attach_w;
    let attach_y = send_y;
    r.fill_rounded_rect(
        Rect::new(attach_x, attach_y, attach_w, 34.0),
        10.0,
        alpha(hex(0xffffff), 0.055),
    );
    r.stroke_rounded_rect(
        Rect::new(attach_x, attach_y, attach_w, 34.0),
        10.0,
        alpha(hex(0xffffff), 0.14),
        1.0,
    );
    svg_icon(
        r,
        ICON_IMAGE,
        attach_x + 10.0,
        attach_y + 10.0,
        14.0,
        hex(ACCENT),
    );
    view_at(
        r,
        strong(attach_label, 11.5, hex(TEXT)),
        Rect::new(attach_x + 30.0, attach_y + 9.5, attach_tw + 2.0, 15.0),
    );

    // Quiet metadata row below the input: model/service left, context ring and
    // policy dropdown right. Hovering the ring reveals used/available context.
    let meta_y = composer_y + 74.0;
    draw_model_selector(r, ix + 16.0, meta_y);

    let policy_y = meta_y;
    let policy_w = policy_dropdown_width();
    let policy_x = ix + iw - 16.0 - policy_w;
    draw_policy_dropdown(r, policy_x, policy_y, policy_w);

    let ring_size = 20.0;
    let ring_x = policy_x - 10.0 - ring_size;
    let ring_y = meta_y + 3.0;
    context_ring_icon(
        r,
        ring_x,
        ring_y,
        ring_size,
        CONTEXT_USED_K / CONTEXT_TOTAL_K,
    );
    if SHOW_CONTEXT_TOOLTIP {
        draw_context_tooltip(r, ring_x + ring_size * 0.5, composer_y - 2.0);
    }
}

/// Inline model + service selector (no boxed chip, sits in the composer bar).
fn draw_model_selector(r: &mut dyn Renderer, x: f32, y: f32) {
    let name = MODEL_NAME;
    let service = SERVICE_NAME;
    let name_size = 12.0;
    let service_size = 11.5;
    let row_h = 26.0;
    let text_y = y + (row_h - name_size * 1.2) * 0.5;

    view_at(
        r,
        icon("sparkles", 14.0, hex(ACCENT)),
        Rect::new(x, y + (row_h - 14.0) * 0.5, 14.0, 14.0),
    );
    let mut tx = x + 14.0 + 6.0;
    let nw = text_width(name, name_size, true);
    view_at(
        r,
        strong(name, name_size, hex(TEXT)),
        Rect::new(tx, text_y, nw + 2.0, 16.0),
    );
    tx += nw + 5.0;
    view_at(
        r,
        t("·", service_size, hex(DIM)),
        Rect::new(tx, y + (row_h - service_size * 1.2) * 0.5, 8.0, 15.0),
    );
    tx += 7.0;
    let sw = text_width(service, service_size, false);
    view_at(
        r,
        t(service, service_size, hex(MUTED)),
        Rect::new(tx, y + (row_h - service_size * 1.2) * 0.5, sw + 2.0, 15.0),
    );
    tx += sw + 6.0;
    view_at(
        r,
        icon("chevron-down", 11.0, hex(MUTED)),
        Rect::new(tx, y + (row_h - 11.0) * 0.5, 11.0, 11.0),
    );
}

fn policy_dropdown_width() -> f32 {
    11.0 + 13.0 + 6.0 + text_width(POLICY_SELECTED, 11.5, false) + 6.0 + 11.0 + 10.0
}

/// Compact glass dropdown showing the active policy ("Autopilot").
fn draw_policy_dropdown(r: &mut dyn Renderer, x: f32, y: f32, w: f32) {
    let rect = Rect::new(x, y, w, 26.0);
    r.fill_rounded_rect(rect, 9.0, alpha(hex(0x05090f), 0.45));
    r.stroke_rounded_rect(rect, 9.0, alpha(hex(0xffffff), 0.13), 1.0);
    svg_icon(r, ICON_SHIELD, x + 10.0, y + 6.5, 13.0, hex(MUTED));
    let tw = text_width(POLICY_SELECTED, 11.5, false);
    view_at(
        r,
        t(POLICY_SELECTED, 11.5, hex(TEXT)),
        Rect::new(x + 29.0, y + (26.0 - 11.5 * 1.2) * 0.5, tw + 2.0, 15.0),
    );
    view_at(
        r,
        icon("chevron-down", 11.0, hex(MUTED)),
        Rect::new(x + w - 21.0, y + 7.5, 11.0, 11.0),
    );
}

/// Ring icon showing used context; the tooltip shows used/available values.
fn context_ring_icon(r: &mut dyn Renderer, x: f32, y: f32, size: f32, fraction: f32) {
    let fraction = fraction.clamp(0.0, 1.0);
    let radius = 8.5_f32;
    let arc = if fraction <= 0.001 {
        String::new()
    } else if fraction >= 0.999 {
        r##"<circle cx="12" cy="12" r="8.5" fill="none" stroke="#bfdcf2" stroke-width="2.6"/>"##
            .to_string()
    } else {
        let end_angle = -std::f32::consts::FRAC_PI_2 + fraction * std::f32::consts::TAU;
        let ex = 12.0 + radius * end_angle.cos();
        let ey = 12.0 + radius * end_angle.sin();
        let large = if fraction > 0.5 { 1 } else { 0 };
        format!(
            r##"<path d="M 12 3.5 A {radius} {radius} 0 {large} 1 {ex:.2} {ey:.2}" fill="none" stroke="#bfdcf2" stroke-width="2.6" stroke-linecap="round"/>"##
        )
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="8.5" fill="none" stroke="#ffffff" stroke-opacity="0.16" stroke-width="2.6"/>{arc}</svg>"##
    );
    r.draw_svg_with_offset(&svg, Rect::new(x, y, size, size), 0.0);
}

/// Hover card for the context icon: current context used and available.
fn draw_context_tooltip(r: &mut dyn Renderer, center_x: f32, bottom_y: f32) {
    let w = 232.0;
    let h = 54.0;
    let x = center_x - w * 0.5;
    let y = bottom_y - h;
    // Soft shadow + dark glass card.
    r.fill_rounded_rect(
        Rect::new(x - 2.0, y - 1.0, w + 4.0, h + 5.0),
        14.0,
        alpha(hex(0x000000), 0.35),
    );
    r.fill_rounded_rect(Rect::new(x, y, w, h), 12.0, alpha(hex(0x0c131c), 0.96));
    r.stroke_rounded_rect(Rect::new(x, y, w, h), 12.0, alpha(hex(0xffffff), 0.22), 1.0);
    r.fill_rounded_rect(
        Rect::new(x + 12.0, y, w - 24.0, 1.0),
        0.5,
        alpha(hex(0xffffff), 0.3),
    );

    view_at(
        r,
        strong("Context usage", 11.5, hex(TEXT)),
        Rect::new(x + 12.0, y + 8.0, 120.0, 14.0),
    );
    let total = format!("{:.0}k total", CONTEXT_TOTAL_K);
    let total_w = text_width(&total, 10.5, false);
    view_at(
        r,
        t(&total, 10.5, hex(MUTED)),
        Rect::new(x + w - 12.0 - total_w, y + 9.0, total_w + 2.0, 14.0),
    );

    let bar_x = x + 12.0;
    let bar_y = y + 27.0;
    let bar_w = w - 24.0;
    r.fill_rounded_rect(
        Rect::new(bar_x, bar_y, bar_w, 5.0),
        2.5,
        alpha(hex(0xffffff), 0.14),
    );
    let fill_w = bar_w * (CONTEXT_USED_K / CONTEXT_TOTAL_K);
    r.fill_rounded_rect(Rect::new(bar_x, bar_y, fill_w, 5.0), 2.5, hex(ACCENT));
    r.fill_rounded_rect(
        Rect::new(bar_x + 1.0, bar_y + 1.0, (fill_w - 2.0).max(0.0), 1.4),
        0.7,
        alpha(hex(0xffffff), 0.55),
    );

    let used = format!("{:.0}k used", CONTEXT_USED_K);
    let avail = format!("{:.0}k available", CONTEXT_AVAILABLE_K);
    view_at(
        r,
        t(&used, 10.5, hex(TEXT)),
        Rect::new(bar_x, y + 36.0, 90.0, 14.0),
    );
    let avail_w = text_width(&avail, 10.5, false);
    view_at(
        r,
        t(&avail, 10.5, hex(MUTED)),
        Rect::new(x + w - 12.0 - avail_w, y + 36.0, avail_w + 2.0, 14.0),
    );
}

// ============================================================================
// Right column: kanban board + selected task inspector
// ============================================================================

fn draw_board(r: &mut dyn Renderer, x: f32, y: f32, w: f32, h: f32) {
    let ix = x + 18.0;
    let iw = w - 36.0;
    section_title(r, ix, y + 20.0, "Plan", "Kanban board and selected task");

    // Kanban board only: the workflow stages are not repeated as separate rows.
    let columns = [
        ("Todo", hex(0x9cc4e8), "2"),
        ("Doing", hex(ACCENT), "3"),
        ("Review", hex(GOLD), "2"),
    ];
    let gap = 10.0;
    let col_w = (iw - gap * 2.0) / 3.0;
    let col_y = y + 84.0;
    let col_h = 316.0;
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
            (
                "Activity strip",
                "Unread + warnings",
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
        glass_well(r, cx, col_y, col_w, col_h, 14.0);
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
    let callout_y = y + 416.0;
    let callout_h = 50.0;
    let callout = Rect::new(ix, callout_y, iw, callout_h);
    r.fill_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.10));
    r.stroke_rounded_rect(callout, 16.0, alpha(hex(GOLD), 0.48), 1.0);
    view_at(
        r,
        strong("WAITING ON YOU", 11.0, hex(GOLD)),
        Rect::new(ix + 16.0, callout_y + 9.0, 200.0, 14.0),
    );
    view_at(
        r,
        para(
            "Approve or deny the diff patch in Agent chat to start the Review stage.",
            12.5,
            hex(TEXT),
        ),
        Rect::new(ix + 16.0, callout_y + 26.0, iw - 32.0, 20.0),
    );

    // Selected task inspector gives the board detail (with its code preview)
    // without adding another panel.
    draw_task_inspector(r, ix, y + 480.0, iw, 304.0);

    view_at(
        r,
        t("Click a card to inspect · drag to re-plan", 12.0, hex(DIM)),
        Rect::new(ix, y + h - 32.0, iw, 15.0),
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
    if selected {
        glass_card(
            r,
            x,
            y,
            w,
            h,
            12.0,
            alpha(hex(ACCENT), 0.14),
            alpha(hex(ACCENT), 0.72),
        );
    } else {
        glass_card(
            r,
            x,
            y,
            w,
            h,
            12.0,
            alpha(hex(0xffffff), 0.075),
            alpha(hex(0xffffff), 0.16),
        );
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
    glass_well(r, x, y, w, h, 16.0);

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
        let fill = if i == 0 {
            alpha(hex(ACCENT), 0.18)
        } else {
            alpha(hex(0xffffff), 0.06)
        };
        let border = if i == 0 {
            alpha(hex(ACCENT), 0.55)
        } else {
            alpha(hex(0xffffff), 0.16)
        };
        r.fill_rounded_rect(b, 9.0, fill);
        r.stroke_rounded_rect(b, 9.0, border, 1.0);
        view_at(
            r,
            strong(label, 11.5, hex(TEXT)),
            Rect::new(bx + 14.0, by + 8.0, tw + 2.0, 14.0),
        );
        bx += bw + 8.0;
    }
}
