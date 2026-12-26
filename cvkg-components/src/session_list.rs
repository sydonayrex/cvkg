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

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A vertical list of workspace sessions.
///
/// The list owns its entries and renders each row with a title, status badge,
/// updated label, and an unread dot when applicable. Each row is two lines
/// (title + recency on top, status badge below) so long titles and status
/// labels never collide in narrow sidebars. Use [`SessionList::selected`] to
/// mark the active conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionList {
    entries: Vec<SessionEntry>,
    selected: Option<String>,
}

impl SessionList {
    /// Creates a new session list from the provided entries.
    pub fn new(entries: Vec<SessionEntry>) -> Self {
        Self {
            entries,
            selected: None,
        }
    }

    /// Marks the entry with `id` as the active conversation.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Returns the id of the selected entry, if any.
    pub fn selected_id(&self) -> Option<&str> {
        self.selected.as_deref()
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

        renderer.fill_rounded_rect(rect, 10.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 10.0, theme::border(), 1.0);

        let row_h = 56.0;
        let row_gap = 6.0;
        let inset = 6.0;
        let mut y = rect.y + 8.0;

        for entry in &self.entries {
            if y + row_h > rect.y + rect.height + 0.5 {
                break;
            }
            let row_rect = Rect {
                x: rect.x + inset,
                y,
                width: (rect.width - inset * 2.0).max(0.0),
                height: row_h,
            };
            let is_selected = self.selected.as_deref() == Some(entry.id.as_str());
            let row_fill = if is_selected {
                mix(theme::surface_elevated(), theme::accent(), 0.14)
            } else {
                theme::surface_elevated()
            };
            renderer.fill_rounded_rect(row_rect, 8.0, row_fill);
            if is_selected {
                renderer.stroke_rounded_rect(row_rect, 8.0, theme::accent(), 1.25);
                renderer.fill_rounded_rect(
                    Rect {
                        x: row_rect.x + 2.0,
                        y: row_rect.y + 12.0,
                        width: 3.0,
                        height: row_rect.height - 24.0,
                    },
                    1.5,
                    theme::accent(),
                );
            } else {
                renderer.stroke_rounded_rect(row_rect, 8.0, theme::border(), 1.0);
            }

            let left = row_rect.x + 12.0;
            let right = row_rect.x + row_rect.width - 12.0;

            // Line 1: unread dot, truncated title, recency.
            let mut title_x = left;
            if entry.unread {
                renderer.fill_rounded_rect(
                    Rect {
                        x: left,
                        y: row_rect.y + 13.0,
                        width: 7.0,
                        height: 7.0,
                    },
                    3.5,
                    theme::accent(),
                );
                title_x += 12.0;
            }
            let time_size = 11.0;
            let time_w = renderer.measure_text(&entry.updated_label, time_size).0;
            let time_x = (right - time_w).max(title_x);
            let title_size = 13.5;
            let title_max = (time_x - title_x - 8.0).max(24.0);
            let title = fit_label(renderer, &entry.title, title_size, title_max);
            renderer.draw_text_raw(&title, title_x, row_rect.y + 8.0, title_size, theme::text());
            renderer.draw_text_raw(
                &entry.updated_label,
                time_x,
                row_rect.y + 10.0,
                time_size,
                theme::text_muted(),
            );

            // Line 2: status badge with a colored dot, label text, and border.
            let label = entry.status.label();
            let label_size = 10.5;
            let label_w = renderer.measure_text(label, label_size).0;
            let badge_w = (label_w + 27.0).min(row_rect.width - 24.0);
            let badge_rect = Rect {
                x: left,
                y: row_rect.y + 29.0,
                width: badge_w.max(40.0),
                height: 19.0,
            };
            let s_color = entry.status.color();
            renderer.fill_rounded_rect(badge_rect, 9.5, [s_color[0], s_color[1], s_color[2], 0.16]);
            renderer.stroke_rounded_rect(
                badge_rect,
                9.5,
                [s_color[0], s_color[1], s_color[2], 0.55],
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
                s_color,
            );
            let badge_text = fit_label(renderer, label, label_size, badge_rect.width - 25.0);
            renderer.draw_text_raw(
                &badge_text,
                badge_rect.x + 19.0,
                badge_rect.y + (badge_rect.height - label_size * 1.2) * 0.5,
                label_size,
                s_color,
            );

            y += row_h + row_gap;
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
        let h = if rows == 0.0 {
            44.0
        } else {
            16.0 + rows * 56.0 + (rows - 1.0) * 6.0
        };
        Size {
            width: w,
            height: h,
        }
    }
}

fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [
        a[0] * (1.0 - t) + b[0] * t,
        a[1] * (1.0 - t) + b[1] * t,
        a[2] * (1.0 - t) + b[2] * t,
        a[3],
    ]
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
