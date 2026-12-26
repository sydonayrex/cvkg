//! Virtualized log viewer with level filters, search, tailing, and jump-to-latest.
//!
//! Levels always render a text prefix (`T`/`D`/`I`/`W`/`E`) in addition to a
//! themed color so severity is legible without color perception. Only the
//! visible virtual-list window is drawn, keeping 1000+ entry buffers cheap.

use crate::theme;
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, View};

/// Severity of a log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// Verbose trace output.
    Trace,
    /// Diagnostic developer detail.
    Debug,
    /// Ordinary operational message.
    Info,
    /// Recoverable warning.
    Warn,
    /// Failure.
    Error,
}

impl LogLevel {
    /// Non-color level indicator.
    pub fn glyph(self) -> &'static str {
        match self {
            LogLevel::Trace => "T",
            LogLevel::Debug => "D",
            LogLevel::Info => "I",
            LogLevel::Warn => "W",
            LogLevel::Error => "E",
        }
    }

    /// Themed color paired with [`Self::glyph`].
    pub fn color(self) -> [f32; 4] {
        match self {
            LogLevel::Trace => theme::text_dim(),
            LogLevel::Debug => theme::text_muted(),
            LogLevel::Info => theme::info(),
            LogLevel::Warn => theme::warning(),
            LogLevel::Error => theme::error_color(),
        }
    }
}

/// One timestamped log record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    /// Severity level.
    pub level: LogLevel,
    /// Message body.
    pub message: String,
    /// Optional timestamp label.
    pub timestamp: Option<String>,
}

/// Return entries whose level is in `filters` and whose message contains
/// `query` case-insensitively (empty query matches all).
pub fn filter_entries<'a>(
    entries: &'a [LogEntry],
    filters: &[LogLevel],
    query: &str,
) -> Vec<&'a LogEntry> {
    let needle = query.to_lowercase();
    entries
        .iter()
        .filter(|e| {
            filters.contains(&e.level)
                && (needle.is_empty() || e.message.to_lowercase().contains(&needle))
        })
        .collect()
}

/// Truncate `text` to `max_chars` Unicode scalar values, appending `"…"`.
fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Scrollable, virtualized log viewer with filter bar and jump-to-latest pill.
#[derive(Debug, Clone)]
pub struct LogViewer {
    /// Complete log buffer in chronological order.
    pub entries: Vec<LogEntry>,
    /// Enabled levels; empty means no levels shown.
    pub filters: Vec<LogLevel>,
    /// Case-insensitive message filter.
    pub query: String,
    /// When true, the view follows the tail of the buffer.
    pub tailing: bool,
    /// Uniform row height in logical pixels.
    pub row_height: f32,
}

impl View for LogViewer {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::List, "Log viewer")
                .value(format!("{} entries", self.entries.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let header_h = 24.0;
        let header = Rect::new(rect.x, rect.y, rect.width, header_h);
        renderer.push_clip_rect(rect);
        renderer.fill_rect(header, theme::surface_elevated());
        renderer.draw_line(
            rect.x,
            rect.y + header_h - 1.0,
            rect.x + rect.width,
            rect.y + header_h - 1.0,
            theme::border_strong(),
            1.0,
        );
        let mut filter_text = String::from("LEVELS ");
        for level in [
            LogLevel::Trace,
            LogLevel::Debug,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Error,
        ] {
            let mark = if self.filters.contains(&level) {
                level.glyph()
            } else {
                "·"
            };
            filter_text.push_str(&format!("{mark} "));
        }
        renderer.draw_text_raw(
            &filter_text,
            rect.x + 8.0,
            rect.y + 16.0,
            11.0,
            theme::text(),
        );
        if !self.tailing {
            let pill = Rect::new(rect.x + rect.width - 112.0, rect.y + 3.0, 106.0, 18.0);
            renderer.fill_rect(pill, theme::with_alpha(theme::accent(), 0.18));
            renderer.draw_text_raw(
                "Jump to latest",
                pill.x + 6.0,
                pill.y + 13.0,
                10.0,
                theme::accent(),
            );
        }

        let visible = filter_entries(&self.entries, &self.filters, &self.query);
        let body = Rect::new(
            rect.x,
            rect.y + header_h,
            rect.width,
            (rect.height - header_h).max(0.0),
        );
        let row_height = self.row_height.max(12.0);
        let window = compute_virtual_list_window(visible.len(), row_height, 0.0, body.height, 2);
        let font = 11.0;
        for row in window.first_visible..window.last_visible {
            let entry = visible[row];
            let y = body.y + row as f32 * row_height;
            renderer.fill_rect(
                Rect::new(body.x, y + row_height - 1.0, body.width, 1.0),
                theme::border(),
            );
            renderer.draw_text_raw(
                entry.level.glyph(),
                body.x + 8.0,
                y + 15.0,
                font,
                entry.level.color(),
            );
            let ts = entry.timestamp.as_deref().unwrap_or("--:--:--");
            renderer.draw_text_raw(ts, body.x + 26.0, y + 15.0, font, theme::text_muted());
            let max_chars = ((body.width - 120.0) / 6.6).max(1.0) as usize;
            renderer.draw_text_raw(
                &truncate(&entry.message, max_chars),
                body.x + 96.0,
                y + 15.0,
                font,
                theme::text(),
            );
        }
        renderer.pop_clip_rect();
    }
}
