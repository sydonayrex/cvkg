//! Session list component for workspace session navigation.
//!
//! Renders a compact list of session entries with status badges, recency
//! labels, and unread indicators. Uses theme tokens only and typed status
//! enums (no stringly-typed statuses).

use cvkg_core::{Never, Rect, Renderer, Size, View};

use crate::theme;

/// Lifecycle/status of a workspace session shown in the session list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    /// Session exists but is not actively running.
    Idle,
    /// Session is actively running.
    Running,
    /// Session is paused waiting for user approval.
    WaitingApproval,
    /// Session finished successfully.
    Done,
    /// Session ended in an error state.
    Error,
}

impl SessionStatus {
    /// Human-readable label for the status badge.
    pub fn label(self) -> &'static str {
        match self {
            SessionStatus::Idle => "Idle",
            SessionStatus::Running => "Running",
            SessionStatus::WaitingApproval => "Waiting approval",
            SessionStatus::Done => "Done",
            SessionStatus::Error => "Error",
        }
    }

    /// Theme-token color for the status badge.
    pub fn color(self) -> [f32; 4] {
        match self {
            SessionStatus::Idle => theme::text_muted(),
            SessionStatus::Running => theme::accent(),
            SessionStatus::WaitingApproval => theme::warning(),
            SessionStatus::Done => theme::success(),
            SessionStatus::Error => theme::error_color(),
        }
    }
}

/// A single session entry displayed by [`SessionList`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    /// Stable session identifier.
    pub id: String,
    /// Human-readable session title.
    pub title: String,
    /// Current session status.
    pub status: SessionStatus,
    /// Short relative update label (e.g. "2m").
    pub updated_label: String,
    /// Whether the session has unread activity.
    pub unread: bool,
}

/// A vertical list of workspace sessions.
///
/// The list owns its entries and renders each row with a title, status badge,
/// updated label, and an unread dot when applicable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionList {
    entries: Vec<SessionEntry>,
}

impl SessionList {
    /// Creates a new session list from the provided entries.
    pub fn new(entries: Vec<SessionEntry>) -> Self {
        Self { entries }
    }

    /// Returns the session entries in display order.
    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Returns the number of entries in the list.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the list contains no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl View for SessionList {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SessionList");

        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let padding_x = 12.0;
        let row_h = 44.0;
        let mut y = rect.y + 8.0;

        for entry in &self.entries {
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
            let content_y = row_rect.y + 24.0;

            // Unread dot.
            if entry.unread {
                let dot_rect = Rect {
                    x: content_x,
                    y: row_rect.y + 15.0,
                    width: 8.0,
                    height: 8.0,
                };
                renderer.fill_rounded_rect(dot_rect, 4.0, theme::accent());
            }

            let title_x = if entry.unread {
                content_x + 14.0
            } else {
                content_x
            };
            renderer.draw_text_raw(&entry.title, title_x, content_y, 14.0, theme::text());

            // Status badge (right-aligned area).
            let label = entry.status.label();
            let badge_w = (label.chars().count() as f32 * 7.0 + 16.0).max(56.0);
            let updated_w = (entry.updated_label.chars().count() as f32 * 7.0).max(18.0);
            let right_edge = row_rect.x + row_rect.width - padding_x;
            let badge_x = (right_edge - badge_w).max(content_x);
            let updated_x = (badge_x - updated_w - 10.0).max(content_x);

            renderer.draw_text_raw(
                &entry.updated_label,
                updated_x,
                content_y,
                12.0,
                theme::text_muted(),
            );

            let badge_rect = Rect {
                x: badge_x,
                y: row_rect.y + 9.0,
                width: badge_w,
                height: 20.0,
            };
            let s_color = entry.status.color();
            let badge_bg = [s_color[0], s_color[1], s_color[2], 0.18];
            renderer.fill_rounded_rect(badge_rect, 6.0, badge_bg);
            renderer.stroke_rounded_rect(badge_rect, 6.0, s_color, 1.0);
            renderer.draw_text_raw(label, badge_x + 8.0, row_rect.y + 23.0, 11.0, s_color);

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
        let w = proposal.width.unwrap_or(320.0).clamp(220.0, 640.0);
        let rows = self.entries.len() as f32;
        let h = (16.0 + rows * 44.0).max(44.0);
        Size {
            width: w,
            height: h,
        }
    }
}
