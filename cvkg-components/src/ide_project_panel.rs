//! Problems, call stack, variables, and debug console panels backed by the pure IDE data model.
//!
//! All four panels share a 24px row rhythm, a theme-derived injectable palette,
//! clipping to their bounds, virtualized row drawing, and `"…"` truncation for
//! long paths and messages. Diagnostic severity always carries a letter prefix
//! (`E`/`W`/`I`/`H`) in addition to color so it remains legible without color
//! perception.

use crate::theme;
use cvkg_core::ide::file_model::{Diagnostic, DiagnosticSeverity, StackFrame};
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{Rect, Renderer, View};

/// Uniform row height for IDE project/debug panels, in logical pixels.
pub const IDE_PANEL_ROW_HEIGHT: f32 = 24.0;

/// Theme-derived palette for the project/debug panels.
///
/// Every color comes from [`crate::theme`] by default. Host applications can
/// override individual roles with the `.with_*` builders without replacing the
/// whole palette, keeping light, dark, and custom themes coherent.
#[derive(Debug, Clone, PartialEq)]
pub struct IdePanelPalette {
    /// Panel background (transparent by default so the workspace surface shows through).
    pub background: [f32; 4],
    /// Primary row text.
    pub text: [f32; 4],
    /// Secondary text for locations and values.
    pub text_muted: [f32; 4],
    /// Row separator line.
    pub border: [f32; 4],
    /// Selected-row highlight background.
    pub selected_bg: [f32; 4],
    /// Error severity color, paired with the `"E"` prefix.
    pub error: [f32; 4],
    /// Warning severity color, paired with the `"W"` prefix.
    pub warning: [f32; 4],
    /// Info severity color, paired with the `"I"` prefix.
    pub info: [f32; 4],
    /// Hint severity color, paired with the `"H"` prefix.
    pub hint: [f32; 4],
    /// Height of each row in logical pixels.
    pub row_height: f32,
}

impl Default for IdePanelPalette {
    /// Derive every role from the active CVKG theme.
    fn default() -> Self {
        Self {
            background: [0.0, 0.0, 0.0, 0.0],
            text: theme::text(),
            text_muted: theme::text_dim(),
            border: theme::border_strong(),
            selected_bg: theme::with_alpha(theme::text(), 0.10),
            error: theme::error_color(),
            warning: theme::warning(),
            info: theme::info(),
            hint: theme::text_dim(),
            row_height: IDE_PANEL_ROW_HEIGHT,
        }
    }
}

impl IdePanelPalette {
    /// Override the panel background color.
    pub fn with_background(mut self, color: [f32; 4]) -> Self {
        self.background = color;
        self
    }
    /// Override the primary text color.
    pub fn with_text(mut self, color: [f32; 4]) -> Self {
        self.text = color;
        self
    }
    /// Override the secondary text color.
    pub fn with_text_muted(mut self, color: [f32; 4]) -> Self {
        self.text_muted = color;
        self
    }
    /// Override the row separator color.
    pub fn with_border(mut self, color: [f32; 4]) -> Self {
        self.border = color;
        self
    }
    /// Override the selected-row background color.
    pub fn with_selected_bg(mut self, color: [f32; 4]) -> Self {
        self.selected_bg = color;
        self
    }
    /// Override the error severity color.
    pub fn with_error(mut self, color: [f32; 4]) -> Self {
        self.error = color;
        self
    }
    /// Override the warning severity color.
    pub fn with_warning(mut self, color: [f32; 4]) -> Self {
        self.warning = color;
        self
    }
    /// Override the info severity color.
    pub fn with_info(mut self, color: [f32; 4]) -> Self {
        self.info = color;
        self
    }
    /// Override the hint severity color.
    pub fn with_hint(mut self, color: [f32; 4]) -> Self {
        self.hint = color;
        self
    }
    /// Override the row height.
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height.max(1.0);
        self
    }
}

/// Non-color severity indicator for diagnostics.
///
/// Severity is always painted as a letter prefix as well as a color so that
/// `Error`, `Warning`, `Info`, and `Hint` remain distinguishable in grayscale.
pub fn severity_glyph(severity: &DiagnosticSeverity) -> &'static str {
    match severity {
        DiagnosticSeverity::Error => "E",
        DiagnosticSeverity::Warning => "W",
        DiagnosticSeverity::Info => "I",
        DiagnosticSeverity::Hint => "H",
    }
}

/// Palette color associated with a diagnostic severity.
pub fn severity_color(severity: &DiagnosticSeverity, palette: &IdePanelPalette) -> [f32; 4] {
    match severity {
        DiagnosticSeverity::Error => palette.error,
        DiagnosticSeverity::Warning => palette.warning,
        DiagnosticSeverity::Info => palette.info,
        DiagnosticSeverity::Hint => palette.hint,
    }
}

/// Truncate `text` to at most `max_chars` Unicode scalar values, appending `"…"`.
///
/// Returns the original string unchanged when it already fits. Used for long
/// paths and diagnostic messages so rows never overflow their bounds.
pub fn truncate_text(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    if max_chars == 0 {
        return "…".into();
    }
    if chars.clone().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = chars.by_ref().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Shared row preamble: clip to bounds, paint selection and bottom separator.
///
/// Keeping this in one helper guarantees all four panels use the same row
/// height, selection cue, and clipping discipline.
fn begin_rows(
    renderer: &mut dyn Renderer,
    rect: Rect,
    palette: &IdePanelPalette,
    rows: usize,
    selected: Option<usize>,
) {
    if palette.background[3] > 0.0 {
        renderer.fill_rect(rect, palette.background);
    }
    renderer.push_clip_rect(rect);
    let window = compute_virtual_list_window(rows, palette.row_height, 0.0, rect.height, 2);
    for row in window.first_visible..window.last_visible {
        let row_rect = Rect::new(
            rect.x,
            rect.y + row as f32 * palette.row_height,
            rect.width,
            palette.row_height,
        );
        if selected == Some(row) {
            renderer.fill_rect(row_rect, palette.selected_bg);
        }
        renderer.fill_rect(
            Rect::new(
                row_rect.x,
                row_rect.y + row_rect.height - 1.0,
                row_rect.width,
                1.0,
            ),
            palette.border,
        );
    }
}

/// Draw a single truncated text span inside a row.
///
/// `truncate_text` appends an explicit `"…"` at a conservative character
/// budget because the runic shaper's `TextOverflow::Ellipsis` clips trailing
/// glyphs without drawing an ellipsis mark. Drawing through `draw_text_raw`
/// avoids `Text`'s nested vnode translation, keeping cells aligned with row
/// geometry under `SoftwareRenderer`.
fn draw_cell(text: &str, rect: Rect, size: f32, color: [f32; 4], renderer: &mut dyn Renderer) {
    let max_chars = ((rect.width / (size * 0.62)).floor() as usize).max(1);
    let display = truncate_text(text, max_chars);
    renderer.draw_text_raw(&display, rect.x, rect.y, size, color);
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Renders workspace diagnostics with severity glyph + color and file location.
#[derive(Debug, Clone, Default)]
pub struct ProblemsPanel {
    /// Diagnostics to display in input order.
    pub diagnostics: Vec<Diagnostic>,
    /// Index of the currently selected diagnostic.
    pub selected: usize,
}

impl ProblemsPanel {
    /// Construct a panel with the given diagnostics.
    pub fn new(diagnostics: Vec<Diagnostic>, selected: usize) -> Self {
        Self {
            diagnostics,
            selected,
        }
    }
}

/// Draw [`ProblemsPanel`] using an explicit injectable palette.
///
/// Hosts with custom themes call this directly instead of relying on the
/// [`View`] implementation's `IdePanelPalette::default()`.
pub fn render_problems_with_palette(
    renderer: &mut dyn Renderer,
    rect: Rect,
    panel: &ProblemsPanel,
    p: &IdePanelPalette,
) {
    begin_rows(
        renderer,
        rect,
        p,
        panel.diagnostics.len(),
        (panel.selected < panel.diagnostics.len()).then_some(panel.selected),
    );
    let window =
        compute_virtual_list_window(panel.diagnostics.len(), p.row_height, 0.0, rect.height, 2);
    let font = (p.row_height * 0.54).clamp(9.0, 13.0);
    let badge_w = 20.0;
    let loc_w = (rect.width * 0.36).min(180.0);
    for row in window.first_visible..window.last_visible {
        let d = &panel.diagnostics[row];
        let y = rect.y + row as f32 * p.row_height;
        let text_y = y + (p.row_height - font) * 0.5 + 1.5;
        let color = severity_color(&d.severity, p);
        draw_cell(
            severity_glyph(&d.severity),
            Rect::new(rect.x + 6.0, text_y, badge_w, font + 2.0),
            font,
            color,
            renderer,
        );
        let location = format!("{}:{}:{}", d.path.display(), d.line, d.column);
        draw_cell(
            &location,
            Rect::new(rect.x + 6.0 + badge_w, text_y, loc_w, font + 2.0),
            font,
            p.text_muted,
            renderer,
        );
        let msg_x = rect.x + 6.0 + badge_w + loc_w + 6.0;
        draw_cell(
            &d.message,
            Rect::new(
                msg_x,
                text_y,
                (rect.x + rect.width - msg_x).max(0.0),
                font + 2.0,
            ),
            font,
            p.text,
            renderer,
        );
    }
    renderer.pop_clip_rect();
}

impl View for ProblemsPanel {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_problems_with_palette(renderer, rect, self, &IdePanelPalette::default());
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Renders the paused debug call stack, innermost frame first.
#[derive(Debug, Clone, Default)]
pub struct CallStackPanel {
    /// Stack frames to display.
    pub frames: Vec<StackFrame>,
    /// Index of the currently selected frame.
    pub selected: usize,
}

impl CallStackPanel {
    /// Construct a panel with the given frames.
    pub fn new(frames: Vec<StackFrame>, selected: usize) -> Self {
        Self { frames, selected }
    }
}

/// Draw [`CallStackPanel`] using an explicit injectable palette.
pub fn render_call_stack_with_palette(
    renderer: &mut dyn Renderer,
    rect: Rect,
    panel: &CallStackPanel,
    p: &IdePanelPalette,
) {
    begin_rows(
        renderer,
        rect,
        p,
        panel.frames.len(),
        (panel.selected < panel.frames.len()).then_some(panel.selected),
    );
    let window = compute_virtual_list_window(panel.frames.len(), p.row_height, 0.0, rect.height, 2);
    let font = (p.row_height * 0.54).clamp(9.0, 13.0);
    let badge_w = 20.0;
    let loc_w = (rect.width * 0.42).min(190.0);
    for row in window.first_visible..window.last_visible {
        let frame = &panel.frames[row];
        let y = rect.y + row as f32 * p.row_height;
        let text_y = y + (p.row_height - font) * 0.5 + 1.5;
        let marker = if row == panel.selected { ">" } else { " " };
        draw_cell(
            marker,
            Rect::new(rect.x + 6.0, text_y, badge_w, font + 2.0),
            font,
            p.info,
            renderer,
        );
        let name_x = rect.x + 6.0 + badge_w;
        let name_w = (rect.width - 12.0 - badge_w - loc_w - 6.0).max(0.0);
        draw_cell(
            &frame.name,
            Rect::new(name_x, text_y, name_w, font + 2.0),
            font,
            p.text,
            renderer,
        );
        let location = format!("{}:{}", frame.path.display(), frame.line);
        draw_cell(
            &location,
            Rect::new(rect.x + rect.width - loc_w - 6.0, text_y, loc_w, font + 2.0),
            font,
            p.text_muted,
            renderer,
        );
    }
    renderer.pop_clip_rect();
}

impl View for CallStackPanel {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_call_stack_with_palette(renderer, rect, self, &IdePanelPalette::default());
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Renders `(name, value)` variable pairs in a two-column layout.
#[derive(Debug, Clone, Default)]
pub struct VariablesPanel {
    /// Variable name and formatted value pairs.
    pub variables: Vec<(String, String)>,
}

impl VariablesPanel {
    /// Construct a panel with the given variables.
    pub fn new(variables: Vec<(String, String)>) -> Self {
        Self { variables }
    }
}

/// Draw [`VariablesPanel`] using an explicit injectable palette.
pub fn render_variables_with_palette(
    renderer: &mut dyn Renderer,
    rect: Rect,
    panel: &VariablesPanel,
    p: &IdePanelPalette,
) {
    begin_rows(renderer, rect, p, panel.variables.len(), None);
    let window =
        compute_virtual_list_window(panel.variables.len(), p.row_height, 0.0, rect.height, 2);
    let font = (p.row_height * 0.54).clamp(9.0, 13.0);
    let name_w = rect.width * 0.42;
    for row in window.first_visible..window.last_visible {
        let (name, value) = &panel.variables[row];
        let y = rect.y + row as f32 * p.row_height;
        let text_y = y + (p.row_height - font) * 0.5 + 1.5;
        draw_cell(
            name,
            Rect::new(rect.x + 8.0, text_y, name_w - 12.0, font + 2.0),
            font,
            p.info,
            renderer,
        );
        let value_x = rect.x + name_w;
        draw_cell(
            &format!("= {value}"),
            Rect::new(value_x, text_y, rect.width - name_w - 8.0, font + 2.0),
            font,
            p.text,
            renderer,
        );
    }
    renderer.pop_clip_rect();
}

impl View for VariablesPanel {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_variables_with_palette(renderer, rect, self, &IdePanelPalette::default());
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Renders debug console output lines with prompt highlighting.
#[derive(Debug, Clone, Default)]
pub struct DebugConsole {
    /// Console output lines in chronological order.
    pub lines: Vec<String>,
}

impl DebugConsole {
    /// Construct a console with the given lines.
    pub fn new(lines: Vec<String>) -> Self {
        Self { lines }
    }
}

/// Draw [`DebugConsole`] using an explicit injectable palette.
pub fn render_console_with_palette(
    renderer: &mut dyn Renderer,
    rect: Rect,
    console: &DebugConsole,
    p: &IdePanelPalette,
) {
    begin_rows(renderer, rect, p, console.lines.len(), None);
    let window =
        compute_virtual_list_window(console.lines.len(), p.row_height, 0.0, rect.height, 2);
    let font = (p.row_height * 0.54).clamp(9.0, 13.0);
    for row in window.first_visible..window.last_visible {
        let line = &console.lines[row];
        let y = rect.y + row as f32 * p.row_height;
        let text_y = y + (p.row_height - font) * 0.5 + 1.5;
        let color = if line.starts_with('>') {
            p.info
        } else {
            p.text
        };
        draw_cell(
            line,
            Rect::new(rect.x + 8.0, text_y, rect.width - 16.0, font + 2.0),
            font,
            color,
            renderer,
        );
    }
    renderer.pop_clip_rect();
}

impl View for DebugConsole {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        render_console_with_palette(renderer, rect, self, &IdePanelPalette::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_glyphs_are_distinct_letters() {
        assert_eq!(severity_glyph(&DiagnosticSeverity::Error), "E");
        assert_eq!(severity_glyph(&DiagnosticSeverity::Warning), "W");
        assert_eq!(severity_glyph(&DiagnosticSeverity::Info), "I");
        assert_eq!(severity_glyph(&DiagnosticSeverity::Hint), "H");
    }

    #[test]
    fn truncate_text_appends_ellipsis_only_when_needed() {
        assert_eq!(truncate_text("short", 10), "short");
        assert_eq!(truncate_text("exactly", 7), "exactly");
        assert_eq!(truncate_text("abcdefgh", 4), "abc…");
        assert_eq!(truncate_text("αβγδε", 3), "αβ…");
    }
}
