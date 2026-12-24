#![allow(clippy::too_many_arguments)]
//! Light Hermes-style Issues board replica (2000x1005) with an open assign menu.

use cvkg::core::{Never, Rect, Renderer, View};
use cvkg::prelude::*;

use crate::scenes::SceneSpec;
use crate::ui::{hex, text_width};

pub fn scene_spec() -> SceneSpec {
    SceneSpec {
        name: "hermes_issues",
        width: 2000,
        height: 1005,
        render: render_issues,
    }
}

fn render_issues(renderer: &mut dyn Renderer, rect: Rect) {
    IssueBoard.render(renderer, rect);
}

#[derive(Clone)]
struct IssueBoard;

impl View for IssueBoard {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let ox = rect.x;
        let oy = rect.y;
        let white = hex(0xffffff);
        let sidebar_bg = hex(0xfafafa);

        r.fill_rect(rect, sidebar_bg);

        // Main rounded white panel (extends past the right/bottom edges).
        r.fill_rounded_rect(Rect::new(ox + 259.0, oy + 7.0, 1760.0, 1120.0), 12.0, white);

        // Sidebar is painted over the canvas background.
        draw_sidebar(r, ox, oy);

        // Everything in the main panel clips to the panel region.
        r.push_clip_rect(Rect::new(
            ox + 259.0,
            oy + 7.0,
            rect.width - 259.0,
            rect.height - 7.0,
        ));
        draw_main(r, ox, oy);
        r.pop_clip_rect();
    }
}

fn panel(
    r: &mut dyn Renderer,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    fill: [f32; 4],
    border: Option<([f32; 4], f32)>,
) {
    let rect = Rect::new(x, y, w, h);
    r.fill_rounded_rect(rect, radius, fill);
    if let Some((color, width)) = border {
        r.stroke_rounded_rect(rect, radius, color, width);
    }
}

fn circle_fill(r: &mut dyn Renderer, cx: f32, cy: f32, radius: f32, fill: [f32; 4]) {
    panel(
        r,
        cx - radius,
        cy - radius,
        radius * 2.0,
        radius * 2.0,
        radius,
        fill,
        None,
    );
}

fn circle_stroke(r: &mut dyn Renderer, cx: f32, cy: f32, radius: f32, color: [f32; 4], width: f32) {
    panel(
        r,
        cx - radius,
        cy - radius,
        radius * 2.0,
        radius * 2.0,
        radius,
        [0.0, 0.0, 0.0, 0.0],
        Some((color, width)),
    );
}

/// Draw shaped CVKG text with its cap/ink top near `ink_top`.
fn label(
    r: &mut dyn Renderer,
    text: &str,
    x: f32,
    ink_top: f32,
    size: f32,
    bold: bool,
    color: [f32; 4],
) {
    let mut view = Text::new(text)
        .font_size(size)
        .color(color)
        .wrap(false)
        .line_height(1.2);
    if bold {
        view = view.weight(700);
    }
    let y = ink_top - size * 0.27;
    r.push_vnode(Rect::new(x, y, 900.0, size * 1.5), "IssueLabel");
    view.render(r, Rect::new(0.0, 0.0, 900.0, size * 1.5));
    r.pop_vnode();
}

fn label_spaced(
    r: &mut dyn Renderer,
    text: &str,
    x: f32,
    ink_top: f32,
    size: f32,
    bold: bool,
    spacing: f32,
    color: [f32; 4],
) {
    let mut view = Text::new(text)
        .font_size(size)
        .color(color)
        .wrap(false)
        .line_height(1.2)
        .letter_spacing(spacing);
    if bold {
        view = view.weight(700);
    }
    let y = ink_top - size * 0.27;
    r.push_vnode(Rect::new(x, y, 900.0, size * 1.5), "IssueLabel");
    view.render(r, Rect::new(0.0, 0.0, 900.0, size * 1.5));
    r.pop_vnode();
}

fn label_centered(
    r: &mut dyn Renderer,
    text: &str,
    cx: f32,
    ink_top: f32,
    size: f32,
    bold: bool,
    color: [f32; 4],
) {
    let width = text_width(text, size, bold);
    label(r, text, cx - width * 0.5, ink_top, size, bold, color);
}

fn draw_svg(
    r: &mut dyn Renderer,
    body: &str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: [f32; 4],
    stroke: f32,
    fill: &str,
) {
    let rr = (color[0] * 255.0).round() as u8;
    let gg = (color[1] * 255.0).round() as u8;
    let bb = (color[2] * 255.0).round() as u8;
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><g fill="{fill}" stroke="#{rr:02x}{gg:02x}{bb:02x}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{body}</g></svg>"##,
    );
    r.draw_svg_with_offset(&svg, Rect::new(x, y, w, h), 0.0);
}

fn icon(r: &mut dyn Renderer, name: &str, x: f32, y: f32, size: f32, color: [f32; 4]) {
    let body = match name {
        "search" => r#"<circle cx="11" cy="11" r="7.5"/><path d="m21 21-4.3-4.3"/>"#,
        "square-pen" => {
            r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z"/>"#
        }
        "inbox" => {
            r#"<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#
        }
        "circle-user" => {
            r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="10" r="3"/><path d="M7 20.662V19a2 2 0 0 1 2-2h6a2 2 0 0 1 2 2v1.662"/>"#
        }
        "list-checks" => {
            r#"<path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/><path d="M13 6h8"/><path d="M13 12h8"/><path d="M13 18h8"/>"#
        }
        "folder-kanban" => {
            r#"<path d="M3 6 L3 19 L21 19 L21 8 L12 8 L10 5 L3 5 Z"/><path d="M8 11 L8 16"/><path d="M12 11 L12 14"/><path d="M16 11 L16 17"/>"#
        }
        "zap" => {
            r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/>"#
        }
        "bot" => {
            r#"<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#
        }
        "monitor" => {
            r#"<rect width="20" height="14" x="2" y="3" rx="2"/><line x1="8" x2="16" y1="21" y2="21"/><line x1="12" x2="12" y1="17" y2="21"/>"#
        }
        "book-open" => {
            r#"<path d="M12 7v14"/><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z"/>"#
        }
        "settings" => {
            r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#
        }
        "chevron-down" => r#"<path d="m6 9 6 6 6-6"/>"#,
        "chevron-right" => r#"<path d="m9 18 6-6-6-6"/>"#,
        "filter" => r#"<polygon points="22 3 2 3 10 12.46 10 19 14 21 14 12.46 22 3"/>"#,
        "sliders" => {
            r#"<line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/>"#
        }
        "columns" => {
            r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/><path d="M15 3v18"/>"#
        }
        "user-x" => {
            r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><line x1="17" x2="22" y1="8" y2="13"/><line x1="22" x2="17" y1="8" y2="13"/>"#
        }
        "check" => r#"<path d="M20 6 9 17l-5-5"/>"#,
        _ => "",
    };
    draw_svg(r, body, x, y, size, size, color, 1.8, "none");
}

fn draw_sidebar(r: &mut dyn Renderer, ox: f32, oy: f32) {
    let dark = hex(0x111113);
    let body = hex(0x74747d);
    let muted = hex(0x71717a);
    let dim = hex(0x7a7a83);

    // Workspace header
    panel(
        r,
        ox + 15.0,
        oy + 25.0,
        22.0,
        22.0,
        6.0,
        hex(0xf4f4f5),
        Some((hex(0xe7e7ea), 1.0)),
    );
    label_centered(r, "E", ox + 26.0, oy + 30.5, 12.0, false, muted);
    label(
        r,
        "ellen-mem0-assistant",
        ox + 44.5,
        oy + 32.5,
        14.4,
        true,
        dark,
    );
    label(r, "Search…", ox + 40.0, oy + 73.5, 14.5, false, body);
    panel(
        r,
        ox + 203.0,
        oy + 68.0,
        30.0,
        21.0,
        5.0,
        hex(0xf4f4f5),
        Some((hex(0xe7e7ea), 1.0)),
    );
    label_centered(r, "⌘K", ox + 218.0, oy + 73.5, 11.5, false, muted);

    // New issue row
    icon(r, "square-pen", ox + 15.0, oy + 102.5, 16.0, muted);
    label(r, "New Issue", ox + 40.0, oy + 107.5, 14.5, false, body);
    panel(
        r,
        ox + 212.0,
        oy + 101.0,
        21.0,
        22.0,
        5.0,
        hex(0xf4f4f5),
        Some((hex(0xe7e7ea), 1.0)),
    );
    label_centered(r, "C", ox + 222.5, oy + 107.0, 11.5, false, muted);

    // Inbox / My Issues
    icon(r, "inbox", ox + 14.0, oy + 156.0, 17.0, muted);
    label(r, "Inbox", ox + 40.0, oy + 161.5, 14.5, false, body);
    label(r, "7", ox + 225.0, oy + 160.0, 13.0, false, muted);
    icon(r, "circle-user", ox + 14.0, oy + 193.0, 17.0, muted);
    label(r, "My Issues", ox + 40.0, oy + 196.5, 14.5, false, body);

    // Workspace section
    label_spaced(r, "Workspace", ox + 14.0, oy + 247.5, 13.0, false, 0.2, dim);
    panel(
        r,
        ox + 6.0,
        oy + 268.0,
        235.0,
        33.0,
        8.0,
        hex(0xeeeef0),
        None,
    );
    icon(r, "list-checks", ox + 14.0, oy + 277.5, 16.0, body);
    label(r, "Issues", ox + 41.0, oy + 280.5, 14.0, true, dark);
    icon(r, "folder-kanban", ox + 14.0, oy + 312.5, 17.0, muted);
    label(r, "Projects", ox + 40.0, oy + 316.5, 14.5, false, body);
    icon(r, "zap", ox + 14.0, oy + 347.0, 17.0, muted);
    label(r, "Autopilot", ox + 40.0, oy + 352.5, 14.5, false, body);
    icon(r, "bot", ox + 14.0, oy + 384.0, 17.0, muted);
    label(r, "Agents", ox + 40.0, oy + 387.5, 14.5, false, body);

    // Configure section
    label_spaced(r, "Configure", ox + 14.0, oy + 437.5, 13.0, false, 0.2, dim);
    icon(r, "monitor", ox + 14.0, oy + 467.5, 17.0, muted);
    label(r, "Runtimes", ox + 40.0, oy + 470.5, 14.5, false, body);
    icon(r, "book-open", ox + 14.0, oy + 502.5, 17.0, muted);
    label(r, "Skills", ox + 40.0, oy + 507.5, 14.5, false, body);
    icon(r, "settings", ox + 14.0, oy + 537.5, 17.0, muted);
    label(r, "Settings", ox + 40.0, oy + 542.5, 14.5, false, body);
}

fn draw_main(r: &mut dyn Renderer, ox: f32, oy: f32) {
    let white = hex(0xffffff);
    let dark = hex(0x111113);
    let muted = hex(0x71717a);
    let dim = hex(0x7b7b84);
    let border = hex(0xe7e7ea);

    // Top bar border
    r.fill_rect(Rect::new(ox + 259.0, oy + 57.0, 1741.0, 1.0), hex(0xefefef));

    // Breadcrumb
    panel(
        r,
        ox + 273.0,
        oy + 21.0,
        23.0,
        22.0,
        5.0,
        hex(0xf4f4f5),
        Some((hex(0xe7e7ea), 1.0)),
    );
    label_centered(r, "E", ox + 284.5, oy + 26.5, 12.0, false, muted);
    label(
        r,
        "ellen-mem0-assistant",
        ox + 302.0,
        oy + 27.5,
        15.0,
        false,
        muted,
    );
    icon(r, "chevron-right", ox + 459.0, oy + 24.0, 14.0, muted);
    label(r, "Issues", ox + 479.0, oy + 28.0, 14.5, true, dark);

    // Tabs
    panel(
        r,
        ox + 272.0,
        oy + 68.0,
        40.0,
        29.0,
        6.0,
        hex(0xf3f3f4),
        None,
    );
    label_centered(r, "All", ox + 294.0, oy + 77.5, 13.5, false, dark);
    panel(
        r,
        ox + 315.0,
        oy + 68.0,
        87.0,
        29.0,
        6.0,
        white,
        Some((border, 1.0)),
    );
    label_centered(r, "Members", ox + 358.5, oy + 77.5, 13.5, false, muted);
    panel(
        r,
        ox + 405.0,
        oy + 68.0,
        70.0,
        29.0,
        6.0,
        white,
        Some((border, 1.0)),
    );
    label_centered(r, "Agents", ox + 439.0, oy + 77.5, 13.5, false, muted);

    // Top right icon buttons
    for (bx, name) in [(1900.0, "filter"), (1934.0, "sliders"), (1968.0, "columns")] {
        panel(
            r,
            ox + bx,
            oy + 68.0,
            28.0,
            29.0,
            6.0,
            white,
            Some((border, 1.0)),
        );
        icon(r, name, ox + bx + 7.0, oy + 75.5, 14.0, muted);
    }

    // Board columns
    let columns: [(f32, f32, u32); 6] = [
        (152.0, 294.0, 0xfbfbfb),
        (463.0, 294.0, 0xfbfbfb),
        (770.0, 298.0, 0xfdfaf3),
        (1080.0, 297.0, 0xf4f9f5),
        (1391.0, 296.0, 0xf4f7fc),
        (1702.0, 294.0, 0xfdf5f3),
    ];
    for (x, w, color) in columns {
        r.fill_rounded_rect(Rect::new(ox + x, oy + 125.0, w, 1120.0), 10.0, hex(color));
    }

    // Headers: clipped first column + Todo
    let header_count = hex(0x71717a);
    label(r, "0", ox + 259.5, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 383.0, oy + 146.5, muted);
    draw_plus(r, ox + 416.5, oy + 146.5, muted);

    circle_stroke(r, ox + 492.0, oy + 146.5, 6.0, hex(0x71717a), 1.3);
    label(
        r,
        "Todo",
        ox + 505.0,
        oy + 142.5,
        13.5,
        false,
        hex(0x52525b),
    );
    label(r, "4", ox + 552.5, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 693.0, oy + 146.5, muted);
    draw_plus(r, ox + 726.5, oy + 146.5, muted);

    // In Progress badge
    panel(
        r,
        ox + 787.0,
        oy + 136.0,
        106.0,
        22.0,
        6.0,
        hex(0xd4a530),
        None,
    );
    draw_progress_badge_icon(r, ox + 794.0, oy + 140.5, 13.0);
    label(r, "In Progress", ox + 812.0, oy + 141.5, 12.5, true, white);
    label(r, "0", ox + 900.0, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 1003.0, oy + 146.5, muted);
    draw_plus(r, ox + 1036.5, oy + 146.5, muted);

    // In Review badge
    panel(
        r,
        ox + 1097.0,
        oy + 136.0,
        94.0,
        22.0,
        6.0,
        hex(0x44863c),
        None,
    );
    draw_review_badge_icon(r, ox + 1104.0, oy + 140.5, 13.0);
    label(r, "In Review", ox + 1122.0, oy + 141.5, 12.5, true, white);
    label(r, "5", ox + 1200.0, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 1313.0, oy + 146.5, muted);
    draw_plus(r, ox + 1346.5, oy + 146.5, muted);

    // Done badge
    panel(
        r,
        ox + 1407.0,
        oy + 136.0,
        69.0,
        22.0,
        6.0,
        hex(0x1f72d4),
        None,
    );
    circle_fill(r, ox + 1417.0, oy + 147.0, 5.0, white);
    label(r, "Done", ox + 1428.0, oy + 141.5, 12.5, true, white);
    label(r, "0", ox + 1483.0, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 1623.0, oy + 146.5, muted);
    draw_plus(r, ox + 1656.5, oy + 146.5, muted);

    // Blocked badge
    panel(
        r,
        ox + 1717.0,
        oy + 136.0,
        85.0,
        22.0,
        6.0,
        hex(0xd5221e),
        None,
    );
    draw_blocked_badge_icon(r, ox + 1724.0, oy + 140.5, 13.0);
    label(r, "Blocked", ox + 1742.0, oy + 141.5, 12.5, true, white);
    label(r, "2", ox + 1810.0, oy + 142.5, 12.5, false, header_count);
    draw_dots(r, ox + 1933.0, oy + 146.5, muted);
    draw_plus(r, ox + 1966.5, oy + 146.5, muted);

    // Empty state text
    label_centered(r, "No issues", ox + 299.0, oy + 211.0, 14.0, false, dim);
    label_centered(r, "No issues", ox + 919.0, oy + 211.0, 14.0, false, dim);
    label_centered(r, "No issues", ox + 1539.0, oy + 211.0, 14.0, false, dim);

    // Cards
    draw_card(
        r,
        ox,
        475.0,
        174.0,
        270.0,
        104.0,
        "ELL-11",
        &["Project Manager"],
        0,
    );
    draw_card(
        r,
        ox,
        475.0,
        284.0,
        270.0,
        133.0,
        "ELL-10",
        &["HUMAN choose final idea"],
        1,
    );
    draw_card(
        r,
        ox,
        475.0,
        423.0,
        270.0,
        133.0,
        "ELL-2",
        &["brainstorm ideas what to create"],
        2,
    );
    draw_card(
        r,
        ox,
        475.0,
        562.0,
        270.0,
        152.0,
        "ELL-1",
        &["create mem0 hermes agent", "usecase tutorial"],
        3,
    );

    draw_card(
        r,
        ox,
        1093.0,
        174.0,
        273.0,
        135.0,
        "ELL-8",
        &["fact check the content"],
        2,
    );
    draw_card(
        r,
        ox,
        1093.0,
        313.0,
        273.0,
        133.0,
        "ELL-7",
        &["write the tutorial"],
        2,
    );
    draw_card(
        r,
        ox,
        1093.0,
        453.0,
        273.0,
        154.0,
        "ELL-5",
        &["execute and create the integration", "tutorial"],
        2,
    );
    draw_card(
        r,
        ox,
        1093.0,
        612.0,
        273.0,
        134.0,
        "ELL-4",
        &["create script of what to create"],
        2,
    );
    draw_card(
        r,
        ox,
        1093.0,
        751.0,
        273.0,
        133.0,
        "ELL-3",
        &["choose idea"],
        2,
    );

    draw_card(
        r,
        ox,
        1714.0,
        173.0,
        271.0,
        135.0,
        "ELL-9",
        &["final tutorial + repo link"],
        2,
    );
    draw_card(
        r,
        ox,
        1714.0,
        313.0,
        271.0,
        154.0,
        "ELL-6",
        &["QA: test and iterate and make the", "tutorial better"],
        2,
    );

    draw_assign_menu(r, ox, oy);
    draw_tooltip(r, ox, oy);
}

fn draw_dots(r: &mut dyn Renderer, cx: f32, cy: f32, color: [f32; 4]) {
    for dx in [-4.0, 0.0, 4.0] {
        circle_fill(r, cx + dx, cy, 1.25, color);
    }
}

fn draw_plus(r: &mut dyn Renderer, cx: f32, cy: f32, color: [f32; 4]) {
    r.fill_rect(Rect::new(cx - 5.5, cy - 0.75, 11.0, 1.5), color);
    r.fill_rect(Rect::new(cx - 0.75, cy - 5.5, 1.5, 11.0), color);
}

fn draw_progress_badge_icon(r: &mut dyn Renderer, x: f32, y: f32, size: f32) {
    let white = [1.0, 1.0, 1.0, 1.0];
    draw_svg(
        r,
        r##"<circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 0 1 0 18z" fill="#ffffff" stroke="none"/>"##,
        x,
        y,
        size,
        size,
        white,
        2.2,
        "none",
    );
}

fn draw_review_badge_icon(r: &mut dyn Renderer, x: f32, y: f32, size: f32) {
    let white = [1.0, 1.0, 1.0, 1.0];
    draw_svg(
        r,
        r#"<circle cx="12" cy="12" r="9"/><path d="m8.5 12 2.4 2.4 4.6-4.9"/>"#,
        x,
        y,
        size,
        size,
        white,
        2.2,
        "none",
    );
}

fn draw_blocked_badge_icon(r: &mut dyn Renderer, x: f32, y: f32, size: f32) {
    let white = [1.0, 1.0, 1.0, 1.0];
    draw_svg(
        r,
        r#"<circle cx="12" cy="12" r="9"/><line x1="5.7" y1="5.7" x2="18.3" y2="18.3"/>"#,
        x,
        y,
        size,
        size,
        white,
        2.2,
        "none",
    );
}

/// variant: 0 = priority only, 1 = chip + avatar, 2 = chip + bot,
/// 3 = progress pill + chip + priority-only.
fn draw_card(
    r: &mut dyn Renderer,
    ox: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    id: &str,
    title: &[&str],
    variant: u8,
) {
    let card_x = ox + x;
    let card_y = y;
    let inner_x = card_x
        + if x < 600.0 {
            12.0
        } else if x < 1400.0 {
            14.0
        } else {
            13.0
        };
    let dark = hex(0x111113);
    let id_color = hex(0x7c7c85);

    // white card + hairline border
    panel(
        r,
        card_x,
        card_y,
        w,
        h,
        8.0,
        hex(0xffffff),
        Some((hex(0xe9e9ec), 1.0)),
    );

    label(r, id, inner_x, card_y + 17.0, 13.0, false, id_color);

    for (i, line) in title.iter().enumerate() {
        let title_x = if id == "ELL-5" && i == 1 {
            inner_x + 9.0
        } else {
            inner_x
        };
        let title_dy = if x < 600.0 && y > 200.0 {
            39.0
        } else if x > 1700.0 {
            41.0
        } else {
            40.0
        };
        label(
            r,
            line,
            title_x,
            card_y + title_dy + (i as f32) * 20.0,
            15.0,
            false,
            dark,
        );
    }

    let extra_line = if title.len() > 1 { 20.0 } else { 0.0 };
    let chip_y = card_y + 60.0 + extra_line;

    match variant {
        0 => {
            draw_priority(r, inner_x, card_y + 67.0);
        }
        1 | 2 => {
            draw_chip(r, inner_x, chip_y, 167.0);
            let meta_y = chip_y + 35.0;
            if variant == 1 {
                draw_avatar(r, inner_x, meta_y - 1.0);
            } else {
                draw_bot_circle(r, inner_x, meta_y - 1.0);
            }
            draw_priority(r, inner_x + 31.0, meta_y);
        }
        3 => {
            draw_progress_pill(r, inner_x, chip_y);
            draw_chip(r, inner_x + 57.0, chip_y, 168.0);
            draw_priority(r, inner_x, chip_y + 35.0);
        }
        _ => {}
    }
}

fn draw_folder_icon(r: &mut dyn Renderer, x: f32, y: f32, size: f32) {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M3 7 L3 19 L21 19 L21 8 L12 8 L10 5 L3 5 Z" fill="#9a9aa2" stroke="#777780" stroke-width="1.4" stroke-linejoin="round"/></svg>"##;
    r.draw_svg_with_offset(svg, Rect::new(x, y, size, size), 0.0);
}

fn draw_chip(r: &mut dyn Renderer, x: f32, y: f32, w: f32) {
    panel(r, x, y, w, 22.0, 6.0, hex(0xf7f7f8), None);
    draw_folder_icon(r, x + 5.5, y + 4.0, 14.0);
    label(
        r,
        "mem0-hermes agent t...",
        x + 24.5,
        y + 6.3,
        11.7,
        false,
        hex(0x7b7b84),
    );
}

fn draw_priority(r: &mut dyn Renderer, x: f32, y: f32) {
    panel(r, x, y, 95.0, 20.0, 5.0, hex(0xf4f4f5), None);
    let color = hex(0x71717a);
    r.fill_rect(Rect::new(x + 9.0, y + 10.0, 10.0, 1.5), color);
    label(r, "No priority", x + 25.0, y + 6.5, 12.5, false, color);
}

fn draw_progress_pill(r: &mut dyn Renderer, x: f32, y: f32) {
    panel(r, x, y, 50.0, 21.0, 5.0, hex(0xf4f4f5), None);
    circle_stroke(r, x + 14.0, y + 11.0, 6.0, hex(0xb4b4ba), 1.3);
    label(r, "0/9", x + 24.5, y + 8.0, 12.5, false, hex(0x71717a));
}

fn draw_avatar(r: &mut dyn Renderer, x: f32, y: f32) {
    panel(r, x, y, 24.0, 24.0, 12.0, hex(0x4494a5), None);
    let w = text_width("L", 12.0, true);
    label(
        r,
        "L",
        x + 12.0 - w * 0.5,
        y + 5.2,
        12.0,
        true,
        hex(0xffffff),
    );
}

fn draw_bot_circle(r: &mut dyn Renderer, x: f32, y: f32) {
    panel(r, x, y, 24.0, 24.0, 12.0, hex(0xf1f1f3), None);
    icon(r, "bot", x + 5.5, y + 5.5, 13.0, hex(0x71717a));
}

fn draw_assign_menu(r: &mut dyn Renderer, ox: f32, oy: f32) {
    let dark = hex(0x111113);
    let muted = hex(0x71717a);
    let dim = hex(0x7a7a83);

    // soft shadow + surface
    panel(
        r,
        ox + 912.0,
        oy + 297.0,
        227.0,
        290.0,
        12.0,
        [0.0, 0.0, 0.0, 0.08],
        None,
    );
    panel(
        r,
        ox + 916.0,
        oy + 295.0,
        219.0,
        288.0,
        10.0,
        hex(0xffffff),
        Some((hex(0xd7d7db), 1.0)),
    );

    r.push_clip_rect(Rect::new(ox + 917.0, oy + 296.0, 217.0, 286.0));

    label(
        r,
        "Assign to...",
        ox + 925.0,
        oy + 308.3,
        15.0,
        false,
        muted,
    );
    r.fill_rect(Rect::new(ox + 917.0, oy + 330.0, 218.0, 1.0), hex(0xf2f2f4));

    icon(r, "user-x", ox + 928.0, oy + 344.0, 15.0, hex(0x8a8a92));
    label(r, "Unassigned", ox + 953.0, oy + 347.5, 14.5, false, muted);

    label_spaced(r, "MEMBERS", ox + 929.0, oy + 380.3, 12.5, false, 0.9, dim);
    panel(
        r,
        ox + 929.0,
        oy + 404.0,
        19.0,
        19.0,
        9.5,
        hex(0x4494a5),
        None,
    );
    let lw = text_width("L", 11.0, true);
    label(
        r,
        "L",
        ox + 938.5 - lw * 0.5,
        oy + 408.5,
        11.0,
        true,
        hex(0xffffff),
    );
    label(r, "Livia Ellen", ox + 956.5, oy + 408.6, 14.5, false, dark);

    label_spaced(r, "AGENTS", ox + 929.0, oy + 444.0, 12.5, false, 1.0, dim);

    let rows: [(&str, f32); 4] = [
        ("technical writer agent", 472.5),
        ("100x engineer", 506.5),
        ("deep research agent", 539.5),
        ("fact checker agent", 573.5),
    ];
    for (text, ink_top) in rows {
        let cy = ink_top + 7.0;
        panel(
            r,
            ox + 928.0,
            oy + cy - 10.0,
            20.0,
            20.0,
            10.0,
            hex(0xf1f1f3),
            None,
        );
        icon(r, "bot", ox + 932.0, oy + cy - 6.0, 12.0, hex(0x71717a));
        label(r, text, ox + 956.0, oy + ink_top, 14.5, false, dark);
    }

    icon(r, "check", ox + 1100.0, oy + 571.0, 14.0, hex(0x71717a));
    r.pop_clip_rect();
}

fn draw_tooltip(r: &mut dyn Renderer, ox: f32, oy: f32) {
    panel(
        r,
        ox + 1114.0,
        oy + 306.0,
        149.0,
        27.0,
        4.0,
        hex(0xe5e6e8),
        Some((hex(0xc7c8cc), 1.0)),
    );
    label_spaced(
        r,
        "fact checker agent",
        ox + 1125.0,
        oy + 314.6,
        14.5,
        false,
        0.12,
        hex(0x4a4a52),
    );
}
