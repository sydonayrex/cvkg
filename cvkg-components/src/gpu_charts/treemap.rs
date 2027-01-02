use crate::RADIUS_XS;
use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};

/// A node in a treemap visualization.
pub struct TreemapNode {
    /// Display label.
    pub label: String,
    /// Relative size (area) of this node.
    pub value: f32,
    /// Child nodes (for hierarchical treemaps).
    pub children: Vec<TreemapNode>,
    /// Fill color override (None = auto-assigned from palette).
    pub color: Option<[f32; 4]>,
}

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Treemap chart — hierarchical data visualization using nested rectangles.
pub struct TreemapChart {
    pub(crate) nodes: Vec<TreemapNode>,
}

impl Default for TreemapChart {
    fn default() -> Self {
        Self::new()
    }
}

impl TreemapChart {
    /// Create a new empty TreemapChart.
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    /// Set node data items.
    pub fn nodes(mut self, nodes: Vec<TreemapNode>) -> Self {
        self.nodes = nodes;
        self
    }
}

impl View for TreemapChart {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.nodes.is_empty() {
            return;
        }
        let total_val: f32 = self.nodes.iter().map(|n| n.value.max(0.0)).sum();
        if !total_val.is_finite() || total_val <= 0.0 {
            return;
        }
        slice_and_dice(renderer, &self.nodes, rect, 0);
    }
}

/// Recursively subdivide `rect` among `nodes` using alternating slice-and-dice.
///
/// Nodes with `children` reserve a 18px header band for their own label and
/// partition the remaining area among their descendants, so hierarchical data
/// is actually drawn instead of being collapsed to a single solid block.
fn slice_and_dice(renderer: &mut dyn Renderer, nodes: &[TreemapNode], rect: Rect, depth: u32) {
    let total: f32 = nodes.iter().map(|n| n.value.max(0.0)).sum();
    if !total.is_finite() || total <= 0.0 {
        return;
    }
    let mut remaining = rect;
    let mut vertical = rect.width >= rect.height;
    for (i, node) in nodes.iter().enumerate() {
        let ratio = node.value.max(0.0) / total;
        let cell = if vertical {
            let w = remaining.width * ratio;
            let c = Rect {
                x: remaining.x,
                y: remaining.y,
                width: w,
                height: remaining.height,
            };
            remaining.x += w;
            remaining.width = (remaining.width - w).max(0.0);
            c
        } else {
            let h = remaining.height * ratio;
            let c = Rect {
                x: remaining.x,
                y: remaining.y,
                width: remaining.width,
                height: h,
            };
            remaining.y += h;
            remaining.height = (remaining.height - h).max(0.0);
            c
        };
        vertical = !vertical;
        if cell.width < 1.0 || cell.height < 1.0 {
            continue;
        }
        let color = node.color.unwrap_or_else(|| {
            let shade = 1.0 - 0.11 * (depth + i as u32) as f32;
            [
                (theme::accent()[0] * shade.max(0.35)).min(1.0),
                (theme::accent()[1] * shade.max(0.35)).min(1.0),
                (theme::accent()[2] * shade.max(0.35)).min(1.0),
                1.0,
            ]
        });
        renderer.fill_rounded_rect(cell, RADIUS_XS, color);
        renderer.stroke_rounded_rect(cell, RADIUS_XS, theme::border_strong(), 0.75);

        if !node.children.is_empty() && cell.height > 40.0 && cell.width > 40.0 {
            let header = Rect {
                x: cell.x,
                y: cell.y,
                width: cell.width,
                height: 18.0,
            };
            renderer.fill_rect(header, theme::surface_elevated());
            renderer.draw_text_raw(&node.label, cell.x + 4.0, cell.y + 9.0, 10.0, theme::text());
            let body = Rect {
                x: cell.x + 2.0,
                y: cell.y + 19.0,
                width: (cell.width - 4.0).max(1.0),
                height: (cell.height - 21.0).max(1.0),
            };
            slice_and_dice(renderer, &node.children, body, depth + 1);
        } else {
            renderer.draw_text_raw(
                &node.label,
                cell.x + 4.0,
                cell.y + 10.0,
                10.0,
                theme::text(),
            );
        }
    }
}

impl LayoutView for TreemapChart {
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
