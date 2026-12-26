//! Compact context-window gauge bound to [`ContextUsage`].
//!
//! Surface the exact token budget state without color-only cues: every state
//! has a label and glyph, the numeric readout uses fixed-width tabular digits,
//! and an optional tooltip breaks down input, output, and cached tokens.

use super::{AgenticPalette, truncate};
use crate::agent_run::ContextUsage;
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Never, Rect, Renderer, View};

/// Four-band usage classification derived from [`ContextUsage::percent_used`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContextMeterState {
    /// Under 50% of the context window.
    Low,
    /// 50–74% of the context window.
    Moderate,
    /// 75–89% of the context window.
    High,
    /// 90%+ or a full window ([`ContextUsage::is_full`]).
    Critical,
}

impl ContextMeterState {
    /// Classify a usage snapshot; a full window is always `Critical`.
    pub fn from_usage(usage: &ContextUsage) -> Self {
        if usage.is_full() {
            return Self::Critical;
        }
        match usage.percent_used() {
            0..=49 => Self::Low,
            50..=74 => Self::Moderate,
            75..=89 => Self::High,
            _ => Self::Critical,
        }
    }

    /// Non-color text label for this state.
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Moderate => "moderate",
            Self::High => "high",
            Self::Critical => "critical",
        }
    }

    /// Rasterization-safe ASCII glyph paired with the state color.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Low => "-",
            Self::Moderate => "=",
            Self::High => "+",
            Self::Critical => "!",
        }
    }

    /// Themed status color; always accompanied by [`Self::label`] and [`Self::glyph`].
    pub fn color(self, palette: &ContextMeterPalette) -> [f32; 4] {
        match self {
            Self::Low => palette.low,
            Self::Moderate => palette.moderate,
            Self::High => palette.high,
            Self::Critical => palette.critical,
        }
    }
}

/// Theme-derived palette for [`ContextTokenMeter`].
///
/// Each severity role can be overridden individually with `.with_*` builders.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextMeterPalette {
    /// Shared agentic palette supplying surface, text, and border roles.
    pub base: AgenticPalette,
    /// Empty gauge track.
    pub track: [f32; 4],
    /// Tooltip surface.
    pub tooltip_bg: [f32; 4],
    /// Color for [`ContextMeterState::Low`].
    pub low: [f32; 4],
    /// Color for [`ContextMeterState::Moderate`].
    pub moderate: [f32; 4],
    /// Color for [`ContextMeterState::High`].
    pub high: [f32; 4],
    /// Color for [`ContextMeterState::Critical`].
    pub critical: [f32; 4],
    /// Gauge height in logical pixels.
    pub bar_height: f32,
}

impl Default for ContextMeterPalette {
    fn default() -> Self {
        Self {
            base: AgenticPalette::default(),
            track: theme::progress_track(),
            tooltip_bg: theme::tooltip_bg(),
            low: theme::success(),
            moderate: theme::info(),
            high: theme::warning(),
            critical: theme::error_color(),
            bar_height: 8.0,
        }
    }
}

impl ContextMeterPalette {
    /// Replace the shared agentic palette.
    pub fn with_base(mut self, base: AgenticPalette) -> Self {
        self.base = base;
        self
    }

    /// Override the surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.base = self.base.with_surface(c);
        self
    }

    /// Override the empty track color.
    pub fn with_track(mut self, c: [f32; 4]) -> Self {
        self.track = c;
        self
    }

    /// Override the primary text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.base = self.base.with_text(c);
        self
    }

    /// Override the muted text color.
    pub fn with_text_muted(mut self, c: [f32; 4]) -> Self {
        self.base = self.base.with_text_muted(c);
        self
    }

    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.base = self.base.with_border(c);
        self
    }

    /// Override the tooltip surface color.
    pub fn with_tooltip_bg(mut self, c: [f32; 4]) -> Self {
        self.tooltip_bg = c;
        self
    }

    /// Override the low-state color.
    pub fn with_low(mut self, c: [f32; 4]) -> Self {
        self.low = c;
        self
    }

    /// Override the moderate-state color.
    pub fn with_moderate(mut self, c: [f32; 4]) -> Self {
        self.moderate = c;
        self
    }

    /// Override the high-state color.
    pub fn with_high(mut self, c: [f32; 4]) -> Self {
        self.high = c;
        self
    }

    /// Override the critical-state color.
    pub fn with_critical(mut self, c: [f32; 4]) -> Self {
        self.critical = c;
        self
    }

    /// Override the gauge height.
    pub fn with_bar_height(mut self, h: f32) -> Self {
        self.bar_height = h;
        self
    }
}

/// Context window gauge [`View`] bound to a [`ContextUsage`] snapshot.
///
/// The input/output/cached breakdown is rendered below the gauge whenever there
/// is vertical room, so a full context window explains *why* it is full.
#[derive(Clone, Debug)]
pub struct ContextTokenMeter {
    /// Token accounting snapshot.
    pub usage: ContextUsage,
    /// Theme-derived, injectable palette.
    pub palette: ContextMeterPalette,
    /// Optional caption shown beside the percentage.
    pub label: String,
}

impl ContextTokenMeter {
    /// Create a meter with default themed palette.
    pub fn new(usage: ContextUsage) -> Self {
        Self {
            usage,
            palette: ContextMeterPalette::default(),
            label: "CONTEXT".into(),
        }
    }

    /// Replace the palette.
    pub fn palette(mut self, palette: ContextMeterPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Replace the caption text.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Current classification state.
    pub fn state(&self) -> ContextMeterState {
        ContextMeterState::from_usage(&self.usage)
    }
}

impl View for ContextTokenMeter {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        let state = self.state();
        Some(
            AriaProperties::new(AriaRole::Progressbar, "Context token usage")
                .value(format!(
                    "{}% {}",
                    self.usage.percent_used(),
                    state.label()
                )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let state = self.state();
        let color = state.color(p);
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 6.0, p.base.surface);
        renderer.stroke_rounded_rect(rect, 6.0, p.base.border, 1.0);

        let line_y = rect.y + 18.0;
        renderer.draw_text_raw(
            &truncate(&self.label, 16),
            rect.x + 10.0,
            line_y,
            10.0,
            p.base.text_muted,
        );
        let status = format!("{} {} {:>3}%", state.glyph(), state.label(), self.usage.percent_used());
        renderer.draw_text_raw(
            &status,
            rect.x + rect.width - status.chars().count() as f32 * 6.6 - 12.0,
            line_y,
            10.0,
            color,
        );

        let bar_x = rect.x + 10.0;
        let bar_y = rect.y + 26.0;
        let bar_w = (rect.width - 20.0).max(1.0);
        let track = Rect::new(bar_x, bar_y, bar_w, p.bar_height);
        renderer.fill_rounded_rect(track, 3.0, p.track);
        let used = bar_w * (self.usage.percent_used() as f32 / 100.0);
        if used > 0.5 {
            renderer.fill_rounded_rect(
                Rect::new(bar_x, bar_y, used, p.bar_height),
                3.0,
                color,
            );
        }

        let detail_y = bar_y + p.bar_height + 16.0;
        let tt_rect = Rect::new(bar_x, detail_y - 11.0, bar_w, 22.0);
        // Require the entire tooltip box plus clip margin to fit inside the card;
        // otherwise skip it rather than drawing a clipped half-tooltip.
        if tt_rect.y >= rect.y
            && tt_rect.y + tt_rect.height <= rect.y + rect.height
        {
            let cached = self
                .usage
                .cache_read_tokens
                .saturating_add(self.usage.cache_write_tokens);
            let tooltip = format!(
                "IN {:>6}  OUT {:>6}  CACHE {:>6}  WIN {:>6}",
                self.usage.input_tokens, self.usage.output_tokens, cached, self.usage.window_tokens
            );
            let max_chars = (((tt_rect.width - 12.0) / 6.6).max(1.0)) as usize;
            renderer.fill_rounded_rect(tt_rect, 3.0, p.tooltip_bg);
            renderer.draw_text_raw(
                &truncate(&tooltip, max_chars),
                tt_rect.x + 6.0,
                detail_y + 3.0,
                10.0,
                p.base.text,
            );
        }
        renderer.pop_clip_rect();
    }
}
