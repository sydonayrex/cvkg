//! Animated SVG view component.
//!
//! Renders a pre-loaded SVG with a deterministic animation time offset so
//! `SoftwareSession` and GPU callers can seek exact frames.

use cvkg_core::{Never, Rect, Renderer, SvgFit, View};

/// A primitive view that draws a named SVG with animation/time controls.
#[derive(Clone, Debug)]
pub struct AnimatedSvg {
    /// Registered SVG asset name.
    pub name: String,
    /// Destination fit mode.
    pub fit: SvgFit,
    /// Animation time offset in seconds.
    pub time_offset: f32,
}

impl AnimatedSvg {
    /// Create an animated SVG view for a previously loaded SVG name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fit: SvgFit::Meet,
            time_offset: 0.0,
        }
    }

    /// Set aspect-fit mode.
    pub fn fit(mut self, fit: SvgFit) -> Self {
        self.fit = fit;
        self
    }

    /// Set deterministic animation time offset in seconds.
    pub fn time_offset(mut self, secs: f32) -> Self {
        self.time_offset = secs;
        self
    }
}

impl View for AnimatedSvg {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("AnimatedSvg is a leaf view")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.draw_svg_fit(&self.name, rect, self.fit, self.time_offset);
    }
}
