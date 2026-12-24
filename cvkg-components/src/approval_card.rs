//! Approval card component for agent action approval requests.
//!
//! Renders a compact card showing the request details (title, reason, optional
//! command preview, risk label) and three decision actions. The card is a
//! design-system component: it uses theme tokens only and carries no
//! stringly-typed status fields.

use std::sync::Arc;

use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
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

        // Title.
        renderer.draw_text_raw(
            &self.request.title,
            content_x,
            y + 16.0,
            16.0,
            theme::text(),
        );
        y += 28.0;

        // Risk label badge.
        let risk = risk_label(self.request.risk);
        let risk_w = (risk.chars().count() as f32 * 7.5 + 16.0).max(72.0);
        let risk_rect = Rect {
            x: content_x,
            y,
            width: risk_w,
            height: 22.0,
        };
        let r_color = risk_color(self.request.risk);
        let badge_bg = [r_color[0], r_color[1], r_color[2], 0.18];
        renderer.fill_rounded_rect(risk_rect, 6.0, badge_bg);
        renderer.stroke_rounded_rect(risk_rect, 6.0, r_color, 1.0);
        renderer.draw_text_raw(risk, content_x + 8.0, y + 15.0, 12.0, r_color);
        y += 32.0;

        // Reason.
        renderer.draw_text_raw(
            &self.request.reason,
            content_x,
            y + 14.0,
            13.0,
            theme::text_muted(),
        );
        y += 24.0;

        // Command preview (optional).
        if let Some(command) = &self.request.command_preview {
            let preview_label = "Command:";
            renderer.draw_text_raw(
                preview_label,
                content_x,
                y + 13.0,
                12.0,
                theme::text_muted(),
            );
            y += 18.0;

            let preview_h = 30.0;
            let preview_rect = Rect {
                x: content_x,
                y,
                width: content_w,
                height: preview_h,
            };
            renderer.fill_rounded_rect(preview_rect, 6.0, theme::surface());
            renderer.stroke_rounded_rect(preview_rect, 6.0, theme::border(), 1.0);
            renderer.draw_text_raw(command, content_x + 10.0, y + 20.0, 13.0, theme::text());
            y += preview_h + 10.0;
        } else {
            y += 4.0;
        }

        // Action buttons.
        let button_h = 32.0;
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
            renderer.fill_rounded_rect(button_rect, 8.0, fill);
            let label = decision.label();
            let label_x = bx + 12.0;
            renderer.draw_text_raw(label, label_x, y + 20.0, 13.0, theme::chat_text_user());
            if let Some(on_decision) = &self.on_decision {
                let on_decision = on_decision.clone();
                let hit = button_rect;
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
        let mut height = 16.0 + 28.0 + 32.0 + 24.0 + 16.0 + 32.0 + 16.0;
        if self.request.command_preview.is_some() {
            height += 18.0 + 30.0 + 10.0;
        }
        Size { width, height }
    }
}
