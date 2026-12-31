//! Thread / session switcher with branch grouping, fork metadata, checkpoints,
//! background-run and unread indicators.
//!
//! `group_by_branch` preserves first-seen group order and entry order within
//! each group. [`View::render`] flattens that grouping into branch headers
//! (24px) followed by their entry rows, virtualized with
//! `compute_virtual_list_window`. `selected` indexes the flattened **entry**
//! order (branch headers are skipped by ArrowUp/ArrowDown), and the current
//! selection persists in CVKG system state.

use crate::ide_extras::interaction::{read_bool, register_focus_gate};
use crate::ide_project_panel::truncate_text;
use crate::theme;
use cvkg_core::virtual_list::compute_virtual_list_window_variable;
use cvkg_core::{
    AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, load_system_state,
    update_system_state,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// One conversation thread / agent run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadEntry {
    /// Stable thread identifier.
    pub id: String,
    /// Human-readable thread title.
    pub title: String,
    /// Branch name, if associated with a git branch.
    pub branch: Option<String>,
    /// Thread id this thread was forked from.
    pub fork_of: Option<String>,
    /// Latest checkpoint label.
    pub checkpoint: Option<String>,
    /// Active thread highlight.
    pub is_active: bool,
    /// Background run in progress.
    pub is_running_background: bool,
    /// Unread activity indicator.
    pub has_unread: bool,
    /// Archived thread (dimmed + explicit label).
    pub is_archived: bool,
}

/// Group entry indices by branch name, preserving first-seen group order and
/// entry order within every group.
pub fn group_by_branch(entries: &[ThreadEntry]) -> Vec<(Option<String>, Vec<usize>)> {
    let mut groups: Vec<(Option<String>, Vec<usize>)> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        if let Some(pos) = groups.iter().position(|(b, _)| b == &entry.branch) {
            groups[pos].1.push(i);
        } else {
            groups.push((entry.branch.clone(), vec![i]));
        }
    }
    groups
}

/// One flattened row in the thread switcher's variable-height list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThreadRow {
    /// 24px branch header.
    Header(String),
    /// `row_height` entry row referencing an index into `ThreadSwitcher::entries`.
    Entry(usize),
}

impl ThreadRow {
    /// Flatten `groups` into headers and entry rows in display order.
    pub fn from_groups(groups: &[(Option<String>, Vec<usize>)]) -> Vec<Self> {
        let mut rows = Vec::new();
        for (branch, indices) in groups {
            rows.push(ThreadRow::Header(
                branch.clone().unwrap_or_else(|| "Ungrouped".into()),
            ));
            for &i in indices {
                rows.push(ThreadRow::Entry(i));
            }
        }
        rows
    }
}

/// Cumulative row offsets for [`ThreadRow::from_groups`], with a final sentinel.
///
/// `prefix[0] == 0` and `prefix.len() == rows.len() + 1` so callers can pass it
/// directly to `compute_virtual_list_window_variable` with an absolute `viewport_y`.
pub fn thread_row_prefix_heights(
    groups: &[(Option<String>, Vec<usize>)],
    header_h: f32,
    row_h: f32,
) -> Vec<f32> {
    let rows = ThreadRow::from_groups(groups);
    let mut prefix = Vec::with_capacity(rows.len() + 1);
    prefix.push(0.0);
    for row in rows {
        let h = match row {
            ThreadRow::Header(_) => header_h,
            ThreadRow::Entry(_) => row_h,
        };
        prefix.push(prefix.last().copied().unwrap_or(0.0) + h);
    }
    prefix
}

/// Virtualized, keyboard-navigable thread switcher.
#[derive(Debug, Clone)]
pub struct ThreadSwitcher {
    /// Threads in display order.
    pub entries: Vec<ThreadEntry>,
    /// Initial selected index into the flattened entry order.
    pub selected: usize,
    /// Uniform entry row height in logical pixels.
    pub row_height: f32,
}

impl ThreadSwitcher {
    /// Focus-gate key scoped to this switcher's entry set and geometry.
    fn focus_state_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        "thread_switcher_focus".hash(&mut hasher);
        for e in &self.entries {
            e.id.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Stable system-state key derived from all thread ids.
    fn state_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        "thread_switcher".hash(&mut hasher);
        for e in &self.entries {
            e.id.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// Resolve the active selection, preferring persisted keyboard state.
    pub fn selected_index(&self) -> usize {
        let s = load_system_state();
        let persisted = s
            .get_component_state::<usize>(self.state_key())
            .and_then(|v| v.read().ok().map(|g| *g))
            .unwrap_or(self.selected);
        persisted.min(self.entries.len().saturating_sub(1))
    }
}

impl View for ThreadSwitcher {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Listbox, "Thread switcher")
                .value(format!("{} threads", self.entries.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let header_h = 24.0;
        let row_h = self.row_height.max(24.0);
        let groups = group_by_branch(&self.entries);
        let selected = self.selected_index();
        let text = theme::text();
        let muted = theme::text_muted();
        let border = theme::border();

        // Build the flattened row descriptor list: branch headers + entry rows.
        let rows = ThreadRow::from_groups(&groups);
        let prefix = thread_row_prefix_heights(&groups, header_h, row_h);

        let _world_origin = renderer.current_translation();
        renderer.push_clip_rect(rect);
        renderer.set_aria_role("listbox");
        // Variable-height prefix sums with absolute `viewport_y` keep the virtual
        // window tight even with many 24px group headers mixed into 40px rows.
        let window = compute_virtual_list_window_variable(&prefix, rect.y, rect.height, 2);
        let start = window.first_visible.min(rows.len());
        let end = window.last_visible.min(rows.len());
        for (idx, row) in rows.iter().enumerate().take(end).skip(start) {
            let y = rect.y + prefix[idx];
            let h = match row {
                ThreadRow::Header(_) => header_h,
                ThreadRow::Entry(_) => row_h,
            };
            if y + h > rect.y + rect.height {
                break;
            }
            match row {
                ThreadRow::Header(label) => {
                    renderer.fill_rect(
                        Rect::new(rect.x, y, rect.width, header_h),
                        theme::surface_elevated(),
                    );
                    renderer.draw_text_raw(label, rect.x + 8.0, y + 16.0, 10.0, theme::accent());
                }
                ThreadRow::Entry(idx) => {
                    let entry = &self.entries[*idx];
                    let row = Rect::new(rect.x, y, rect.width, h);
                    if *idx == selected || entry.is_active {
                        renderer.fill_rect(row, theme::with_alpha(theme::accent(), 0.12));
                    }
                    renderer.draw_line(
                        rect.x,
                        y + row_h - 1.0,
                        rect.x + rect.width,
                        y + row_h - 1.0,
                        border,
                        1.0,
                    );
                    let title_color = if entry.is_archived { muted } else { text };
                    let title_max = ((rect.width - 200.0) / 7.0).max(1.0) as usize;
                    renderer.draw_text_raw(
                        &truncate_text(&entry.title, title_max),
                        rect.x + 10.0,
                        y + 18.0,
                        12.0,
                        title_color,
                    );

                    let mut meta_x = rect.x + rect.width - 192.0;
                    if entry.is_running_background {
                        let pulse = if crate::spring_hook::motion_gate(
                            cvkg_anim::MotionIntent::CommunicateState,
                        )
                        .suppresses_motion()
                        {
                            1.0
                        } else {
                            0.6 + 0.4 * (renderer.elapsed_time() * 1.5).sin().abs()
                        };
                        renderer.fill_rect(
                            Rect::new(meta_x, y + 10.0, 5.0 * pulse, 5.0),
                            theme::accent(),
                        );
                        renderer.draw_text_raw(
                            "running",
                            meta_x + 10.0,
                            y + 18.0,
                            10.0,
                            theme::accent(),
                        );
                        meta_x += 68.0;
                    }
                    if entry.has_unread {
                        renderer.fill_rect(Rect::new(meta_x, y + 10.0, 5.0, 5.0), theme::info());
                        renderer.draw_text_raw(
                            "unread",
                            meta_x + 10.0,
                            y + 18.0,
                            10.0,
                            theme::info(),
                        );
                        meta_x += 62.0;
                    }
                    if entry.is_archived {
                        renderer.draw_text_raw("archived", meta_x, y + 18.0, 10.0, muted);
                    }
                    if let Some(checkpoint) = &entry.checkpoint {
                        renderer.draw_text_raw(
                            &format!("#{}", truncate_text(checkpoint, 6)),
                            rect.x + 10.0,
                            y + 33.0,
                            9.0,
                            theme::success(),
                        );
                    }
                    if let Some(fork) = &entry.fork_of {
                        renderer.draw_text_raw(
                            &format!("> from {}", truncate_text(fork, 10)),
                            rect.x + 90.0,
                            y + 33.0,
                            9.0,
                            muted,
                        );
                    }
                    if *idx == selected {
                        renderer.register_a11y("option", &format!("selected {}", entry.title));
                    }
                }
            }
        }

        let key = self.state_key();
        let focus_key = self.focus_state_key();
        let count = self.entries.len();
        register_focus_gate(renderer, focus_key, rect);
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if read_bool(focus_key)
                    && let Event::KeyDown { key: k, .. } = event
                    && (k == "ArrowUp" || k == "ArrowDown")
                    && count > 0
                {
                    let current = {
                        let s = load_system_state();
                        s.get_component_state::<usize>(key)
                            .and_then(|v| v.read().ok().map(|g| *g))
                            .unwrap_or(0)
                            .min(count - 1)
                    };
                    let next = if k == "ArrowDown" {
                        (current + 1).min(count - 1)
                    } else {
                        current.saturating_sub(1)
                    };
                    update_system_state(move |s| {
                        let mut s = s.clone();
                        s.set_component_state(key, next);
                        s
                    });
                }
            }),
        );
        renderer.pop_clip_rect();
    }
}
