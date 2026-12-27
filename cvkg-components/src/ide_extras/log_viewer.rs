//! Virtualized log viewer with level filters, search, tailing, and jump-to-latest.
//!
//! Levels always render a text prefix (`T`/`D`/`I`/`W`/`E`) in addition to a
//! themed color so severity is legible without color perception. Only the
//! visible virtual-list window is drawn, keeping 1000+ entry buffers cheap.

use crate::ide_project_panel::truncate_text;
use crate::theme;
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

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

/// Scrollable, virtualized log viewer with filter bar and jump-to-latest pill.
#[derive(Clone, Default)]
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
    /// Invoked when the "Jump to latest" pill is clicked; when absent, the pill
    /// is omitted so no inert interactive-looking affordance is shown.
    pub on_jump_to_latest: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for LogViewer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogViewer")
            .field("entries", &self.entries.len())
            .field("filters", &self.filters)
            .field("query", &self.query)
            .field("tailing", &self.tailing)
            .field("row_height", &self.row_height)
            .field("on_jump_to_latest", &self.on_jump_to_latest.is_some())
            .finish()
    }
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
        let world_origin = renderer.current_translation();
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
            if let Some(cb) = &self.on_jump_to_latest {
                let pill = Rect::new(rect.x + rect.width - 112.0, rect.y + 3.0, 106.0, 18.0)
                    .offset(world_origin.x, world_origin.y);
                renderer.fill_rect(pill, theme::with_alpha(theme::accent(), 0.18));
                renderer.draw_text_raw(
                    "Jump to latest",
                    pill.x + 6.0,
                    pill.y + 13.0,
                    10.0,
                    theme::accent(),
                );
                let cb = cb.clone();
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event: Event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && pill.contains(x, y)
                        {
                            cb();
                        }
                    }),
                );
            } else {
                renderer.draw_text_raw(
                    "paused",
                    rect.x + rect.width - 58.0,
                    rect.y + 16.0,
                    10.0,
                    theme::text_muted(),
                );
            }
        }

        let visible = filter_entries(&self.entries, &self.filters, &self.query);
        let body = Rect::new(
            rect.x,
            rect.y + header_h,
            rect.width,
            (rect.height - header_h).max(0.0),
        );
        let row_height = self.row_height.max(12.0);
        // Tailing follows the newest entries instead of always passing scroll 0.
        let scroll_offset = if self.tailing {
            (visible.len() as f32 * row_height - body.height).max(0.0)
        } else {
            0.0
        };
        let window =
            compute_virtual_list_window(visible.len(), row_height, scroll_offset, body.height, 2);
        let font = 11.0;
        let baseline_offset = (row_height - 2.0).min(15.0);
        for row in window.first_visible..window.last_visible {
            let entry = visible[row];
            let y = body.y + row as f32 * row_height - scroll_offset;
            renderer.fill_rect(
                Rect::new(body.x, y + row_height - 1.0, body.width, 1.0),
                theme::border(),
            );
            renderer.draw_text_raw(
                entry.level.glyph(),
                body.x + 8.0,
                y + baseline_offset,
                font,
                entry.level.color(),
            );
            let ts = entry.timestamp.as_deref().unwrap_or("--:--:--");
            renderer.draw_text_raw(
                ts,
                body.x + 26.0,
                y + baseline_offset,
                font,
                theme::text_muted(),
            );
            let max_chars = ((body.width - 120.0) / 6.6).max(1.0) as usize;
            renderer.draw_text_raw(
                &truncate_text(&entry.message, max_chars),
                body.x + 96.0,
                y + baseline_offset,
                font,
                theme::text(),
            );
        }
        renderer.pop_clip_rect();
    }
}
