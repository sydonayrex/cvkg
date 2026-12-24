//! Tool call card component for agent tool invocations.
//!
//! Renders a compact card showing the tool name, a typed state badge, an
//! arguments summary, and (when expanded) output / exit code details. The card
//! is a design-system component: it uses theme tokens only and carries no
//! stringly-typed status fields.

use std::sync::Arc;

use cvkg_core::{Event, Never, Rect, Renderer, Size, View};

use crate::agent_run::{ToolRun, ToolRunState};
use crate::theme;

fn state_label(state: ToolRunState) -> &'static str {
    match state {
        ToolRunState::Queued => "Queued",
        ToolRunState::Running => "Running",
        ToolRunState::WaitingApproval => "Waiting approval",
        ToolRunState::Succeeded => "Succeeded",
        ToolRunState::Failed => "Failed",
        ToolRunState::Cancelled => "Cancelled",
    }
}

fn state_color(state: ToolRunState) -> [f32; 4] {
    match state {
        ToolRunState::Queued => theme::text_muted(),
        ToolRunState::Running => theme::accent(),
        ToolRunState::WaitingApproval => theme::warning(),
        ToolRunState::Succeeded => theme::success(),
        ToolRunState::Failed => theme::error_color(),
        ToolRunState::Cancelled => theme::text_muted(),
    }
}

fn truncate_summary(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}...")
    } else {
        taken
    }
}

/// A card that presents a [`ToolRun`] with a collapsible details section.
///
/// The card always shows the tool name, a typed state badge, and an arguments
/// summary. When not collapsed, it also shows output and exit code when present.
#[derive(Clone)]
pub struct ToolCallCard {
    run: ToolRun,
    collapsed: bool,
    on_toggle: Option<Arc<dyn Fn(bool) + Send + Sync>>,
}

impl ToolCallCard {
    /// Create a new tool call card for the given run.
    pub fn new(run: ToolRun) -> Self {
        Self {
            run,
            collapsed: false,
            on_toggle: None,
        }
    }

    /// Set the collapsed state.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Attach a callback invoked when the card is toggled.
    ///
    /// The callback receives the new collapsed state.
    pub fn on_toggle(mut self, f: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.on_toggle = Some(Arc::new(f));
        self
    }

    /// Returns a reference to the underlying tool run.
    pub fn run(&self) -> &ToolRun {
        &self.run
    }

    /// Returns whether the card is collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Emit a toggle to the configured callback, if any.
    pub fn emit_toggle(&self) {
        if let Some(callback) = &self.on_toggle {
            callback(!self.collapsed);
        }
    }

    fn args_summary(&self) -> String {
        truncate_summary(&self.run.args_text(), 72)
    }
}

impl View for ToolCallCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ToolCallCard");

        renderer.fill_rounded_rect(rect, 10.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 10.0, theme::border(), 1.0);

        let padding = 16.0;
        let content_x = rect.x + padding;
        let content_w = if rect.width > padding * 2.0 {
            rect.width - padding * 2.0
        } else {
            rect.width
        };
        let mut y = rect.y + padding;

        // Header row: tool name + state badge.
        renderer.draw_text_raw(&self.run.name, content_x, y + 16.0, 15.0, theme::text());

        let label = state_label(self.run.state);
        let badge_w = (label.chars().count() as f32 * 7.0 + 16.0).max(64.0);
        let badge_x = (content_x + content_w - badge_w).max(content_x);
        let badge_rect = Rect {
            x: badge_x,
            y,
            width: badge_w,
            height: 22.0,
        };
        let s_color = state_color(self.run.state);
        let badge_bg = [s_color[0], s_color[1], s_color[2], 0.18];
        renderer.fill_rounded_rect(badge_rect, 6.0, badge_bg);
        renderer.stroke_rounded_rect(badge_rect, 6.0, s_color, 1.0);
        renderer.draw_text_raw(label, badge_x + 8.0, y + 15.0, 12.0, s_color);
        y += 30.0;

        // Args summary.
        let summary = self.args_summary();
        renderer.draw_text_raw(
            "Args:",
            content_x,
            y + 13.0,
            12.0,
            theme::text_muted(),
        );
        renderer.draw_text_raw(&summary, content_x + 42.0, y + 13.0, 12.0, theme::text());
        y += 22.0;

        if !self.collapsed {
            if let Some(output) = &self.run.output {
                if !output.is_empty() {
                    renderer.draw_text_raw(
                        "Output:",
                        content_x,
                        y + 13.0,
                        12.0,
                        theme::text_muted(),
                    );
                    y += 18.0;
                    let output_h = 44.0;
                    let output_rect = Rect {
                        x: content_x,
                        y,
                        width: content_w,
                        height: output_h,
                    };
                    renderer.fill_rounded_rect(output_rect, 6.0, theme::surface());
                    renderer.stroke_rounded_rect(output_rect, 6.0, theme::border(), 1.0);
                    let output_summary = truncate_summary(output, 120);
                    renderer.draw_text_raw(
                        &output_summary,
                        content_x + 10.0,
                        y + 20.0,
                        12.0,
                        theme::text(),
                    );
                    y += output_h + 8.0;
                }
            }

            if let Some(exit_code) = self.run.exit_code {
                let exit_text = format!("Exit code: {exit_code}");
                let exit_color = if exit_code == 0 {
                    theme::success()
                } else {
                    theme::error_color()
                };
                renderer.draw_text_raw(&exit_text, content_x, y + 13.0, 12.0, exit_color);
                y += 20.0;
            }
        }

        // Register a click handler over the whole card for toggle callbacks.
        if let Some(on_toggle) = &self.on_toggle {
            let on_toggle = on_toggle.clone();
            let next = !self.collapsed;
            let hit = rect;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && hit.contains(x, y)
                    {
                        on_toggle(next);
                    }
                }),
            );
        }

        let _ = y;
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: cvkg_core::layout::SizeProposal) -> Size {
        let width = proposal.width.unwrap_or(420.0);
        let mut height = 16.0 + 30.0 + 22.0 + 16.0;
        if !self.collapsed {
            if self
                .run
                .output
                .as_ref()
                .is_some_and(|output| !output.is_empty())
            {
                height += 18.0 + 44.0 + 8.0;
            }
            if self.run.exit_code.is_some() {
                height += 20.0;
            }
        }
        Size { width, height }
    }
}
