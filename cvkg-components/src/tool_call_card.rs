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

        renderer.fill_rounded_rect(rect, 12.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 12.0, theme::border(), 1.0);

        let padding = 16.0;
        let content_x = rect.x + padding;
        let content_w = if rect.width > padding * 2.0 {
            rect.width - padding * 2.0
        } else {
            rect.width
        };
        let mut y = rect.y + padding;

        // Header row: tool name + state badge (dot + label + border).
        let header_h = 24.0;
        let name_size = 15.0;
        let name = fit_label(renderer, &self.run.name, name_size, content_w - 150.0);
        renderer.draw_text_raw(
            &name,
            content_x,
            y + (header_h - name_size * 1.2) * 0.5,
            name_size,
            theme::text(),
        );

        let label = state_label(self.run.state);
        let badge_size = 12.0;
        let label_w = renderer.measure_text(label, badge_size).0;
        let badge_w = (label_w + 32.0).max(84.0).min(content_w);
        let badge_rect = Rect {
            x: content_x + content_w - badge_w,
            y,
            width: badge_w,
            height: header_h,
        };
        let s_color = state_color(self.run.state);
        let badge_bg = [s_color[0], s_color[1], s_color[2], 0.16];
        renderer.fill_rounded_rect(badge_rect, 12.0, badge_bg);
        renderer.stroke_rounded_rect(badge_rect, 12.0, s_color, 1.0);
        renderer.fill_rounded_rect(
            Rect {
                x: badge_rect.x + 10.0,
                y: badge_rect.y + (header_h - 6.0) * 0.5,
                width: 6.0,
                height: 6.0,
            },
            3.0,
            s_color,
        );
        renderer.draw_text_raw(
            label,
            badge_rect.x + 22.0,
            badge_rect.y + (header_h - badge_size * 1.2) * 0.5,
            badge_size,
            s_color,
        );
        y += header_h + 8.0;

        // Args summary, width-aware so it never spills past the card edge.
        let args_size = 12.0;
        renderer.draw_text_raw("Args", content_x, y, args_size, theme::text_muted());
        let summary = fit_label(renderer, &self.args_summary(), args_size, content_w - 40.0);
        renderer.draw_text_raw(&summary, content_x + 40.0, y, args_size, theme::text());
        y += args_size * 1.2 + 10.0;

        if !self.collapsed {
            if let Some(output) = &self.run.output
                && !output.is_empty()
            {
                let label_size = 12.0;
                renderer.draw_text_raw("Output", content_x, y, label_size, theme::text_muted());
                y += label_size * 1.2 + 6.0;

                let output_h = 46.0;
                let output_rect = Rect {
                    x: content_x,
                    y,
                    width: content_w,
                    height: output_h,
                };
                renderer.fill_rounded_rect(output_rect, 7.0, theme::surface());
                renderer.stroke_rounded_rect(output_rect, 7.0, theme::border(), 1.0);
                let out_size = 12.0;
                let max_chars = ((content_w - 24.0) / (out_size * 0.62)).max(8.0) as usize;
                let output_summary = truncate_summary(output, max_chars);
                renderer.draw_text_raw(
                    &output_summary,
                    content_x + 12.0,
                    y + (output_h - out_size * 1.2) * 0.5,
                    out_size,
                    theme::text(),
                );
                y += output_h + 10.0;
            }

            if let Some(exit_code) = self.run.exit_code {
                let exit_text = format!("Exit code: {exit_code}");
                let exit_color = if exit_code == 0 {
                    theme::success()
                } else {
                    theme::error_color()
                };
                let exit_size = 12.0;
                renderer.draw_text_raw(&exit_text, content_x, y, exit_size, exit_color);
                y += exit_size * 1.2 + 6.0;
            }
        }

        // Register a click handler over the whole card for toggle callbacks.
        if let Some(on_toggle) = &self.on_toggle {
            let on_toggle = on_toggle.clone();
            let next = !self.collapsed;
            let hit = crate::to_world(renderer, rect);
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

    fn intrinsic_size(
        &self,
        _renderer: &mut dyn Renderer,
        proposal: cvkg_core::layout::SizeProposal,
    ) -> Size {
        let width = proposal.width.unwrap_or(420.0);
        // Mirrors the render cursor: top pad + header + gap + args line + gap
        // + optional output block + optional exit line + bottom pad.
        let mut height = 16.0 + 24.0 + 8.0 + 12.0 * 1.2 + 10.0 + 16.0;
        if !self.collapsed {
            if self
                .run
                .output
                .as_ref()
                .is_some_and(|output| !output.is_empty())
            {
                height += 12.0 * 1.2 + 6.0 + 46.0 + 10.0;
            }
            if self.run.exit_code.is_some() {
                height += 12.0 * 1.2 + 6.0;
            }
        }
        Size { width, height }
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
