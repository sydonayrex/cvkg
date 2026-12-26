//! Streaming message bubble with copy, retry, and branch actions.
//!
//! Hover reveals an action bar with three explicitly labeled clickable regions
//! (`Copy`, `Retry`, `Branch`); copy passes the plain message text to `on_copy`
//! without touching the OS clipboard, so hosts own clipboard and persistence
//! policy. Retry and branch are inert while the bubble is still streaming.
//! `aria-live="polite"` announces streaming updates; a caret + shimmer tail
//! indicates active generation without relying on color alone.

use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, is_reduced_motion};
use std::sync::Arc;

/// Lifecycle state of a streamed assistant message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleState {
    /// Waiting for a generation slot.
    Queued,
    /// Tokens are still arriving.
    Streaming,
    /// Generation finished normally.
    Complete,
    /// Generation was interrupted by the user.
    Interrupted,
    /// Generation failed.
    Error,
}

/// Host-owned callbacks for bubble actions.
#[derive(Clone, Default)]
pub struct BubbleActions {
    /// Receives the plain message text on Copy.
    pub on_copy: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Invoked on Retry when not streaming.
    pub on_retry: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Invoked on Branch when not streaming.
    pub on_branch: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl std::fmt::Debug for BubbleActions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BubbleActions")
            .field("on_copy", &self.on_copy.is_some())
            .field("on_retry", &self.on_retry.is_some())
            .field("on_branch", &self.on_branch.is_some())
            .finish()
    }
}

/// Agent message bubble with streaming affordance and hover action bar.
#[derive(Debug, Clone)]
pub struct StreamingMessageBubble {
    /// Plain message text.
    pub text: String,
    /// Role label (e.g. `"assistant"`).
    pub role: String,
    /// Current streaming lifecycle state.
    pub state: BubbleState,
    /// Host callbacks for Copy/Retry/Branch.
    pub actions: BubbleActions,
    /// Show the action bar on hover.
    pub is_hovered: bool,
}

impl StreamingMessageBubble {
    /// Replace the action callbacks.
    pub fn actions(mut self, actions: BubbleActions) -> Self {
        self.actions = actions;
        self
    }

    /// Set the streaming state.
    pub fn state(mut self, state: BubbleState) -> Self {
        self.state = state;
        self
    }

    /// Set the hovered state controlling action-bar visibility.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.is_hovered = hovered;
        self
    }

    /// Non-color state indicator label.
    fn state_label(&self) -> &'static str {
        match self.state {
            BubbleState::Queued => "queued",
            BubbleState::Streaming => "streaming",
            BubbleState::Complete => "complete",
            BubbleState::Interrupted => "interrupted",
            BubbleState::Error => "error",
        }
    }
}

impl View for StreamingMessageBubble {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        let mut props = AriaProperties::new(AriaRole::Status, format!("{} message", self.role))
            .value(format!("{}: {}", self.state_label(), self.text));
        props.live = Some("polite".into());
        Some(props)
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let text = theme::text();
        let muted = theme::text_muted();
        let border = theme::border_strong();
        let body_h = (rect.height - 26.0).max(32.0);
        let body = Rect::new(rect.x, rect.y, rect.width, body_h);

        renderer.push_clip_rect(rect);
        renderer.fill_rect(body, theme::surface_elevated());
        renderer.draw_line(
            body.x,
            body.y,
            body.x,
            body.y + body.height,
            theme::accent(),
            2.0,
        );
        renderer.draw_text_raw(
            &self.role,
            rect.x + 10.0,
            rect.y + 16.0,
            11.0,
            theme::accent(),
        );
        renderer.draw_text_raw(
            self.state_label(),
            rect.x + rect.width - 76.0,
            rect.y + 16.0,
            10.0,
            muted,
        );

        let max_chars = ((rect.width - 28.0) / 7.2).max(1.0) as usize;
        let shown: String = self.text.chars().take(max_chars).collect();
        renderer.draw_text_raw(&shown, rect.x + 10.0, rect.y + 40.0, 13.0, text);

        if matches!(self.state, BubbleState::Streaming) {
            let tail_x = rect.x + 10.0 + shown.chars().count() as f32 * 7.2;
            // A visible caret plus the "streaming" label marks active generation.
            let blink = if is_reduced_motion() {
                1.0
            } else {
                (renderer.elapsed_time() * 2.0).fract()
            };
            if blink > 0.25 {
                renderer.fill_rect(Rect::new(tail_x, rect.y + 27.0, 2.0, 14.0), theme::accent());
            }
        }

        if self.is_hovered {
            let bar_y = rect.y + rect.height - 26.0;
            renderer.draw_line(rect.x, bar_y, rect.x + rect.width, bar_y, border, 1.0);
            let buttons = [
                ("Copy", 8.0, 48.0),
                ("Retry", 64.0, 56.0),
                ("Branch", 128.0, 64.0),
            ];
            let streaming = self.state == BubbleState::Streaming;
            let plain_text = self.text.clone();
            let on_copy = self.actions.on_copy.clone();
            let on_retry = self.actions.on_retry.clone();
            let on_branch = self.actions.on_branch.clone();
            for (label, dx, w) in buttons {
                let b_rect = Rect::new(rect.x + dx, bar_y + 4.0, w, 18.0);
                let enabled = label != "Retry" && label != "Branch" || !streaming;
                renderer.fill_rect(b_rect, theme::with_alpha(theme::accent(), 0.10));
                renderer.draw_text_raw(
                    label,
                    b_rect.x + 5.0,
                    b_rect.y + 13.0,
                    10.0,
                    if enabled { text } else { muted },
                );
                let cb_copy = if label == "Copy" {
                    on_copy.clone()
                } else {
                    None
                };
                let cb_retry = if label == "Retry" && enabled {
                    on_retry.clone()
                } else {
                    None
                };
                let cb_branch = if label == "Branch" && enabled {
                    on_branch.clone()
                } else {
                    None
                };
                let txt = plain_text.clone();
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event: Event| {
                        if let Event::PointerDown { x, y, .. } = event
                            && b_rect.contains(x, y)
                        {
                            if let Some(cb) = &cb_copy {
                                cb(txt.clone());
                            }
                            if let Some(cb) = &cb_retry {
                                cb();
                            }
                            if let Some(cb) = &cb_branch {
                                cb();
                            }
                        }
                    }),
                );
            }
        }
        renderer.pop_clip_rect();
    }
}
