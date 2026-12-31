//! Thinking / reasoning accordion with collapsed summary and expandable detail.
//!
//! Exposes `aria-expanded` on its button semantics, a non-color state indicator
//! (shimmer bar + `"thinking"` text while running, check/error glyph and text
//! otherwise), tabular elapsed time, and `Enter`/`Space` keyboard toggling backed
//! by persistent CVKG system state.

use crate::ide_extras::interaction::{read_bool, register_focus_gate};
use crate::ide_project_panel::truncate_text;
use crate::theme;
use cvkg_core::{
    AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, load_system_state,
    update_system_state,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Lifecycle of a reasoning / thinking trace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReasoningState {
    /// Still producing reasoning steps.
    Thinking,
    /// Reasoning finished successfully.
    Complete,
    /// Reasoning terminated with an error.
    Failed,
}

/// One expandable reasoning step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReasoningStep {
    /// Short step label.
    pub label: String,
    /// Detailed step description.
    pub detail: String,
}

/// Collapsed summary + expandable detail view for agent reasoning.
#[derive(Debug, Clone)]
pub struct ReasoningAccordion {
    /// One-line summary shown in the collapsed header.
    pub summary: String,
    /// Ordered reasoning steps shown when expanded.
    pub steps: Vec<ReasoningStep>,
    /// Current reasoning state.
    pub state: ReasoningState,
    /// Elapsed duration in milliseconds.
    pub elapsed_ms: u64,
    /// Forced expanded state; when false, persistent system state is consulted.
    pub expanded: bool,
}

impl ReasoningAccordion {
    /// Stable state key derived from the summary so toggles persist per trace.
    fn state_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.summary.hash(&mut hasher);
        hasher.finish()
    }

    /// Resolve whether the accordion is currently expanded.
    fn is_expanded(&self) -> bool {
        self.expanded || read_reasoning_state(self.state_key())
    }

    /// Non-color state glyph and label.
    fn state_cue(&self) -> (&'static str, &'static str, [f32; 4]) {
        match self.state {
            ReasoningState::Thinking => ("⋯", "thinking", theme::accent()),
            ReasoningState::Complete => ("✓", "done", theme::success()),
            ReasoningState::Failed => ("✗", "failed", theme::error_color()),
        }
    }
}

/// Format `ms` as `"840ms"` or `"1.2s"` with compact tabular digits.
pub fn fmt_elapsed(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.1}s", ms as f32 / 1000.0)
    }
}

/// Read the persistent expanded flag for `id`.
fn read_reasoning_state(id: u64) -> bool {
    let s = load_system_state();
    s.get_component_state::<bool>(id)
        .and_then(|v| v.read().ok().map(|g| *g))
        .unwrap_or(false)
}

/// Flip the persistent expanded flag for `id`, returning the new value.
fn flip_reasoning_state(id: u64) -> bool {
    let current = read_reasoning_state(id);
    let next = !current;
    update_system_state(move |s| {
        let mut s = s.clone();
        s.set_component_state(id, next);
        s
    });
    next
}

/// Toggle the persisted expanded state keyed by `id`, returning the new state.
///
/// The renderer parameter is retained as part of the component's public seam so
/// hosts can call this from pointer/keyboard dispatch sites alongside rendering.
pub fn toggle_reasoning(_renderer: &mut dyn Renderer, id: u64) -> bool {
    flip_reasoning_state(id)
}

impl View for ReasoningAccordion {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Button, self.summary.clone())
                .expanded(self.is_expanded()),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let expanded = self.is_expanded();
        let header_h: f32 = 38.0;
        let header = Rect::new(rect.x, rect.y, rect.width, header_h.min(rect.height));
        let header_world = header.offset(world_origin.x, world_origin.y);
        let text = theme::text();
        let muted = theme::text_muted();
        let border = theme::border_strong();
        let (glyph, state_label, state_color) = self.state_cue();

        renderer.push_clip_rect(rect);
        renderer.fill_rect(header, theme::surface_elevated());
        renderer.draw_line(
            rect.x,
            rect.y + header.height - 1.0,
            rect.x + rect.width,
            rect.y + header.height - 1.0,
            border,
            1.0,
        );
        let chevron = if expanded { "v" } else { ">" };
        renderer.draw_text_raw(chevron, rect.x + 8.0, rect.y + 21.0, 12.0, theme::accent());
        renderer.draw_text_raw(&self.summary, rect.x + 28.0, rect.y + 21.0, 13.0, text);

        let elapsed = fmt_elapsed(self.elapsed_ms);
        let elapsed_x = (rect.x + rect.width - 136.0).max(rect.x + 160.0);
        renderer.draw_text_raw(&elapsed, elapsed_x, rect.y + 21.0, 12.0, muted);
        renderer.draw_text_raw(glyph, elapsed_x + 54.0, rect.y + 21.0, 12.0, state_color);
        renderer.draw_text_raw(
            state_label,
            elapsed_x + 70.0,
            rect.y + 21.0,
            11.0,
            state_color,
        );

        if matches!(self.state, ReasoningState::Thinking) {
            // Shimmer bar sweeps with elapsed_time unless reduced motion is active;
            // the "thinking" label above is the non-color cue.
            let bar_rect = Rect::new(
                rect.x + 26.0,
                rect.y + header_h - 4.0,
                (rect.width - 180.0).max(20.0),
                2.0,
            );
            renderer.fill_rect(bar_rect, theme::border());
            let sweep =
                if crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
                    .suppresses_motion()
                {
                    0.0
                } else {
                    (renderer.elapsed_time() * 0.35).fract()
                };
            let w = (bar_rect.width * 0.25).max(12.0);
            let sx = bar_rect.x + sweep * (bar_rect.width - w);
            renderer.fill_rect(Rect::new(sx, bar_rect.y, w, 2.0), theme::accent());
        }

        let key = self.state_key();
        let focus_key = {
            let mut h = DefaultHasher::new();
            "reasoning_focus".hash(&mut h);
            key.hash(&mut h);
            h.finish()
        };
        register_focus_gate(renderer, focus_key, rect);
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if read_bool(focus_key)
                    && let Event::KeyDown { key: k, .. } = event
                    && (k == "Enter" || k == " " || k == "Space")
                {
                    flip_reasoning_state(key);
                }
            }),
        );
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                if let Event::PointerClick { x, y, .. } = event
                    && header_world.contains(x, y)
                {
                    flip_reasoning_state(key);
                }
            }),
        );

        if expanded {
            let mut y = rect.y + header_h + 6.0;
            let row_h = 22.0;
            for step in &self.steps {
                if y + row_h > rect.y + rect.height {
                    break;
                }
                renderer.draw_text_raw("•", rect.x + 12.0, y + 15.0, 11.0, theme::accent());
                renderer.draw_text_raw(&step.label, rect.x + 26.0, y + 15.0, 11.0, text);
                let detail_x = rect.x + 132.0;
                if detail_x < rect.x + rect.width - 20.0 {
                    let max_chars = ((rect.x + rect.width - detail_x) / 6.5).max(1.0) as usize;
                    renderer.draw_text_raw(
                        &truncate_text(&step.detail, max_chars),
                        detail_x,
                        y + 15.0,
                        11.0,
                        muted,
                    );
                }
                y += row_h;
            }
        }
        renderer.pop_clip_rect();
    }
}
