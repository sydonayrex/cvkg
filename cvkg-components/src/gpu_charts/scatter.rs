use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
pub struct ScatterPlot {
    pub(crate) points: Vec<(f32, f32)>,
    pub(crate) color: [f32; 4],
}

impl Default for ScatterPlot {
    fn default() -> Self {
        Self::new()
    }
}

impl ScatterPlot {
    pub fn new() -> Self {
        Self {
            points: Vec::new(),
            color: theme::warning(),
        }
    }

    pub fn points(mut self, pts: Vec<(f32, f32)>) -> Self {
        self.points = pts;
        self
    }
}

impl View for ScatterPlot {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.points.is_empty() {
            return;
        }

        let padding = 40.0;
        let chart_w = rect.width - padding * 2.0;
        let chart_h = rect.height - padding * 2.0;

        let mut min_x = 0.0_f32;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = 0.0_f32;
        let mut max_y = f32::NEG_INFINITY;
        let mut has_finite = false;
        for &(x, y) in &self.points {
            if x.is_finite() && y.is_finite() {
                has_finite = true;
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if !has_finite {
            return;
        }
        let range_x = (max_x - min_x).max(0.001);
        let range_y = (max_y - min_y).max(0.001);

        for &(x, y) in &self.points {
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let px = rect.x + padding + ((x - min_x) / range_x) * chart_w;
            let py = rect.y + rect.height - padding - ((y - min_y) / range_y) * chart_h;
            renderer.fill_ellipse(
                Rect {
                    x: px - 4.0,
                    y: py - 4.0,
                    width: 8.0,
                    height: 8.0,
                },
                self.color,
            );
        }
    }
}

impl LayoutView for ScatterPlot {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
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
    fn scatter_handles_small_range_negative_and_nan() {
        let mut renderer = MockRenderer::new();
        let rect = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 300.0,
        };
        ScatterPlot::new()
            .points(vec![
                (-0.2, -0.1),
                (0.05, 0.08),
                (f32::NAN, 0.5),
                (0.1, f32::INFINITY),
            ])
            .render(&mut renderer, rect);
        assert!(!renderer.calls.is_empty());
    }
}
