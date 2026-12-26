//! Thread / session switcher with branch grouping, fork metadata, checkpoints,
//! background-run and unread indicators.
//!
//! `group_by_branch` preserves first-seen group order and entry order within
//! each group. [`View::render`] flattens that grouping into branch headers
//! (24px) followed by their entry rows, virtualized with
//! `compute_virtual_list_window`. `selected` indexes the flattened **entry**
//! order (branch headers are skipped by ArrowUp/ArrowDown), and the current
//! selection persists in CVKG system state.

use crate::theme;
use cvkg_core::virtual_list::compute_virtual_list_window;
use cvkg_core::{
    AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, is_reduced_motion,
    load_system_state, update_system_state,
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

/// Truncate `text` to `max_chars` Unicode scalar values, appending `"…"`.
fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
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
        enum Row {
            Header(String),
            Entry(usize),
        }
        let mut rows: Vec<Row> = Vec::new();
        for (branch, indices) in &groups {
            rows.push(Row::Header(
                branch.clone().unwrap_or_else(|| "Ungrouped".into()),
            ));
            for &i in indices {
                rows.push(Row::Entry(i));
            }
        }

        renderer.push_clip_rect(rect);
        renderer.set_aria_role("listbox");
        // Assign exact cumulative positions so branch headers are 24px while
        // entry rows keep `row_height`; the virtual window bounds iteration.
        let mut positioned: Vec<(f32, f32, &Row)> = Vec::with_capacity(rows.len());
        let mut cursor = rect.y;
        for row in &rows {
            let h = match row {
                Row::Header(_) => header_h,
                Row::Entry(_) => row_h,
            };
            positioned.push((cursor, h, row));
            cursor += h;
        }
        let window = compute_virtual_list_window(
            rows.len(),
            row_h,
            0.0,
            (rect.height + groups.len() as f32 * header_h).max(rect.height),
            2,
        );
        let start = window.first_visible.min(positioned.len());
        let end = window.last_visible.min(positioned.len());
        for &(y, h, row) in &positioned[start..end] {
            if y >= rect.y + rect.height {
                break;
            }
            match row {
                Row::Header(label) => {
                    renderer.fill_rect(
                        Rect::new(rect.x, y, rect.width, header_h),
                        theme::surface_elevated(),
                    );
                    renderer.draw_text_raw(label, rect.x + 8.0, y + 16.0, 10.0, theme::accent());
                }
                Row::Entry(idx) => {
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
                        &truncate(&entry.title, title_max),
                        rect.x + 10.0,
                        y + 18.0,
                        12.0,
                        title_color,
                    );

                    let mut meta_x = rect.x + rect.width - 192.0;
                    if entry.is_running_background {
                        let pulse = if is_reduced_motion() {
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
                            &format!("#{}", truncate(checkpoint, 6)),
                            rect.x + 10.0,
                            y + 33.0,
                            9.0,
                            theme::success(),
                        );
                    }
                    if let Some(fork) = &entry.fork_of {
                        renderer.draw_text_raw(
                            &format!("> from {}", truncate(fork, 10)),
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
        let count = self.entries.len();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if let Event::KeyDown { key: k, .. } = event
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
