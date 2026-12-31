//! Agent presence orb bound to a typed [`AgentRunState`].

use crate::agent_run::AgentRunState;
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, View};

/// Injectable palette for [`OracleOrb`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct OrbPalette {
    pub glow: [f32; 4],
    pub text: [f32; 4],
    pub error: [f32; 4],
    pub success: [f32; 4],
}

impl Default for OrbPalette {
    fn default() -> Self {
        Self {
            glow: theme::accent(),
            text: theme::text(),
            error: theme::error_color(),
            success: theme::success(),
        }
    }
}

impl OrbPalette {
    /// Override the orb glow color.
    pub fn with_glow(mut self, c: [f32; 4]) -> Self {
        self.glow = c;
        self
    }
    /// Override the status text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the error status color.
    pub fn with_error(mut self, c: [f32; 4]) -> Self {
        self.error = c;
        self
    }
    /// Override the completed status color.
    pub fn with_success(mut self, c: [f32; 4]) -> Self {
        self.success = c;
        self
    }
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// The AI's visual presence: a pulsating runic orb bound to agent run state.
///
/// `activity` (`0.0..=1.0`) controls pulse amplitude and shard orbit speed.
/// `run_state` supplies a text status cue and semantic color role so state is
/// never conveyed by animation or color alone. When `crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState).suppresses_motion()`
/// or `NO_ANIMATIONS` is set, the orb snaps to a static frame.
#[doc(alias = "Orb")]
pub struct OracleOrb {
    pub size: f32,
    pub color: [f32; 4],
    pub activity: f32,
    pub run_state: AgentRunState,
    pub palette: Option<OrbPalette>,
}

impl OracleOrb {
    /// Create an orb of `size` pixels with the default `Idle` state.
    pub fn new(size: f32) -> Self {
        Self {
            size,
            color: theme::accent(),
            activity: 0.5,
            run_state: AgentRunState::Idle,
            palette: None,
        }
    }

    /// Set pulse intensity in `0.0..=1.0`.
    pub fn activity(mut self, val: f32) -> Self {
        self.activity = val.clamp(0.0, 1.0);
        self
    }

    /// Bind the orb to a typed agent lifecycle state.
    pub fn run_state(mut self, state: AgentRunState) -> Self {
        self.run_state = state;
        self
    }

    /// Override the orb palette.
    pub fn palette(mut self, palette: OrbPalette) -> Self {
        self.palette = Some(palette);
        self
    }
}

impl OracleOrb {
    /// Non-color status label paired with the orb's visual activity.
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

impl View for OracleOrb {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "OracleOrb");
        let p = self.palette.clone().unwrap_or_default();
        let reduced = crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion();
        let t = if reduced {
            0.0
        } else {
            renderer.elapsed_time()
        };
        let center_x = rect.x + rect.width / 2.0;
        let center_y = rect.y + (rect.height - 24.0) / 2.0;
        let base_radius = (self.size / 2.0)
            .min(rect.width / 2.0)
            .min((rect.height - 24.0) / 2.0);
        let state_color = match self.run_state {
            AgentRunState::Error => p.error,
            AgentRunState::Done => p.success,
            _ => self.color,
        };
        let activity = if reduced {
            0.0
        } else {
            match self.run_state {
                AgentRunState::Idle | AgentRunState::Done => self.activity * 0.3,
                _ => self.activity,
            }
        };

        let pulse = 1.0 + (t * (2.0 + activity * 5.0)).sin() * 0.1 * activity;
        let radius = base_radius * pulse;

        for i in 1..4 {
            let layer_radius = radius * (1.0 + i as f32 * 0.16);
            let alpha = 0.4 / i as f32;
            let mut c = state_color;
            c[3] *= alpha;
            renderer.gungnir(
                Rect {
                    x: center_x - layer_radius,
                    y: center_y - layer_radius,
                    width: layer_radius * 2.0,
                    height: layer_radius * 2.0,
                },
                c,
                15.0 * activity,
                0.8,
            );
        }

        renderer.fill_ellipse(
            Rect::new(
                center_x - radius,
                center_y - radius,
                radius * 2.0,
                radius * 2.0,
            ),
            [state_color[0], state_color[1], state_color[2], 0.30],
        );
        let runes = ['ᚦ', 'ᚢ', 'ᚱ', 'ᚲ'];
        let rune_idx = if reduced {
            0
        } else {
            ((t * 2.0).floor() as usize) % runes.len()
        };
        renderer.draw_text_raw(
            &runes[rune_idx].to_string(),
            center_x - 10.0,
            center_y + 10.0,
            24.0,
            p.text,
        );

        for i in 0..6 {
            let angle = t * 2.0 + (i as f32 * std::f32::consts::PI * 2.0 / 6.0);
            let dist = radius * 1.35;
            let sx = center_x + angle.cos() * dist;
            let sy = center_y + angle.sin() * dist;
            renderer.fill_rect(
                Rect {
                    x: sx - 2.0,
                    y: sy - 2.0,
                    width: 4.0,
                    height: 4.0,
                },
                state_color,
            );
        }

        let label = self.status_label();
        let (w, _) = renderer.measure_text(label, 12.0);
        renderer.draw_text_raw(
            label,
            center_x - w / 2.0,
            rect.y + rect.height - 18.0,
            12.0,
            p.text,
        );
        renderer.pop_vnode();
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(AriaProperties::new(AriaRole::Status, self.status_label()))
    }
}

/// Standard English alias for OracleOrb.
pub use OracleOrb as Orb;
