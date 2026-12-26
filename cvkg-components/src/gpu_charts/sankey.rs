use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
pub struct SankeyChart {
    pub(crate) flows: Vec<(String, String, f32)>,
}

impl Default for SankeyChart {
    fn default() -> Self {
        Self::new()
    }
}

impl SankeyChart {
    /// Create a new empty SankeyChart.
    pub fn new() -> Self {
        Self { flows: Vec::new() }
    }

    /// Set flow items.
    pub fn flows(mut self, flows: Vec<(String, String, f32)>) -> Self {
        self.flows = flows;
        self
    }
}

impl View for SankeyChart {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.flows.is_empty() {
            return;
        }

        // Simulating node blocks on left and right, and connectors
        let left_x = rect.x + 76.0;
        let right_x = rect.x + rect.width - 96.0;
        let node_w = 20.0;

        let total_flow: f32 = self.flows.iter().map(|(_, _, v)| v).sum();
        if total_flow <= 0.0 {
            return;
        }

        let mut left_y = rect.y + 20.0;
        let mut right_y = rect.y + 20.0;

        for (from, to, val) in &self.flows {
            let flow_h = (val / total_flow) * (rect.height - 40.0);

            // Draw source node block
            renderer.fill_rounded_rect(
                Rect {
                    x: left_x,
                    y: left_y,
                    width: node_w,
                    height: flow_h.max(4.0),
                },
                2.0,
                theme::accent(),
            );

            // Draw target node block
            renderer.fill_rounded_rect(
                Rect {
                    x: right_x,
                    y: right_y,
                    width: node_w,
                    height: flow_h.max(4.0),
                },
                2.0,
                theme::success(),
            );

            // Draw flowing connector as a few translucent ribbons so the
            // relationship stays visible without washing out into a solid block.
            let ribbons = 4;
            for r in 0..ribbons {
                let offset = ((r as f32 + 0.5) / ribbons as f32 - 0.5) * flow_h * 0.7;
                renderer.draw_line(
                    left_x + node_w,
                    left_y + flow_h / 2.0 + offset,
                    right_x,
                    right_y + flow_h / 2.0 + offset,
                    [
                        theme::accent()[0],
                        theme::accent()[1],
                        theme::accent()[2],
                        0.10,
                    ],
                    (flow_h / ribbons as f32).max(1.0),
                );
            }

            renderer.draw_text_raw(from, rect.x + 8.0, left_y + 2.0, 10.0, theme::text());
            renderer.draw_text_raw(
                to,
                right_x + node_w + 6.0,
                right_y + 2.0,
                10.0,
                theme::text(),
            );

            left_y += flow_h + 10.0;
            right_y += flow_h + 10.0;
        }
    }
}

impl LayoutView for SankeyChart {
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
