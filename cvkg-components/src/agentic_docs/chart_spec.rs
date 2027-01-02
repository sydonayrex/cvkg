//! Declarative agentic data-visualization components.
//!
//! Charts are represented as structured [`ChartSpec`] values bound to a query ID
//! and rendered through the existing `gpu_charts` views — never raw HTML. The
//! surrounding components expose the *reasoning* and *lineage* behind the chart:
//! rationale/encoding swap, anomaly overlays, query provenance, freshness, and
//! cross-filter selection shared across charts, tables, and narrative prose.

use super::{AgenticPalette, draw_button, draw_pill, truncate};
use crate::gpu_charts::{BarChart, LineChart, ScatterPlot};
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Declarative chart encoding chosen by the agent or the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartEncoding {
    /// Categorical comparison.
    Bar,
    /// Continuous trend over an ordered dimension.
    Line,
    /// Two-variable correlation.
    Scatter,
}

impl ChartEncoding {
    /// Non-color text label for the encoding.
    pub fn label(self) -> &'static str {
        match self {
            Self::Bar => "bar",
            Self::Line => "line",
            Self::Scatter => "scatter",
        }
    }
}

/// One named data series in a [`ChartSpec`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSeries {
    /// Series name shown in the card legend.
    pub name: String,
    /// Category or x-axis labels.
    pub x: Vec<String>,
    /// Numeric y values aligned with `x`.
    pub y: Vec<f32>,
}

/// Canonical, HTML-free chart specification bound to a query ID.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartSpec {
    /// Chart title.
    pub title: String,
    /// Query ID this spec is bound to; data transport stays at the app layer.
    pub query_id: String,
    /// Visual encoding.
    pub encoding: ChartEncoding,
    /// Ordered series to plot.
    pub series: Vec<ChartSeries>,
    /// Render a loading skeleton while the bound query runs.
    pub loading: bool,
}

/// Type-erased render choice over the existing `gpu_charts` views and the
/// multi-series overlay renderer.
///
/// `View` requires `Self: Sized`, so a small enum avoids trait-object coercion.
enum ChartRender {
    Bar(BarChart),
    Line(LineChart),
    Scatter(ScatterPlot),
    Multi(MultiSeriesPlot),
}

impl View for ChartRender {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        match self {
            Self::Bar(v) => v.render(renderer, rect),
            Self::Line(v) => v.render(renderer, rect),
            Self::Scatter(v) => v.render(renderer, rect),
            Self::Multi(v) => v.render(renderer, rect),
        }
    }
}

/// Renders every series of a [`ChartSpec`] with grouped bars, overlaid lines,
/// or overlaid scatter points plus a labeled legend.
///
/// Multi-series specs must never silently drop `series[1..]`; this view keeps
/// all plotted values visible with palette-derived distinct colors.
struct MultiSeriesPlot {
    encoding: ChartEncoding,
    series: Vec<ChartSeries>,
    palette: AgenticPalette,
}

impl MultiSeriesPlot {
    /// Distinct palette color for a series index.
    fn color(&self, index: usize) -> [f32; 4] {
        self.palette.series_color(index)
    }

    /// Finite `(y_min, y_max)` bounds across every series, including 0.0 as baseline
    /// and guaranteeing a non-zero span to avoid division by zero.
    fn y_bounds(&self) -> (f32, f32) {
        let mut min_y = 0.0_f32;
        let mut max_y = 0.0_f32;
        for v in self.series.iter().flat_map(|s| s.y.iter().copied()) {
            if v.is_finite() {
                min_y = min_y.min(v);
                max_y = max_y.max(v);
            }
        }
        if (max_y - min_y).abs() < 0.001 {
            max_y = min_y + 1.0;
        }
        (min_y, max_y)
    }
}

impl View for MultiSeriesPlot {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let legend_h = 20.0;
        let axis_h = 18.0;
        let pad_x = 36.0;
        let plot = Rect::new(
            rect.x + pad_x,
            rect.y + legend_h,
            (rect.width - pad_x - 12.0).max(1.0),
            (rect.height - legend_h - axis_h).max(1.0),
        );
        let base_y = plot.y + plot.height;
        let (y_min, y_max) = self.y_bounds();
        let y_range = (y_max - y_min).max(0.001);
        let y_to_px = |v: f32| -> f32 { base_y - ((v - y_min) / y_range) * plot.height };
        let zero_y = y_to_px(0.0).clamp(plot.y, base_y);
        let categories = self
            .series
            .iter()
            .map(|s| s.x.len().max(s.y.len()))
            .max()
            .unwrap_or(1)
            .max(1);
        let count = self.series.len().max(1);

        // Legend with colored swatches and series names (non-color text cue).
        let mut lx = rect.x + 8.0;
        for (i, s) in self.series.iter().enumerate() {
            let color = self.color(i);
            let swatch = Rect::new(lx, rect.y + 7.0, 9.0, 9.0);
            renderer.fill_rect(swatch, color);
            let name = truncate(&s.name, 14);
            renderer.draw_text_raw(&name, lx + 12.0, rect.y + 15.0, 10.0, p.text);
            lx += 12.0 + name.chars().count() as f32 * 6.2 + 14.0;
            if lx > rect.x + rect.width - 20.0 {
                break;
            }
        }
        renderer.draw_line(plot.x, base_y, plot.x + plot.width, base_y, p.border, 1.0);
        renderer.draw_line(plot.x, plot.y, plot.x, base_y, p.border, 1.0);
        renderer.draw_text_raw(
            &format!("{y_max:.0}"),
            rect.x + 6.0,
            plot.y + 9.0,
            9.0,
            p.text_muted,
        );
        renderer.draw_text_raw(
            &format!("{y_min:.0}"),
            rect.x + 6.0,
            base_y,
            9.0,
            p.text_muted,
        );

        match self.encoding {
            ChartEncoding::Bar => {
                let slot = plot.width / categories as f32;
                let group = (slot * 0.72).max(2.0);
                let bar_w = (group / count as f32 - 2.0).max(1.0);
                for (cat, label) in self
                    .series
                    .first()
                    .map(|s| s.x.as_slice())
                    .unwrap_or(&[])
                    .iter()
                    .enumerate()
                {
                    renderer.draw_text_raw(
                        &truncate(label, 8),
                        plot.x + cat as f32 * slot + 4.0,
                        base_y + 13.0,
                        9.0,
                        p.text_muted,
                    );
                }
                for (si, series) in self.series.iter().enumerate() {
                    let color = self.color(si);
                    for (cat, &value) in series.y.iter().enumerate() {
                        if !value.is_finite() {
                            continue;
                        }
                        let val_y = y_to_px(value);
                        let top = val_y.min(zero_y);
                        let h = (val_y - zero_y).abs();
                        let bx = plot.x
                            + cat as f32 * slot
                            + (slot - group) * 0.5
                            + si as f32 * (bar_w + 2.0);
                        renderer.fill_rect(Rect::new(bx, top, bar_w, h), color);
                    }
                }
            }
            ChartEncoding::Line => {
                for (si, series) in self.series.iter().enumerate() {
                    let color = self.color(si);
                    let pts: Vec<(f32, f32)> = series
                        .y
                        .iter()
                        .enumerate()
                        .filter(|(_, v)| v.is_finite())
                        .map(|(i, &v)| {
                            let x = plot.x
                                + (i as f32 / (series.y.len() - 1).max(1) as f32) * plot.width;
                            let y = y_to_px(v);
                            (x, y)
                        })
                        .collect();
                    for pair in pts.windows(2) {
                        renderer.draw_line(pair[0].0, pair[0].1, pair[1].0, pair[1].1, color, 2.0);
                    }
                    for (x, y) in pts {
                        renderer.fill_rounded_rect(
                            Rect::new(x - 2.0, y - 2.0, 4.0, 4.0),
                            2.0,
                            color,
                        );
                    }
                }
                if let Some(first) = self.series.first() {
                    for (i, label) in first.x.iter().enumerate() {
                        if i % (categories / 6).max(1) == 0 {
                            let x =
                                plot.x + (i as f32 / (categories - 1).max(1) as f32) * plot.width;
                            renderer.draw_text_raw(
                                &truncate(label, 6),
                                x - 8.0,
                                base_y + 13.0,
                                9.0,
                                p.text_muted,
                            );
                        }
                    }
                }
            }
            ChartEncoding::Scatter => {
                for (si, series) in self.series.iter().enumerate() {
                    let color = self.color(si);
                    for (i, &v) in series.y.iter().enumerate() {
                        if !v.is_finite() {
                            continue;
                        }
                        let x =
                            plot.x + (i as f32 / (series.y.len() - 1).max(1) as f32) * plot.width;
                        let y = y_to_px(v);
                        renderer.fill_rounded_rect(
                            Rect::new(x - 3.0, y - 3.0, 6.0, 6.0),
                            3.0,
                            color,
                        );
                    }
                }
                renderer.draw_text_raw("INDEX", plot.x, base_y + 13.0, 9.0, p.text_muted);
            }
        }
    }
}

impl ChartSpec {
    /// Build a renderer for every series in the spec through existing `gpu_charts`
    /// views (single series) or the multi-series overlay plot.
    ///
    /// Contract: returns `None` while `loading` or when no numeric values exist,
    /// so callers never plot an empty or partially loaded query result.
    pub fn chart_view(&self, palette: &AgenticPalette) -> Option<impl View<Body = Never>> {
        if self.loading {
            return None;
        }
        let populated: Vec<&ChartSeries> = self.series.iter().filter(|s| !s.y.is_empty()).collect();
        let first = *populated.first()?;
        if populated.len() > 1 {
            return Some(ChartRender::Multi(MultiSeriesPlot {
                encoding: self.encoding,
                series: populated.into_iter().cloned().collect(),
                palette: palette.clone(),
            }));
        }
        Some(match self.encoding {
            ChartEncoding::Bar => ChartRender::Bar(
                BarChart::new()
                    .bars(
                        first
                            .x
                            .iter()
                            .cloned()
                            .zip(first.y.iter().copied())
                            .collect(),
                    )
                    .color(palette.accent),
            ),
            ChartEncoding::Line => {
                ChartRender::Line(LineChart::new().data(first.y.clone()).color(palette.accent))
            }
            ChartEncoding::Scatter => {
                let pts: Vec<(f32, f32)> = first
                    .y
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (i as f32, v))
                    .collect();
                let mut plot = ScatterPlot::new().points(pts);
                plot.color = palette.accent;
                ChartRender::Scatter(plot)
            }
        })
    }

    /// Bind anomaly callouts to the real plotted x length of this spec.
    ///
    /// Callout indices are mapped against the longest series so overlays line
    /// up with plotted points instead of being inferred from the callouts.
    pub fn anomaly_layer(&self, callouts: Vec<AnomalyCallout>) -> AnomalyCalloutLayer {
        let point_count = self
            .series
            .iter()
            .map(|s| s.x.len().max(s.y.len()))
            .max()
            .unwrap_or(1);
        AnomalyCalloutLayer::new(callouts).point_count(point_count)
    }
}

/// Render a card containing a declarative [`ChartSpec`] or a loading skeleton.
#[derive(Clone, Debug)]
pub struct ChartSpecCard {
    /// Canonical chart specification.
    pub spec: ChartSpec,
    /// Include the header showing title, query ID, and encoding.
    pub show_header: bool,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl ChartSpecCard {
    /// Create a card from a declarative spec.
    pub fn new(spec: ChartSpec, show_header: bool) -> Self {
        Self {
            spec,
            show_header,
            palette: AgenticPalette::default(),
        }
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for ChartSpecCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Chart spec card").value(format!(
                "{} ({})",
                self.spec.title,
                self.spec.encoding.label()
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 6.0, p.surface);
        renderer.stroke_rounded_rect(rect, 6.0, p.border, 1.0);

        let header_h = if self.show_header { 42.0 } else { 6.0 };
        if self.show_header {
            renderer.draw_text_raw(
                &truncate(&self.spec.title, 42),
                rect.x + 10.0,
                rect.y + 17.0,
                13.0,
                p.text,
            );
            let meta = format!("{} | {}", self.spec.encoding.label(), self.spec.query_id);
            renderer.draw_text_raw(
                &truncate(&meta, 42),
                rect.x + 10.0,
                rect.y + 32.0,
                10.0,
                p.text_muted,
            );
            renderer.draw_line(
                rect.x,
                rect.y + header_h,
                rect.x + rect.width,
                rect.y + header_h,
                p.border,
                1.0,
            );
        }

        let body = Rect::new(
            rect.x + 6.0,
            rect.y + header_h + 4.0,
            (rect.width - 12.0).max(1.0),
            (rect.height - header_h - 10.0).max(1.0),
        );
        if self.spec.loading {
            // Deterministic skeleton bands; animation is optional at the app layer.
            for i in 0..4 {
                let band_w = body.width
                    * match i {
                        0 => 0.85,
                        1 => 0.62,
                        2 => 0.93,
                        _ => 0.48,
                    };
                let band = Rect::new(body.x + 12.0, body.y + 16.0 + i as f32 * 28.0, band_w, 14.0);
                renderer.fill_rounded_rect(band, 3.0, theme::with_alpha(p.text, 0.42));
                renderer.stroke_rounded_rect(band, 3.0, p.accent, 1.0);
            }
            renderer.draw_text_raw(
                "LOADING QUERY",
                body.x + 12.0,
                body.y + body.height - 10.0,
                11.0,
                p.text,
            );
        } else if let Some(view) = self.spec.chart_view(&self.palette) {
            view.render(renderer, body);
        } else {
            renderer.draw_text_raw(
                "NO SERIES",
                body.x + 12.0,
                body.y + 20.0,
                11.0,
                p.text_muted,
            );
        }
        renderer.pop_clip_rect();
    }
}

/// Human-readable rationale for an agent's encoding choice plus valid alternatives.
#[derive(Debug, Clone, PartialEq)]
pub struct DataToChartRationale {
    /// Encoding the agent selected.
    pub encoding: ChartEncoding,
    /// Why that encoding fits the query result.
    pub reason: String,
    /// Alternative encodings the user can swap to in one click.
    pub alternatives: Vec<ChartEncoding>,
}

/// Inline pill that explains an encoding choice and exposes one-click swaps.
#[derive(Clone)]
pub struct RationalePill {
    /// Rationale payload.
    pub rationale: DataToChartRationale,
    /// Invoked with the chosen encoding when an alternative pill is pressed.
    pub on_swap: Option<Arc<dyn Fn(ChartEncoding) + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for RationalePill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RationalePill")
            .field("rationale", &self.rationale)
            .field("on_swap", &self.on_swap.is_some())
            .finish()
    }
}

impl RationalePill {
    /// Create a rationale pill.
    pub fn new(rationale: DataToChartRationale) -> Self {
        Self {
            rationale,
            on_swap: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Register the one-click encoding swap callback.
    pub fn on_swap(mut self, cb: Arc<dyn Fn(ChartEncoding) + Send + Sync>) -> Self {
        self.on_swap = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for RationalePill {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Note, "Data-to-chart rationale")
                .value(self.rationale.reason.clone()),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        let swap_count = self.rationale.alternatives.len();
        let reserved = if self.on_swap.is_some() {
            (swap_count as f32 * 98.0).min((rect.width * 0.45).max(0.0))
        } else {
            0.0
        };
        let mut x = rect.x + 8.0;
        let y = rect.y + 8.0;
        let max_chars = (((rect.width - 20.0 - reserved) / 6.4).max(1.0)) as usize;
        let caption = format!(
            "WHY {}? {}",
            self.rationale.encoding.label().to_uppercase(),
            self.rationale.reason
        );
        let pill = draw_pill(renderer, x, y, &truncate(&caption, max_chars), p.info, p);
        x += pill.width + 8.0;

        if let Some(cb) = &self.on_swap {
            for alt in &self.rationale.alternatives {
                if x + 92.0 > rect.x + rect.width {
                    break;
                }
                let label = format!("SWAP:{}", alt.label().to_uppercase());
                let alt = *alt;
                let cb = cb.clone();
                let press: Arc<dyn Fn() + Send + Sync> = Arc::new(move || cb(alt));
                let btn = Rect::new(x, y, 92.0, 20.0);
                draw_button(renderer, btn, &label, p.accent, p, Some(&press));
                x += btn.width + 8.0;
            }
        }
        renderer.pop_clip_rect();
    }
}

/// Kind of AI-detected feature pinned onto a plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnomalyCalloutKind {
    /// Unusual single point.
    Outlier,
    /// Change in trend direction.
    Inflection,
    /// Shaded uncertainty range.
    ConfidenceBand,
}

impl AnomalyCalloutKind {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Outlier => "outlier",
            Self::Inflection => "inflection",
            Self::ConfidenceBand => "confidence band",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Outlier => "!",
            Self::Inflection => "^",
            Self::ConfidenceBand => "~",
        }
    }
}

/// One outlier, inflection, or confidence band bound to an x index.
#[derive(Debug, Clone, PartialEq)]
pub struct AnomalyCallout {
    /// Feature classification.
    pub kind: AnomalyCalloutKind,
    /// Zero-based x index on the plot.
    pub index: usize,
    /// Short explanation shown in the callout.
    pub label: String,
    /// Normalized `(low, high)` band for [`AnomalyCalloutKind::ConfidenceBand`].
    pub band: Option<(f32, f32)>,
}

/// Overlay layer that pins detected anomalies and bands onto a plot.
#[derive(Clone, Debug)]
pub struct AnomalyCalloutLayer {
    /// Callouts to render.
    pub callouts: Vec<AnomalyCallout>,
    /// Number of x positions used to map `index` to a horizontal fraction.
    pub point_count: usize,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl AnomalyCalloutLayer {
    /// Create an overlay layer; prefer [`Self::point_count`] or
    /// [`crate::agentic_docs::ChartSpec::anomaly_layer`] to bind real data length.
    pub fn new(callouts: Vec<AnomalyCallout>) -> Self {
        let point_count = callouts
            .iter()
            .map(|c| c.index + 1)
            .max()
            .unwrap_or(1)
            .max(2);
        Self {
            callouts,
            point_count,
            palette: AgenticPalette::default(),
        }
    }

    /// Bind the overlay to the real number of plotted x positions.
    pub fn point_count(mut self, point_count: usize) -> Self {
        self.point_count = point_count.max(2);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for AnomalyCalloutLayer {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Anomaly callout layer")
                .value(format!("{} callouts", self.callouts.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rect(rect, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let pad = 16.0;
        let chart_w = (rect.width - pad * 2.0).max(1.0);
        let chart_h = (rect.height - pad * 2.0).max(1.0);
        let base_y = rect.y + rect.height - pad;
        let denom = (self.point_count - 1).max(1) as f32;
        renderer.draw_line(
            rect.x + pad - 6.0,
            base_y,
            rect.x + rect.width - pad + 6.0,
            base_y,
            p.border,
            1.0,
        );

        for (n, callout) in self.callouts.iter().enumerate() {
            let idx = callout.index.min(self.point_count.saturating_sub(1));
            let cx = rect.x + pad + (idx as f32 / denom) * chart_w;
            let color = match callout.kind {
                AnomalyCalloutKind::Outlier => p.error,
                AnomalyCalloutKind::Inflection => p.warning,
                AnomalyCalloutKind::ConfidenceBand => p.info,
            };
            if let Some((low, high)) = callout.band {
                let (lo, hi) = (low.min(high).clamp(0.0, 1.0), low.max(high).clamp(0.0, 1.0));
                let top = base_y - hi * chart_h;
                let bot = base_y - lo * chart_h;
                renderer.fill_rect(
                    Rect::new(cx - 8.0, top, 16.0, (bot - top).max(2.0)),
                    theme::with_alpha(color, 0.25),
                );
                renderer.draw_line(cx - 8.0, top, cx + 8.0, top, color, 1.0);
            }
            let pin_y = base_y - chart_h * 0.72;
            renderer.fill_rounded_rect(Rect::new(cx - 7.0, pin_y - 7.0, 14.0, 14.0), 7.0, color);
            renderer.draw_text_raw(callout.kind.glyph(), cx - 3.0, pin_y + 3.0, 10.0, p.text);
            renderer.draw_line(cx, pin_y + 7.0, cx, base_y, color, 1.0);
            let caption = truncate(&format!("{} {}", callout.kind.label(), callout.label), 26);
            let caption_w = caption.chars().count() as f32 * 6.2;
            let label_x = (cx - caption_w * 0.5)
                .max(rect.x + 6.0)
                .min(rect.x + rect.width - caption_w - 6.0);
            // Stagger by callout order (not x index) so adjacent anomalies
            // never stack their captions on the same line.
            let label_y = rect.y + 12.0 + (n % 3) as f32 * 14.0;
            renderer.draw_text_raw(&caption, label_x, label_y, 10.0, color);
        }
        renderer.pop_clip_rect();
    }
}

/// Exact query and row count behind a chart series.
#[derive(Debug, Clone, PartialEq)]
pub struct QueryProvenance {
    /// Query identifier matching [`ChartSpec::query_id`].
    pub query_id: String,
    /// SQL/code text shown verbatim in the drawer.
    pub sql: String,
    /// Number of rows returned by the query.
    pub row_count: usize,
    /// Human-readable filter predicates.
    pub predicates: Vec<String>,
}

/// Collapsible query provenance drawer with row count and filter predicates.
#[derive(Clone)]
pub struct QueryProvenanceDrawer {
    /// Query provenance payload.
    pub provenance: QueryProvenance,
    /// Expand the SQL/code view.
    pub expanded: bool,
    /// Called when the header `[+]`/`[-]` affordance is pressed; host flips `expanded`.
    pub on_toggle: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for QueryProvenanceDrawer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("QueryProvenanceDrawer")
            .field("provenance", &self.provenance)
            .field("expanded", &self.expanded)
            .field("on_toggle", &self.on_toggle.is_some())
            .finish()
    }
}

impl QueryProvenanceDrawer {
    /// Create a provenance drawer.
    pub fn new(provenance: QueryProvenance, expanded: bool) -> Self {
        Self {
            provenance,
            expanded,
            on_toggle: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a toggle callback to the header `[+]`/`[-]` affordance.
    pub fn on_toggle(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_toggle = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for QueryProvenanceDrawer {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Query provenance drawer")
                .value(format!("{} rows", self.provenance.row_count))
                .expanded(self.expanded),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let header = if self.on_toggle.is_some() {
            format!(
                "{} {}",
                if self.expanded { "[-]" } else { "[+]" },
                self.provenance.query_id
            )
        } else {
            self.provenance.query_id.clone()
        };
        renderer.draw_text_raw(
            &truncate(&header, 36),
            rect.x + 8.0,
            rect.y + 16.0,
            11.0,
            p.text,
        );
        if let Some(cb) = &self.on_toggle {
            let header_rect = crate::to_world(
                renderer,
                Rect::new(rect.x, rect.y, rect.width, p.row_height),
            );
            let cb = cb.clone();
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event: Event| {
                    if let Event::PointerDown { x, y, .. } = event
                        && header_rect.contains(x, y)
                    {
                        cb();
                    }
                }),
            );
        }
        let rows = format!("ROWS {:>5}", self.provenance.row_count);
        renderer.draw_text_raw(
            &rows,
            rect.x + rect.width - rows.chars().count() as f32 * 6.6 - 8.0,
            rect.y + 16.0,
            10.0,
            p.accent,
        );
        if self.expanded {
            renderer.draw_line(
                rect.x,
                rect.y + 24.0,
                rect.x + rect.width,
                rect.y + 24.0,
                p.border,
                1.0,
            );
            let filters = format!("WHERE {}", self.provenance.predicates.join(" AND "));
            renderer.draw_text_raw(
                &truncate(&filters, 62),
                rect.x + 8.0,
                rect.y + 40.0,
                10.0,
                p.text_muted,
            );
            let mut y = rect.y + 58.0;
            for line in self.provenance.sql.lines().take(3) {
                if y + 12.0 > rect.y + rect.height {
                    break;
                }
                renderer.draw_text_raw(&truncate(line, 68), rect.x + 10.0, y, 10.0, p.text);
                y += 16.0;
            }
        }
        renderer.pop_clip_rect();
    }
}

/// Freshness classification of a data snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FreshnessState {
    /// Snapshot lag is within the allowed threshold.
    Fresh,
    /// Snapshot lag exceeds the allowed threshold.
    Stale,
}

impl FreshnessState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Stale => "stale",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Fresh => "+",
            Self::Stale => "!",
        }
    }
}

/// Snapshot timestamp and warehouse lag metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotFreshness {
    /// Human-readable capture timestamp.
    pub captured_at: String,
    /// Observed warehouse lag in seconds.
    pub lag_secs: u64,
    /// Maximum acceptable lag in seconds.
    pub max_lag_secs: u64,
}

impl SnapshotFreshness {
    /// Classify the snapshot; at or below `max_lag_secs` is fresh.
    pub fn state(&self) -> FreshnessState {
        if self.lag_secs <= self.max_lag_secs {
            FreshnessState::Fresh
        } else {
            FreshnessState::Stale
        }
    }
}

/// Freshness badge with snapshot timestamp, lag, and re-run trigger.
#[derive(Clone)]
pub struct FreshnessBadge {
    /// Snapshot metadata.
    pub freshness: SnapshotFreshness,
    /// Called when the re-run trigger is pressed; the button renders only when attached.
    pub on_rerun: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for FreshnessBadge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FreshnessBadge")
            .field("freshness", &self.freshness)
            .field("on_rerun", &self.on_rerun.is_some())
            .finish()
    }
}

impl FreshnessBadge {
    /// Create a freshness badge; attach `on_rerun` to display the action button.
    pub fn new(freshness: SnapshotFreshness) -> Self {
        Self {
            freshness,
            on_rerun: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a re-run callback; the button only renders when present.
    pub fn on_rerun(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_rerun = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for FreshnessBadge {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Status, "Snapshot freshness").value(format!(
                "{} lag {}s",
                self.freshness.state().label(),
                self.freshness.lag_secs
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let state = self.freshness.state();
        let color = match state {
            FreshnessState::Fresh => p.success,
            FreshnessState::Stale => p.warning,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let status = format!("{} {}", state.glyph(), state.label().to_uppercase());
        draw_pill(renderer, rect.x + 8.0, rect.y + 7.0, &status, color, p);
        let meta = format!(
            "{} | lag {}s / {}s",
            self.freshness.captured_at, self.freshness.lag_secs, self.freshness.max_lag_secs
        );
        let btn_w = if self.on_rerun.is_some() { 64.0 } else { 0.0 };
        let meta_max = (((rect.width - 140.0 - btn_w) / 6.0).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&meta, meta_max),
            rect.x + 96.0,
            rect.y + 21.0,
            10.0,
            p.text,
        );
        if let Some(cb) = &self.on_rerun {
            draw_button(
                renderer,
                Rect::new(rect.x + rect.width - 72.0, rect.y + 7.0, 64.0, 20.0),
                "RE-RUN",
                p.accent,
                p,
                Some(cb),
            );
        }
        renderer.pop_clip_rect();
    }
}

/// Selection shared across charts, tables, and narrative blocks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrossFilterSelection {
    /// Dimension key, e.g. `"region"`.
    pub dimension: String,
    /// Currently selected values along that dimension.
    pub values: Vec<String>,
}

impl CrossFilterSelection {
    /// Toggle `value` in the selection, keeping values sorted and deduplicated.
    pub fn toggle(mut self, value: impl Into<String>) -> Self {
        let v = value.into();
        if let Some(pos) = self.values.iter().position(|item| item == &v) {
            self.values.remove(pos);
        } else {
            self.values.push(v);
            self.values.sort();
            self.values.dedup();
        }
        self
    }

    /// True when no values are selected (unfiltered).
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// Cross-filter / brushing bar synced across charts, tables, and the brief.
#[derive(Clone)]
pub struct CrossFilterBar {
    /// Dimension being filtered.
    pub dimension: String,
    /// Available values for the dimension.
    pub options: Vec<String>,
    /// Current selection model.
    pub selection: CrossFilterSelection,
    /// Called with the updated selection when a value pill is pressed.
    pub on_change: Option<Arc<dyn Fn(CrossFilterSelection) + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for CrossFilterBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrossFilterBar")
            .field("dimension", &self.dimension)
            .field("options", &self.options)
            .field("selection", &self.selection)
            .field("on_change", &self.on_change.is_some())
            .finish()
    }
}

impl CrossFilterBar {
    /// Create a cross-filter bar.
    pub fn new(
        dimension: impl Into<String>,
        options: Vec<String>,
        selection: CrossFilterSelection,
    ) -> Self {
        Self {
            dimension: dimension.into(),
            options,
            selection,
            on_change: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a selection-change callback.
    pub fn on_change(mut self, cb: Arc<dyn Fn(CrossFilterSelection) + Send + Sync>) -> Self {
        self.on_change = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for CrossFilterBar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Toolbar, "Cross filter bar").value(format!(
                "{}: {}",
                self.dimension,
                self.selection.values.join(",")
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        renderer.draw_text_raw(
            &truncate(&format!("FILTER:{}", self.dimension.to_uppercase()), 18),
            rect.x + 8.0,
            rect.y + 21.0,
            10.0,
            p.text_muted,
        );
        let mut x = rect.x + 108.0;
        let y = rect.y + 8.0;
        for option in &self.options {
            if x + 64.0 > rect.x + rect.width {
                break;
            }
            let active = self.selection.values.iter().any(|v| v == option);
            let label = format!(
                "{} {}",
                if active { "[x]" } else { "[ ]" },
                truncate(option, 8)
            );
            let btn_w = (label.chars().count() as f32 * 6.6 + 16.0).max(44.0);
            let btn = Rect::new(x, y, btn_w, 20.0);
            let color = if active { p.accent } else { p.text_muted };
            let press = self.on_change.as_ref().map(|cb| {
                let next = self.selection.clone().toggle(option.clone());
                let cb = cb.clone();
                Arc::new(move || cb(next.clone())) as Arc<dyn Fn() + Send + Sync>
            });
            draw_button(renderer, btn, &label, color, p, press.as_ref());
            x += btn.width + 6.0;
        }
        renderer.pop_clip_rect();
    }
}
