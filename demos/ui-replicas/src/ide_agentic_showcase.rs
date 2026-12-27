//! Reference-grade IDE and agentic coding harness showcase scenes.
//!
//! Six composed CVKG views modeled on the "Next-Gen Coding IDE Interfaces" and
//! "Next-Gen Agentic Coding Harnesses" reference sheets. Every scene shares one
//! window chrome grammar, aligned four-column gutters, measured text placement,
//! and a single accent hue derived from the active CVKG theme.

use std::path::{Path, PathBuf};

use cvkg::components::agent_run::ContextUsage;
use cvkg::components::agentic_docs::{
    AgenticPalette, ChartEncoding, ChartSeries, ChartSpec, ChartSpecCard, ContextTokenMeter,
};
use cvkg::components::diff::parse_unified_diff;
use cvkg::components::diff_view::DiffView;
use cvkg::components::ide_extras::{TaskLedger, TaskStatus, TaskStep, ThreadEntry, ThreadSwitcher};
use cvkg::components::ide_project_panel::{
    IdePanelPalette, ProblemsPanel, render_problems_with_palette,
};
use cvkg::components::theme;
use cvkg::core::{
    Diagnostic, DiagnosticSeverity, Never, Rect, Renderer, SemanticColors, Size, SizeProposal,
    View, clear_current_theme, set_current_theme,
};
use cvkg::prelude::*;
use cvkg_render_software::SoftwareRenderer;

use crate::ui::{
    Rule, Shape, alpha, between, ellipsize, hcenter, hex, hstack, icon, mono, para, spacer, strong,
    t, view_at, vstack,
};

/// Render a single scene function at `width × height` into a PNG.
fn render_scene_to_png(
    accent: [f32; 4],
    render: fn(&mut dyn Renderer, Rect),
    width: u32,
    height: u32,
    path: &Path,
) -> anyhow::Result<()> {
    install_scene_theme(accent);
    let mut renderer = SoftwareRenderer::new(width, height);
    render(
        &mut renderer,
        Rect::new(0.0, 0.0, width as f32, height as f32),
    );
    clear_current_theme();
    let rgba: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|pixel| pixel.to_le_bytes())
        .collect();
    let frame = cvkg_export_raster::CapturedFrame {
        width,
        height,
        rgba,
    };
    let png = cvkg_export_raster::encode_png(&frame)
        .map_err(|error| anyhow::anyhow!("encode PNG failed: {error}"))?;
    std::fs::write(path, png)?;
    Ok(())
}

// ============================================================================
// Palette — derived from the active CVKG theme, with one accent hue per scene
// ============================================================================

/// Layout metrics shared by all six scenes.
const WINDOW_PAD: f32 = 28.0;
const CAPTION_H: f32 = 92.0;
const TITLEBAR_H: f32 = 34.0;
const STATUSBAR_H: f32 = 26.0;
const RAIL_W: f32 = 34.0;
const GUTTER: f32 = 1.0;

#[derive(Clone, Copy, Debug)]
struct Palette {
    accent: [f32; 4],
    accent_soft: [f32; 4],
    canvas: [f32; 4],
    chrome: [f32; 4],
    rail: [f32; 4],
    tree: [f32; 4],
    editor: [f32; 4],
    inspector: [f32; 4],
    surface: [f32; 4],
    elevated: [f32; 4],
    border: [f32; 4],
    text: [f32; 4],
    muted: [f32; 4],
    dim: [f32; 4],
    success: [f32; 4],
    warning: [f32; 4],
    error: [f32; 4],
    code_kw: [f32; 4],
    code_fn: [f32; 4],
    code_str: [f32; 4],
    code_num: [f32; 4],
    code_comment: [f32; 4],
}

impl Palette {
    fn new(accent: [f32; 4], tint: [f32; 4]) -> Self {
        let base = use_theme_colors();
        let editor = mix_rgb(base.editor, tint, 0.22);
        let tree = mix_rgb(base.tree, tint, 0.26);
        let rail = mix_rgb(base.rail, tint, 0.30);
        let chrome = mix_rgb(base.chrome, tint, 0.24);
        let inspector = mix_rgb(base.inspector, tint, 0.24);
        Self {
            accent,
            accent_soft: alpha(accent, 0.18),
            canvas: base.canvas,
            chrome,
            rail,
            tree,
            editor,
            inspector,
            surface: mix_rgb(editor, accent, 0.04),
            elevated: mix_rgb(editor, accent, 0.08),
            border: mix_rgb(theme::border_strong(), tint, 0.20),
            text: theme::text(),
            muted: theme::text_muted(),
            dim: theme::text_dim(),
            success: theme::success(),
            warning: theme::warning(),
            error: theme::error_color(),
            code_kw: mix_rgb(accent, theme::text(), 0.18),
            code_fn: mix_rgb(accent, [1.0, 1.0, 1.0, 1.0], 0.45),
            code_str: mix_rgb(theme::success(), [1.0, 1.0, 1.0, 1.0], 0.22),
            code_num: mix_rgb(theme::warning(), [1.0, 1.0, 1.0, 1.0], 0.25),
            code_comment: theme::text_dim(),
        }
    }

    fn agentic(&self) -> AgenticPalette {
        AgenticPalette::default()
            .with_surface(self.surface)
            .with_surface_elevated(self.elevated)
            .with_text(self.text)
            .with_text_muted(self.muted)
            .with_border(self.border)
            .with_accent(self.accent)
    }
}

struct BaseColors {
    canvas: [f32; 4],
    chrome: [f32; 4],
    rail: [f32; 4],
    tree: [f32; 4],
    editor: [f32; 4],
    inspector: [f32; 4],
}

fn use_theme_colors() -> BaseColors {
    let t = cvkg::core::use_theme();
    let c = |col: cvkg::core::Color| [col.r, col.g, col.b, col.a];
    let bg = c(t.background);
    let surf = c(t.surface);
    BaseColors {
        canvas: [bg[0] * 0.62, bg[1] * 0.62, bg[2] * 0.62, 1.0],
        chrome: [surf[0] * 1.06, surf[1] * 1.06, surf[2] * 1.06, 1.0],
        rail: [surf[0] * 0.78, surf[1] * 0.78, surf[2] * 0.78, 1.0],
        tree: [surf[0] * 0.88, surf[1] * 0.88, surf[2] * 0.88, 1.0],
        editor: [bg[0] * 1.18, bg[1] * 1.18, bg[2] * 1.18, 1.0],
        inspector: [surf[0] * 0.92, surf[1] * 0.92, surf[2] * 0.92, 1.0],
    }
}

fn mix_rgb(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] * (1.0 - t) + b[0] * t,
        a[1] * (1.0 - t) + b[1] * t,
        a[2] * (1.0 - t) + b[2] * t,
        1.0,
    ]
}

fn install_scene_theme(accent: [f32; 4]) {
    let mut colors = SemanticColors::dark();
    colors.accent = cvkg::core::Color::new(accent[0], accent[1], accent[2], 1.0);
    colors.primary =
        cvkg::core::Color::new(accent[0] * 0.72, accent[1] * 0.72, accent[2] * 0.72, 1.0);
    set_current_theme(colors);
}

// ============================================================================
// Measured text primitives — every centered/right aligned label is measured
// ============================================================================

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

/// Exact shaped width from the active renderer, with `measure_text` fallback.
///
/// `SoftwareRenderer::measure_text` uses a coarse char-count estimate, while
/// `draw_text_raw` uses the Runic shaper; centering with the estimate drifts
/// visibly. Shaping through the renderer keeps both measurement and drawing on
/// the same glyph metrics.
fn measure_label(r: &mut dyn Renderer, text: &str, size: f32) -> f32 {
    let family = cvkg::runic_text::effective_default_family();
    let span =
        cvkg::runic_text::TextSpan::new(text, cvkg::runic_text::TextStyle::new(&family, size));
    r.shape_rich_text(
        &[span],
        None,
        cvkg::runic_text::TextAlign::Start,
        cvkg::runic_text::TextOverflow::Visible,
    )
    .map(|shaped| shaped.width / r.text_scale_factor().max(1.0))
    .unwrap_or_else(|| r.measure_text(text, size).0)
}

fn truncate_label(r: &mut dyn Renderer, text: &str, max_width: f32, size: f32) -> String {
    if measure_label(r, text, size) <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let next = format!("{out}{ch}…");
        if measure_label(r, &next, size) > max_width {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".into()
    } else {
        format!("{out}…")
    }
}

/// Draw a single measured line at `(x, top)` using the baseline rule.
#[allow(clippy::too_many_arguments)] // Internal text helper; params mirror draw-text call shape.
fn draw_label(
    r: &mut dyn Renderer,
    text: &str,
    x: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
    align: Align,
    max_width: Option<f32>,
) {
    let label = max_width
        .map(|w| truncate_label(r, text, w, size))
        .unwrap_or_else(|| text.to_string());
    let tw = measure_label(r, &label, size);
    let px = match align {
        Align::Left => x,
        Align::Center => x - tw * 0.5,
        Align::Right => x - tw,
    };
    r.draw_text_raw(&label, px, top + size * 0.75, size, color);
}

// ============================================================================
// Shared chrome — consistent window controls, title, footer status segments
// ============================================================================

struct WindowSpec {
    caption_num: &'static str,
    caption_title: &'static str,
    caption_sub: &'static str,
    title: &'static str,
    status_left: &'static str,
    status_right: &'static str,
}

/// Draw backdrop, caption, window card and chrome; return the interior rect.
fn begin_window(r: &mut dyn Renderer, rect: Rect, p: &Palette, spec: &WindowSpec) -> Rect {
    // Blueprint grid backdrop.
    r.fill_rect(rect, p.canvas);
    let grid = alpha(p.accent, 0.07);
    let step = 56.0;
    let mut gx = rect.x + 14.0;
    while gx < rect.x + rect.width {
        r.fill_rect(Rect::new(gx, rect.y, 1.0, rect.height), grid);
        gx += step;
    }
    let mut gy = rect.y + 14.0;
    while gy < rect.y + rect.height {
        r.fill_rect(Rect::new(rect.x, gy, rect.width, 1.0), grid);
        gy += step;
    }
    // Outer blueprint frame.
    r.stroke_rect(
        Rect::new(
            rect.x + 10.0,
            rect.y + 10.0,
            rect.width - 20.0,
            rect.height - 20.0,
        ),
        alpha(p.accent, 0.16),
        1.0,
    );

    // Caption, like the reference sheets: number + title + subtitle.
    let caption_x = rect.x + WINDOW_PAD;
    draw_label(
        r,
        spec.caption_num,
        caption_x,
        rect.y + 16.0,
        15.0,
        p.accent,
        Align::Left,
        None,
    );
    draw_label(
        r,
        spec.caption_title,
        caption_x + 34.0,
        rect.y + 14.0,
        21.0,
        p.text,
        Align::Left,
        None,
    );
    draw_label(
        r,
        spec.caption_sub,
        caption_x + 34.0,
        rect.y + 42.0,
        12.5,
        p.muted,
        Align::Left,
        None,
    );

    let win = Rect::new(
        rect.x + WINDOW_PAD,
        rect.y + CAPTION_H,
        rect.width - WINDOW_PAD * 2.0,
        rect.height - CAPTION_H - WINDOW_PAD,
    );
    r.fill_rounded_rect(win, 8.0, p.editor);
    r.stroke_rounded_rect(win, 8.0, p.border, 1.0);

    // Title bar.
    let bar = Rect::new(win.x + 1.0, win.y + 1.0, win.width - 2.0, TITLEBAR_H);
    r.fill_rect(bar, p.chrome);
    r.fill_rect(
        Rect::new(bar.x, bar.y + bar.height, bar.width, 1.0),
        p.border,
    );
    let dot_colors = [
        mix_rgb(theme::error_color(), [1.0, 1.0, 1.0, 1.0], 0.05),
        mix_rgb(theme::warning(), [1.0, 1.0, 1.0, 1.0], 0.05),
        mix_rgb(theme::success(), [1.0, 1.0, 1.0, 1.0], 0.05),
    ];
    for (i, c) in dot_colors.iter().enumerate() {
        r.fill_ellipse(
            Rect::new(bar.x + 11.0 + i as f32 * 16.0, bar.y + 12.0, 9.0, 9.0),
            *c,
        );
    }
    draw_label(
        r,
        spec.title,
        bar.x + bar.width * 0.5,
        bar.y + 9.0,
        13.0,
        p.text,
        Align::Center,
        Some(bar.width * 0.5),
    );
    // Right-side chrome glyphs.
    draw_label(
        r,
        "—  □  ×",
        bar.x + bar.width - 12.0,
        bar.y + 9.0,
        12.0,
        p.muted,
        Align::Right,
        None,
    );

    // Footer status bar.
    let status_y = win.y + win.height - STATUSBAR_H;
    let status = Rect::new(win.x + 1.0, status_y, win.width - 2.0, STATUSBAR_H - 1.0);
    r.fill_rect(status, p.chrome);
    r.fill_rect(
        Rect::new(status.x, status.y - 1.0, status.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        spec.status_left,
        status.x + 14.0,
        status.y + 6.0,
        11.0,
        p.accent,
        Align::Left,
        None,
    );
    draw_label(
        r,
        spec.status_right,
        status.x + status.width - 14.0,
        status.y + 6.0,
        11.0,
        p.muted,
        Align::Right,
        None,
    );

    Rect::new(
        win.x + 1.0,
        bar.y + bar.height + 1.0,
        win.width - 2.0,
        status_y - (bar.y + bar.height + 1.0) - 1.0,
    )
}

/// Four-column gutter geometry shared by all scenes.
struct Columns {
    rail: Rect,
    tree: Rect,
    main: Rect,
    inspector: Rect,
}

fn split_columns(body: Rect, tree_w: f32, inspector_w: f32) -> Columns {
    let x0 = body.x;
    let x1 = x0 + RAIL_W;
    let x2 = x1 + GUTTER + tree_w;
    let x3 = body.x + body.width - inspector_w - GUTTER;
    Columns {
        rail: Rect::new(x0, body.y, RAIL_W, body.height),
        tree: Rect::new(x1 + GUTTER, body.y, tree_w, body.height),
        main: Rect::new(
            x2 + GUTTER,
            body.y,
            (x3 - x2 - GUTTER * 2.0).max(100.0),
            body.height,
        ),
        inspector: Rect::new(x3, body.y, inspector_w, body.height),
    }
}

fn paint_columns(
    r: &mut dyn Renderer,
    c: &Columns,
    p: &Palette,
    rail: &[&'static str],
    active: usize,
) {
    r.fill_rect(c.rail, p.rail);
    r.fill_rect(c.tree, p.tree);
    r.fill_rect(c.main, p.editor);
    r.fill_rect(c.inspector, p.inspector);
    for side in [
        c.rail.x + c.rail.width,
        c.tree.x + c.tree.width,
        c.main.x + c.main.width,
    ] {
        r.fill_rect(Rect::new(side, c.rail.y, GUTTER, c.rail.height), p.border);
    }
    for (i, name) in rail.iter().enumerate() {
        let y = c.rail.y + 12.0 + i as f32 * 34.0;
        if i == active {
            r.fill_rounded_rect(
                Rect::new(c.rail.x + 5.0, y - 3.0, RAIL_W - 10.0, 28.0),
                5.0,
                p.accent_soft,
            );
            r.fill_rect(Rect::new(c.rail.x, y - 2.0, 2.0, 26.0), p.accent);
        }
        let fg = if i == active { p.accent } else { p.dim };
        view_at(
            r,
            icon(name, 15.0, fg),
            Rect::new(c.rail.x + 9.0, y + 3.0, 16.0, 16.0),
        );
    }
    view_at(
        r,
        icon("settings", 15.0, p.dim),
        Rect::new(c.rail.x + 9.0, c.rail.y + c.rail.height - 28.0, 16.0, 16.0),
    );
}

/// Section header inside a column with a rule on the bottom.
fn section_header_view(
    title: &'static str,
    badge: Option<&'static str>,
    p: &Palette,
) -> impl View + Clone + use<> {
    let mut row = between(6.0)
        .child(strong(title, 10.5, p.muted))
        .child(spacer().flex(1.0));
    if let Some(b) = badge {
        row = row.child(t(b, 10.0, p.accent));
    }
    vstack(0.0)
        .child(row.padding_sides(10.0, 10.0, 8.0, 10.0))
        .child(Rule::h(p.border))
}

fn tree_row(
    label: &'static str,
    icon_name: &'static str,
    depth: f32,
    selected: bool,
    p: &Palette,
) -> impl View + Clone + use<> {
    let fg = if selected { p.text } else { p.muted };
    let bg = if selected {
        p.accent_soft
    } else {
        [0.0, 0.0, 0.0, 0.0]
    };
    let mut row = hstack(7.0)
        .child(icon(
            icon_name,
            12.0,
            if selected { p.accent } else { p.dim },
        ))
        .child(ellipsize(label, 12.0, fg).flex(1.0));
    if selected {
        row = row.child(Shape::dot(5.0, p.accent));
    }
    Surface::new(row)
        .padding_xy(10.0 + depth, 5.0)
        .background(bg)
}

/// A fractional fill bar rendered relative to its own bounds.
#[derive(Clone)]
struct BarFill {
    fraction: f32,
    color: [f32; 4],
}

impl View for BarFill {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let w = rect.width * self.fraction.clamp(0.0, 1.0);
        renderer.fill_rounded_rect(
            Rect::new(rect.x, rect.y, w, rect.height),
            rect.height * 0.5,
            self.color,
        );
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(0.0),
            height: 4.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for BarFill {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(0.0),
            height: 4.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

/// A compact progress bar with measured right-aligned percentage.
fn meter_view(
    label: &'static str,
    pct: f32,
    value: &'static str,
    p: &Palette,
) -> impl View + Clone + use<> {
    let fill = if pct > 0.85 { p.warning } else { p.accent };
    vstack(4.0)
        .child(
            between(4.0)
                .child(t(label, 10.5, p.muted))
                .child(mono(value, 10.5, p.text)),
        )
        .child(
            Surface::new(BarFill {
                fraction: pct,
                color: fill,
            })
            .height(4.0)
            .radius(2.0)
            .background(alpha(p.border, 0.8))
            .padding(0.0),
        )
}

/// A status chip with glyph + label (never color alone).
fn status_chip(
    glyph: &'static str,
    label: &'static str,
    color: [f32; 4],
    p: &Palette,
) -> impl View + Clone + use<> {
    Surface::new(
        hstack(5.0)
            .child(t(glyph, 10.0, color))
            .child(t(label, 10.0, p.text)),
    )
    .padding_xy(7.0, 3.0)
    .radius(4.0)
    .background(alpha(color, 0.14))
    .border(alpha(color, 0.40), 1.0)
}

/// Rich code lines with explicit token colors for hero code panes.
#[derive(Clone)]
struct CodeLine {
    num: usize,
    spans: Vec<(&'static str, usize)>, // (text, color_slot)
    highlight: bool,
}

fn render_code_lines(r: &mut dyn Renderer, rect: Rect, lines: &[CodeLine], p: &Palette) {
    let row_h = 17.0;
    r.push_clip_rect(rect);
    let colors = [
        p.text,
        p.code_kw,
        p.code_fn,
        p.code_str,
        p.code_num,
        p.code_comment,
        p.accent,
    ];
    for (i, line) in lines.iter().enumerate() {
        let y = rect.y + i as f32 * row_h;
        if y > rect.y + rect.height {
            break;
        }
        if line.highlight {
            r.fill_rect(
                Rect::new(rect.x, y, rect.width, row_h),
                alpha(p.accent, 0.11),
            );
            r.fill_rect(Rect::new(rect.x, y, 2.0, row_h), p.accent);
        }
        draw_label(
            r,
            &format!("{:>2}", line.num),
            rect.x + 9.0,
            y + 3.0,
            10.5,
            p.dim,
            Align::Right,
            None,
        );
        let mut x = rect.x + 32.0;
        let avail = rect.width - 40.0;
        for (text, slot) in &line.spans {
            let w = measure_label(r, text, 11.0);
            if x + w > rect.x + avail {
                break;
            }
            r.draw_text_raw(text, x, y + 3.0 + 11.0 * 0.75, 11.0, colors[*slot]);
            x += w;
        }
    }
    r.pop_clip_rect();
}

/// ProblemsPanel rendered with the showcase palette injected.
#[derive(Clone)]
struct ThemedProblems {
    panel: ProblemsPanel,
    palette: IdePanelPalette,
}

impl ThemedProblems {
    fn new(diagnostics: Vec<Diagnostic>, selected: usize, p: &Palette) -> Self {
        Self {
            panel: ProblemsPanel::new(diagnostics, selected),
            palette: IdePanelPalette {
                row_height: 22.0,
                background: p.surface,
                border: p.border,
                text: p.text,
                text_muted: p.muted,
                error: p.error,
                warning: p.warning,
                info: p.accent,
                hint: p.dim,
                selected_bg: p.accent_soft,
            },
        }
    }
}

impl View for ThemedProblems {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_problems_with_palette(renderer, rect, &self.panel, &self.palette);
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: 90.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for ThemedProblems {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: 90.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

/// Two-line card with measured, baseline-aligned rows — immune to nested
/// stack collapsing in fixed-height `view_at` slots.
#[derive(Clone)]
struct Card2Line {
    title: &'static str,
    title_color: [f32; 4],
    tag: &'static str,
    detail: &'static str,
    bg: [f32; 4],
    border: [f32; 4],
}

impl View for Card2Line {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rounded_rect(rect, 5.0, self.bg);
        renderer.stroke_rounded_rect(rect, 5.0, self.border, 1.0);
        let inner = rect.width - 18.0;
        draw_label(
            renderer,
            self.title,
            rect.x + 9.0,
            rect.y + 7.0,
            11.0,
            self.title_color,
            Align::Left,
            Some(inner * 0.55),
        );
        draw_label(
            renderer,
            self.tag,
            rect.x + rect.width - 9.0,
            rect.y + 8.0,
            9.0,
            theme::text_dim(),
            Align::Right,
            Some(inner * 0.40),
        );
        draw_label(
            renderer,
            self.detail,
            rect.x + 9.0,
            rect.y + 26.0,
            10.0,
            theme::text_muted(),
            Align::Left,
            Some(inner),
        );
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 180.0,
            height: 48.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for Card2Line {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(180.0),
            height: 48.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

/// File row with a left file name and right-aligned status label.
#[derive(Clone)]
struct PatchRow {
    file: &'static str,
    status: &'static str,
    status_color: [f32; 4],
    surface: [f32; 4],
    border: [f32; 4],
    text: [f32; 4],
    accent: [f32; 4],
}

impl View for PatchRow {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rounded_rect(rect, 4.0, self.surface);
        renderer.stroke_rounded_rect(rect, 4.0, self.border, 1.0);
        let icon = Rect::new(rect.x + 8.0, rect.y + 9.0, 12.0, 12.0);
        renderer.stroke_rect(icon, self.accent, 1.0);
        draw_label(
            renderer,
            self.file,
            rect.x + 26.0,
            rect.y + 7.0,
            10.5,
            self.text,
            Align::Left,
            Some(rect.width - 110.0),
        );
        draw_label(
            renderer,
            self.status,
            rect.x + rect.width - 8.0,
            rect.y + 8.0,
            9.0,
            self.status_color,
            Align::Right,
            Some(80.0),
        );
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 220.0,
            height: 30.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for PatchRow {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(220.0),
            height: 30.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

/// A custom view that paints a native CVKG component at a measured rect.
#[derive(Clone)]
struct ComponentAt<V: View + Clone> {
    view: V,
    height: f32,
}

impl<V: View + Clone> ComponentAt<V> {
    fn new(view: V, height: f32) -> Self {
        Self { view, height }
    }
}

impl<V: View + Clone> View for ComponentAt<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        view_at(renderer, self.view.clone(), rect);
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: self.height,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl<V: View + Clone> cvkg::core::LayoutView for ComponentAt<V> {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: self.height,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

// ============================================================================
// Scene 01 — Agentic Workspace IDE (cyan accent)
// ============================================================================

fn agentic_workspace_ide(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0x4fb8e8), hex(0x10222d));
    let spec = WindowSpec {
        caption_num: "01",
        caption_title: "AGENTIC WORKSPACE IDE",
        caption_sub: "(AI-DRIVEN DIFF & REFACTOR)",
        title: "FIREUG  ·  cvkg / ide_agentic_showcase.rs",
        status_left: "✓ AGENT: MATTERN   ✓ TESTS PASSED",
        status_right: "READY STATE · MAIN · UTF-8 · RUST",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 172.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["files", "search", "git-branch", "puzzle", "bug"],
        0,
    );

    // Tree column.
    view_at(r, section_header_view("EXPLORER", Some("CVKG"), &p), c.tree);
    let tree_items: &[(&str, &str, f32, bool)] = &[
        ("src", "folder", 0.0, false),
        ("main.rs", "file", 10.0, false),
        ("lib.rs", "file", 10.0, false),
        ("ide_agentic_showcase.rs", "file", 10.0, true),
        ("scenes.rs", "file", 10.0, false),
        ("ui.rs", "file", 10.0, false),
        ("components", "folder", 0.0, false),
        ("DockingWorkspace", "layers", 10.0, false),
        ("TextEditor", "layers", 10.0, false),
        ("Cargo.toml", "file", 0.0, false),
        ("README.md", "book", 0.0, false),
    ];
    let mut ty = c.tree.y + 30.0;
    for (label, ic, depth, sel) in tree_items {
        view_at(
            r,
            tree_row(label, ic, *depth, *sel, &p),
            Rect::new(c.tree.x, ty, c.tree.width, 22.0),
        );
        ty += 22.0;
    }
    r.fill_rect(
        Rect::new(c.tree.x, c.tree.y + c.tree.height - 92.0, c.tree.width, 1.0),
        p.border,
    );
    view_at(
        r,
        vstack(6.0)
            .child(strong("AGENT QUEUE", 10.0, p.muted))
            .child(status_chip("+", "3 files staged", p.accent, &p))
            .child(status_chip("~", "1 refactor", p.warning, &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 88.0,
            c.tree.width,
            84.0,
        ),
    );

    // Main pane — tab strip + code + inline diff + terminal.
    let tab_h = 26.0;
    let tabs = Rect::new(c.main.x, c.main.y, c.main.width, tab_h);
    r.fill_rect(tabs, p.chrome);
    r.fill_rect(
        Rect::new(tabs.x, tabs.y + tabs.height, tabs.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "ide_agentic_showcase.rs",
        tabs.x + 12.0,
        tabs.y + 6.0,
        11.5,
        p.text,
        Align::Left,
        None,
    );
    draw_label(
        r,
        "×   +",
        tabs.x + tabs.width - 12.0,
        tabs.y + 6.0,
        11.0,
        p.muted,
        Align::Right,
        None,
    );

    let code_h = 336.0;
    let code_rect = Rect::new(c.main.x, tabs.y + tab_h + 1.0, c.main.width, code_h);
    let lines = vec![
        CodeLine {
            num: 11,
            spans: vec![
                ("pub fn ", 1),
                ("render_workspace", 2),
                ("(&self, r: &mut dyn Renderer) {", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 12,
            spans: vec![
                ("    let ", 1),
                ("state", 0),
                (" = self.session.snapshot();", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 13,
            spans: vec![
                ("    let ", 1),
                ("plan", 0),
                (" = agent.propose_refactor(&state);", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 14,
            spans: vec![("    // invariant: aligned gutters, measured text", 5)],
            highlight: false,
        },
        CodeLine {
            num: 15,
            spans: vec![("    for ", 1), ("step", 0), (" in plan.steps() {", 0)],
            highlight: true,
        },
        CodeLine {
            num: 16,
            spans: vec![("        apply_patch(r, step.diff());", 0)],
            highlight: true,
        },
        CodeLine {
            num: 17,
            spans: vec![
                ("        assert_eq!(step.status(), ", 0),
                ("Passed", 6),
                (");", 0),
            ],
            highlight: true,
        },
        CodeLine {
            num: 18,
            spans: vec![("    }", 0)],
            highlight: false,
        },
        CodeLine {
            num: 19,
            spans: vec![("    r.flush();", 0)],
            highlight: false,
        },
        CodeLine {
            num: 20,
            spans: vec![("}", 0)],
            highlight: false,
        },
        CodeLine {
            num: 21,
            spans: vec![("", 0)],
            highlight: false,
        },
        CodeLine {
            num: 22,
            spans: vec![("#[cfg(test)]", 1)],
            highlight: false,
        },
        CodeLine {
            num: 23,
            spans: vec![("mod tests {", 1)],
            highlight: false,
        },
        CodeLine {
            num: 24,
            spans: vec![("    use super::*;", 0)],
            highlight: false,
        },
        CodeLine {
            num: 25,
            spans: vec![("", 0)],
            highlight: false,
        },
        CodeLine {
            num: 26,
            spans: vec![("    #[test]", 1)],
            highlight: false,
        },
        CodeLine {
            num: 27,
            spans: vec![("    fn aligns_gutters() {", 1)],
            highlight: false,
        },
        CodeLine {
            num: 28,
            spans: vec![("        let w = DockingWorkspace::new();", 0)],
            highlight: false,
        },
        CodeLine {
            num: 29,
            spans: vec![("        assert_eq!(w.panel_count(), 0);", 0)],
            highlight: false,
        },
        CodeLine {
            num: 30,
            spans: vec![("    }", 0)],
            highlight: false,
        },
        CodeLine {
            num: 31,
            spans: vec![("}", 0)],
            highlight: false,
        },
    ];
    render_code_lines(r, code_rect, &lines, &p);

    let diff_y = code_rect.y + code_rect.height + 6.0;
    let diff_rect = Rect::new(c.main.x, diff_y, c.main.width, 124.0);
    r.fill_rect(diff_rect, p.surface);
    r.fill_rect(
        Rect::new(diff_rect.x, diff_rect.y, diff_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "INLINE DIFF  ·  agent patch #3",
        diff_rect.x + 12.0,
        diff_rect.y + 5.0,
        10.5,
        p.accent,
        Align::Left,
        None,
    );
    view_at(
        r,
        ComponentAt::new(
            DiffView::new(parse_unified_diff(
                "--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -4,3 +4,4 @@\n-pub mod old;\n+pub mod docking_workspace;\n+pub mod ide_agentic_showcase;\n pub mod scenes;\n",
            )),
            78.0,
        ),
        Rect::new(
            diff_rect.x + 4.0,
            diff_rect.y + 22.0,
            diff_rect.width - 8.0,
            98.0,
        ),
    );

    let term_y = diff_rect.y + diff_rect.height + 6.0;
    let term_rect = Rect::new(
        c.main.x,
        term_y,
        c.main.width,
        c.main.y + c.main.height - term_y,
    );
    r.fill_rect(term_rect, alpha(p.border, 0.22));
    r.fill_rect(
        Rect::new(term_rect.x, term_rect.y, term_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "TERMINAL  ·  cargo test -p ui-replicas",
        term_rect.x + 12.0,
        term_rect.y + 5.0,
        10.5,
        p.muted,
        Align::Left,
        None,
    );
    view_at(
        r,
        vstack(4.0)
            .child(mono("✓ 14 tests passed · 0 failed · 1.8s", 11.0, p.success))
            .child(mono(
                "> agent: inline diff applied, resuming plan",
                11.0,
                p.accent,
            ))
            .child(mono(
                "> cargo check --workspace --all-targets",
                11.0,
                p.muted,
            ))
            .child(mono("    Finished `dev` profile in 0.42s", 11.0, p.dim))
            .child(mono(
                "> agent: verifying visual alignment metrics",
                11.0,
                p.accent,
            ))
            .child(mono(
                "✓ 0 clipped baselines · 0 off-center labels",
                11.0,
                p.success,
            ))
            .padding_sides(12.0, 8.0, 10.0, 8.0),
        Rect::new(term_rect.x, term_rect.y + 22.0, term_rect.width, 130.0),
    );

    // Inspector column: TaskLedger + context meter.
    view_at(
        r,
        section_header_view("AGENT PLAN", Some("3/4"), &p),
        c.inspector,
    );
    let ledger = TaskLedger {
        steps: vec![
            TaskStep {
                id: "1".into(),
                title: "Inspect workspace".into(),
                status: TaskStatus::Done,
                elapsed_ms: 820,
                output: None,
                error: None,
            },
            TaskStep {
                id: "2".into(),
                title: "Propose diff".into(),
                status: TaskStatus::Done,
                elapsed_ms: 1410,
                output: None,
                error: None,
            },
            TaskStep {
                id: "3".into(),
                title: "Apply patch".into(),
                status: TaskStatus::InProgress,
                elapsed_ms: 430,
                output: None,
                error: None,
            },
            TaskStep {
                id: "4".into(),
                title: "Verify tests".into(),
                status: TaskStatus::Pending,
                elapsed_ms: 0,
                output: None,
                error: None,
            },
        ],
        selected: 2,
        ..Default::default()
    };
    view_at(
        r,
        ComponentAt::new(ledger, 164.0),
        Rect::new(
            c.inspector.x + 4.0,
            c.inspector.y + 30.0,
            c.inspector.width - 8.0,
            162.0,
        ),
    );
    let iy = c.inspector.y + 202.0;
    view_at(
        r,
        section_header_view("CONTEXT", Some("16K"), &p),
        Rect::new(c.inspector.x, iy, c.inspector.width, 24.0),
    );
    view_at(
        r,
        ComponentAt::new(
            ContextTokenMeter::new(ContextUsage {
                input_tokens: 9200,
                output_tokens: 2400,
                cache_read_tokens: 3100,
                cache_write_tokens: 0,
                window_tokens: 16384,
                estimated_cost_usd: Some(0.14),
            })
            .label("ctx 11.6k / 16k"),
            74.0,
        ),
        Rect::new(
            c.inspector.x + 8.0,
            iy + 32.0,
            c.inspector.width - 16.0,
            66.0,
        ),
    );
    view_at(
        r,
        vstack(6.0)
            .child(strong("DIAGNOSTICS", 10.0, p.muted))
            .child(status_chip("+", "0 errors", p.success, &p))
            .child(status_chip("!", "2 warnings", p.warning, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(c.inspector.x, iy + 104.0, c.inspector.width, 84.0),
    );
    view_at(
        r,
        section_header_view("CHANGE IMPACT", None, &p),
        Rect::new(c.inspector.x, iy + 200.0, c.inspector.width, 24.0),
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("Files touched", 0.18, "3", &p))
            .child(meter_view("Lines added", 0.42, "+124", &p))
            .child(meter_view("Lines removed", 0.12, "-26", &p))
            .child(Rule::h(p.border))
            .child(status_chip("+", "Review ready", p.success, &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(c.inspector.x, iy + 228.0, c.inspector.width, 180.0),
    );
}

// ============================================================================
// Scene 02 — Cyberpunk / Neon Code IDE (magenta accent)
// ============================================================================

fn cyberpunk_ide(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0xf05cc8), hex(0x241028));
    let spec = WindowSpec {
        caption_num: "03",
        caption_title: "CYBERPUNK / NEON CODE IDE",
        caption_sub: "(AST & SHADER INSPECTOR)",
        title: "WORKSPACE  ·  shader_ast.wgsl",
        status_left: "◈ WGSL AST   ◈ SHADER HOT-RELOAD",
        status_right: "VULKAN 1.3 · FPS 60 · ASYNC SIMD · DEBUG",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 152.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["files", "search", "git-branch", "layers", "bug"],
        3,
    );

    // Accent edge glow along the window perimeter.
    r.stroke_rect(
        Rect::new(
            body.x - 1.0,
            body.y - 1.0,
            body.width + 2.0,
            body.height + 2.0,
        ),
        alpha(p.accent, 0.45),
        1.0,
    );

    view_at(
        r,
        section_header_view("WORKSPACE", Some("NEON"), &p),
        c.tree,
    );
    let items: &[(&str, &str, bool)] = &[
        ("src", "folder", false),
        ("renderer.wgsl", "file", false),
        ("shader_ast.wgsl", "file", true),
        ("post_fx.wgsl", "file", false),
        ("raymarch.wgsl", "file", false),
        ("ast_nodes.rs", "code", false),
        ("pipeline.rs", "code", false),
    ];
    let mut ty = c.tree.y + 30.0;
    for (label, ic, sel) in items {
        view_at(
            r,
            tree_row(label, ic, 0.0, *sel, &p),
            Rect::new(c.tree.x, ty, c.tree.width, 22.0),
        );
        ty += 22.0;
    }
    view_at(
        r,
        vstack(5.0)
            .child(strong("PIPELINE", 10.0, p.muted))
            .child(status_chip("◈", "SPIR-V OK", p.accent, &p))
            .child(status_chip("+", "2 bound", p.success, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 96.0,
            c.tree.width,
            92.0,
        ),
    );

    let tab_h = 26.0;
    let tabs = Rect::new(c.main.x, c.main.y, c.main.width, tab_h);
    r.fill_rect(tabs, p.chrome);
    draw_label(
        r,
        "shader_ast.wgsl",
        tabs.x + 12.0,
        tabs.y + 6.0,
        11.5,
        p.accent,
        Align::Left,
        None,
    );
    draw_label(
        r,
        "AST   □   ×",
        tabs.x + tabs.width - 12.0,
        tabs.y + 6.0,
        10.5,
        p.muted,
        Align::Right,
        None,
    );

    let code_rect = Rect::new(
        c.main.x,
        tabs.y + tab_h + 1.0,
        c.main.width - 140.0,
        c.main.height - tab_h - 1.0,
    );
    let lines = vec![
        CodeLine {
            num: 1,
            spans: vec![("// vertex stage · neon pipeline", 5)],
            highlight: false,
        },
        CodeLine {
            num: 2,
            spans: vec![("@", 6), ("vertex", 1)],
            highlight: false,
        },
        CodeLine {
            num: 3,
            spans: vec![("fn ", 1), ("vs_main", 2), ("(", 0)],
            highlight: false,
        },
        CodeLine {
            num: 4,
            spans: vec![("  @builtin(vertex_index) ", 1), ("vid", 0), (": u32", 1)],
            highlight: false,
        },
        CodeLine {
            num: 5,
            spans: vec![(") -> ", 1), ("VertexOut", 2), (" {", 0)],
            highlight: false,
        },
        CodeLine {
            num: 6,
            spans: vec![
                ("  var ", 1),
                ("pos", 0),
                (" = ", 0),
                ("array<vec2f, 3>", 6),
                ("(", 0),
            ],
            highlight: true,
        },
        CodeLine {
            num: 7,
            spans: vec![("    vec2f(-1.0, -1.0), vec2f(3.0, -1.0),", 3)],
            highlight: true,
        },
        CodeLine {
            num: 8,
            spans: vec![("    vec2f(-1.0,  3.0),", 3)],
            highlight: true,
        },
        CodeLine {
            num: 9,
            spans: vec![("  );", 0)],
            highlight: false,
        },
        CodeLine {
            num: 10,
            spans: vec![("  out.clip = vec4f(pos[vid], 0.0, 1.0);", 0)],
            highlight: false,
        },
        CodeLine {
            num: 11,
            spans: vec![("  out.uv   = pos[vid] * 0.5 + 0.5;", 0)],
            highlight: false,
        },
        CodeLine {
            num: 12,
            spans: vec![("  return out;", 1)],
            highlight: false,
        },
        CodeLine {
            num: 13,
            spans: vec![("}", 0)],
            highlight: false,
        },
        CodeLine {
            num: 14,
            spans: vec![("", 0)],
            highlight: false,
        },
        CodeLine {
            num: 15,
            spans: vec![("@", 6), ("fragment", 1)],
            highlight: false,
        },
        CodeLine {
            num: 16,
            spans: vec![
                ("fn ", 1),
                ("fs_main", 2),
                ("(in: VertexOut) -> vec4f {", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 17,
            spans: vec![("  let ", 1), ("n", 0), (" = fbm(in.uv * 4.0);", 0)],
            highlight: false,
        },
        CodeLine {
            num: 18,
            spans: vec![("  return vec4f(neon(n), 1.0);", 0)],
            highlight: false,
        },
        CodeLine {
            num: 19,
            spans: vec![("}", 0)],
            highlight: false,
        },
    ];
    render_code_lines(r, code_rect, &lines, &p);

    let compile_y = code_rect.y + 350.0;
    let compile_rect = Rect::new(
        code_rect.x,
        compile_y,
        code_rect.width,
        code_rect.y + code_rect.height - compile_y,
    );
    r.fill_rect(compile_rect, p.rail);
    r.fill_rect(
        Rect::new(compile_rect.x, compile_rect.y, compile_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "SHADER COMPILE LOG  ·  NAGA / SPIR-V",
        compile_rect.x + 12.0,
        compile_rect.y + 6.0,
        10.0,
        p.muted,
        Align::Left,
        None,
    );
    view_at(
        r,
        vstack(5.0)
            .child(mono(
                "✓ vertex vs_main compiled · 34 instr",
                10.5,
                p.success,
            ))
            .child(mono(
                "✓ fragment fs_main compiled · 58 instr",
                10.5,
                p.success,
            ))
            .child(mono(
                "◈ bind group 0: uniforms, texture, sampler",
                10.5,
                p.accent,
            ))
            .child(mono(
                "◈ entry point: main · target: spirv1.6",
                10.5,
                p.muted,
            ))
            .child(mono(
                "✓ hot-reload armed · watching shader_ast.wgsl",
                10.5,
                p.code_str,
            ))
            .child(mono("> press F5 to recompile pipeline", 10.5, p.dim))
            .padding_sides(12.0, 8.0, 10.0, 8.0),
        Rect::new(
            compile_rect.x,
            compile_rect.y + 24.0,
            compile_rect.width,
            140.0,
        ),
    );

    let right_x = code_rect.x + code_rect.width;
    let ast_rect = Rect::new(
        right_x,
        tabs.y + tab_h + 1.0,
        c.main.width - code_rect.width,
        168.0,
    );
    r.fill_rect(ast_rect, p.inspector);
    r.fill_rect(
        Rect::new(ast_rect.x, ast_rect.y, 1.0, ast_rect.height),
        p.border,
    );
    draw_label(
        r,
        "UNIT AST",
        ast_rect.x + 10.0,
        ast_rect.y + 6.0,
        10.5,
        p.accent,
        Align::Left,
        None,
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("├─ fn vs_main", 10.5, p.text))
            .child(mono("│  ├─ array<vec2f,3>", 10.5, p.accent))
            .child(mono("│  └─ return VertexOut", 10.5, p.muted))
            .child(mono("└─ fn fs_main", 10.5, p.text))
            .child(mono("   └─ call fbm(uv)", 10.5, p.code_str))
            .padding_sides(10.0, 6.0, 8.0, 8.0),
        Rect::new(ast_rect.x, ast_rect.y + 24.0, ast_rect.width, 110.0),
    );
    draw_label(
        r,
        "WEBGPU INSPECTOR",
        ast_rect.x + 10.0,
        ast_rect.y + ast_rect.height - 28.0,
        10.0,
        p.muted,
        Align::Left,
        None,
    );
    view_at(
        r,
        Shape::new(ast_rect.width - 20.0, 14.0, 3.0, alpha(p.accent, 0.22)),
        Rect::new(
            ast_rect.x + 10.0,
            ast_rect.y + ast_rect.height - 16.0,
            ast_rect.width - 20.0,
            12.0,
        ),
    );

    let term_rect = Rect::new(
        right_x,
        ast_rect.y + ast_rect.height,
        c.main.width - code_rect.width,
        c.main.height - ast_rect.height - ast_rect.y + c.main.y,
    );
    r.fill_rect(term_rect, p.rail);
    r.fill_rect(
        Rect::new(term_rect.x, term_rect.y, term_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "TERMINAL",
        term_rect.x + 10.0,
        term_rect.y + 6.0,
        10.0,
        p.muted,
        Align::Left,
        None,
    );
    view_at(
        r,
        vstack(4.0)
            .child(mono("> naga validate", 10.5, p.text))
            .child(mono("✓ 0 errors", 10.5, p.success))
            .child(mono("✓ 1 pipeline", 10.5, p.accent))
            .padding_sides(10.0, 6.0, 8.0, 8.0),
        Rect::new(term_rect.x, term_rect.y + 24.0, term_rect.width, 64.0),
    );

    view_at(
        r,
        section_header_view("INSPECTOR", Some("LIVE"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("SHADER STATS", 10.0, p.muted))
            .child(meter_view("Registers", 0.62, "62%", &p))
            .child(meter_view("Uniforms", 0.28, "28%", &p))
            .child(meter_view("Texture units", 0.44, "44%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            126.0,
        ),
    );
    view_at(
        r,
        section_header_view("DIAGNOSTICS", Some("2"), &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 162.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        ComponentAt::new(
            ThemedProblems::new(
                vec![
                    Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        path: "shader_ast.wgsl".into(),
                        line: 6,
                        column: 12,
                        message: "unused binding".into(),
                    },
                    Diagnostic {
                        severity: DiagnosticSeverity::Info,
                        path: "post_fx.wgsl".into(),
                        line: 18,
                        column: 4,
                        message: "loop unrolled".into(),
                    },
                ],
                0,
                &p,
            ),
            96.0,
        ),
        Rect::new(
            c.inspector.x + 4.0,
            c.inspector.y + 190.0,
            c.inspector.width - 8.0,
            96.0,
        ),
    );
    view_at(
        r,
        vstack(5.0)
            .child(strong("PREVIEW", 10.0, p.muted))
            .child(
                Surface::new(hcenter(0.0).child(mono("◈  NEON FIELD", 11.0, p.accent)))
                    .height(48.0)
                    .radius(4.0)
                    .background(alpha(p.accent, 0.10))
                    .border(alpha(p.accent, 0.45), 1.0),
            )
            .padding_sides(10.0, 10.0, 10.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 294.0,
            c.inspector.width,
            86.0,
        ),
    );
    view_at(
        r,
        section_header_view("BUFFER BINDINGS", Some("3"), &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 386.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("0  uniforms   256B", 10.0, p.text))
            .child(mono("1  scene_tex  rgba16f", 10.0, p.accent))
            .child(mono("2  linear     clamp", 10.0, p.muted))
            .child(Rule::h(p.border))
            .child(status_chip("+", "Validation clean", p.success, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 414.0,
            c.inspector.width,
            130.0,
        ),
    );
}

// ============================================================================
// Scene 03 — Spatial / Call-Graph IDE (steel-blue accent)
// ============================================================================

fn spatial_ide(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0x6c9bd2), hex(0x101c2c));
    let spec = WindowSpec {
        caption_num: "05",
        caption_title: "SPATIAL / GRAPH CODE IDE",
        caption_sub: "(CALL-GRAPH MINIMAP & TRACE)",
        title: "WORKSPACE  ·  router.rs  ·  call graph",
        status_left: "⌘ TRACING   ·   DEPTH 6   ·   24 NODES",
        status_right: "TRACING · N = 5 · SPAN 16ms · HEAP 5.8M",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 172.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["files", "search", "git-branch", "git-merge", "bug"],
        3,
    );

    view_at(r, section_header_view("EXPLORER", Some("SRC"), &p), c.tree);
    let items: &[(&str, &str, f32)] = &[
        ("src", "folder", 0.0),
        ("router.rs", "file", 10.0),
        ("dispatch.rs", "file", 10.0),
        ("middleware.rs", "file", 10.0),
        ("scheduler.rs", "file", 10.0),
        ("transport", "folder", 10.0),
        ("http.rs", "file", 20.0),
        ("grpc.rs", "file", 20.0),
        ("node_graph.rs", "file", 0.0),
        ("call_stack.rs", "file", 0.0),
        ("trace.rs", "file", 0.0),
    ];
    let mut ty = c.tree.y + 30.0;
    for (label, ic, depth) in items {
        let sel = *label == "router.rs";
        view_at(
            r,
            tree_row(label, ic, *depth, sel, &p),
            Rect::new(c.tree.x, ty, c.tree.width, 22.0),
        );
        ty += 22.0;
    }

    let tab_h = 26.0;
    let tabs = Rect::new(c.main.x, c.main.y, c.main.width, tab_h);
    r.fill_rect(tabs, p.chrome);
    draw_label(
        r,
        "router.rs",
        tabs.x + 12.0,
        tabs.y + 6.0,
        11.5,
        p.text,
        Align::Left,
        None,
    );
    draw_label(
        r,
        "◈ CALL GRAPH",
        tabs.x + tabs.width - 12.0,
        tabs.y + 6.0,
        10.5,
        p.accent,
        Align::Right,
        None,
    );

    let code_w = c.main.width * 0.62;
    let code_rect = Rect::new(
        c.main.x,
        tabs.y + tab_h + 1.0,
        code_w,
        c.main.height - tab_h - 1.0,
    );
    let lines = vec![
        CodeLine {
            num: 1,
            spans: vec![
                ("pub async fn ", 1),
                ("route", 2),
                ("(req: Request) -> Result<Response> {", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 2,
            spans: vec![
                ("    let ", 1),
                ("span", 0),
                (" = trace::enter(", 0),
                ("\"route\"", 3),
                (");", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 3,
            spans: vec![
                ("    let ", 1),
                ("ctx", 0),
                (" = resolve_context(&req)?;", 0),
            ],
            highlight: true,
        },
        CodeLine {
            num: 4,
            spans: vec![
                ("    match ", 1),
                ("dispatch", 0),
                ("(&ctx, &req).await {", 0),
            ],
            highlight: true,
        },
        CodeLine {
            num: 5,
            spans: vec![("        Ok(resp) => {", 0)],
            highlight: false,
        },
        CodeLine {
            num: 6,
            spans: vec![("            span.record(", 0), ("200", 4), (");", 0)],
            highlight: false,
        },
        CodeLine {
            num: 7,
            spans: vec![("            Ok(resp)", 0)],
            highlight: false,
        },
        CodeLine {
            num: 8,
            spans: vec![("        }", 0)],
            highlight: false,
        },
        CodeLine {
            num: 9,
            spans: vec![("        Err(e) => {", 0)],
            highlight: false,
        },
        CodeLine {
            num: 10,
            spans: vec![("            middleware::recover(e).await", 0)],
            highlight: false,
        },
        CodeLine {
            num: 11,
            spans: vec![("        }", 0)],
            highlight: false,
        },
        CodeLine {
            num: 12,
            spans: vec![("    }", 0)],
            highlight: false,
        },
        CodeLine {
            num: 13,
            spans: vec![("}", 0)],
            highlight: false,
        },
        CodeLine {
            num: 14,
            spans: vec![("", 0)],
            highlight: false,
        },
        CodeLine {
            num: 15,
            spans: vec![
                ("fn ", 1),
                ("resolve_context", 2),
                ("(req: &Request) -> Ctx {", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 16,
            spans: vec![
                ("    let ", 1),
                ("id", 0),
                (" = req.header(", 0),
                ("\"x-trace\"", 3),
                (");", 0),
            ],
            highlight: false,
        },
        CodeLine {
            num: 17,
            spans: vec![("    Ctx::new(id)", 0)],
            highlight: false,
        },
        CodeLine {
            num: 18,
            spans: vec![("}", 0)],
            highlight: false,
        },
    ];
    render_code_lines(r, code_rect, &lines, &p);

    // Graph minimap panel — explicit nodes and measured edges.
    let gx = code_rect.x + code_rect.width;
    let graph_rect = Rect::new(gx, code_rect.y, c.main.width - code_w, code_rect.height);
    r.fill_rect(graph_rect, p.inspector);
    r.fill_rect(
        Rect::new(gx, graph_rect.y, 1.0, graph_rect.height),
        p.border,
    );
    draw_label(
        r,
        "CALL STACK",
        graph_rect.x + 12.0,
        graph_rect.y + 8.0,
        11.0,
        p.accent,
        Align::Left,
        None,
    );
    draw_label(
        r,
        "DEPTH 6",
        graph_rect.x + graph_rect.width - 12.0,
        graph_rect.y + 8.0,
        10.0,
        p.dim,
        Align::Right,
        None,
    );

    let nodes: &[(f32, f32, &str, bool)] = &[
        (0.0, 0.0, "route", true),
        (-0.7, 1.0, "resolve", false),
        (0.7, 1.0, "dispatch", false),
        (-1.0, 2.0, "header", false),
        (0.3, 2.0, "sched", false),
        (1.0, 2.0, "http", false),
        (0.7, 3.0, "recover", false),
    ];
    let cx = graph_rect.x + graph_rect.width * 0.5;
    let cy = graph_rect.y + 58.0;
    let ux = 34.0;
    let uy = 38.0;
    let pts: Vec<(f32, f32)> = nodes
        .iter()
        .map(|(dx, dy, _, _)| (cx + dx * ux, cy + dy * uy))
        .collect();
    for (i, (dx, dy, _, _)) in nodes.iter().enumerate() {
        if *dy > 0.0 {
            let parent = nodes
                .iter()
                .position(|(px, py, _, _)| *py == dy - 1.0 && (*px - dx).abs() < 0.8)
                .unwrap_or(0);
            r.fill_rect(
                Rect::new(
                    pts[parent].0.min(pts[i].0),
                    pts[parent].1,
                    (pts[parent].0 - pts[i].0).abs() + 1.0,
                    1.0,
                ),
                alpha(p.accent, 0.40),
            );
            r.fill_rect(
                Rect::new(
                    pts[i].0,
                    pts[parent].1.min(pts[i].1),
                    1.0,
                    (pts[i].1 - pts[parent].1).abs(),
                ),
                alpha(p.accent, 0.40),
            );
        }
    }
    for (i, (_, _, label, active)) in nodes.iter().enumerate() {
        let (px, py) = pts[i];
        r.fill_rounded_rect(
            Rect::new(px - 22.0, py - 9.0, 44.0, 18.0),
            3.0,
            if *active { p.accent } else { p.surface },
        );
        r.stroke_rounded_rect(
            Rect::new(px - 22.0, py - 9.0, 44.0, 18.0),
            3.0,
            alpha(p.accent, 0.65),
            1.0,
        );
        draw_label(
            r,
            label,
            px,
            py - 5.0,
            10.0,
            if *active { p.canvas } else { p.text },
            Align::Center,
            Some(42.0),
        );
    }
    let trace_y = graph_rect.y + 230.0;
    r.fill_rect(
        Rect::new(graph_rect.x, trace_y, graph_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "CALL STACK",
        graph_rect.x + 12.0,
        trace_y + 10.0,
        11.0,
        p.accent,
        Align::Left,
        None,
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("route  ·  4.2ms", 10.0, p.text))
            .child(mono("└ dispatch  ·  3.1ms", 10.0, p.muted))
            .child(mono("  └ http    ·  1.9ms", 10.0, p.accent))
            .child(mono("└ resolve  ·  0.4ms", 10.0, p.dim))
            .padding_sides(12.0, 10.0, 8.0, 8.0),
        Rect::new(graph_rect.x, trace_y + 30.0, graph_rect.width, 90.0),
    );
    let spark_y = trace_y + 150.0;
    r.fill_rect(
        Rect::new(graph_rect.x, spark_y, graph_rect.width, 1.0),
        p.border,
    );
    draw_label(
        r,
        "FRAME TIMELINE",
        graph_rect.x + 12.0,
        spark_y + 10.0,
        11.0,
        p.accent,
        Align::Left,
        None,
    );
    draw_label(
        r,
        "16.0ms",
        graph_rect.x + graph_rect.width - 12.0,
        spark_y + 10.0,
        10.0,
        p.dim,
        Align::Right,
        None,
    );
    let samples = [
        0.32, 0.48, 0.38, 0.56, 0.72, 0.44, 0.62, 0.84, 0.52, 0.41, 0.66, 0.36, 0.58, 0.46, 0.70,
        0.34,
    ];
    let sw = (graph_rect.width - 24.0) / samples.len() as f32;
    let base = spark_y + 92.0;
    for (i, s) in samples.iter().enumerate() {
        let h = s * 62.0;
        r.fill_rect(
            Rect::new(graph_rect.x + 12.0 + i as f32 * sw, base - h, sw - 3.0, h),
            alpha(p.accent, 0.55 + *s * 0.3),
        );
    }
    r.fill_rect(
        Rect::new(graph_rect.x + 12.0, base, graph_rect.width - 24.0, 1.0),
        p.border,
    );
    draw_label(
        r,
        "PROFILE  ·  input stream  ·  12m  ·  3.9%",
        c.main.x + 12.0,
        c.main.y + c.main.height - 28.0,
        10.0,
        p.muted,
        Align::Left,
        None,
    );

    view_at(
        r,
        section_header_view("TRACE METRICS", Some("LIVE"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("CPU", 0.42, "42%", &p))
            .child(meter_view("Span depth", 0.60, "6", &p))
            .child(meter_view("Cache", 0.78, "78%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            120.0,
        ),
    );
    view_at(
        r,
        section_header_view("CHART", Some("LATENCY"), &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 156.0,
            c.inspector.width,
            24.0,
        ),
    );
    let chart = ChartSpecCard::new(
        ChartSpec {
            title: "span latency".into(),
            query_id: "trace.latency".into(),
            encoding: ChartEncoding::Line,
            series: vec![ChartSeries {
                name: "p95".into(),
                x: vec![
                    "1".into(),
                    "2".into(),
                    "3".into(),
                    "4".into(),
                    "5".into(),
                    "6".into(),
                ],
                y: vec![4.8, 6.1, 5.2, 7.4, 5.9, 4.2],
            }],
            loading: false,
        },
        true,
    )
    .palette(p.agentic());
    view_at(
        r,
        ComponentAt::new(chart, 148.0),
        Rect::new(
            c.inspector.x + 6.0,
            c.inspector.y + 184.0,
            c.inspector.width - 12.0,
            150.0,
        ),
    );
    view_at(
        r,
        section_header_view("SPAN DETAILS", Some("HOT"), &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 342.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("dispatch  ·  3.1ms", 10.0, p.text))
            .child(mono("http.send ·  1.9ms", 10.0, p.accent))
            .child(mono("resolve   ·  0.4ms", 10.0, p.muted))
            .child(Rule::h(p.border))
            .child(status_chip("+", "No cycles", p.success, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 370.0,
            c.inspector.width,
            126.0,
        ),
    );
}

// ============================================================================
// Scene 04 — Multi-Agent Swarm Harness (amber accent)
// ============================================================================

fn swarm_harness(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0xe8a84b), hex(0x241a0c));
    let spec = WindowSpec {
        caption_num: "01",
        caption_title: "MULTI-AGENT SWARM HARNESS",
        caption_sub: "(COLLABORATIVE COORDINATION CONSOLE)",
        title: "ORCHESTRATION DASHBOARD  ·  LOOP #3",
        status_left: "05:37:50 · 16.3k tokens · LOOP #3",
        status_right: "SWARM ACTIVE · 4 AGENTS · 1 LIVE PATCH",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 168.0, 196.0);
    paint_columns(r, &c, &p, &["grid", "chat", "bot", "puzzle", "shield"], 0);

    // Left: multi-agent hierarchy.
    view_at(
        r,
        section_header_view("MULTI-AGENT HIERARCHY", Some("4"), &p),
        c.tree,
    );
    let agents: &[(&str, &str, &str)] = &[
        ("ARCHITECT", "Planned", "planned plan"),
        ("CODER-1", "Generating src/auth.rs", "writing patch"),
        ("TESTER-2", "Verifying coverage", "verifying"),
        ("REVIEWER", "Waiting", "review"),
    ];
    let mut y = c.tree.y + 30.0;
    for (name, detail, status) in agents {
        let active = *name == "CODER-1";
        view_at(
            r,
            Card2Line {
                title: name,
                title_color: if active { p.accent } else { p.text },
                tag: status,
                detail,
                bg: if active { p.accent_soft } else { p.surface },
                border: if active {
                    alpha(p.accent, 0.55)
                } else {
                    p.border
                },
            },
            Rect::new(c.tree.x + 8.0, y, c.tree.width - 16.0, 52.0),
        );
        y += 60.0;
    }
    view_at(
        r,
        vstack(5.0)
            .child(strong("SWARM STATE", 10.0, p.muted))
            .child(status_chip("+", "1 orchestrator", p.accent, &p))
            .child(status_chip("~", "3 workers", p.success, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 92.0,
            c.tree.width,
            88.0,
        ),
    );

    // Main: 3-column swarm workspace (timeline | execution | patch diff).
    let col_w = c.main.width / 3.0;
    for i in 1..3 {
        r.fill_rect(
            Rect::new(c.main.x + col_w * i as f32, c.main.y, 1.0, c.main.height),
            p.border,
        );
    }
    let c1 = Rect::new(c.main.x, c.main.y, col_w, c.main.height);
    let c2 = Rect::new(c.main.x + col_w, c.main.y, col_w, c.main.height);
    let c3 = Rect::new(
        c.main.x + col_w * 2.0,
        c.main.y,
        c.main.width - col_w * 2.0,
        c.main.height,
    );

    view_at(
        r,
        section_header_view("LIVE MULTI-AGENT COMMUNICATION", None, &p),
        c1,
    );
    let msgs: &[(&str, &str, bool)] = &[
        ("Architect", "proposed plan for auth", false),
        ("Coder-1", "generating src/auth.rs", true),
        ("Tester-2", "verifying coverage", false),
        ("Orchestrator", "merge gate: pending", false),
    ];
    let mut my = c1.y + 34.0;
    for (who, msg, active) in msgs {
        view_at(
            r,
            Card2Line {
                title: who,
                title_color: if *active { p.accent } else { p.text },
                tag: "",
                detail: msg,
                bg: if *active { p.accent_soft } else { p.surface },
                border: p.border,
            },
            Rect::new(c1.x + 8.0, my, c1.width - 16.0, 44.0),
        );
        my += 52.0;
    }
    view_at(
        r,
        section_header_view("SHARED EXECUTION CONSOLE", None, &p),
        Rect::new(c1.x, c1.y + 268.0, c1.width, 24.0),
    );
    view_at(
        r,
        ComponentAt::new(
            TaskLedger {
                steps: vec![
                    TaskStep {
                        id: "a".into(),
                        title: "Architect plan".into(),
                        status: TaskStatus::Done,
                        elapsed_ms: 1200,
                        output: None,
                        error: None,
                    },
                    TaskStep {
                        id: "b".into(),
                        title: "Coder-1 patch".into(),
                        status: TaskStatus::InProgress,
                        elapsed_ms: 840,
                        output: None,
                        error: None,
                    },
                    TaskStep {
                        id: "c".into(),
                        title: "Tester-2 suite".into(),
                        status: TaskStatus::Pending,
                        elapsed_ms: 0,
                        output: None,
                        error: None,
                    },
                ],
                selected: 1,
                ..Default::default()
            },
            126.0,
        ),
        Rect::new(c1.x + 4.0, c1.y + 296.0, c1.width - 8.0, 126.0),
    );
    r.fill_rect(Rect::new(c1.x, c1.y + 438.0, c1.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("CONSENSUS LOG", None, &p),
        Rect::new(c1.x, c1.y + 438.0, c1.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("[03s] arch: plan v1", 10.0, p.muted))
            .child(mono("[11s] coder: patch ready", 10.0, p.accent))
            .child(mono("[18s] tester: suite queued", 10.0, p.text))
            .child(mono("[24s] reviewer: gate open", 10.0, p.success))
            .child(mono("[31s] orch: loop #3", 10.0, p.dim))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(c1.x, c1.y + 466.0, c1.width, 140.0),
    );

    view_at(r, section_header_view("AGENT TIMELINE", None, &p), c2);
    let tl_x = c2.x + 64.0;
    let mut ty = c2.y + 36.0;
    for (i, (who, _, _)) in agents.iter().enumerate() {
        view_at(
            r,
            t(*who, 9.5, p.muted).monospace(),
            Rect::new(c2.x + 8.0, ty, 54.0, 16.0),
        );
        let start = 8.0 + i as f32 * 16.0;
        let w = (c2.width - start - 24.0) * if i == 1 { 0.62 } else { 0.48 };
        r.fill_rounded_rect(
            Rect::new(tl_x + start, ty + 2.0, w, 12.0),
            3.0,
            if i == 1 {
                p.accent
            } else {
                alpha(p.accent, 0.32)
            },
        );
        ty += 28.0;
    }
    r.fill_rect(Rect::new(c2.x, c2.y + 164.0, c2.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("TOKEN BUDGET", None, &p),
        Rect::new(c2.x, c2.y + 164.0, c2.width, 24.0),
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("Architect", 0.22, "3.6k", &p))
            .child(meter_view("Coder-1", 0.48, "7.8k", &p))
            .child(meter_view("Tester-2", 0.18, "2.9k", &p))
            .child(meter_view("Reviewer", 0.08, "1.2k", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(c2.x, c2.y + 192.0, c2.width, 124.0),
    );
    r.fill_rect(Rect::new(c2.x, c2.y + 330.0, c2.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("AGENT ROLES", None, &p),
        Rect::new(c2.x, c2.y + 330.0, c2.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(status_chip("+", "Architect / plan", p.accent, &p))
            .child(status_chip("~", "Coder-1 / patch", p.warning, &p))
            .child(status_chip("o", "Tester-2 / verify", p.success, &p))
            .child(status_chip("-", "Reviewer / gate", p.dim, &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(c2.x, c2.y + 358.0, c2.width, 150.0),
    );
    view_at(
        r,
        vstack(4.0)
            .child(strong("LOOP BUDGET", 10.0, p.muted))
            .child(meter_view("Iterations", 0.60, "3/5", &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(c2.x, c2.y + 520.0, c2.width, 70.0),
    );

    view_at(
        r,
        section_header_view("LIVE PATCH DIFF", Some("+2 -1"), &p),
        c3,
    );
    view_at(
        r,
        ComponentAt::new(
            DiffView::new(parse_unified_diff(
                "--- a/src/auth.rs\n+++ b/src/auth.rs\n@@ -8,4 +8,5 @@\n-    return None;\n+    let claims = verify(token)?;\n+    return Some(claims);\n }\n",
            )),
            180.0,
        ),
        Rect::new(c3.x + 4.0, c3.y + 26.0, c3.width - 8.0, 180.0),
    );
    view_at(
        r,
        section_header_view("AGENT MEMORY", Some("4 KEYS"), &p),
        Rect::new(c3.x, c3.y + 214.0, c3.width, 24.0),
    );
    view_at(
        r,
        vstack(5.0)
            .child(meter_view("Shared scratchpad", 0.64, "64%", &p))
            .child(meter_view("Vector recall", 0.35, "35%", &p))
            .padding_sides(10.0, 10.0, 10.0, 8.0),
        Rect::new(c3.x, c3.y + 242.0, c3.width, 68.0),
    );
    r.fill_rect(Rect::new(c3.x, c3.y + 322.0, c3.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("PATCH VERIFICATION", None, &p),
        Rect::new(c3.x, c3.y + 322.0, c3.width, 24.0),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "syntax ok", p.success, &p))
            .child(status_chip("+", "unit suite ok", p.success, &p))
            .child(status_chip("!", "awaiting review", p.warning, &p))
            .child(meter_view("Coverage", 0.86, "86%", &p))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(c3.x, c3.y + 350.0, c3.width, 150.0),
    );
    view_at(
        r,
        status_chip("+", "NEW CODY", p.accent, &p),
        Rect::new(c3.x + 10.0, c3.y + c3.height - 36.0, 120.0, 24.0),
    );

    view_at(
        r,
        section_header_view("ORCHESTRATOR", Some("LIVE"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("RUN HEALTH", 10.0, p.muted))
            .child(status_chip("+", "No deadlocks", p.success, &p))
            .child(status_chip("~", "1 merge gate", p.warning, &p))
            .child(meter_view("Throughput", 0.76, "76%", &p))
            .child(meter_view("Context", 0.52, "52%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            168.0,
        ),
    );
    view_at(
        r,
        section_header_view("EVENT LOG", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 204.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(4.0)
            .child(mono("t+03s spawn", 10.0, p.dim))
            .child(mono("t+11s plan ok", 10.0, p.success))
            .child(mono("t+24s patch", 10.0, p.accent))
            .child(mono("t+31s lint", 10.0, p.muted))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 232.0,
            c.inspector.width,
            90.0,
        ),
    );
    view_at(
        r,
        section_header_view("SWARM GUARDRAILS", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 332.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "merge gate on", p.success, &p))
            .child(status_chip("+", "fs sandbox", p.success, &p))
            .child(status_chip("-", "net isolated", p.dim, &p))
            .child(meter_view("Token cap", 0.58, "16.3k", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 360.0,
            c.inspector.width,
            160.0,
        ),
    );
}

// ============================================================================
// Scene 05 — Evaluation & Benchmark Harness (emerald accent)
// ============================================================================

fn evaluation_harness(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0x46c98a), hex(0x0d241a));
    let spec = WindowSpec {
        caption_num: "02",
        caption_title: "EVALUATION & BENCHMARK HARNESS",
        caption_sub: "(SWE-BENCH / TESTED SANDBOX)",
        title: "AUTOMATED AGENTIC EXECUTION SUITES",
        status_left: "SANDBOX CONTAINER: RUNNING · CPU x24 · MEM 21GB · TIMEOUT 12h",
        status_right: "118 / 118 PASSED · PASS RATE 94.2%",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 168.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["grid", "check-square", "terminal", "chart", "shield"],
        1,
    );

    view_at(
        r,
        section_header_view("TEST SUITE MATRIX", Some("7×8"), &p),
        c.tree,
    );
    // Heatmap grid — 7 rows × 8 cells.
    let gx = c.tree.x + 14.0;
    let gy = c.tree.y + 40.0;
    let cell = 15.0;
    let step = 18.0;
    for row in 0..7 {
        for col in 0..8 {
            let pass = !(row == 6 && col >= 5) && !(row == 4 && col == 7);
            let fill = if pass {
                alpha(p.accent, 0.72 - row as f32 * 0.03)
            } else {
                alpha(p.error, 0.45)
            };
            r.fill_rounded_rect(
                Rect::new(gx + col as f32 * step, gy + row as f32 * step, cell, cell),
                2.0,
                fill,
            );
        }
    }
    view_at(
        r,
        vstack(6.0)
            .child(strong("MATRIX KEY", 10.0, p.muted))
            .child(status_chip("+", "Pass", p.success, &p))
            .child(status_chip("x", "Fail", p.error, &p))
            .padding_sides(12.0, 12.0, 10.0, 10.0),
        Rect::new(c.tree.x, gy + 170.0, c.tree.width, 80.0),
    );
    view_at(
        r,
        section_header_view("TEST RUN #42", None, &p),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 118.0,
            c.tree.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(4.0)
            .child(strong("PASS RATE: 94.2%", 12.0, p.accent))
            .child(t("118 / 118 PASSED", 10.5, p.muted))
            .padding_sides(12.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 94.0,
            c.tree.width,
            58.0,
        ),
    );

    // Main: isolated sandbox runner + patch evaluation.
    let left_w = c.main.width * 0.66;
    let left = Rect::new(c.main.x, c.main.y, left_w, c.main.height);
    let right = Rect::new(
        c.main.x + left_w,
        c.main.y,
        c.main.width - left_w,
        c.main.height,
    );
    r.fill_rect(Rect::new(right.x, right.y, 1.0, right.height), p.border);

    view_at(
        r,
        section_header_view("LIVE ISOLATED SANDBOX TEST RUNNER", Some("EPHEMERAL"), &p),
        left,
    );
    view_at(
        r,
        vstack(7.0)
            .child(mono("patch -> container / patch tests", 11.0, p.text))
            .child(mono("Executing agent / patch tests", 11.0, p.accent))
            .child(Surface::new(ellipsize("Error: Trace: CodeGen generated [false (missing)] in stitch/stitcher.rs / tests/stitcher.rs", 10.5, p.error)).padding_xy(10.0, 8.0).radius(4.0).background(alpha(p.error, 0.12)).border(alpha(p.error, 0.40), 1.0))
            .child(mono("Test output:", 10.5, p.muted))
            .child(mono("File: /evm/evm/specs/states/evm.ts", 10.5, p.muted))
            .child(mono("       /file/core/specs/stitch/tests.py", 10.5, p.muted))
            .child(mono("✓ 118 passed · 0 regressions", 10.5, p.success))
            .padding_sides(12.0, 12.0, 10.0, 10.0),
        Rect::new(left.x, left.y + 28.0, left.width, 172.0),
    );
    r.fill_rect(Rect::new(left.x, left.y + 208.0, left.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("SUITE BREAKDOWN", None, &p),
        Rect::new(left.x, left.y + 208.0, left.width, 24.0),
    );
    let suites: &[(&str, f32, &str)] = &[
        ("core.unit", 0.98, "98%"),
        ("stitcher.parity", 0.92, "92%"),
        ("wgpu.smoke", 1.00, "100%"),
        ("export.raster", 0.94, "94%"),
        ("cli.integration", 0.88, "88%"),
    ];
    let mut sy = left.y + 240.0;
    for (name, pct, val) in suites {
        view_at(
            r,
            meter_view(name, *pct, val, &p),
            Rect::new(left.x + 12.0, sy, left.width - 24.0, 34.0),
        );
        sy += 42.0;
    }
    r.fill_rect(Rect::new(left.x, sy + 8.0, left.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("SANDBOX TELEMETRY", Some("EPHEMERAL"), &p),
        Rect::new(left.x, sy + 8.0, left.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("container: sw-bench-runner:42", 10.5, p.text))
            .child(mono(
                "cpu: 24 vCPU · mem: 21 GB · disk: 8 GB",
                10.5,
                p.muted,
            ))
            .child(mono("network: disabled · fs: overlay ro", 10.5, p.accent))
            .child(mono("timeout: 12h · elapsed: 00:41:18", 10.5, p.dim))
            .padding_sides(12.0, 10.0, 10.0, 8.0),
        Rect::new(left.x, sy + 36.0, left.width, 110.0),
    );

    view_at(r, section_header_view("PATCH EVALUATION", None, &p), right);
    let eval_items: &[(&str, f32, &str)] = &[
        ("PATCH SCORE", 0.88, "88%"),
        ("CODE COVERAGE", 0.96, "96.4%"),
        ("SYNTAX VALIDATION", 0.99, "PASS"),
        ("TEST STABILITY", 0.94, "94.2%"),
    ];
    let mut ey = right.y + 34.0;
    for (label, pct, val) in eval_items {
        view_at(
            r,
            vstack(5.0)
                .child(strong(*label, 10.0, p.muted))
                .child(mono(
                    *val,
                    15.0,
                    if *pct > 0.9 { p.success } else { p.accent },
                ))
                .child(
                    Surface::new(BarFill {
                        fraction: *pct,
                        color: p.accent,
                    })
                    .height(5.0)
                    .radius(2.0)
                    .background(alpha(p.border, 0.8))
                    .padding(0.0),
                )
                .padding_sides(12.0, 12.0, 8.0, 8.0),
            Rect::new(right.x, ey, right.width, 72.0),
        );
        ey += 80.0;
    }
    r.fill_rect(Rect::new(right.x, ey + 8.0, right.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("RUN SUMMARY", Some("#42"), &p),
        Rect::new(right.x, ey + 8.0, right.width, 24.0),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "118 / 118 passed", p.success, &p))
            .child(status_chip("~", "1 patch rejected", p.warning, &p))
            .child(mono("baseline: 91.4%", 10.0, p.muted))
            .child(mono("delta:   +2.8%", 10.0, p.accent))
            .padding_sides(12.0, 10.0, 10.0, 8.0),
        Rect::new(right.x, ey + 36.0, right.width, 124.0),
    );

    view_at(
        r,
        section_header_view("BENCHMARK TREND", Some("p95"), &p),
        c.inspector,
    );
    let chart = ChartSpecCard::new(
        ChartSpec {
            title: "eval pass rate".into(),
            query_id: "bench.rate".into(),
            encoding: ChartEncoding::Line,
            series: vec![ChartSeries {
                name: "pass %".into(),
                x: vec!["1".into(), "2".into(), "3".into(), "4".into(), "5".into()],
                y: vec![71.0, 78.0, 84.0, 91.0, 94.2],
            }],
            loading: false,
        },
        true,
    )
    .palette(p.agentic());
    view_at(
        r,
        ComponentAt::new(chart, 156.0),
        Rect::new(
            c.inspector.x + 6.0,
            c.inspector.y + 28.0,
            c.inspector.width - 12.0,
            156.0,
        ),
    );
    view_at(
        r,
        section_header_view("SANDBOX", Some("ISOLATED"), &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 190.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "net: off", p.success, &p))
            .child(status_chip("+", "fs: ro", p.success, &p))
            .child(status_chip("!", "cpu: 24x", p.warning, &p))
            .child(meter_view("Timeout", 0.20, "12h", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 218.0,
            c.inspector.width,
            128.0,
        ),
    );
    view_at(
        r,
        section_header_view("RUN HISTORY", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 354.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("#42  94.2%  +", 10.0, p.success))
            .child(mono("#41  91.4%  +", 10.0, p.muted))
            .child(mono("#40  88.0%  ~", 10.0, p.warning))
            .child(mono("#39  84.6%  +", 10.0, p.muted))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 382.0,
            c.inspector.width,
            100.0,
        ),
    );
}

// ============================================================================
// Scene 06 — Secure Sandbox & Guardrail Harness (coral-red accent)
// ============================================================================

fn guardrail_harness(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0xe8705a), hex(0x28120f));
    let spec = WindowSpec {
        caption_num: "04",
        caption_title: "SECURE SANDBOX & GUARDRAIL HARNESS",
        caption_sub: "(TOOL-USE AUDITING)",
        title: "AGENT RUNTIME EXECUTION  ·  POLICY ENFORCED",
        status_left: "SHIELD ACTIVE · POLICY v4 · AUDIT STREAM LIVE",
        status_right: "0 VIOLATIONS · 4 BLOCKED · 2 APPROVED",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 168.0, 196.0);
    paint_columns(r, &c, &p, &["shield", "terminal", "list", "lock", "bug"], 0);

    view_at(
        r,
        section_header_view("TOOL-USE LEDGER", Some("LIVE"), &p),
        c.tree,
    );
    let ledger: &[(&str, &str, [f32; 4])] = &[
        ("x", "SHELL: BLOCKED", p.error),
        ("!", "BASH: REDIRECTED", p.warning),
        ("+", "FILE: WRITE ALLOWED", p.success),
        ("+", "GIT: ALLOWED", p.success),
        ("-", "NET: ISOLATED", p.dim),
    ];
    let mut ly = c.tree.y + 30.0;
    for (glyph, label, color) in ledger {
        view_at(
            r,
            status_chip(glyph, label, *color, &p),
            Rect::new(c.tree.x + 8.0, ly, c.tree.width - 16.0, 24.0),
        );
        ly += 30.0;
    }
    view_at(
        r,
        section_header_view("POLICY RULES", Some("v4"), &p),
        Rect::new(c.tree.x, c.tree.y + 206.0, c.tree.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("deny  shell.rm -rf", 10.0, p.error))
            .child(mono("allow fs.write src/", 10.0, p.success))
            .child(mono("deny  net.egress", 10.0, p.warning))
            .child(mono("audit all.tool_calls", 10.0, p.muted))
            .padding_sides(10.0, 10.0, 10.0, 8.0),
        Rect::new(c.tree.x, c.tree.y + 234.0, c.tree.width, 92.0),
    );

    // Main: prompt & action approval + shell command + decisions.
    let main_w = c.main.width * 0.62;
    let left = Rect::new(c.main.x, c.main.y, main_w, c.main.height);
    let right = Rect::new(
        c.main.x + main_w,
        c.main.y,
        c.main.width - main_w,
        c.main.height,
    );
    r.fill_rect(Rect::new(right.x, right.y, 1.0, right.height), p.border);
    view_at(
        r,
        section_header_view("PROMPT AND ACTION APPROVAL", Some("1 PENDING"), &p),
        left,
    );
    let card = Surface::new(
        vstack(8.0)
            .child(strong("Shell command", 12.0, p.text))
            .child(para(
                "Shell command  command,  subprocess command,  or  &  command",
                10.5,
                p.muted,
            ))
            .child(
                Surface::new(mono("cargo test -p cvkg-components", 10.5, p.text))
                    .padding_xy(10.0, 7.0)
                    .radius(4.0)
                    .background(p.canvas)
                    .border(p.border, 1.0),
            )
            .child(
                Surface::new(mono("test_audit.log::run", 10.5, p.muted))
                    .padding_xy(10.0, 6.0)
                    .radius(4.0)
                    .background(p.canvas),
            )
            .child(
                Surface::new(hcenter(6.0).child(strong("+  APPROVE COMMAND", 11.0, p.canvas)))
                    .padding_xy(12.0, 8.0)
                    .radius(5.0)
                    .background(p.success),
            )
            .child(
                Surface::new(hcenter(6.0).child(strong("x  DENY / OVERRIDE", 11.0, p.canvas)))
                    .padding_xy(12.0, 8.0)
                    .radius(5.0)
                    .background(alpha(p.error, 0.75)),
            )
            .child(
                Surface::new(hcenter(6.0).child(t("EDIT COMMAND", 10.5, p.text)))
                    .padding_xy(12.0, 7.0)
                    .radius(5.0)
                    .background(p.elevated)
                    .border(p.border, 1.0),
            )
            .padding_xy(14.0, 12.0),
    )
    .radius(6.0)
    .background(p.surface)
    .border(p.border, 1.0);
    view_at(
        r,
        card,
        Rect::new(left.x + 12.0, left.y + 34.0, left.width - 24.0, 248.0),
    );
    view_at(
        r,
        section_header_view("AUDIT STREAM", None, &p),
        Rect::new(left.x, left.y + 290.0, left.width, 24.0),
    );
    view_at(
        r,
        ComponentAt::new(
            ThemedProblems::new(
                vec![
                    Diagnostic {
                        severity: DiagnosticSeverity::Error,
                        path: "policy/shell.rs".into(),
                        line: 42,
                        column: 9,
                        message: "rm -rf denied".into(),
                    },
                    Diagnostic {
                        severity: DiagnosticSeverity::Warning,
                        path: "policy/net.rs".into(),
                        line: 18,
                        column: 3,
                        message: "egress isolated".into(),
                    },
                    Diagnostic {
                        severity: DiagnosticSeverity::Info,
                        path: "audit/log.rs".into(),
                        line: 7,
                        column: 1,
                        message: "hash chained".into(),
                    },
                ],
                0,
                &p,
            ),
            90.0,
        ),
        Rect::new(left.x + 4.0, left.y + 316.0, left.width - 8.0, 126.0),
    );
    r.fill_rect(Rect::new(left.x, left.y + 456.0, left.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("AUDIT CHAIN", Some("SHA256"), &p),
        Rect::new(left.x, left.y + 456.0, left.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("block #1841  a91f2c…  verified", 10.5, p.success))
            .child(mono("block #1842  7c3d8b…  verified", 10.5, p.success))
            .child(mono("block #1843  2e5f1a…  pending", 10.5, p.warning))
            .padding_sides(12.0, 10.0, 8.0, 8.0),
        Rect::new(left.x, left.y + 484.0, left.width, 90.0),
    );

    view_at(
        r,
        section_header_view("SANDBOX TELEMETRY", Some("VERIFIED"), &p),
        right,
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("SASTSANDBOX", 10.0, p.muted))
            .child(strong("CLEAN", 16.0, p.success))
            .child(Rule::h(p.border))
            .child(strong("CSV AUDIT", 10.0, p.muted))
            .child(strong("0 VULNERABILITIES", 12.0, p.success))
            .child(Rule::h(p.border))
            .child(strong("PROCESS TREE", 10.0, p.muted))
            .child(strong("4DB", 12.0, p.text))
            .child(meter_view("Isolation", 0.96, "96%", &p))
            .padding_sides(12.0, 12.0, 10.0, 10.0),
        Rect::new(right.x, right.y + 28.0, right.width, 250.0),
    );
    view_at(
        r,
        section_header_view("PERMISSION MATRIX", None, &p),
        Rect::new(right.x, right.y + 284.0, right.width, 24.0),
    );
    let perms: &[(&str, &str, [f32; 4])] = &[
        ("read", "allow", p.success),
        ("write", "allow", p.success),
        ("exec", "ask", p.warning),
        ("network", "deny", p.error),
    ];
    let mut py = right.y + 310.0;
    for (k, v, col) in perms {
        view_at(
            r,
            between(4.0)
                .child(mono(*k, 10.5, p.text))
                .child(t(*v, 10.0, *col))
                .padding_sides(12.0, 4.0, 8.0, 8.0),
            Rect::new(right.x, py, right.width, 24.0),
        );
        py += 26.0;
    }
    view_at(
        r,
        section_header_view("SANDBOX LIMITS", None, &p),
        Rect::new(right.x, py + 12.0, right.width, 24.0),
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("CPU quota", 0.42, "42%", &p))
            .child(meter_view("Memory", 0.58, "58%", &p))
            .child(meter_view("FS writes", 0.14, "14%", &p))
            .padding_sides(12.0, 10.0, 10.0, 10.0),
        Rect::new(right.x, py + 40.0, right.width, 120.0),
    );

    view_at(
        r,
        section_header_view("GUARDRAILS", Some("ARMED"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(status_chip("+", "Approval gate", p.success, &p))
            .child(status_chip("x", "Shell blocked", p.error, &p))
            .child(status_chip("-", "Net isolated", p.muted, &p))
            .child(meter_view("Policy coverage", 0.94, "94%", &p))
            .child(meter_view("Audit queue", 0.22, "22%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            172.0,
        ),
    );
    view_at(
        r,
        section_header_view("RECENT DECISIONS", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 208.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(5.0)
            .child(mono("x  rm -rf /tmp", 10.0, p.error))
            .child(mono("+  cargo test", 10.0, p.success))
            .child(mono("!  curl api", 10.0, p.warning))
            .child(mono("+  git status", 10.0, p.success))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 236.0,
            c.inspector.width,
            92.0,
        ),
    );
    view_at(
        r,
        section_header_view("RUNTIME POLICY", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 336.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "seccomp: strict", p.success, &p))
            .child(status_chip("+", "cgroups: v2", p.success, &p))
            .child(status_chip("-", "cap_drop: ALL", p.muted, &p))
            .child(meter_view("Audit lag", 0.08, "8%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 364.0,
            c.inspector.width,
            148.0,
        ),
    );
}

// ============================================================================
// Scene 07 — Human-in-the-loop steering harness (violet accent)
// ============================================================================

fn steering_harness(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0xa586e8), hex(0x1c142a));
    let spec = WindowSpec {
        caption_num: "05",
        caption_title: "HUMAN-IN-THE-LOOP STEERING DECK",
        caption_sub: "(COLLABORATIVE STEERING)",
        title: "INTERACTIVE STEERING  ·  P-PROTOTYPE",
        status_left: "REVERT TO CHECKPOINT #2   ·   APPROVE & MERGE",
        status_right: "HUMAN SIGN-OFF REQUIRED · 1 THREAD ACTIVE",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 168.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["user", "chat", "git-branch", "check-square", "shield"],
        1,
    );

    view_at(
        r,
        section_header_view("COLLABORATION", Some("2 HUMANS"), &p),
        c.tree,
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("Checkpoint #2", 11.0, p.accent))
            .child(t("(Human Feedback)", 10.0, p.muted))
            .child(Rule::h(p.border))
            .child(strong("Checkpoint #3", 11.0, p.text))
            .child(t("(Agent Iteration)", 10.0, p.muted))
            .child(Rule::h(p.border))
            .child(strong("Checkpoint #4", 11.0, p.text))
            .child(t("(Awaiting review)", 10.0, p.dim))
            .padding_sides(10.0, 12.0, 10.0, 10.0),
        Rect::new(c.tree.x, c.tree.y + 30.0, c.tree.width, 160.0),
    );
    view_at(
        r,
        section_header_view("THREADS", Some("BRANCH"), &p),
        Rect::new(c.tree.x, c.tree.y + 198.0, c.tree.width, 24.0),
    );
    let threads = ThreadSwitcher {
        entries: vec![
            ThreadEntry {
                id: "t1".into(),
                title: "main / steering".into(),
                branch: Some("main".into()),
                fork_of: None,
                checkpoint: Some("cp-4".into()),
                is_active: true,
                is_running_background: false,
                has_unread: false,
                is_archived: false,
            },
            ThreadEntry {
                id: "t2".into(),
                title: "checkpoint revert".into(),
                branch: Some("main".into()),
                fork_of: Some("t1".into()),
                checkpoint: Some("cp-2".into()),
                is_active: false,
                is_running_background: true,
                has_unread: true,
                is_archived: false,
            },
        ],
        selected: 0,
        row_height: 34.0,
    };
    view_at(
        r,
        ComponentAt::new(threads, 120.0),
        Rect::new(c.tree.x + 4.0, c.tree.y + 226.0, c.tree.width - 8.0, 120.0),
    );

    let third = c.main.width / 3.0;
    for i in 1..3 {
        r.fill_rect(
            Rect::new(c.main.x + third * i as f32, c.main.y, 1.0, c.main.height),
            p.border,
        );
    }
    let col1 = Rect::new(c.main.x, c.main.y, third, c.main.height);
    let col2 = Rect::new(c.main.x + third, c.main.y, third, c.main.height);
    let col3 = Rect::new(
        c.main.x + third * 2.0,
        c.main.y,
        c.main.width - third * 2.0,
        c.main.height,
    );
    view_at(r, section_header_view("PROMPT", None, &p), col1);
    let prompt = Surface::new(
        vstack(8.0)
            .child(hstack(4.0).child(strong("Human:", 11.0, p.accent)).child(t(
                "Tighten caching via Redis",
                11.0,
                p.text,
            )))
            .child(Rule::h(p.border))
            .child(
                hstack(4.0)
                    .child(strong("Agent:", 11.0, p.success))
                    .child(t("Cached checkpoints in /state", 11.0, p.muted)),
            )
            .child(Rule::h(p.border))
            .child(strong("Live terminal", 10.0, p.muted))
            .child(
                Surface::new(mono("npm run test:cache", 10.5, p.text))
                    .padding_xy(9.0, 6.0)
                    .radius(4.0)
                    .background(p.canvas)
                    .border(p.border, 1.0),
            )
            .padding_xy(10.0, 10.0),
    )
    .radius(5.0)
    .background(p.surface)
    .border(p.border, 1.0);
    view_at(
        r,
        prompt,
        Rect::new(col1.x + 10.0, col1.y + 32.0, col1.width - 20.0, 240.0),
    );
    view_at(
        r,
        status_chip("+", "LIVE TERMINAL", p.success, &p),
        Rect::new(col1.x + 10.0, col1.y + 284.0, 140.0, 24.0),
    );
    view_at(
        r,
        section_header_view("HUMAN FEEDBACK", Some("2"), &p),
        Rect::new(col1.x, col1.y + 326.0, col1.width, 24.0),
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("Checkpoint #2", 10.5, p.accent))
            .child(t(
                "Prefer read-through cache over write-through",
                10.0,
                p.muted,
            ))
            .child(Rule::h(p.border))
            .child(strong("Checkpoint #4", 10.5, p.text))
            .child(t("Hold merge until p95 verified", 10.0, p.muted))
            .padding_sides(12.0, 10.0, 10.0, 8.0),
        Rect::new(col1.x, col1.y + 354.0, col1.width, 140.0),
    );

    view_at(r, section_header_view("LIVE DIFF", Some("+3 -2"), &p), col2);
    view_at(
        r,
        ComponentAt::new(
            DiffView::new(parse_unified_diff(
                "--- a/src/cache.rs\n+++ b/src/cache.rs\n@@ -2,4 +2,5 @@\n-  let ttl = 30;\n+  let ttl = 300;\n+  let key = format!(\"cp:{id}\");\n   store.set(key, ttl);\n",
            )),
            210.0,
        ),
        Rect::new(col2.x + 4.0, col2.y + 28.0, col2.width - 8.0, 210.0),
    );
    r.fill_rect(Rect::new(col2.x, col2.y + 248.0, col2.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("DIFF IMPACT", None, &p),
        Rect::new(col2.x, col2.y + 248.0, col2.width, 24.0),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("+", "1 file changed", p.success, &p))
            .child(meter_view("Patch size", 0.16, "3 lines", &p))
            .child(meter_view("Test coverage", 0.92, "92%", &p))
            .padding_sides(12.0, 10.0, 10.0, 8.0),
        Rect::new(col2.x, col2.y + 276.0, col2.width, 120.0),
    );
    view_at(r, section_header_view("STEERING CONTROLS", None, &p), col3);
    view_at(
        r,
        vstack(12.0)
            .child(strong("CREATIVITY", 10.0, p.muted))
            .child(meter_view("temperature", 0.42, "0.42", &p))
            .child(strong("STRICTNESS", 10.0, p.muted))
            .child(meter_view("constraints", 0.78, "0.78", &p))
            .child(strong("TEST CONSTRAINTS", 10.0, p.muted))
            .child(status_chip("+", "cache hit ≥ 90%", p.success, &p))
            .child(status_chip("+", "p95 < 12ms", p.success, &p))
            .padding_sides(12.0, 12.0, 10.0, 10.0),
        Rect::new(col3.x, col3.y + 30.0, col3.width, 250.0),
    );
    view_at(
        r,
        status_chip("~", "REVERT TO CHECKPOINT #2", p.warning, &p),
        Rect::new(col3.x + 10.0, col3.y + col3.height - 72.0, 176.0, 26.0),
    );
    view_at(
        r,
        status_chip("+", "APPROVE & MERGE", p.success, &p),
        Rect::new(col3.x + 10.0, col3.y + col3.height - 40.0, 150.0, 26.0),
    );

    view_at(
        r,
        section_header_view("SIGN-OFF", Some("PENDING"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(status_chip("!", "1 approval", p.warning, &p))
            .child(status_chip("+", "tests green", p.success, &p))
            .child(meter_view("Human trust", 0.84, "84%", &p))
            .child(meter_view("Context", 0.46, "46%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            160.0,
        ),
    );
    view_at(
        r,
        section_header_view("CHECKPOINTS", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 196.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(5.0)
            .child(mono("#2  human", 10.0, p.accent))
            .child(mono("#3  agent", 10.0, p.text))
            .child(mono("#4  review", 10.0, p.warning))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 224.0,
            c.inspector.width,
            80.0,
        ),
    );
    view_at(
        r,
        section_header_view("STEERING STATE", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 312.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(7.0)
            .child(status_chip("~", "1 approval", p.warning, &p))
            .child(status_chip("+", "sandbox ok", p.success, &p))
            .child(meter_view("Confidence", 0.78, "78%", &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 340.0,
            c.inspector.width,
            140.0,
        ),
    );
}

// ============================================================================
// Scene 08 — Repo-Scale Refactor Harness (sky-blue accent)
// ============================================================================

fn refactor_harness(r: &mut dyn Renderer, rect: Rect) {
    let p = Palette::new(hex(0x5fa8e8), hex(0x101e2c));
    let spec = WindowSpec {
        caption_num: "06",
        caption_title: "REPO-SCALE REFACTOR HARNESS",
        caption_sub: "(LARGE-SCALE CODEBASE MIGRATION)",
        title: "REPOSITORY-SCALE AI MIGRATION",
        status_left: "FILES MODIFIED: 42  ·  LINE REF: +1240 / -260  ·  ELAPSED: 4h 12m",
        status_right: "14 MODULES COMPLETED · 2 IN PROGRESS",
    };
    let body = begin_window(r, rect, &p, &spec);
    let c = split_columns(body, 168.0, 196.0);
    paint_columns(
        r,
        &c,
        &p,
        &["files", "search", "git-merge", "grid", "check-square"],
        2,
    );

    view_at(
        r,
        section_header_view("CODEBASE REPOSITORY", Some("14 MOD"), &p),
        c.tree,
    );
    // Dependency graph of modules.
    let nodes: &[(f32, f32)] = &[
        (0.0, 0.0),
        (-0.8, 1.0),
        (0.0, 1.0),
        (0.8, 1.0),
        (-1.0, 2.0),
        (-0.3, 2.0),
        (0.4, 2.0),
        (1.0, 2.0),
        (-0.6, 3.0),
        (0.2, 3.0),
    ];
    let cx = c.tree.x + c.tree.width * 0.5;
    let cy = c.tree.y + 54.0;
    let ux = 36.0;
    let uy = 34.0;
    for (a, b) in [
        (0, 1),
        (0, 2),
        (0, 3),
        (1, 4),
        (1, 5),
        (2, 5),
        (2, 6),
        (3, 6),
        (3, 7),
        (4, 8),
        (5, 9),
        (6, 9),
    ] {
        let (ax, ay) = (cx + nodes[a].0 * ux, cy + nodes[a].1 * uy);
        let (bx, by) = (cx + nodes[b].0 * ux, cy + nodes[b].1 * uy);
        r.fill_rect(
            Rect::new(ax.min(bx), ay, (bx - ax).abs() + 1.0, 1.0),
            alpha(p.accent, 0.45),
        );
        r.fill_rect(
            Rect::new(bx, ay.min(by), 1.0, (by - ay).abs()),
            alpha(p.accent, 0.45),
        );
    }
    for (i, (dx, dy)) in nodes.iter().enumerate() {
        let x = cx + dx * ux;
        let y = cy + dy * uy;
        let done = i < 7;
        r.fill_rounded_rect(
            Rect::new(x - 6.0, y - 6.0, 12.0, 12.0),
            2.0,
            if done { p.accent } else { p.elevated },
        );
        r.stroke_rounded_rect(
            Rect::new(x - 6.0, y - 6.0, 12.0, 12.0),
            2.0,
            alpha(p.accent, 0.75),
            1.0,
        );
    }
    view_at(
        r,
        vstack(5.0)
            .child(strong("WORKSPACE", 10.0, p.muted))
            .child(strong("14 modules completed", 11.0, p.accent))
            .child(t("42 files modified", 10.0, p.muted))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.tree.x,
            c.tree.y + c.tree.height - 82.0,
            c.tree.width,
            78.0,
        ),
    );

    let third = c.main.width / 3.0;
    for i in 1..3 {
        r.fill_rect(
            Rect::new(c.main.x + third * i as f32, c.main.y, 1.0, c.main.height),
            p.border,
        );
    }
    let col1 = Rect::new(c.main.x, c.main.y, third, c.main.height);
    let col2 = Rect::new(c.main.x + third, c.main.y, third, c.main.height);
    let col3 = Rect::new(
        c.main.x + third * 2.0,
        c.main.y,
        c.main.width - third * 2.0,
        c.main.height,
    );

    view_at(
        r,
        section_header_view("FILE-BY-FILE PATCH BATCH", Some("42"), &p),
        col1,
    );
    let patches: &[(&str, &str, [f32; 4])] = &[
        ("src/auth.rs", "VERIFIED", p.success),
        ("src/ux/auth.ts", "ORGANIZING", p.warning),
        ("tests/auth_tests.py", "PENDING", p.dim),
        ("src/transport.rs", "VERIFIED", p.success),
        ("src/scenes.rs", "VERIFIED", p.success),
        ("tests/smoke.sh", "PENDING", p.dim),
        ("src/render/mod.rs", "VERIFIED", p.success),
        ("src/layout/mod.rs", "ORGANIZING", p.warning),
    ];
    let mut py = col1.y + 30.0;
    for (file, status, col) in patches {
        view_at(
            r,
            PatchRow {
                file,
                status,
                status_color: *col,
                surface: p.surface,
                border: p.border,
                text: p.text,
                accent: p.accent,
            },
            Rect::new(col1.x + 8.0, py, col1.width - 16.0, 30.0),
        );
        py += 36.0;
    }
    r.fill_rect(Rect::new(col1.x, py + 10.0, col1.width, 1.0), p.border);
    view_at(
        r,
        section_header_view("MIGRATION LOG", Some("LIVE"), &p),
        Rect::new(col1.x, py + 10.0, col1.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(mono("[01h] scan 17 modules", 10.0, p.muted))
            .child(mono("[02h] rewrite auth", 10.0, p.accent))
            .child(mono("[03h] verify parity", 10.0, p.success))
            .child(mono("[04h] organize ux", 10.0, p.warning))
            .padding_sides(12.0, 10.0, 8.0, 8.0),
        Rect::new(col1.x, py + 38.0, col1.width, 120.0),
    );

    view_at(
        r,
        section_header_view("STATIC ANALYSIS", Some("TYPE CHECK"), &p),
        col2,
    );
    let chart = ChartSpecCard::new(
        ChartSpec {
            title: "complexity drift".into(),
            query_id: "refactor.complexity".into(),
            encoding: ChartEncoding::Line,
            series: vec![ChartSeries {
                name: "cyclomatic".into(),
                x: vec![
                    "1".into(),
                    "2".into(),
                    "3".into(),
                    "4".into(),
                    "5".into(),
                    "6".into(),
                ],
                y: vec![18.0, 15.0, 12.0, 10.0, 8.0, 6.0],
            }],
            loading: false,
        },
        true,
    )
    .palette(p.agentic());
    view_at(
        r,
        ComponentAt::new(chart, 150.0),
        Rect::new(col2.x + 8.0, col2.y + 30.0, col2.width - 16.0, 150.0),
    );
    view_at(
        r,
        section_header_view("MIGRATION PROGRESS", None, &p),
        Rect::new(col2.x, col2.y + 190.0, col2.width, 24.0),
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("Modules", 0.82, "14/17", &p))
            .child(meter_view("Files", 0.68, "42/62", &p))
            .child(meter_view("Type checks", 0.94, "94%", &p))
            .padding_sides(12.0, 10.0, 10.0, 10.0),
        Rect::new(col2.x, col2.y + 218.0, col2.width, 116.0),
    );

    view_at(
        r,
        section_header_view("ENTER TELEMETRY", Some("LIVE"), &p),
        col3,
    );
    view_at(
        r,
        vstack(8.0)
            .child(strong("ERRORS: 0", 12.0, p.success))
            .child(strong("WARNINGS: 2", 12.0, p.warning))
            .child(strong("COMPILER: OK", 12.0, p.accent))
            .child(Rule::h(p.border))
            .child(strong("RECENT COMMITS", 10.0, p.muted))
            .child(mono("a91f2c  refactor: auth", 10.0, p.text))
            .child(mono("7c3d8b  fix: transport", 10.0, p.text))
            .child(mono("2e5f1a  test: parity", 10.0, p.muted))
            .padding_sides(12.0, 12.0, 10.0, 10.0),
        Rect::new(col3.x, col3.y + 30.0, col3.width, 200.0),
    );
    view_at(
        r,
        section_header_view("VERIFICATION", Some("PASS"), &p),
        Rect::new(col3.x, col3.y + 238.0, col3.width, 24.0),
    );
    view_at(
        r,
        vstack(6.0)
            .child(status_chip("+", "cargo check ok", p.success, &p))
            .child(status_chip("+", "unit suite ok", p.success, &p))
            .child(status_chip("!", "2 lint notes", p.warning, &p))
            .padding_sides(12.0, 10.0, 10.0, 10.0),
        Rect::new(col3.x, col3.y + 266.0, col3.width, 90.0),
    );

    view_at(
        r,
        section_header_view("SCOPE", Some("17 MOD"), &p),
        c.inspector,
    );
    view_at(
        r,
        vstack(8.0)
            .child(meter_view("Completed", 0.82, "14", &p))
            .child(meter_view("Organizing", 0.12, "2", &p))
            .child(meter_view("Pending", 0.06, "1", &p))
            .child(Rule::h(p.border))
            .child(strong("GUARDRAILS", 10.0, p.muted))
            .child(status_chip("+", "no API break", p.success, &p))
            .child(status_chip("+", "tests green", p.success, &p))
            .padding_sides(10.0, 10.0, 10.0, 10.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 30.0,
            c.inspector.width,
            190.0,
        ),
    );
    view_at(
        r,
        section_header_view("DIFF SUMMARY", None, &p),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 226.0,
            c.inspector.width,
            24.0,
        ),
    );
    view_at(
        r,
        vstack(5.0)
            .child(mono("+1240 insertions", 10.0, p.success))
            .child(mono("- 260 deletions", 10.0, p.error))
            .child(mono("42 files", 10.0, p.muted))
            .padding_sides(10.0, 10.0, 8.0, 8.0),
        Rect::new(
            c.inspector.x,
            c.inspector.y + 254.0,
            c.inspector.width,
            70.0,
        ),
    );
}

// ============================================================================
// Public rendering entry point
// ============================================================================

struct ShowcaseScene {
    index: usize,
    accent: [f32; 4],
    render: fn(&mut dyn Renderer, Rect),
}

const SCENES: &[ShowcaseScene] = &[
    ShowcaseScene {
        index: 1,
        accent: hex(0x4fb8e8),
        render: agentic_workspace_ide,
    },
    ShowcaseScene {
        index: 2,
        accent: hex(0xf05cc8),
        render: cyberpunk_ide,
    },
    ShowcaseScene {
        index: 3,
        accent: hex(0x6c9bd2),
        render: spatial_ide,
    },
    ShowcaseScene {
        index: 4,
        accent: hex(0xe8a84b),
        render: swarm_harness,
    },
    ShowcaseScene {
        index: 5,
        accent: hex(0x46c98a),
        render: evaluation_harness,
    },
    ShowcaseScene {
        index: 6,
        accent: hex(0xe8705a),
        render: guardrail_harness,
    },
    ShowcaseScene {
        index: 7,
        accent: hex(0xa586e8),
        render: steering_harness,
    },
    ShowcaseScene {
        index: 8,
        accent: hex(0x5fa8e8),
        render: refactor_harness,
    },
];

/// Render all eight showcase scenes to `out_dir` and return written PNG paths.
pub fn render_showcase(out_dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out_dir)?;
    let mut written = Vec::new();
    for scene in SCENES {
        let path = out_dir.join(format!("showcase_{:02}.png", scene.index));
        render_scene_to_png(scene.accent, scene.render, 1600, 900, &path)?;
        written.push(path);
    }
    Ok(written)
}

/// Render one scene by 1-based index.
pub fn render_one(index: usize, out_dir: &Path) -> anyhow::Result<PathBuf> {
    let scene = SCENES
        .iter()
        .find(|s| s.index == index)
        .ok_or_else(|| anyhow::anyhow!("unknown showcase scene {index}"))?;
    std::fs::create_dir_all(out_dir)?;
    let path = out_dir.join(format!("showcase_{:02}.png", scene.index));
    render_scene_to_png(scene.accent, scene.render, 1600, 900, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_showcase_pngs() {
        let out = Path::new("/tmp/opencode/ide-review");
        let paths = render_showcase(out).expect("render showcase");
        assert_eq!(paths.len(), SCENES.len());
        for path in paths {
            assert!(path.exists(), "missing {}", path.display());
        }
    }
}
