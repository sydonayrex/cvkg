//! Activity center component for workspace notifications and run updates.
//!
//! Renders a compact list of activity items (agent runs, background tasks,
//! approvals, errors, and informational messages) with typed kind/level
//! indicators and unread markers. Uses theme tokens only and typed enums
//! (no stringly-typed statuses).

use cvkg_core::{Never, Rect, Renderer, Size, View};

use crate::theme;

/// Category of an activity item shown in the activity center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    /// An agent run lifecycle update.
    AgentRun,
    /// A background task update.
    BackgroundTask,
    /// An approval-related notification.
    Approval,
    /// An error notification.
    Error,
    /// A general informational notification.
    Info,
}

impl ActivityKind {
    /// Human-readable label for the kind indicator.
    pub fn label(self) -> &'static str {
        match self {
            ActivityKind::AgentRun => "Run",
            ActivityKind::BackgroundTask => "Task",
            ActivityKind::Approval => "Approval",
            ActivityKind::Error => "Error",
            ActivityKind::Info => "Info",
        }
    }
}

/// Severity/intent level for an activity item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityLevel {
    /// Informational.
    Info,
    /// Warning that may need attention.
    Warning,
    /// Error/failure.
    Error,
    /// Successful completion.
    Success,
}

impl ActivityLevel {
    /// Theme-token color for the level indicator.
    pub fn color(self) -> [f32; 4] {
        match self {
            ActivityLevel::Info => theme::accent(),
            ActivityLevel::Warning => theme::warning(),
            ActivityLevel::Error => theme::error_color(),
            ActivityLevel::Success => theme::success(),
        }
    }
}

/// A single activity entry displayed by [`ActivityCenter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityItem {
    /// Stable item identifier.
    pub id: String,
    /// Category of the activity.
    pub kind: ActivityKind,
    /// Severity/intent level.
    pub level: ActivityLevel,
    /// Short title shown as the primary line.
    pub title: String,
    /// Supporting detail shown as the secondary line.
    pub detail: String,
    /// Whether the item is unread.
    pub unread: bool,
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A vertical list of recent workspace activity items.
///
/// The center owns its items and provides accessors for rendering and tests.
/// It renders each row with a kind/level indicator, title, detail, and an
/// unread marker when applicable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityCenter {
    items: Vec<ActivityItem>,
}

impl ActivityCenter {
    /// Creates a new activity center from the provided items.
    pub fn new(items: Vec<ActivityItem>) -> Self {
        Self { items }
    }

    /// Returns the activity items in display order.
    pub fn items(&self) -> &[ActivityItem] {
        &self.items
    }

    /// Returns the number of activity items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when there are no activity items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the number of unread items.
    pub fn unread_count(&self) -> usize {
        self.items.iter().filter(|item| item.unread).count()
    }
}

impl View for ActivityCenter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ActivityCenter");

        renderer.fill_rounded_rect(rect, 10.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 10.0, theme::border(), 1.0);

        let row_h = 52.0;
        let mut y = rect.y + 8.0;

        for item in &self.items {
            if y + row_h - 4.0 > rect.y + rect.height + 0.5 {
                break;
            }
            let row_rect = Rect {
                x: rect.x + 6.0,
                y,
                width: (rect.width - 12.0).max(0.0),
                height: row_h - 4.0,
            };
            renderer.fill_rounded_rect(row_rect, 8.0, theme::surface_elevated());
            renderer.stroke_rounded_rect(row_rect, 8.0, theme::border(), 1.0);

            let left = row_rect.x + 12.0;
            let right = row_rect.x + row_rect.width - 12.0;

            // Line 1 right: kind badge with colored dot + label.
            let level_color = item.level.color();
            let kind_label = item.kind.label();
            let badge_size = 10.5;
            let kind_w = renderer.measure_text(kind_label, badge_size).0;
            let badge_w = (kind_w + 28.0).max(48.0).min(row_rect.width - 24.0);
            let badge_rect = Rect {
                x: right - badge_w,
                y: row_rect.y + 7.0,
                width: badge_w,
                height: 19.0,
            };
            renderer.fill_rounded_rect(
                badge_rect,
                9.5,
                [level_color[0], level_color[1], level_color[2], 0.16],
            );
            renderer.stroke_rounded_rect(
                badge_rect,
                9.5,
                [level_color[0], level_color[1], level_color[2], 0.55],
                1.0,
            );
            renderer.fill_rounded_rect(
                Rect {
                    x: badge_rect.x + 8.0,
                    y: badge_rect.y + 6.5,
                    width: 6.0,
                    height: 6.0,
                },
                3.0,
                level_color,
            );
            let kind_fit = fit_label(renderer, kind_label, badge_size, badge_rect.width - 25.0);
            renderer.draw_text_raw(
                &kind_fit,
                badge_rect.x + 19.0,
                badge_rect.y + (badge_rect.height - badge_size * 1.2) * 0.5,
                badge_size,
                level_color,
            );

            // Line 1 left: unread marker + truncated title.
            let mut text_x = left;
            if item.unread {
                renderer.fill_rounded_rect(
                    Rect {
                        x: left,
                        y: row_rect.y + 12.0,
                        width: 7.0,
                        height: 7.0,
                    },
                    3.5,
                    theme::accent(),
                );
                text_x += 12.0;
            }
            let title_size = 14.0;
            let title_max = (badge_rect.x - text_x - 8.0).max(24.0);
            let title = fit_label(renderer, &item.title, title_size, title_max);
            renderer.draw_text_raw(&title, text_x, row_rect.y + 8.0, title_size, theme::text());

            // Line 2: detail clamped to the full row width.
            let detail_size = 12.0;
            let detail = fit_label(renderer, &item.detail, detail_size, right - text_x);
            renderer.draw_text_raw(
                &detail,
                text_x,
                row_rect.y + 27.0,
                detail_size,
                theme::text_muted(),
            );

            y += row_h;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::layout::SizeProposal,
    ) -> Size {
        let w = proposal.width.unwrap_or(360.0).clamp(240.0, 720.0);
        let rows = self.items.len() as f32;
        let h = (16.0 + rows * 52.0).max(44.0);
        Size {
            width: w,
            height: h,
        }
    }
}

/// Clamp a single-line label to `max_width`, appending an ellipsis when cut.
fn fit_label(renderer: &mut dyn Renderer, text: &str, size: f32, max_width: f32) -> String {
    if renderer.measure_text(text, size).0 <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push('…');
        if renderer.measure_text(&candidate, size).0 > max_width {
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
