//! Plan / task checklist ledger with explicit status cues and retry/skip actions.
//!
//! Each [`TaskStep`] carries a glyph and a text status label in addition to a
//! themed color, tabular elapsed time, and expandable output/error detail for
//! the selected step. `Failed` steps expose a `Retry` action invoking
//! `on_retry` with the step id; `Blocked` and `Pending` steps expose `Skip`
//! invoking `on_skip`.

use crate::ide_project_panel::truncate_text;
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Lifecycle state of one task in a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskStatus {
    /// Not started.
    Pending,
    /// Currently running.
    InProgress,
    /// Finished successfully.
    Done,
    /// Waiting on an external blocker.
    Blocked,
    /// Terminated with an error.
    Failed,
    /// Deliberately skipped.
    Skipped,
}

/// One checklist item in a [`TaskLedger`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskStep {
    /// Stable step identifier passed to retry/skip callbacks.
    pub id: String,
    /// Human-readable step title.
    pub title: String,
    /// Current status.
    pub status: TaskStatus,
    /// Elapsed execution time in milliseconds.
    pub elapsed_ms: u64,
    /// Captured stdout/detail shown for the selected step.
    pub output: Option<String>,
    /// Error detail shown for the selected step.
    pub error: Option<String>,
}

impl TaskStatus {
    /// Non-color text label for this status.
    pub fn label(self) -> &'static str {
        match self {
            TaskStatus::Pending => "pending",
            TaskStatus::InProgress => "running",
            TaskStatus::Done => "done",
            TaskStatus::Blocked => "blocked",
            TaskStatus::Failed => "failed",
            TaskStatus::Skipped => "skipped",
        }
    }

    /// Themed status color, always paired with [`status_glyph`] and [`Self::label`].
    pub fn color(self) -> [f32; 4] {
        match self {
            TaskStatus::Pending => theme::text_muted(),
            TaskStatus::InProgress => theme::accent(),
            TaskStatus::Done => theme::success(),
            TaskStatus::Blocked => theme::warning(),
            TaskStatus::Failed => theme::error_color(),
            TaskStatus::Skipped => theme::text_dim(),
        }
    }
}

/// Single table of `(status, canonical_glyph, raster_glyph)` cues.
///
/// Keeping both glyph sets in one table prevents the exported `status_glyph`
/// and the built-in-font `render_glyph` from drifting apart.
const STATUS_CUES: [(TaskStatus, &str, &str); 6] = [
    (TaskStatus::Pending, "○", "o"),
    (TaskStatus::InProgress, "◐", ">"),
    (TaskStatus::Done, "✓", "+"),
    (TaskStatus::Blocked, "⊘", "!"),
    (TaskStatus::Failed, "✗", "x"),
    (TaskStatus::Skipped, "–", "-"),
];

/// Rendering-safe non-color glyph for each [`TaskStatus`].
///
/// The exported [`status_glyph`] uses canonical Unicode checklist symbols;
/// this picks plain-ASCII equivalents that rasterize cleanly with the built-in
/// runic font, both sourced from [`STATUS_CUES`].
pub fn render_glyph(status: TaskStatus) -> &'static str {
    STATUS_CUES
        .iter()
        .find(|(s, _, _)| *s == status)
        .map(|(_, _, g)| *g)
        .unwrap_or("?")
}

/// Unique non-color glyph for each [`TaskStatus`].
pub fn status_glyph(status: TaskStatus) -> &'static str {
    STATUS_CUES
        .iter()
        .find(|(s, _, _)| *s == status)
        .map(|(_, g, _)| *g)
        .unwrap_or("?")
}

/// Format elapsed milliseconds with fixed tabular digits.
fn fmt_elapsed(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms:>5}ms")
    } else {
        format!("{:>5.1}s", ms as f32 / 1000.0)
    }
}

/// Interactive plan / task checklist [`View`].
#[derive(Clone, Default)]
pub struct TaskLedger {
    /// Ordered checklist steps.
    pub steps: Vec<TaskStep>,
    /// Index of the selected step whose output/error detail is expanded.
    pub selected: usize,
    /// Called with `step.id` when a `Failed` step's Retry button is pressed.
    pub on_retry: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Called with `step.id` when a `Blocked` or `Pending` step's Skip button is pressed.
    pub on_skip: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

impl std::fmt::Debug for TaskLedger {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TaskLedger")
            .field("steps", &self.steps)
            .field("selected", &self.selected)
            .field("on_retry", &self.on_retry.is_some())
            .field("on_skip", &self.on_skip.is_some())
            .finish()
    }
}

impl View for TaskLedger {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::List, "Task ledger")
                .value(format!("{} steps", self.steps.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let header_h = 24.0;
        let row_h = 28.0;
        let text = theme::text();
        let muted = theme::text_muted();

        let world_origin = renderer.current_translation();
        renderer.push_clip_rect(rect);
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw("STATUS", rect.x + 8.0, rect.y + 16.0, 10.0, muted);
        renderer.draw_text_raw("TASK", rect.x + 96.0, rect.y + 16.0, 10.0, muted);
        renderer.draw_text_raw(
            "ELAPSED",
            rect.x + rect.width - 84.0,
            rect.y + 16.0,
            10.0,
            muted,
        );
        renderer.draw_line(
            rect.x,
            rect.y + header_h - 1.0,
            rect.x + rect.width,
            rect.y + header_h - 1.0,
            theme::border_strong(),
            1.0,
        );

        for (i, step) in self.steps.iter().enumerate() {
            let row_y = rect.y + header_h + i as f32 * row_h;
            if row_y + row_h > rect.y + rect.height {
                break;
            }
            let row = Rect::new(rect.x, row_y, rect.width, row_h);
            if i == self.selected {
                renderer.fill_rect(row, theme::with_alpha(theme::accent(), 0.10));
            }
            renderer.draw_line(
                rect.x,
                row_y + row_h - 1.0,
                rect.x + rect.width,
                row_y + row_h - 1.0,
                theme::border(),
                1.0,
            );
            let color = step.status.color();
            renderer.draw_text_raw(
                render_glyph(step.status),
                rect.x + 8.0,
                row_y + 18.0,
                12.0,
                color,
            );
            renderer.draw_text_raw(
                step.status.label(),
                rect.x + 28.0,
                row_y + 18.0,
                10.0,
                color,
            );
            let title_max = ((rect.width - 220.0) / 7.2).max(1.0) as usize;
            renderer.draw_text_raw(
                &truncate_text(&step.title, title_max),
                rect.x + 96.0,
                row_y + 18.0,
                12.0,
                text,
            );
            renderer.draw_text_raw(
                &fmt_elapsed(step.elapsed_ms),
                rect.x + rect.width - 84.0,
                row_y + 18.0,
                10.0,
                muted,
            );

            let action = match step.status {
                TaskStatus::Failed => Some(("Retry", self.on_retry.clone())),
                TaskStatus::Blocked | TaskStatus::Pending => Some(("Skip", self.on_skip.clone())),
                _ => None,
            };
            // Only draw an affordance when the host supplied a callback, so a
            // visible button never pretends to be interactive.
            if let Some((label, Some(cb))) = action {
                let btn = Rect::new(rect.x + rect.width - 172.0, row_y + 4.0, 48.0, 18.0)
                    .offset(world_origin.x, world_origin.y);
                renderer.fill_rect(btn, theme::with_alpha(color, 0.14));
                renderer.draw_text_raw(label, btn.x + 5.0, btn.y + 13.0, 10.0, color);
                let id = step.id.clone();
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event: Event| {
                        if let Event::PointerDown { x, y, .. } = event
                            && btn.contains(x, y)
                        {
                            cb(id.clone());
                        }
                    }),
                );
            }
        }

        if let Some(step) = self.steps.get(self.selected) {
            let detail_y = rect.y + header_h + self.steps.len() as f32 * row_h + 8.0;
            if detail_y + 34.0 <= rect.y + rect.height {
                let detail = step
                    .error
                    .as_deref()
                    .or(step.output.as_deref())
                    .unwrap_or("No output");
                renderer.draw_text_raw("DETAIL", rect.x + 8.0, detail_y + 12.0, 10.0, muted);
                let max_chars = ((rect.width - 24.0) / 6.8).max(1.0) as usize;
                renderer.draw_text_raw(
                    &truncate_text(detail, max_chars),
                    rect.x + 8.0,
                    detail_y + 30.0,
                    11.0,
                    if step.error.is_some() {
                        theme::error_color()
                    } else {
                        text
                    },
                );
            }
        }
        renderer.pop_clip_rect();
    }
}
