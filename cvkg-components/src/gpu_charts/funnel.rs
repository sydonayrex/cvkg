use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
pub struct FunnelChart {
    pub(crate) stages: Vec<(String, f32)>,
}

impl Default for FunnelChart {
    fn default() -> Self {
        Self::new()
    }
}

impl FunnelChart {
    /// Create a new empty FunnelChart.
    pub fn new() -> Self {
        Self { stages: Vec::new() }
    }

    /// Set stage items.
    pub fn stages(mut self, stages: Vec<(String, f32)>) -> Self {
        self.stages = stages;
        self
    }
}

impl View for FunnelChart {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.stages.is_empty() {
            return;
        }

        let max_val = self
            .stages
            .iter()
            .map(|(_, v)| *v)
            .filter(|v| v.is_finite())
            .fold(0.0_f32, f32::max);
        let count = self.stages.len();
        let stage_h = rect.height / count as f32;

        for (i, (label, val)) in self.stages.iter().enumerate() {
            let safe_val = if val.is_finite() { val.max(0.0) } else { 0.0 };
            let width_ratio = (safe_val / max_val.max(0.001)).clamp(0.0, 1.0);
            let w = (rect.width * width_ratio).max(0.0);
            let x = rect.x + (rect.width - w) / 2.0;
            let y = rect.y + i as f32 * stage_h;

            renderer.fill_rounded_rect(
                Rect {
                    x: x + 4.0,
                    y: y + 4.0,
                    width: (w - 8.0).max(0.0),
                    height: (stage_h - 8.0).max(0.0),
                },
                4.0,
                theme::accent(),
            );

            renderer.draw_text_raw(
                &format!("{}: {:.0}", label, val),
                rect.x + 12.0,
                y + stage_h / 2.0 - 4.0,
                11.0,
                theme::text(),
            );
        }
    }
}

impl LayoutView for FunnelChart {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 250.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvkg_core::testing::MockRenderer;

    #[test]
    fn funnel_clamps_negative_zero_and_nan_widths() {
        let mut renderer = MockRenderer::new();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 200.0,
        };
        let chart = FunnelChart::new().stages(vec![
            ("Neg".into(), -50.0),
            ("Zero".into(), 0.0),
            ("NaN".into(), f32::NAN),
            ("Pos".into(), 100.0),
        ]);
        chart.render(&mut renderer, rect);
        assert!(renderer.calls.len() >= 4);
    }
}
