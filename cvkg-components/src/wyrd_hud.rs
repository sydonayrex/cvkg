//! Precision telemetry HUD bound to a typed agent run state.

use crate::agent_run::AgentRunState;
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, View};

/// Injectable palette for [`WyrdHUD`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct HudPalette {
    pub surface: [f32; 4],
    pub grid: [f32; 4],
    pub bracket: [f32; 4],
    pub header: [f32; 4],
    pub key: [f32; 4],
    pub value: [f32; 4],
    pub status: [f32; 4],
    pub error: [f32; 4],
}

impl Default for HudPalette {
    fn default() -> Self {
        Self {
            surface: theme::surface(),
            grid: theme::with_alpha(theme::accent(), 0.12),
            bracket: theme::focus_ring(),
            header: theme::warning(),
            key: theme::text_muted(),
            value: theme::text(),
            status: theme::accent(),
            error: theme::error_color(),
        }
    }
}

impl HudPalette {
    /// Override the HUD surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the grid line color.
    pub fn with_grid(mut self, c: [f32; 4]) -> Self {
        self.grid = c;
        self
    }
    /// Override the corner bracket color.
    pub fn with_bracket(mut self, c: [f32; 4]) -> Self {
        self.bracket = c;
        self
    }
    /// Override the header color.
    pub fn with_header(mut self, c: [f32; 4]) -> Self {
        self.header = c;
        self
    }
    /// Override the key label color.
    pub fn with_key(mut self, c: [f32; 4]) -> Self {
        self.key = c;
        self
    }
    /// Override the value text color.
    pub fn with_value(mut self, c: [f32; 4]) -> Self {
        self.value = c;
        self
    }
    /// Override the status color.
    pub fn with_status(mut self, c: [f32; 4]) -> Self {
        self.status = c;
        self
    }
    /// Override the error color.
    pub fn with_error(mut self, c: [f32; 4]) -> Self {
        self.error = c;
        self
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// A high-fidelity tactical readout for GPU, agent and session telemetry.
///
/// Bind `run_state` to display a non-color text state cue alongside key/value
/// rows. `rage_mode` amplifies the scan-bar glitch; when reduced motion is
/// active the scan bar and glitch snap to a static position.
#[doc(alias = "HUD")]
pub struct WyrdHUD {
    pub title: String,
    pub values: Vec<(String, String)>,
    pub rage_mode: bool,
    pub run_state: AgentRunState,
    pub palette: Option<HudPalette>,
}

impl WyrdHUD {
    /// Create a HUD with the given title and label/value pairs.
    pub fn new(title: impl Into<String>, values: Vec<(String, String)>) -> Self {
        Self {
            title: title.into(),
            values,
            rage_mode: false,
            run_state: AgentRunState::Idle,
            palette: None,
        }
    }

    /// Enable amplified glitch and error-tinted corners.
    pub fn with_rage(mut self, enabled: bool) -> Self {
        self.rage_mode = enabled;
        self
    }

    /// Bind the HUD to a typed agent lifecycle state.
    pub fn run_state(mut self, state: AgentRunState) -> Self {
        self.run_state = state;
        self
    }

    /// Override the HUD palette.
    pub fn palette(mut self, palette: HudPalette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Non-color status label corresponding to `run_state`.
    pub fn status_label(&self) -> &'static str {
        match self.run_state {
            AgentRunState::Idle => "idle",
            AgentRunState::Thinking => "thinking",
            AgentRunState::Streaming => "streaming",
            AgentRunState::ToolRunning => "tool running",
            AgentRunState::WaitingApproval => "awaiting approval",
            AgentRunState::Done => "done",
            AgentRunState::Error => "error",
            AgentRunState::Cancelled => "cancelled",
        }
    }
}

impl View for WyrdHUD {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "WyrdHUD");
        let p = self.palette.clone().unwrap_or_default();
        let reduced = crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion();
        let t = if reduced {
            0.0
        } else {
            renderer.elapsed_time()
        };

        renderer.fill_rect(rect, p.surface);
        let step = 20.0;
        let mut x = rect.x;
        while x < rect.x + rect.width {
            renderer.draw_line(x, rect.y, x, rect.y + rect.height, p.grid, 0.5);
            x += step;
        }

        let b = 15.0;
        let c = p.bracket;
        renderer.draw_line(rect.x, rect.y, rect.x + b, rect.y, c, 1.0);
        renderer.draw_line(rect.x, rect.y, rect.x, rect.y + b, c, 1.0);
        renderer.draw_line(
            rect.x + rect.width - b,
            rect.y + rect.height,
            rect.x + rect.width,
            rect.y + rect.height,
            c,
            1.0,
        );
        renderer.draw_line(
            rect.x + rect.width,
            rect.y + rect.height - b,
            rect.x + rect.width,
            rect.y + rect.height,
            c,
            1.0,
        );

        renderer.draw_text_raw(&self.title, rect.x + 10.0, rect.y + 10.0, 16.0, p.header);
        let status = format!("● {}", self.status_label());
        let status_color = if self.run_state == AgentRunState::Error {
            p.error
        } else {
            p.status
        };
        let (status_w, _) = renderer.measure_text(&status, 11.0);
        renderer.draw_text_raw(
            &status,
            rect.x + rect.width - status_w - 12.0,
            rect.y + 12.0,
            11.0,
            status_color,
        );
        renderer.draw_line(
            rect.x + 10.0,
            rect.y + 33.0,
            rect.x + rect.width - 10.0,
            rect.y + 33.0,
            p.grid,
            1.0,
        );

        let val_x = rect.x + rect.width * 0.52;
        for (i, (k, v)) in self.values.iter().enumerate() {
            let y = rect.y + 48.0 + (i as f32 * 24.0);
            if y + 14.0 > rect.y + rect.height - 12.0 {
                break;
            }
            renderer.draw_text_raw(k, rect.x + 10.0, y, 12.0, p.key);
            renderer.draw_text_raw(v, val_x, y, 13.0, p.value);
        }

        let scan_y = rect.y
            + if reduced {
                rect.height * 0.5
            } else {
                (t * 50.0).fract() * rect.height
            };
        if self.rage_mode {
            let v_size = 32.0;
            let v_color = theme::with_alpha(p.error, 0.2);
            renderer.fill_rect(Rect::new(rect.x, rect.y, v_size, v_size), v_color);
            renderer.fill_rect(
                Rect::new(rect.x + rect.width - v_size, rect.y, v_size, v_size),
                v_color,
            );
            renderer.fill_rect(
                Rect::new(rect.x, rect.y + rect.height - v_size, v_size, v_size),
                v_color,
            );
            renderer.fill_rect(
                Rect::new(
                    rect.x + rect.width - v_size,
                    rect.y + rect.height - v_size,
                    v_size,
                    v_size,
                ),
                v_color,
            );
        }
        renderer.draw_line(rect.x, scan_y, rect.x + rect.width, scan_y, p.status, 1.5);
        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(AriaRole::Status, self.status_label()))
    }
}

/// Standard English alias for WyrdHUD.
pub use WyrdHUD as HUD;
