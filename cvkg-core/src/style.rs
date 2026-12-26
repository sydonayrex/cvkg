//! Semantic style values shared by components.
//!
//! A `Style` carries meaning, not resolved RGBA. Each backend resolves a
//! semantic token against its active theme. ``merge`` applies state overlays
//! so five widget states share one definition.
//!
//! ``transition`` carries optional interpolation metadata so a state overlay
//! can be blended over time by a spring driver instead of snapping instantly.

/// Semantic color roles used by UI state overlays.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticColor {
    Primary,
    Secondary,
    Muted,
    Border,
    Success,
    Danger,
    Warning,
    Text,
    Surface,
}

/// Named transition speeds, matching the spring vocabulary in `cvkg-anim`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TransitionSpeed {
    /// Tactile press / release / toggle feedback.
    Snappy,
    /// Hover enter, focus ring, subtle state shift.
    #[default]
    Fluid,
    /// Modal, drawer, panel expansion.
    Heavy,
    /// Error shake, playful settle.
    Bouncy,
}

/// CSS-like transition metadata for a style overlay.
///
/// `properties` lists which fields should be interpolated rather than swapped;
/// `speed` selects the spring preset. When `properties` is empty, no
/// interpolation is requested.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StyleTransition {
    pub speed: TransitionSpeed,
    pub background: bool,
    pub foreground: bool,
    pub border: bool,
    pub radius: bool,
}

impl StyleTransition {
    /// Transition all supported style properties with `speed`.
    pub fn all(speed: TransitionSpeed) -> Self {
        Self {
            speed,
            background: true,
            foreground: true,
            border: true,
            radius: true,
        }
    }

    /// True when at least one property is interpolated.
    pub fn is_active(&self) -> bool {
        self.background || self.foreground || self.border || self.radius
    }
}

/// A resolvable component style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    pub background: Option<SemanticColor>,
    pub foreground: Option<SemanticColor>,
    pub border: Option<SemanticColor>,
    pub radius: Option<f32>,
    pub disabled_background: Option<SemanticColor>,
    pub reduced_motion: bool,
    /// Optional interpolation metadata applied when this style is used as a
    /// state overlay (e.g. hover or focus).
    pub transition: Option<StyleTransition>,
}

impl Style {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn background(mut self, token: SemanticColor) -> Self {
        self.background = Some(token);
        self
    }

    pub fn disabled_background(mut self, token: SemanticColor) -> Self {
        self.disabled_background = Some(token);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    pub fn transition(mut self, transition: StyleTransition) -> Self {
        self.transition = Some(transition);
        self
    }

    /// Overlay `other` on `self`. Explicit values in `other` win.
    pub fn merge(self, other: &Style) -> Self {
        Self {
            background: other.background.or(self.background),
            foreground: other.foreground.or(self.foreground),
            border: other.border.or(self.border),
            radius: other.radius.or(self.radius),
            disabled_background: other.disabled_background.or(self.disabled_background),
            reduced_motion: self.reduced_motion || other.reduced_motion,
            transition: other.transition.clone().or(self.transition),
        }
    }

    /// Blend `other` over `self` by progress `t` (0..1) for enabled properties.
    ///
    /// Semantic colors cannot be numerically blended; numeric properties such
    /// as `radius` interpolate, while color tokens crossfade at the 0.5 mark
    /// (backends can refine this once tokens resolve against an active theme).
    pub fn blend(&self, other: &Style, t: f32) -> Style {
        let t = t.clamp(0.0, 1.0);
        let tr = other.transition.clone().or_else(|| self.transition.clone());
        let mut out = self.clone().merge(other);
        if crate::reduced_motion::is_reduced_motion() {
            out.transition = tr;
            return out;
        }
        let Some(tr) = tr.filter(|t| t.is_active()) else {
            out.transition = None;
            return out;
        };
        if tr.radius {
            match (self.radius, other.radius) {
                (Some(a), Some(b)) => out.radius = Some(a + (b - a) * t),
                (None, Some(b)) => out.radius = Some(b * t),
                (Some(a), None) => out.radius = Some(a * (1.0 - t)),
                (None, None) => {}
            }
        }
        // Color tokens are discrete; a crossfade threshold switches tokens
        // halfway through the spring so the transition still has a midpoint.
        let pick = |a: Option<SemanticColor>, b: Option<SemanticColor>| {
            if t >= 0.5 { b.or(a) } else { a.or(b) }
        };
        if tr.background {
            out.background = pick(self.background, other.background);
        }
        if tr.foreground {
            out.foreground = pick(self.foreground, other.foreground);
        }
        if tr.border {
            out.border = pick(self.border, other.border);
        }
        out.transition = Some(tr);
        out
    }

    pub fn resolve_disabled_background(&self) -> Option<SemanticColor> {
        self.disabled_background
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_preserves_transition() {
        let base = Style::new()
            .background(SemanticColor::Surface)
            .transition(StyleTransition::all(TransitionSpeed::Fluid));
        let hover = Style::new().background(SemanticColor::Primary);
        let merged = base.merge(&hover);
        assert_eq!(merged.background, Some(SemanticColor::Primary));
        assert!(merged.transition.unwrap().is_active());
    }

    #[test]
    fn blend_interpolates_radius() {
        let base = Style::new()
            .radius(4.0)
            .transition(StyleTransition {
                radius: true,
                ..Default::default()
            });
        let hover = Style::new().radius(12.0);
        assert_eq!(base.blend(&hover, 0.25).radius, Some(6.0));
        assert_eq!(base.blend(&hover, 0.0).radius, Some(4.0));
        assert_eq!(base.blend(&hover, 1.0).radius, Some(12.0));
    }
}
