//! Agentic data-visualization, office production, and cross-cutting glue components.
//!
//! The data/layout/prose decoupling rule from `agentic_ai_design_system_components.md`
//! governs this module: charts are declarative specs bound to query IDs, briefs are
//! AST blocks with section locks, and exports render from canonical state. No
//! component here embeds raw HTML or owns a query/export/sync transport — those
//! stay at the application layer behind typed callbacks.

pub mod chart_spec;
pub mod context_meter;
pub mod glue;
pub mod office;

pub use chart_spec::{
    AnomalyCallout, AnomalyCalloutKind, AnomalyCalloutLayer, ChartEncoding, ChartSeries, ChartSpec,
    ChartSpecCard, CrossFilterBar, CrossFilterSelection, DataToChartRationale, FreshnessBadge,
    FreshnessState, QueryProvenance, QueryProvenanceDrawer, RationalePill, SnapshotFreshness,
};
pub use context_meter::{ContextMeterPalette, ContextMeterState, ContextTokenMeter};
pub use glue::{
    AssumptionChipState, AssumptionParameterChip, CheckpointBranchBar, CheckpointState,
    EvidenceCounts, EvidenceKind, EvidenceLineageDrawer, EvidenceLink, HumanSignoffLockToggle,
    LockState, PublishSyncActionCard, PublishSyncState, SchemaGuardState, SchemaTypeGuardCard,
};
pub use office::{
    BoundGridFormulaCell, BrandGuardrailBar, BrandGuardrailFlag, BrandTokenGuardrailBar,
    BriefSection, BriefSectionAction, BriefSectionKind, ExportFormat, ExportPreflightIssue,
    ExportRenditionInspector, FormulaCell, FormulaCellKind, RedlineDiffPill, RedlineKind,
    SectionedBriefBlock, SlideDeckFrameStrip, SlideFrame, TocClaimMap, TocClaimNode,
};

use crate::theme;

/// Shared theme-derived palette for agentic document and data-viz components.
///
/// Every role is sourced from [`crate::theme`] so light, dark, and custom themes
/// stay coherent. `.with_*` builders let hosts override individual roles while
/// leaving the rest theme-driven.
#[derive(Debug, Clone, PartialEq)]
pub struct AgenticPalette {
    /// Card/panel background.
    pub surface: [f32; 4],
    /// Elevated surface for overlays, tooltips, and drawers.
    pub surface_elevated: [f32; 4],
    /// Primary text.
    pub text: [f32; 4],
    /// Secondary text for metadata and captions.
    pub text_muted: [f32; 4],
    /// Separator and card outline.
    pub border: [f32; 4],
    /// Active/interactive accent.
    pub accent: [f32; 4],
    /// Positive/verified/fresh state.
    pub success: [f32; 4],
    /// Caution/coerced/stale state.
    pub warning: [f32; 4],
    /// Blocked/critical/stale danger state.
    pub error: [f32; 4],
    /// Informational/neutral accent.
    pub info: [f32; 4],
    /// Skeleton shimmer base.
    pub skeleton: [f32; 4],
    /// Row height used across compact agentic surfaces, in logical pixels.
    pub row_height: f32,
}

impl Default for AgenticPalette {
    /// Resolve every role from the active CVKG theme.
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            surface_elevated: theme::surface_overlay(),
            text: theme::text(),
            text_muted: theme::text_muted(),
            border: theme::border_strong(),
            accent: theme::accent(),
            success: theme::success(),
            warning: theme::warning(),
            error: theme::error_color(),
            info: theme::info(),
            skeleton: theme::skeleton_base(),
            row_height: 24.0,
        }
    }
}

impl AgenticPalette {
    /// Override the primary surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }

    /// Override the elevated surface color.
    pub fn with_surface_elevated(mut self, c: [f32; 4]) -> Self {
        self.surface_elevated = c;
        self
    }

    /// Override the primary text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }

    /// Override the muted text color.
    pub fn with_text_muted(mut self, c: [f32; 4]) -> Self {
        self.text_muted = c;
        self
    }

    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }

    /// Override the accent color.
    pub fn with_accent(mut self, c: [f32; 4]) -> Self {
        self.accent = c;
        self
    }

    /// Override the success color.
    pub fn with_success(mut self, c: [f32; 4]) -> Self {
        self.success = c;
        self
    }

    /// Override the warning color.
    pub fn with_warning(mut self, c: [f32; 4]) -> Self {
        self.warning = c;
        self
    }

    /// Override the error color.
    pub fn with_error(mut self, c: [f32; 4]) -> Self {
        self.error = c;
        self
    }

    /// Override the info color.
    pub fn with_info(mut self, c: [f32; 4]) -> Self {
        self.info = c;
        self
    }

    /// Override the skeleton base color.
    pub fn with_skeleton(mut self, c: [f32; 4]) -> Self {
        self.skeleton = c;
        self
    }

    /// Override the compact row height.
    pub fn with_row_height(mut self, h: f32) -> Self {
        self.row_height = h;
        self
    }

    /// Distinct, theme-derived color for a plotted series by zero-based index.
    ///
    /// Cycles through the palette's semantic roles so multi-series charts never
    /// reuse the same color for adjacent series and always honor host overrides.
    pub fn series_color(&self, index: usize) -> [f32; 4] {
        match index % 5 {
            0 => self.accent,
            1 => self.success,
            2 => self.info,
            3 => self.warning,
            _ => self.error,
        }
    }
}

/// Truncate `text` to `max_chars`, appending `"…"` when clipped.
///
/// Shared by compact agentic surfaces so long queries, citations, and prose
/// never overflow their card bounds.
pub(crate) fn truncate(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let prefix: String = text.chars().take(max_chars - 1).collect();
    format!("{prefix}…")
}

/// Draw a themed pill/badge with a non-color text label and glyph.
///
/// Returns the rectangle of the pill so callers can attach hit-testing handlers.
pub(crate) fn draw_pill(
    renderer: &mut dyn cvkg_core::Renderer,
    x: f32,
    y: f32,
    label: &str,
    color: [f32; 4],
    palette: &AgenticPalette,
) -> cvkg_core::Rect {
    // Measure when the renderer supports text shaping; fall back to a generous
    // 10px glyph estimate so labels never spill past the pill border.
    let measured = renderer.measure_text(label, 10.0).0;
    let estimated = label.chars().count() as f32 * 6.6;
    let w = (measured.max(estimated) + 16.0).max(44.0);
    let h = 20.0;
    let rect = cvkg_core::Rect::new(x, y, w, h);
    renderer.fill_rounded_rect(rect, 4.0, theme::with_alpha(color, 0.18));
    renderer.stroke_rounded_rect(rect, 4.0, palette.border, 1.0);
    renderer.draw_text_raw(label, x + 7.0, y + 14.0, 10.0, color);
    rect
}

/// Draw a themed compact action button and register its pointerdown handler.
///
/// Shared across agentic chart, office, and glue views so button geometry,
/// palette usage, and hit-testing cannot drift between components. When
/// `on_press` is `None` the button is still drawn as a display-only affordance
/// but registers no inert handler.
pub(crate) fn draw_button(
    renderer: &mut dyn cvkg_core::Renderer,
    rect: cvkg_core::Rect,
    label: &str,
    color: [f32; 4],
    palette: &AgenticPalette,
    on_press: Option<&std::sync::Arc<dyn Fn() + Send + Sync>>,
) {
    renderer.fill_rounded_rect(rect, 3.0, theme::with_alpha(color, 0.18));
    renderer.stroke_rounded_rect(rect, 3.0, palette.border, 1.0);
    renderer.draw_text_raw(label, rect.x + 6.0, rect.y + rect.height * 0.7, 9.0, color);
    if let Some(cb) = on_press {
        let cb = cb.clone();
        let hit = crate::to_world(renderer, rect);
        renderer.register_handler(
            "pointerdown",
            std::sync::Arc::new(move |event: cvkg_core::Event| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = event
                    && hit.contains(x, y)
                {
                    cb();
                }
            }),
        );
    }
}
