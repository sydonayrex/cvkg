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

        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let padding_x = 12.0;
        let row_h = 52.0;
        let mut y = rect.y + 8.0;

        for item in &self.items {
            let row_rect = Rect {
                x: rect.x + 6.0,
                y,
                width: if rect.width > 12.0 {
                    rect.width - 12.0
                } else {
                    rect.width
                },
                height: row_h - 4.0,
            };
            renderer.fill_rounded_rect(row_rect, 6.0, theme::surface_elevated());
            renderer.stroke_rounded_rect(row_rect, 6.0, theme::border(), 1.0);

            let content_x = row_rect.x + padding_x;
            let title_y = row_rect.y + 20.0;
            let detail_y = row_rect.y + 36.0;

            // Unread marker.
            let mut text_x = content_x;
            if item.unread {
                let dot_rect = Rect {
                    x: content_x,
                    y: row_rect.y + 14.0,
                    width: 8.0,
                    height: 8.0,
                };
                renderer.fill_rounded_rect(dot_rect, 4.0, theme::accent());
                text_x += 14.0;
            }

            // Kind/level indicator badge.
            let level_color = item.level.color();
            let kind_label = item.kind.label();
            let right_edge = row_rect.x + row_rect.width - 8.0;
            let badge_w = (kind_label.chars().count() as f32 * 7.0 + 16.0).max(44.0);
            let badge_w = badge_w.min((right_edge - text_x).max(0.0));
            let badge_rect = Rect {
                x: text_x,
                y: row_rect.y + 8.0,
                width: badge_w,
                height: 18.0,
            };
            let badge_bg = [level_color[0], level_color[1], level_color[2], 0.18];
            renderer.fill_rounded_rect(badge_rect, 5.0, badge_bg);
            renderer.stroke_rounded_rect(badge_rect, 5.0, level_color, 1.0);
            if badge_w > 16.0 {
                renderer.draw_text_raw(
                    kind_label,
                    badge_rect.x + 8.0,
                    badge_rect.y + 13.0,
                    11.0,
                    level_color,
                );
            }

            // Title and detail.
            let title_x = (text_x + badge_w + 10.0).min(right_edge);
            if title_x < right_edge {
                renderer.draw_text_raw(&item.title, title_x, title_y, 14.0, theme::text());
                renderer.draw_text_raw(&item.detail, title_x, detail_y, 12.0, theme::text_muted());
            }

            y += row_h;
            if y > rect.y + rect.height {
                break;
            }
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
