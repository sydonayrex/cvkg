//! Approval card component for agent action approval requests.
//!
//! Renders a compact card showing the request details (title, reason, optional
//! command preview, risk label) and three decision actions. The card is a
//! design-system component: it uses theme tokens only and carries no
//! stringly-typed status fields.

use std::sync::Arc;

use cvkg_core::layout::SizeProposal;
use cvkg_core::{Event, Never, Rect, Renderer, Size, View};

use crate::agent_run::{ApprovalRequest, RiskLevel};
use crate::theme;

/// A user decision for an [`ApprovalRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApprovalDecision {
    /// Allow the requested action once.
    AllowOnce,
    /// Allow the requested action and remember the choice.
    AllowAlways,
    /// Deny the requested action.
    Deny,
}

impl ApprovalDecision {
    /// Human-readable label used for rendering.
    pub fn label(self) -> &'static str {
        match self {
            Self::AllowOnce => "Allow once",
            Self::AllowAlways => "Always allow",
            Self::Deny => "Deny",
        }
    }
}

fn risk_label(risk: RiskLevel) -> &'static str {
    match risk {
        RiskLevel::Low => "Low risk",
        RiskLevel::Medium => "Medium risk",
        RiskLevel::High => "High risk",
    }
}

fn risk_color(risk: RiskLevel) -> [f32; 4] {
    match risk {
        RiskLevel::Low => theme::success(),
        RiskLevel::Medium => theme::warning(),
        RiskLevel::High => theme::error_color(),
    }
}

/// A card that presents an [`ApprovalRequest`] and offers decision actions.
///
/// The card exposes the request and the available decisions for inspection, and
/// accepts an optional decision callback via [`ApprovalCard::on_decision`].
#[derive(Clone)]
pub struct ApprovalCard {
    request: ApprovalRequest,
    on_decision: Option<Arc<dyn Fn(ApprovalDecision) + Send + Sync>>,
}

impl ApprovalCard {
    /// Create a new approval card for the given request.
    pub fn new(request: ApprovalRequest) -> Self {
        Self {
            request,
            on_decision: None,
        }
    }

    /// Attach a callback invoked when a decision is made.
    pub fn on_decision(mut self, f: impl Fn(ApprovalDecision) + Send + Sync + 'static) -> Self {
        self.on_decision = Some(Arc::new(f));
        self
    }

    /// Returns a reference to the underlying request.
    pub fn request(&self) -> &ApprovalRequest {
        &self.request
    }

    /// Returns the decision options in display order.
    pub fn decision_options(&self) -> Vec<ApprovalDecision> {
        vec![
            ApprovalDecision::AllowOnce,
            ApprovalDecision::AllowAlways,
            ApprovalDecision::Deny,
        ]
    }

    /// Emit a decision to the configured callback, if any.
    pub fn emit_decision(&self, decision: ApprovalDecision) {
        if let Some(callback) = &self.on_decision {
            callback(decision);
        }
    }

    fn decision_fill(&self, decision: ApprovalDecision) -> [f32; 4] {
        match decision {
            ApprovalDecision::AllowOnce => theme::accent(),
            ApprovalDecision::AllowAlways => theme::success(),
            ApprovalDecision::Deny => theme::error_color(),
        }
    }
}

impl View for ApprovalCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ApprovalCard");

        // Card container.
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

        // Title.
        let title_size = 16.0;
        let title = fit_label(renderer, &self.request.title, title_size, content_w);
        renderer.draw_text_raw(&title, content_x, y, title_size, theme::text());
        y += title_size * 1.2 + 7.0;

        // Risk badge: colored dot + text label + border (not color-only).
        let risk = risk_label(self.request.risk);
        let risk_size = 12.0;
        let risk_w = (renderer.measure_text(risk, risk_size).0 + 32.0).max(84.0);
        let risk_rect = Rect {
            x: content_x,
            y,
            width: risk_w,
            height: 22.0,
        };
        let r_color = risk_color(self.request.risk);
        let badge_bg = [r_color[0], r_color[1], r_color[2], 0.16];
        renderer.fill_rounded_rect(risk_rect, 8.0, badge_bg);
        renderer.stroke_rounded_rect(risk_rect, 8.0, r_color, 1.0);
        renderer.fill_rounded_rect(
            Rect {
                x: risk_rect.x + 10.0,
                y: risk_rect.y + 8.0,
                width: 6.0,
                height: 6.0,
            },
            3.0,
            r_color,
        );
        renderer.draw_text_raw(
            risk,
            risk_rect.x + 22.0,
            risk_rect.y + (risk_rect.height - risk_size * 1.2) * 0.5,
            risk_size,
            r_color,
        );
        y += 22.0 + 12.0;

        // Reason.
        let reason_size = 13.0;
        let reason = fit_label(renderer, &self.request.reason, reason_size, content_w);
        renderer.draw_text_raw(&reason, content_x, y, reason_size, theme::text_muted());
        y += reason_size * 1.2 + 12.0;

        // Command preview (optional).
        if let Some(command) = &self.request.command_preview {
            let label_size = 12.0;
            renderer.draw_text_raw("Command", content_x, y, label_size, theme::text_muted());
            y += label_size * 1.2 + 5.0;

            let preview_h = 32.0;
            let preview_rect = Rect {
                x: content_x,
                y,
                width: content_w,
                height: preview_h,
            };
            renderer.fill_rounded_rect(preview_rect, 7.0, theme::surface());
            renderer.stroke_rounded_rect(preview_rect, 7.0, theme::border(), 1.0);
            let cmd_size = 13.0;
            let cmd = fit_label(renderer, command, cmd_size, preview_rect.width - 24.0);
            renderer.draw_text_raw(
                &cmd,
                content_x + 12.0,
                y + (preview_h - cmd_size * 1.2) * 0.5,
                cmd_size,
                theme::text(),
            );
            y += preview_h + 12.0;
        }

        // Action buttons: equal width, centered labels, typed decisions.
        let button_h = 34.0;
        let gap = 10.0;
        let options = self.decision_options();
        let count = options.len() as f32;
        let total_gap = gap * (count - 1.0).max(0.0);
        let button_w = if content_w > total_gap {
            ((content_w - total_gap) / count).max(72.0)
        } else {
            72.0
        };

        for (index, decision) in options.iter().enumerate() {
            let bx = content_x + index as f32 * (button_w + gap);
            let button_rect = Rect {
                x: bx,
                y,
                width: button_w,
                height: button_h,
            };
            let fill = self.decision_fill(*decision);
            renderer.fill_rounded_rect(button_rect, 10.0, fill);
            let label = decision.label();
            let label_size = 13.0;
            let label_w = renderer
                .measure_text(label, label_size)
                .0
                .min(button_w - 12.0);
            let label_x = bx + (button_w - label_w).max(0.0) * 0.5;
            renderer.draw_text_raw(
                label,
                label_x,
                y + (button_h - label_size * 1.2) * 0.5,
                label_size,
                theme::chat_text_user(),
            );
            if let Some(on_decision) = &self.on_decision {
                let on_decision = on_decision.clone();
                let hit = crate::to_world(renderer, button_rect);
                let decision = *decision;
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && hit.contains(x, y)
                        {
                            on_decision(decision);
                        }
                    }),
                );
            }
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let width = proposal.width.unwrap_or(420.0);
        let mut height = 16.0 + 16.0 * 1.2 + 7.0 + 22.0 + 12.0 + 13.0 * 1.2 + 12.0 + 34.0 + 16.0;
        if self.request.command_preview.is_some() {
            height += 12.0 * 1.2 + 5.0 + 32.0 + 12.0;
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
