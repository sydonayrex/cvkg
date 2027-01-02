//! Filled pie chart with radial wedge geometry, legend, and slice hit-testing.
//!
//! The software/vector renderer has no arbitrary polygon primitive, so each
//! wedge is rasterized as a dense radial fan of overlapping strokes. The pure
//! [`PieChart::slice_geometry`] and [`PieChart::hit_test`] methods let hosts
//! and tests use exact polar angles without depending on raster details.

use crate::theme;
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Never, Rect, Renderer, Size, View};
use std::sync::Arc;

/// Themeable palette for pie slices, separators, and legend text.
///
/// Defaults are derived from [`theme::*`](crate::theme); hosts can override any
/// role with `.with_*` builders. If no explicit slice colors are supplied,
/// [`DEFAULT_SLICE_COLORS`] derived from semantic theme tokens is used.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PiePalette {
    /// Background of the chart container.
    pub background: [f32; 4],
    /// Separator / outer ring color.
    pub border: [f32; 4],
    /// Legend and percentage label text.
    pub text: [f32; 4],
    /// Slice color cycle (8 roles).
    pub slice_colors: [[f32; 4]; 8],
}

impl Default for PiePalette {
    fn default() -> Self {
        Self {
            background: theme::surface(),
            border: theme::border_strong(),
            text: theme::text(),
            slice_colors: [
                theme::accent(),
                theme::info(),
                theme::success(),
                theme::warning(),
                theme::error_color(),
                theme::primary(),
                theme::secondary(),
                theme::text_muted(),
            ],
        }
    }
}

impl PiePalette {
    /// Override the background color.
    pub fn with_background(mut self, c: [f32; 4]) -> Self {
        self.background = c;
        self
    }
    /// Override the separator / outer ring color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the label text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the slice color cycle.
    pub fn with_slice_colors(mut self, colors: [[f32; 4]; 8]) -> Self {
        self.slice_colors = colors;
        self
    }
}

/// Pure geometry of one filled pie slice.
#[derive(Debug, Clone, PartialEq)]
pub struct PieSlice {
    /// Slice label.
    pub label: String,
    /// Slice value as supplied by the caller.
    pub value: f32,
    /// Fraction of the total (`0.0..=1.0`).
    pub fraction: f32,
    /// Start angle in radians, measured clockwise from the positive x-axis.
    pub start_angle: f32,
    /// Angular span in radians.
    pub sweep: f32,
    /// Pie center in screen coordinates.
    pub center: [f32; 2],
    /// Pie radius in pixels.
    pub radius: f32,
    /// Filled wedge color.
    pub color: [f32; 4],
    /// Legend swatch/row rect for this slice.
    pub legend_rect: Rect,
}

/// Pie chart with filled wedges, a right-hand legend, and pointer hit-testing.
///
/// # Contract
/// - Angles are clockwise from the positive x-axis (`0.0..TAU`).
/// - `hit_test` returns the slice index when `(x, y)` lies within `radius` of
///   the center and inside a slice's angular span; the exact center returns
///   `None` so a degenerate angle cannot claim a hit.
/// - `on_select` receives the label of the clicked slice.
pub struct PieChart {
    /// State key for isolated render state.
    pub state_id: u64,
    pub(crate) data: Vec<(String, f32)>,
    pub(crate) colors: Vec<[f32; 4]>,
    pub(crate) on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
    pub(crate) palette: PiePalette,
}

impl Default for PieChart {
    fn default() -> Self {
        Self::new()
    }
}

impl PieChart {
    /// Create a new empty PieChart.
    pub fn new() -> Self {
        Self {
            state_id: 0x0000_71E0,
            data: Vec::new(),
            colors: Vec::new(),
            on_select: None,
            palette: PiePalette::default(),
        }
    }

    /// Set the render state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Set data slices (negative values are ignored in total/geometry).
    pub fn slices(mut self, slices: Vec<(String, f32)>) -> Self {
        self.data = slices;
        self
    }

    /// Set explicit slice colors.
    pub fn colors(mut self, colors: Vec<[f32; 4]>) -> Self {
        self.colors = colors;
        self
    }

    /// Receive the slice label on pointer click.
    pub fn on_select<F>(mut self, cb: F) -> Self
    where
        F: Fn(String) + Send + Sync + 'static,
    {
        self.on_select = Some(Arc::new(cb));
        self
    }

    /// Override the chart palette.
    pub fn palette(mut self, palette: PiePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Compute wedge geometry and legend rects for `rect`.
    ///
    /// Reserves a 140px right column for the legend; the pie occupies the
    /// remaining left area. Returns an empty vector when total value <= 0.
    pub fn slice_geometry(&self, rect: Rect) -> Vec<PieSlice> {
        let total: f32 = self.data.iter().map(|(_, v)| (*v).max(0.0)).sum();
        if !total.is_finite() || total <= 0.0 {
            return Vec::new();
        }
        let legend_w = (rect.width * 0.32)
            .clamp(96.0, 150.0)
            .min(rect.width * 0.45);
        let plot = Rect::new(rect.x, rect.y, rect.width - legend_w, rect.height);
        let center = [plot.x + plot.width / 2.0, plot.y + plot.height / 2.0];
        let radius = (plot.width.min(plot.height) / 2.0 - 18.0).max(12.0);
        let legend_x = rect.x + rect.width - legend_w + 8.0;
        let row_h = ((rect.height - 24.0) / self.data.len().max(1) as f32).max(0.0);

        let mut start_angle = 0.0f32;
        let mut out = Vec::with_capacity(self.data.len());
        for (i, (label, value)) in self.data.iter().enumerate() {
            let v = (*value).max(0.0);
            let fraction = v / total;
            let sweep = fraction * std::f32::consts::TAU;
            let color = self
                .colors
                .get(i)
                .copied()
                .unwrap_or(self.palette.slice_colors[i % self.palette.slice_colors.len()]);
            let legend_rect = Rect::new(
                legend_x,
                rect.y + 12.0 + i as f32 * row_h,
                legend_w - 16.0,
                row_h.max(14.0),
            );
            out.push(PieSlice {
                label: label.clone(),
                value: *value,
                fraction,
                start_angle,
                sweep,
                center,
                radius,
                color,
                legend_rect,
            });
            start_angle += sweep;
        }
        out
    }

    /// Legend row rectangles matching [`slice_geometry`].
    pub fn legend_rects(&self, rect: Rect) -> Vec<(String, Rect)> {
        self.slice_geometry(rect)
            .into_iter()
            .map(|s| (s.label, s.legend_rect))
            .collect()
    }

    /// Return the slice index hit by `(x, y)`, or `None` outside the pie.
    pub fn hit_test(&self, rect: Rect, x: f32, y: f32) -> Option<usize> {
        hit_test_geometry(&self.slice_geometry(rect), x, y)
    }
}

/// Polar hit test over precomputed slice geometry.
fn hit_test_geometry(slices: &[PieSlice], x: f32, y: f32) -> Option<usize> {
    let first = slices.first()?;
    let dx = x - first.center[0];
    let dy = y - first.center[1];
    let dist = (dx * dx + dy * dy).sqrt();
    if dist < 2.0 || dist > first.radius {
        return None;
    }
    let mut angle = dy.atan2(dx);
    if angle < 0.0 {
        angle += std::f32::consts::TAU;
    }
    slices.iter().position(|s| {
        let end = s.start_angle + s.sweep;
        if end >= std::f32::consts::TAU {
            angle >= s.start_angle || angle < end - std::f32::consts::TAU
        } else {
            angle >= s.start_angle && angle < end
        }
    })
}

impl View for PieChart {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "PieChart");
        let world_origin = renderer.current_translation();
        let p = self.palette;
        renderer.fill_rounded_rect(rect, 4.0, p.background);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);

        let slices = self.slice_geometry(rect);
        if slices.is_empty() {
            renderer.pop_vnode();
            return;
        }
        let [cx, cy] = slices[0].center;
        let radius = slices[0].radius;

        for slice in &slices {
            // Fill the wedge as a dense radial fan. Overlapping strokes avoid
            // gaps that a coarse triangle fan leaves in the software renderer.
            let spoke_w = (radius * 0.055).max(2.2);
            let steps = ((slice.sweep * radius / 5.0).ceil() as usize).clamp(4, 240);
            for i in 0..steps {
                let a = slice.start_angle + slice.sweep * (i as f32 + 0.5) / steps as f32;
                renderer.draw_line(
                    cx,
                    cy,
                    cx + radius * a.cos(),
                    cy + radius * a.sin(),
                    slice.color,
                    spoke_w,
                );
            }
            // Separator from center to rim on the slice boundary.
            renderer.draw_line(
                cx,
                cy,
                cx + radius * slice.start_angle.cos(),
                cy + radius * slice.start_angle.sin(),
                p.border,
                1.5,
            );
        }

        renderer.stroke_ellipse(
            Rect {
                x: cx - radius,
                y: cy - radius,
                width: radius * 2.0,
                height: radius * 2.0,
            },
            p.border,
            1.5,
        );

        // Legend with color swatch, label, and percentage cue.
        for slice in &slices {
            let r = slice.legend_rect;
            renderer.fill_rect(Rect::new(r.x, r.y + 2.0, 10.0, 10.0), slice.color);
            renderer.stroke_rect(Rect::new(r.x, r.y + 2.0, 10.0, 10.0), p.border, 0.5);
            renderer.draw_text_raw(
                &format!("{}  {:.0}%", slice.label, slice.fraction * 100.0),
                r.x + 16.0,
                r.y + 2.0,
                10.0,
                p.text,
            );
        }

        if self.on_select.is_some() {
            let cb = self.on_select.clone();
            let hit_slices = slices.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev
                        && let Some(idx) =
                            hit_test_geometry(&hit_slices, x - world_origin.x, y - world_origin.y)
                        && let Some(cb) = &cb
                    {
                        cb(hit_slices[idx].label.clone());
                    }
                }),
            );
        }
        renderer.pop_vnode();
    }
}

impl LayoutView for PieChart {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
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
