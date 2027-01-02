//! Office document and production components.
//!
//! Briefs are modeled as AST sections with explicit locks, slide layouts carry
//! aspect-ratio and overflow metadata, grid cells distinguish static/formula/
//! agent-derived values with hoverable citations, and export pre-flight reads
//! canonical state instead of ad-hoc rendered markup.

use super::{AgenticPalette, draw_button, draw_pill, truncate};
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

// ── 1. Sectioned Brief / Memo Block ─────────────────────────────────────────

/// Canonical section roles of an agentic brief or memo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BriefSectionKind {
    /// High-level conclusion and headline numbers.
    ExecutiveSummary,
    /// Explicit assumptions and defaults used to compute numbers.
    Assumptions,
    /// Known risks, caveats, and stale-data warnings.
    Risks,
    /// Concrete follow-up actions.
    NextSteps,
}

impl BriefSectionKind {
    /// Canonical human-readable section heading.
    pub fn label(self) -> &'static str {
        match self {
            Self::ExecutiveSummary => "Executive Summary",
            Self::Assumptions => "Assumptions",
            Self::Risks => "Risks",
            Self::NextSteps => "Next Steps",
        }
    }
}

/// One AST block of a brief with a human lock flag.
#[derive(Debug, Clone, PartialEq)]
pub struct BriefSection {
    /// Semantic section role.
    pub kind: BriefSectionKind,
    /// Heading shown in the block.
    pub title: String,
    /// Prose content for this section.
    pub prose: String,
    /// When true, later agent passes must not overwrite this section.
    pub locked: bool,
}

/// Per-section editing action emitted by [`SectionedBriefBlock`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BriefSectionAction {
    /// Regenerate prose from canonical evidence.
    Regenerate,
    /// Shorten prose while preserving claims.
    Tighten,
    /// Rewrite prose in a named tone (e.g. `"neutral"`).
    Tone(String),
}

/// AST-backed brief block with per-section regenerate/tighten/tone controls.
#[derive(Clone)]
pub struct SectionedBriefBlock {
    /// Ordered canonical sections.
    pub sections: Vec<BriefSection>,
    /// Called with `(section_index, action)` when a control is pressed.
    /// Locked sections never emit actions.
    pub on_action: Option<Arc<dyn Fn(usize, BriefSectionAction) + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for SectionedBriefBlock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SectionedBriefBlock")
            .field("sections", &self.sections)
            .field("on_action", &self.on_action.is_some())
            .finish()
    }
}

impl SectionedBriefBlock {
    /// Create a brief block from AST sections.
    pub fn new(sections: Vec<BriefSection>) -> Self {
        Self {
            sections,
            on_action: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Register the per-section action callback.
    pub fn on_action(mut self, cb: Arc<dyn Fn(usize, BriefSectionAction) + Send + Sync>) -> Self {
        self.on_action = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for SectionedBriefBlock {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Sectioned brief")
                .value(format!("{} sections", self.sections.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let header_h = 24.0;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 6.0, p.surface);
        renderer.stroke_rounded_rect(rect, 6.0, p.border, 1.0);
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            p.surface_elevated,
        );
        renderer.draw_text_raw("BRIEF SECTIONS", rect.x + 10.0, rect.y + 16.0, crate::theme::font_scale(11.0), p.text);
        let lock_hint = format!(
            "{} LOCKED",
            self.sections.iter().filter(|s| s.locked).count()
        );
        renderer.draw_text_raw(
            &lock_hint,
            rect.x + rect.width - lock_hint.chars().count() as f32 * 6.2 - 10.0,
            rect.y + 16.0,
            crate::theme::font_scale(10.0),
            p.warning,
        );

        let mut y = rect.y + header_h;
        for (idx, section) in self.sections.iter().enumerate() {
            let prose_chars = ((rect.width - 30.0) / 6.4).max(1.0) as usize;
            let row_h = 62.0;
            if y + row_h > rect.y + rect.height {
                break;
            }
            renderer.draw_line(rect.x, y, rect.x + rect.width, y, p.border, 1.0);
            let heading = format!(
                "{} {}",
                if section.locked { "[LOCK]" } else { "[EDIT]" },
                section.title
            );
            renderer.draw_text_raw(
                &truncate(&heading, 44),
                rect.x + 10.0,
                y + 16.0,
                crate::theme::font_scale(12.0),
                if section.locked { p.warning } else { p.text },
            );
            renderer.draw_text_raw(
                &truncate(&section.prose, prose_chars),
                rect.x + 10.0,
                y + 34.0,
                crate::theme::font_scale(11.0),
                p.text_muted,
            );

            if let Some(cb) = &self.on_action
                && !section.locked
            {
                let mut bx = rect.x + rect.width - 214.0;
                for (label, action) in [
                    ("REGEN", BriefSectionAction::Regenerate),
                    ("TIGHTEN", BriefSectionAction::Tighten),
                    ("TONE", BriefSectionAction::Tone("neutral".into())),
                ] {
                    let cb = cb.clone();
                    let action = action.clone();
                    let press: Arc<dyn Fn() + Send + Sync> =
                        Arc::new(move || cb(idx, action.clone()));
                    draw_button(
                        renderer,
                        Rect::new(bx, y + 41.0, 62.0, 17.0),
                        label,
                        p.accent,
                        p,
                        Some(&press),
                    );
                    bx += 68.0;
                }
            }
            y += row_h;
        }
        renderer.pop_clip_rect();
    }
}

// ── 2. Slide / Deck Frame Strip ─────────────────────────────────────────────

/// One slide thumbnail in a [`SlideDeckFrameStrip`].
#[derive(Debug, Clone, PartialEq)]
pub struct SlideFrame {
    /// Slide heading.
    pub title: String,
    /// Visible bullet lines.
    pub bullets: Vec<String>,
    /// True when content exceeds the master-layout safe area.
    pub overflow: bool,
    /// Width / height ratio locked to the deck master.
    pub aspect_ratio: f32,
}

/// Thumbnail rail + master-layout inspector with overflow and aspect warnings.
#[derive(Clone, Debug)]
pub struct SlideDeckFrameStrip {
    /// Ordered slide frames.
    pub frames: Vec<SlideFrame>,
    /// Index of the inspected slide.
    pub selected: usize,
    /// Name of the deck master layout.
    pub master_layout: String,
    /// Canonical master width/height ratio every frame is validated against.
    pub master_aspect_ratio: f32,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl SlideDeckFrameStrip {
    /// Create a frame strip with master-layout metadata and a 16:9 default master ratio.
    pub fn new(frames: Vec<SlideFrame>, selected: usize, master_layout: impl Into<String>) -> Self {
        Self {
            frames,
            selected,
            master_layout: master_layout.into(),
            master_aspect_ratio: 16.0 / 9.0,
            palette: AgenticPalette::default(),
        }
    }

    /// Override the canonical master aspect ratio used to validate every frame.
    pub fn master_aspect_ratio(mut self, ratio: f32) -> Self {
        self.master_aspect_ratio = ratio;
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Indices of frames that violate the master aspect ratio or overflow the safe area.
    pub fn warnings(&self) -> Vec<String> {
        self.frames
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                let mut notes = Vec::new();
                if f.overflow {
                    notes.push("overflow".to_string());
                }
                if (f.aspect_ratio - self.master_aspect_ratio).abs() > 0.01 {
                    notes.push("aspect mismatch".to_string());
                }
                if notes.is_empty() {
                    None
                } else {
                    Some(format!("slide {}: {}", i + 1, notes.join(", ")))
                }
            })
            .collect()
    }
}

impl View for SlideDeckFrameStrip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Slide deck frame strip").value(format!(
                "{} slides, master {}",
                self.frames.len(),
                self.master_layout
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 6.0, p.surface);
        renderer.stroke_rounded_rect(rect, 6.0, p.border, 1.0);
        let master_note = format!("MASTER: {}", truncate(&self.master_layout, 22));
        renderer.draw_text_raw(&master_note, rect.x + 10.0, rect.y + 15.0, crate::theme::font_scale(10.0), p.text);
        let aspect = format!("MASTER {:.2}", self.master_aspect_ratio);
        renderer.draw_text_raw(
            &aspect,
            rect.x + rect.width - aspect.chars().count() as f32 * 6.2 - 10.0,
            rect.y + 15.0,
            crate::theme::font_scale(10.0),
            p.info,
        );
        renderer.draw_line(
            rect.x,
            rect.y + 22.0,
            rect.x + rect.width,
            rect.y + 22.0,
            p.border,
            1.0,
        );

        let mut x = rect.x + 10.0;
        let thumb_w = 82.0;
        let thumb_h = 62.0;
        for (i, frame) in self.frames.iter().enumerate() {
            if x + thumb_w > rect.x + rect.width - 8.0 {
                break;
            }
            let thumb = Rect::new(x, rect.y + 30.0, thumb_w, thumb_h);
            renderer.fill_rounded_rect(thumb, 3.0, p.surface_elevated);
            renderer.stroke_rounded_rect(
                thumb,
                3.0,
                if i == self.selected {
                    p.accent
                } else {
                    p.border
                },
                if i == self.selected { 2.0 } else { 1.0 },
            );
            renderer.draw_text_raw(
                &truncate(&frame.title, 12),
                x + 4.0,
                thumb.y + 13.0,
                crate::theme::font_scale(9.0),
                p.text,
            );
            let bullet_limit = if frame.overflow { 1 } else { 2 };
            for (b, bullet) in frame.bullets.iter().take(bullet_limit).enumerate() {
                renderer.draw_text_raw(
                    &truncate(bullet, 12),
                    x + 4.0,
                    thumb.y + 27.0 + b as f32 * 10.0,
                    crate::theme::font_scale(8.0),
                    p.text_muted,
                );
            }
            if frame.overflow {
                renderer.draw_text_raw("! OVF", x + 4.0, thumb.y + 48.0, crate::theme::font_scale(8.0), p.warning);
            }
            x += thumb_w + 8.0;
        }

        let warn = self.warnings().join(" | ");
        let warn_color = if warn.is_empty() {
            p.success
        } else {
            p.warning
        };
        let warn_label = if warn.is_empty() {
            "+ NO LAYOUT WARNINGS".to_string()
        } else {
            format!("! {warn}")
        };
        renderer.draw_text_raw(
            &truncate(&warn_label, 64),
            rect.x + 10.0,
            rect.y + rect.height - 10.0,
            crate::theme::font_scale(10.0),
            warn_color,
        );
        renderer.pop_clip_rect();
    }
}

// ── 3. Bound Grid / Formula Cell ────────────────────────────────────────────

/// Origin of a grid cell's displayed value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FormulaCellKind {
    /// Literal value typed by a human.
    Static,
    /// Evaluated spreadsheet formula.
    Formula,
    /// Value produced by an agent with a source citation.
    AgentDerived,
}

impl FormulaCellKind {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Formula => "formula",
            Self::AgentDerived => "agent",
        }
    }
}

/// One cell in a bound spreadsheet-like grid.
#[derive(Debug, Clone, PartialEq)]
pub struct FormulaCell {
    /// Cell identifier (e.g. `"B1"`).
    pub id: String,
    /// Raw input (literal, formula, or agent expression).
    pub raw: String,
    /// Canonical computed/displayed value.
    pub value: String,
    /// Cell origin classification.
    pub kind: FormulaCellKind,
    /// Source citation shown on hover for agent-derived cells.
    pub citation: Option<String>,
}

/// Grid row of typed cells with citation hover for agent-derived values.
#[derive(Clone, Debug)]
pub struct BoundGridFormulaCell {
    /// Cells shown in order.
    pub cells: Vec<FormulaCell>,
    /// Index of the hovered/selected cell whose citation is expanded.
    pub selected: usize,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl BoundGridFormulaCell {
    /// Create a grid view with a selected cell index.
    pub fn new(cells: Vec<FormulaCell>, selected: usize) -> Self {
        Self {
            cells,
            selected,
            palette: AgenticPalette::default(),
        }
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for BoundGridFormulaCell {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Grid, "Bound formula grid")
                .value(format!("{} cells", self.cells.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let header_h = 22.0;
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            p.surface_elevated,
        );
        renderer.draw_text_raw("ID", rect.x + 8.0, rect.y + 15.0, crate::theme::font_scale(10.0), p.text_muted);
        renderer.draw_text_raw("RAW", rect.x + 46.0, rect.y + 15.0, crate::theme::font_scale(10.0), p.text_muted);
        renderer.draw_text_raw("VALUE", rect.x + 210.0, rect.y + 15.0, crate::theme::font_scale(10.0), p.text_muted);
        renderer.draw_text_raw("SOURCE", rect.x + 292.0, rect.y + 15.0, crate::theme::font_scale(10.0), p.text_muted);

        let row_h = p.row_height;
        for (i, cell) in self.cells.iter().enumerate() {
            let row_y = rect.y + header_h + i as f32 * row_h;
            if row_y + row_h > rect.y + rect.height {
                break;
            }
            if i == self.selected {
                renderer.fill_rect(
                    Rect::new(rect.x, row_y, rect.width, row_h),
                    theme::with_alpha(p.accent, 0.12),
                );
            }
            renderer.draw_line(
                rect.x,
                row_y + row_h - 1.0,
                rect.x + rect.width,
                row_y + row_h - 1.0,
                p.border,
                1.0,
            );
            let color = match cell.kind {
                FormulaCellKind::Static => p.text,
                FormulaCellKind::Formula => p.info,
                FormulaCellKind::AgentDerived => p.accent,
            };
            renderer.draw_text_raw(&cell.id, rect.x + 8.0, row_y + 16.0, crate::theme::font_scale(10.0), p.text_muted);
            renderer.draw_text_raw(
                &truncate(&cell.raw, 22),
                rect.x + 46.0,
                row_y + 16.0,
                crate::theme::font_scale(10.0),
                color,
            );
            renderer.draw_text_raw(
                &truncate(&cell.value, 10),
                rect.x + 210.0,
                row_y + 16.0,
                crate::theme::font_scale(10.0),
                p.text,
            );
            renderer.draw_text_raw(cell.kind.label(), rect.x + 292.0, row_y + 16.0, crate::theme::font_scale(10.0), color);
        }
        if let Some(cell) = self.cells.get(self.selected)
            && let Some(citation) = &cell.citation
        {
            let y = rect.y + rect.height - 14.0;
            renderer.draw_text_raw(
                &truncate(&format!("CITE {} -> {}", cell.id, citation), 68),
                rect.x + 8.0,
                y,
                crate::theme::font_scale(10.0),
                p.accent,
            );
        }
        renderer.pop_clip_rect();
    }
}

// ── 4. Template & Brand-Token Guardrail Bar ─────────────────────────────────

/// Category of brand-template drift flagged before export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrandGuardrailFlag {
    /// Font family, size, or weight drift.
    Typography,
    /// Palette/token drift.
    Palette,
    /// Margin or safe-area drift.
    Margin,
    /// Header/footer content drift.
    HeaderFooter,
}

impl BrandGuardrailFlag {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Typography => "typography",
            Self::Palette => "palette",
            Self::Margin => "margin",
            Self::HeaderFooter => "header/footer",
        }
    }
}

/// Guardrail bar flagging typography, palette, margin, and header/footer drift.
#[derive(Clone, Debug)]
pub struct BrandTokenGuardrailBar {
    /// Template/master name being enforced.
    pub template: String,
    /// Detected drift categories; empty means compliant.
    pub flags: Vec<BrandGuardrailFlag>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl BrandTokenGuardrailBar {
    /// Create a guardrail bar for a template and its detected drift flags.
    pub fn new(template: impl Into<String>, flags: Vec<BrandGuardrailFlag>) -> Self {
        Self {
            template: template.into(),
            flags,
            palette: AgenticPalette::default(),
        }
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

/// Alias matching the canonical section title.
pub type BrandGuardrailBar = BrandTokenGuardrailBar;

impl View for BrandTokenGuardrailBar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Status, "Brand token guardrail")
                .value(format!("{} drift flags", self.flags.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let status = if self.flags.is_empty() {
            draw_pill(renderer, rect.x + 8.0, rect.y + 8.0, "+ OK", p.success, p)
        } else {
            draw_pill(
                renderer,
                rect.x + 8.0,
                rect.y + 8.0,
                &format!("! {} DRIFT", self.flags.len()),
                p.warning,
                p,
            )
        };
        let mut x = status.x + status.width + 10.0;
        renderer.draw_text_raw(
            &truncate(&self.template, 20),
            x,
            rect.y + 21.0,
            crate::theme::font_scale(10.0),
            p.text,
        );
        x += 130.0;
        for flag in &self.flags {
            if x + 110.0 > rect.x + rect.width {
                break;
            }
            x += draw_pill(renderer, x, rect.y + 8.0, flag.label(), p.warning, p).width + 6.0;
        }
        renderer.pop_clip_rect();
    }
}

// ── 5. Table-of-Contents & Claim Map ────────────────────────────────────────

/// Outline entry linking a KPI, table, chart, or section to its evidence node.
#[derive(Debug, Clone, PartialEq)]
pub struct TocClaimNode {
    /// Human-readable outline label.
    pub label: String,
    /// Section index in the canonical brief AST.
    pub section_index: usize,
    /// Evidence node identifier (query ID, ontology entity, or source file).
    pub evidence_node: String,
}

/// Outline that maps every brief claim back to an evidence node.
#[derive(Clone, Debug)]
pub struct TocClaimMap {
    /// Ordered outline nodes.
    pub nodes: Vec<TocClaimNode>,
    /// Index of the selected claim.
    pub selected: usize,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl TocClaimMap {
    /// Create a claim map with a selected node.
    pub fn new(nodes: Vec<TocClaimNode>, selected: usize) -> Self {
        Self {
            nodes,
            selected,
            palette: AgenticPalette::default(),
        }
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for TocClaimMap {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Navigation, "Table of contents and claim map")
                .value(format!("{} claims", self.nodes.len())),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        renderer.draw_text_raw(
            "OUTLINE -> EVIDENCE",
            rect.x + 8.0,
            rect.y + 15.0,
            crate::theme::font_scale(10.0),
            p.text_muted,
        );
        let row_h = p.row_height;
        for (i, node) in self.nodes.iter().enumerate() {
            let y = rect.y + 22.0 + i as f32 * row_h;
            if y + row_h > rect.y + rect.height {
                break;
            }
            if i == self.selected {
                renderer.fill_rect(
                    Rect::new(rect.x, y, rect.width, row_h),
                    theme::with_alpha(p.accent, 0.12),
                );
            }
            let label = format!("S{} {}", node.section_index + 1, truncate(&node.label, 20));
            renderer.draw_text_raw(&label, rect.x + 8.0, y + 16.0, crate::theme::font_scale(10.0), p.text);
            renderer.draw_text_raw("=>", rect.x + 196.0, y + 16.0, crate::theme::font_scale(10.0), p.accent);
            renderer.draw_text_raw(
                &truncate(&node.evidence_node, 30),
                rect.x + 218.0,
                y + 16.0,
                crate::theme::font_scale(10.0),
                p.info,
            );
        }
        renderer.pop_clip_rect();
    }
}

// ── 6. Redline / Track-Changes Diff Pill ────────────────────────────────────

/// Whether a redline proposes an agent rewrite or protects a human lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RedlineKind {
    /// Agent-proposed rewrite of a paragraph or cell.
    AgentRewrite,
    /// Human-locked content that would be clobbered.
    HumanLocked,
}

impl RedlineKind {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::AgentRewrite => "agent rewrite",
            Self::HumanLocked => "human locked",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::AgentRewrite => "~",
            Self::HumanLocked => "#",
        }
    }
}

/// Accept/reject pill for paragraph- or cell-level redlines.
#[derive(Clone)]
pub struct RedlineDiffPill {
    /// Redline classification.
    pub kind: RedlineKind,
    /// Paragraph or cell scope identifier.
    pub scope: String,
    /// Previous text/value.
    pub before: String,
    /// Proposed text/value.
    pub after: String,
    /// Called when Accept is pressed.
    pub on_accept: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Called when Reject is pressed.
    pub on_reject: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for RedlineDiffPill {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedlineDiffPill")
            .field("kind", &self.kind)
            .field("scope", &self.scope)
            .field("before", &self.before)
            .field("after", &self.after)
            .field("on_accept", &self.on_accept.is_some())
            .field("on_reject", &self.on_reject.is_some())
            .finish()
    }
}

impl RedlineDiffPill {
    /// Create a redline pill for a paragraph or cell.
    pub fn new(
        kind: RedlineKind,
        scope: impl Into<String>,
        before: impl Into<String>,
        after: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            scope: scope.into(),
            before: before.into(),
            after: after.into(),
            on_accept: None,
            on_reject: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach an accept callback (button renders only when present).
    pub fn on_accept(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_accept = Some(cb);
        self
    }

    /// Attach a reject callback (button renders only when present).
    pub fn on_reject(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_reject = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for RedlineDiffPill {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Redline diff pill").value(format!(
                "{} {}",
                self.kind.label(),
                self.scope
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.kind {
            RedlineKind::AgentRewrite => p.info,
            RedlineKind::HumanLocked => p.warning,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let header = format!(
            "{} {} | {}",
            self.kind.glyph(),
            self.kind.label(),
            self.scope
        );
        renderer.draw_text_raw(
            &truncate(&header, 46),
            rect.x + 8.0,
            rect.y + 15.0,
            crate::theme::font_scale(10.0),
            color,
        );
        renderer.draw_text_raw(
            &truncate(&format!("- {}", self.before), 54),
            rect.x + 8.0,
            rect.y + 32.0,
            crate::theme::font_scale(10.0),
            p.text_muted,
        );
        renderer.draw_text_raw(
            &truncate(&format!("+ {}", self.after), 54),
            rect.x + 8.0,
            rect.y + 47.0,
            crate::theme::font_scale(10.0),
            p.text,
        );

        let mut bx = rect.x + rect.width - 124.0;
        for (label, cb) in [("ACCEPT", &self.on_accept), ("REJECT", &self.on_reject)] {
            if let Some(cb) = cb {
                draw_button(
                    renderer,
                    Rect::new(bx, rect.y + 8.0, 56.0, 20.0),
                    label,
                    color,
                    p,
                    Some(cb),
                );
                bx += 60.0;
            }
        }
        renderer.pop_clip_rect();
    }
}

// ── 7. Export & Rendition Inspector ─────────────────────────────────────────

/// Downloadable export format target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// Word document.
    Docx,
    /// Slide deck.
    Pptx,
    /// Spreadsheet.
    Xlsx,
    /// Fixed-layout PDF.
    Pdf,
}

impl ExportFormat {
    /// Canonical file extension for this target.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Docx => "docx",
            Self::Pptx => "pptx",
            Self::Xlsx => "xlsx",
            Self::Pdf => "pdf",
        }
    }
}

/// Pre-flight rendition problem detected before export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportPreflightIssue {
    /// Table extends past the printable/design safe area.
    ClippedTable,
    /// Heading stranded at the bottom of a page or slide.
    OrphanedHeading,
    /// Required font is unavailable on the export target.
    MissingFont,
}

impl ExportPreflightIssue {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::ClippedTable => "clipped table",
            Self::OrphanedHeading => "orphaned heading",
            Self::MissingFont => "missing font",
        }
    }
}

/// Pre-flight inspector for format targets and rendition issues.
#[derive(Clone)]
pub struct ExportRenditionInspector {
    /// Enabled downloadable format targets.
    pub targets: Vec<ExportFormat>,
    /// Pre-flight problems found in canonical state.
    pub issues: Vec<ExportPreflightIssue>,
    /// True when the rendition is cleared for export.
    pub ready: bool,
    /// Called with the chosen format when a target pill is pressed.
    /// Targets are display-only when no callback is attached.
    pub on_export: Option<Arc<dyn Fn(ExportFormat) + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for ExportRenditionInspector {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExportRenditionInspector")
            .field("targets", &self.targets)
            .field("issues", &self.issues)
            .field("ready", &self.ready)
            .field("on_export", &self.on_export.is_some())
            .finish()
    }
}

impl ExportRenditionInspector {
    /// Create a pre-flight inspector.
    pub fn new(targets: Vec<ExportFormat>, issues: Vec<ExportPreflightIssue>, ready: bool) -> Self {
        Self {
            targets,
            issues,
            ready,
            on_export: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a download/export callback to the format target pills.
    pub fn on_export(mut self, cb: Arc<dyn Fn(ExportFormat) + Send + Sync>) -> Self {
        self.on_export = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }

    /// One canonical status tuple `(label, color, detail)` derived from
    /// `ready` and `issues` so a blocked rendition never reports zero issues.
    fn status(&self, p: &AgenticPalette) -> (String, [f32; 4], &'static str) {
        if !self.ready {
            ("! BLOCKED".to_string(), p.error, "! EXPORT BLOCKED")
        } else if self.issues.is_empty() {
            ("+ READY".to_string(), p.success, "+ NO RENDITION ISSUES")
        } else {
            (
                format!("! {} ISSUES", self.issues.len()),
                p.warning,
                "! REVIEW RENDITION ISSUES",
            )
        }
    }
}

impl View for ExportRenditionInspector {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Export rendition inspector").value(
                if self.ready {
                    format!("{} issues, ready", self.issues.len())
                } else {
                    format!("{} issues, blocked", self.issues.len())
                },
            ),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        renderer.draw_text_raw(
            "PRE-FLIGHT",
            rect.x + 8.0,
            rect.y + 15.0,
            crate::theme::font_scale(10.0),
            p.text_muted,
        );

        let (status_label, status_color, detail) = self.status(p);
        let status = draw_pill(
            renderer,
            rect.x + 100.0,
            rect.y + 3.0,
            &status_label,
            status_color,
            p,
        );
        let mut x = status.x + status.width + 10.0;
        for target in &self.targets {
            if x + 54.0 > rect.x + rect.width {
                break;
            }
            let pill = draw_pill(renderer, x, rect.y + 3.0, target.extension(), p.info, p);
            if let Some(cb) = &self.on_export {
                let cb = cb.clone();
                let fmt = *target;
                let pill_hit = crate::to_world(renderer, pill);
                renderer.register_handler(
                    "pointerdown",
                    Arc::new(move |event: Event| {
                        if let Event::PointerDown { x: px, y: py, .. } = event
                            && pill_hit.contains(px, py)
                        {
                            cb(fmt);
                        }
                    }),
                );
            }
            x += pill.width + 6.0;
        }
        renderer.draw_line(
            rect.x,
            rect.y + 30.0,
            rect.x + rect.width,
            rect.y + 30.0,
            p.border,
            1.0,
        );
        for (i, issue) in self.issues.iter().enumerate() {
            let y = rect.y + 46.0 + i as f32 * 18.0;
            if y + 12.0 > rect.y + rect.height {
                break;
            }
            renderer.draw_text_raw(
                &format!("! {}", issue.label()),
                rect.x + 10.0,
                y,
                crate::theme::font_scale(10.0),
                p.warning,
            );
        }
        if self.issues.is_empty() || !self.ready {
            renderer.draw_text_raw(detail, rect.x + 10.0, rect.y + 48.0, crate::theme::font_scale(10.0), status_color);
        }
        renderer.pop_clip_rect();
    }
}
