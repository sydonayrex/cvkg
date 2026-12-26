//! Declarative agentic data-visualization components.
//!
//! Charts are represented as structured [`ChartSpec`] values bound to a query ID
//! and rendered through the existing `gpu_charts` views — never raw HTML. The
//! surrounding components expose the *reasoning* and *lineage* behind the chart:
//! rationale/encoding swap, anomaly overlays, query provenance, freshness, and
//! cross-filter selection shared across charts, tables, and narrative prose.

use super::{AgenticPalette, draw_pill, truncate};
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

/// Type-erased render choice over the existing `gpu_charts` views.
///
/// `View` requires `Self: Sized`, so a small enum avoids trait-object coercion
/// while keeping chart rendering delegated to `gpu_charts`.
enum ChartRender {
    Bar(BarChart),
    Line(LineChart),
    Scatter(ScatterPlot),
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
        }
    }
}

impl ChartSpec {
    /// Build a renderer for the spec's first series through existing `gpu_charts` views.
    ///
    /// Contract: returns `None` while `loading` or when no numeric values exist,
    /// so callers never plot an empty or partially loaded query result.
    pub fn chart_view(&self, palette: &AgenticPalette) -> Option<impl View<Body = Never>> {
        if self.loading {
            return None;
        }
        let first = self.series.first()?;
        if first.y.is_empty() {
            return None;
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
            ChartEncoding::Line => ChartRender::Line(
                LineChart::new()
                    .data(first.y.clone())
                    .color(palette.accent),
            ),
            ChartEncoding::Scatter => {
                let pts: Vec<(f32, f32)> = first
                    .y
                    .iter()
                    .enumerate()
                    .map(|(i, &v)| (i as f32, v))
                    .collect();
                ChartRender::Scatter(ScatterPlot::new().points(pts))
            }
        })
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
            AriaProperties::new(AriaRole::Region, "Chart spec card")
                .value(format!("{} ({})", self.spec.title, self.spec.encoding.label())),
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
                let band_w = body.width * match i {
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
            renderer.draw_text_raw("NO SERIES", body.x + 12.0, body.y + 20.0, 11.0, p.text_muted);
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
                let btn = draw_pill(renderer, x, y, &label, p.accent, p);
                let alt = *alt;
                let cb = cb.clone();
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event: Event| {
                        if let Event::PointerDown { x: px, y: py, .. } = event
                            && btn.contains(px, py)
                        {
                            cb(alt);
                        }
                    }),
                );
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
    /// Create an overlay layer with an explicit point count.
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

        for callout in &self.callouts {
            let cx = rect.x + pad + (callout.index as f32 / denom) * chart_w;
            let color = match callout.kind {
                AnomalyCalloutKind::Outlier => p.error,
                AnomalyCalloutKind::Inflection => p.warning,
                AnomalyCalloutKind::ConfidenceBand => p.info,
            };
            if let Some((low, high)) = callout.band {
                let top = base_y - high.clamp(0.0, 1.0) * chart_h;
                let bot = base_y - low.clamp(0.0, 1.0) * chart_h;
                renderer.fill_rect(Rect::new(cx - 8.0, top, 16.0, (bot - top).max(2.0)), theme::with_alpha(color, 0.25));
                renderer.draw_line(cx - 8.0, top, cx + 8.0, top, color, 1.0);
            }
            let pin_y = base_y - chart_h * 0.72;
            renderer.fill_rounded_rect(Rect::new(cx - 7.0, pin_y - 7.0, 14.0, 14.0), 7.0, color);
            renderer.draw_text_raw(
                callout.kind.glyph(),
                cx - 3.0,
                pin_y + 3.0,
                10.0,
                p.text,
            );
            renderer.draw_line(cx, pin_y + 7.0, cx, base_y, color, 1.0);
            let caption = truncate(&format!("{} {}", callout.kind.label(), callout.label), 26);
            let caption_w = caption.chars().count() as f32 * 6.2;
            let label_x = (cx - caption_w * 0.5)
                .max(rect.x + 6.0)
                .min(rect.x + rect.width - caption_w - 6.0);
            let label_y = rect.y + if callout.index % 2 == 0 { 14.0 } else { 28.0 };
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
#[derive(Clone, Debug)]
pub struct QueryProvenanceDrawer {
    /// Query provenance payload.
    pub provenance: QueryProvenance,
    /// Expand the SQL/code view.
    pub expanded: bool,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl QueryProvenanceDrawer {
    /// Create a provenance drawer.
    pub fn new(provenance: QueryProvenance, expanded: bool) -> Self {
        Self {
            provenance,
            expanded,
            palette: AgenticPalette::default(),
        }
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
                .value(format!("{} rows", self.provenance.row_count)),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let header = format!(
            "{} {}",
            if self.expanded { "[-]" } else { "[+]" },
            self.provenance.query_id
        );
        renderer.draw_text_raw(&truncate(&header, 36), rect.x + 8.0, rect.y + 16.0, 11.0, p.text);
        let rows = format!("ROWS {:>5}", self.provenance.row_count);
        renderer.draw_text_raw(
            &rows,
            rect.x + rect.width - rows.chars().count() as f32 * 6.6 - 8.0,
            rect.y + 16.0,
            10.0,
            p.accent,
        );
        if self.expanded {
            renderer.draw_line(rect.x, rect.y + 24.0, rect.x + rect.width, rect.y + 24.0, p.border, 1.0);
            let filters = format!("WHERE {}", self.provenance.predicates.join(" AND "));
            renderer.draw_text_raw(&truncate(&filters, 62), rect.x + 8.0, rect.y + 40.0, 10.0, p.text_muted);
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
    /// Show the re-run action button (only drawn when a callback is attached).
    pub show_rerun: bool,
    /// Called when the re-run trigger is pressed.
    pub on_rerun: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for FreshnessBadge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FreshnessBadge")
            .field("freshness", &self.freshness)
            .field("show_rerun", &self.show_rerun)
            .field("on_rerun", &self.on_rerun.is_some())
            .finish()
    }
}

impl FreshnessBadge {
    /// Create a freshness badge.
    pub fn new(freshness: SnapshotFreshness, show_rerun: bool) -> Self {
        Self {
            freshness,
            show_rerun,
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
            AriaProperties::new(AriaRole::Status, "Snapshot freshness")
                .value(format!("{} lag {}s", self.freshness.state().label(), self.freshness.lag_secs)),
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
        let btn_w = if self.show_rerun && self.on_rerun.is_some() { 64.0 } else { 0.0 };
        let meta_max = (((rect.width - 140.0 - btn_w) / 6.0).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&meta, meta_max),
            rect.x + 96.0,
            rect.y + 21.0,
            10.0,
            p.text,
        );
        if self.show_rerun
            && let Some(cb) = &self.on_rerun
        {
            let btn = Rect::new(rect.x + rect.width - 72.0, rect.y + 7.0, 64.0, 20.0);
            renderer.fill_rounded_rect(btn, 4.0, theme::with_alpha(p.accent, 0.18));
            renderer.stroke_rounded_rect(btn, 4.0, p.border, 1.0);
            renderer.draw_text_raw("RE-RUN", btn.x + 8.0, btn.y + 14.0, 10.0, p.accent);
            let cb = cb.clone();
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |event: Event| {
                    if let Event::PointerDown { x, y, .. } = event
                        && btn.contains(x, y)
                    {
                        cb();
                    }
                }),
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
            AriaProperties::new(AriaRole::Toolbar, "Cross filter bar")
                .value(format!("{}: {}", self.dimension, self.selection.values.join(","))),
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
            let label = format!("{} {}", if active { "[x]" } else { "[ ]" }, truncate(option, 8));
            let btn = draw_pill(
                renderer,
                x,
                y,
                &label,
                if active { p.accent } else { p.text_muted },
                p,
            );
            if let Some(cb) = &self.on_change {
                let next = self.selection.clone().toggle(option.clone());
                let cb = cb.clone();
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event: Event| {
                        if let Event::PointerDown { x: px, y: py, .. } = event
                            && btn.contains(px, py)
                        {
                            cb(next.clone());
                        }
                    }),
                );
            }
            x += btn.width + 6.0;
        }
        renderer.pop_clip_rect();
    }
}
