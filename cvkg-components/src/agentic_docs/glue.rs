//! Cross-cutting agentic glue components.
//!
//! These sit between the chat stream and the canvas whenever an agent authors
//! data-informed deliverables end to end. All six components are UI plus typed
//! state; query, export, and sync transports remain application-layer seams
//! behind callbacks.

use super::{AgenticPalette, draw_button, draw_pill, truncate};
use crate::theme;
use cvkg_core::{AriaProperties, AriaRole, Event, Never, Rect, Renderer, View};
use std::sync::Arc;

// ── 1. Evidence & Lineage Drawer ────────────────────────────────────────────

/// Verification status of one evidence link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EvidenceKind {
    /// Resolved to a live query/source file/ontology entity.
    Verified,
    /// Agent-inferred connection without a direct source.
    Inferred,
    /// Source exists but the snapshot or claim is out of date.
    Stale,
    /// No source attached.
    Unlinked,
}

impl EvidenceKind {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Inferred => "inferred",
            Self::Stale => "stale",
            Self::Unlinked => "unlinked",
        }
    }

    /// Rasterization-safe non-color glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Verified => "+",
            Self::Inferred => "~",
            Self::Stale => "!",
            Self::Unlinked => "?",
        }
    }

    /// Themed status color, always paired with [`Self::label`] and [`Self::glyph`].
    pub fn color(self, palette: &AgenticPalette) -> [f32; 4] {
        match self {
            Self::Verified => palette.success,
            Self::Inferred => palette.info,
            Self::Stale => palette.warning,
            Self::Unlinked => palette.error,
        }
    }
}

/// Lineage mapping a target (chart, KPI, paragraph, table) to its sources.
#[derive(Debug, Clone, PartialEq)]
pub struct EvidenceLink {
    /// Kind of target artifact, e.g. `"chart"`, `"KPI"`, `"paragraph"`.
    pub target_type: String,
    /// Identifier of the target claim or visual.
    pub target_id: String,
    /// Source file path backing the claim.
    pub source_file: String,
    /// Bound query ID, when the target is data-backed.
    pub query_id: Option<String>,
    /// Linked ontology entity, when applicable.
    pub ontology_entity: Option<String>,
    /// Verification state for this link.
    pub kind: EvidenceKind,
}

/// Named counts of evidence links by verification state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvidenceCounts {
    /// Number of verified links.
    pub verified: usize,
    /// Number of inferred links.
    pub inferred: usize,
    /// Number of stale links.
    pub stale: usize,
    /// Number of unlinked links.
    pub unlinked: usize,
}

impl EvidenceCounts {
    /// Total number of counted links.
    pub fn total(self) -> usize {
        self.verified + self.inferred + self.stale + self.unlinked
    }
}

/// Drawer mapping each chart, KPI, or paragraph to files, queries, and entities.
#[derive(Clone)]
pub struct EvidenceLineageDrawer {
    /// Ordered evidence links.
    pub links: Vec<EvidenceLink>,
    /// Index of the inspected link.
    pub selected: usize,
    /// Show source/query/entity detail for the selected link.
    pub expanded: bool,
    /// Called when the header is pressed; host flips `expanded`.
    pub on_toggle: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for EvidenceLineageDrawer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EvidenceLineageDrawer")
            .field("links", &self.links)
            .field("selected", &self.selected)
            .field("expanded", &self.expanded)
            .field("on_toggle", &self.on_toggle.is_some())
            .finish()
    }
}

impl EvidenceLineageDrawer {
    /// Create a lineage drawer with a selected entry and expansion state.
    pub fn new(links: Vec<EvidenceLink>, selected: usize, expanded: bool) -> Self {
        Self {
            links,
            selected,
            expanded,
            on_toggle: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a header toggle callback for the expanded detail view.
    pub fn on_toggle(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_toggle = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Count links by verification state for a compact summary.
    pub fn counts(&self) -> EvidenceCounts {
        let mut counts = EvidenceCounts::default();
        for link in &self.links {
            match link.kind {
                EvidenceKind::Verified => counts.verified += 1,
                EvidenceKind::Inferred => counts.inferred += 1,
                EvidenceKind::Stale => counts.stale += 1,
                EvidenceKind::Unlinked => counts.unlinked += 1,
            }
        }
        counts
    }
}

impl View for EvidenceLineageDrawer {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        let c = self.counts();
        Some(
            AriaProperties::new(AriaRole::Region, "Evidence lineage drawer")
                .value(format!(
                    "{} verified, {} inferred, {} stale, {} unlinked",
                    c.verified, c.inferred, c.stale, c.unlinked
                ))
                .expanded(self.expanded),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let c = self.counts();
        // Show the collapsible glyph only when a toggle handler is wired.
        let prefix = if self.on_toggle.is_some() {
            if self.expanded { "[-] " } else { "[+] " }
        } else {
            ""
        };
        renderer.draw_text_raw(
            &format!(
                "{}EVIDENCE  +{} ~{} !{} ?{}",
                prefix, c.verified, c.inferred, c.stale, c.unlinked
            ),
            rect.x + 8.0,
            rect.y + 15.0,
            10.0,
            p.text,
        );
        renderer.draw_line(
            rect.x,
            rect.y + 22.0,
            rect.x + rect.width,
            rect.y + 22.0,
            p.border,
            1.0,
        );
        if let Some(cb) = &self.on_toggle {
            let header_rect =
                crate::to_world(renderer, Rect::new(rect.x, rect.y, rect.width, 22.0));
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

        let row_h = p.row_height;
        let mut y = rect.y + 24.0;
        for (idx, link) in self.links.iter().enumerate() {
            if y + row_h > rect.y + rect.height {
                break;
            }
            if idx == self.selected {
                renderer.fill_rect(
                    Rect::new(rect.x, y, rect.width, row_h),
                    theme::with_alpha(p.accent, 0.12),
                );
            }
            let color = link.kind.color(p);
            let badge = format!("{} {}", link.kind.glyph(), link.kind.label());
            renderer.draw_text_raw(&badge, rect.x + 8.0, y + 16.0, 10.0, color);
            let target = format!("{}:{}", link.target_type, link.target_id);
            renderer.draw_text_raw(
                &truncate(&target, 24),
                rect.x + 102.0,
                y + 16.0,
                10.0,
                p.text,
            );
            renderer.draw_text_raw(
                &truncate(&link.source_file, 24),
                rect.x + 262.0,
                y + 16.0,
                10.0,
                p.text_muted,
            );
            y += row_h;
        }

        if self.expanded
            && let Some(link) = self.links.get(self.selected)
        {
            let detail_y = y + 10.0;
            if detail_y + 26.0 <= rect.y + rect.height {
                let detail = format!(
                    "SOURCE {} | QUERY {} | ENTITY {}",
                    if link.source_file.is_empty() {
                        "-"
                    } else {
                        &link.source_file
                    },
                    link.query_id.as_deref().unwrap_or("-"),
                    link.ontology_entity.as_deref().unwrap_or("-")
                );
                renderer.draw_text_raw(
                    &truncate(&detail, 68),
                    rect.x + 8.0,
                    detail_y + 12.0,
                    10.0,
                    p.info,
                );
            }
        }
        renderer.pop_clip_rect();
    }
}

// ── 2. Assumption & Parameter Chip ──────────────────────────────────────────

/// Whether an assumption is at its default, edited, or in conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssumptionChipState {
    /// Unmodified default value.
    Default,
    /// Human- or agent-overridden value.
    Overridden,
    /// Conflicting values across sources.
    Conflicting,
}

impl AssumptionChipState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Overridden => "overridden",
            Self::Conflicting => "conflicting",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Default => "=",
            Self::Overridden => "~",
            Self::Conflicting => "!",
        }
    }
}

/// Inline-editable chip surfacing a hidden default or parameter override.
#[derive(Clone)]
pub struct AssumptionParameterChip {
    /// Parameter name, e.g. `"FX rate"`.
    pub name: String,
    /// Canonical default value.
    pub default_value: String,
    /// Currently active value.
    pub current_value: String,
    /// Chip state.
    pub state: AssumptionChipState,
    /// Called when the user requests an inline edit.
    pub on_edit: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for AssumptionParameterChip {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssumptionParameterChip")
            .field("name", &self.name)
            .field("default_value", &self.default_value)
            .field("current_value", &self.current_value)
            .field("state", &self.state)
            .field("on_edit", &self.on_edit.is_some())
            .finish()
    }
}

impl AssumptionParameterChip {
    /// Create a parameter chip with default/current values and a state.
    pub fn new(
        name: impl Into<String>,
        default_value: impl Into<String>,
        current_value: impl Into<String>,
        state: AssumptionChipState,
    ) -> Self {
        Self {
            name: name.into(),
            default_value: default_value.into(),
            current_value: current_value.into(),
            state,
            on_edit: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach an inline-edit callback.
    pub fn on_edit(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_edit = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for AssumptionParameterChip {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Button, "Assumption parameter chip").value(format!(
                "{} {} {}",
                self.name,
                self.current_value,
                self.state.label()
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.state {
            AssumptionChipState::Default => p.text_muted,
            AssumptionChipState::Overridden => p.info,
            AssumptionChipState::Conflicting => p.warning,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let state = format!(
            "{} {}",
            self.state.glyph(),
            self.state.label().to_uppercase()
        );
        draw_pill(renderer, rect.x + 8.0, rect.y + 7.0, &state, color, p);
        let param = format!(
            "{}: {} (default {})",
            self.name, self.current_value, self.default_value
        );
        let max_chars = (((rect.width - 160.0) / 6.2).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&param, max_chars),
            rect.x + 118.0,
            rect.y + 21.0,
            11.0,
            p.text,
        );
        if let Some(cb) = &self.on_edit {
            draw_button(
                renderer,
                Rect::new(rect.x + rect.width - 56.0, rect.y + 7.0, 48.0, 20.0),
                "EDIT",
                p.accent,
                p,
                Some(cb),
            );
        }
        renderer.pop_clip_rect();
    }
}

// ── 3. Checkpoint & Branch Bar ──────────────────────────────────────────────

/// Divergence state of a document + dataset snapshot pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CheckpointState {
    /// Working state matches the last checkpoint.
    Clean,
    /// A named snapshot exists before a bulk rewrite or chart swap.
    Checkpointed,
    /// Active edits have diverged from the checkpoint.
    Diverged,
}

impl CheckpointState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Checkpointed => "checkpointed",
            Self::Diverged => "diverged",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Clean => "+",
            Self::Checkpointed => "#",
            Self::Diverged => "!",
        }
    }
}

/// Snapshot bar tracking document and dataset versions before bulk rewrites.
#[derive(Clone)]
pub struct CheckpointBranchBar {
    /// Canonical document version label.
    pub document_version: String,
    /// Bound dataset version label.
    pub dataset_version: String,
    /// Current checkpoint state.
    pub state: CheckpointState,
    /// Checkpoint name or reason.
    pub label: String,
    /// Optional callback to create a new checkpoint.
    pub on_checkpoint: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Optional callback to restore the last checkpoint.
    pub on_restore: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for CheckpointBranchBar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckpointBranchBar")
            .field("document_version", &self.document_version)
            .field("dataset_version", &self.dataset_version)
            .field("state", &self.state)
            .field("label", &self.label)
            .field("on_checkpoint", &self.on_checkpoint.is_some())
            .field("on_restore", &self.on_restore.is_some())
            .finish()
    }
}

impl CheckpointBranchBar {
    /// Create a snapshot bar for a document/dataset version pair.
    pub fn new(
        document_version: impl Into<String>,
        dataset_version: impl Into<String>,
        state: CheckpointState,
        label: impl Into<String>,
    ) -> Self {
        Self {
            document_version: document_version.into(),
            dataset_version: dataset_version.into(),
            state,
            label: label.into(),
            on_checkpoint: None,
            on_restore: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a checkpoint-create callback.
    pub fn on_checkpoint(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_checkpoint = Some(cb);
        self
    }

    /// Attach a restore-checkpoint callback.
    pub fn on_restore(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_restore = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for CheckpointBranchBar {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Toolbar, "Checkpoint and branch bar").value(format!(
                "{} {}",
                self.state.label(),
                self.label
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.state {
            CheckpointState::Clean => p.success,
            CheckpointState::Checkpointed => p.info,
            CheckpointState::Diverged => p.warning,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        draw_pill(
            renderer,
            rect.x + 8.0,
            rect.y + 7.0,
            &format!("{} {}", self.state.glyph(), self.state.label()),
            color,
            p,
        );
        let versions = format!(
            "DOC {} | DS {} | {}",
            self.document_version, self.dataset_version, self.label
        );
        let reserve = if self.on_checkpoint.is_some() {
            68.0
        } else {
            0.0
        } + if self.on_restore.is_some() { 64.0 } else { 0.0 };
        let max_chars = (((rect.width - 128.0 - reserve) / 6.2).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&versions, max_chars),
            rect.x + 108.0,
            rect.y + 21.0,
            10.0,
            p.text,
        );

        let mut bx = rect.x + rect.width - reserve - 8.0;
        if let Some(cb) = &self.on_restore {
            draw_button(
                renderer,
                Rect::new(bx, rect.y + 7.0, 58.0, 20.0),
                "RESTORE",
                color,
                p,
                Some(cb),
            );
            bx += 62.0;
        }
        if let Some(cb) = &self.on_checkpoint {
            draw_button(
                renderer,
                Rect::new(bx, rect.y + 7.0, 62.0, 20.0),
                "SAVE",
                p.accent,
                p,
                Some(cb),
            );
        }
        renderer.pop_clip_rect();
    }
}

// ── 4. Schema / Type Guard Card ─────────────────────────────────────────────

/// Result of validating a bound column against its expected schema type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SchemaGuardState {
    /// Column matches the expected type with no null or unit errors.
    Valid,
    /// Values were coerced to the expected type; detail explains the conversion.
    Coerced,
    /// Rendering blocked due to an incompatible column, null, or unit error.
    Blocked,
}

impl SchemaGuardState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Valid => "valid",
            Self::Coerced => "coerced",
            Self::Blocked => "blocked",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Valid => "+",
            Self::Coerced => "~",
            Self::Blocked => "x",
        }
    }
}

/// Guard card catching column mismatches, nulls, and unit errors before render.
#[derive(Clone, Debug)]
pub struct SchemaTypeGuardCard {
    /// Column name being checked.
    pub column: String,
    /// Expected schema type or unit.
    pub expected_type: String,
    /// Observed type or unit.
    pub actual_type: String,
    /// Guard verdict.
    pub state: SchemaGuardState,
    /// Additional detail (null count, coercion count, or block reason).
    pub detail: String,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl SchemaTypeGuardCard {
    /// Create a schema guard card for one column.
    pub fn new(
        column: impl Into<String>,
        expected_type: impl Into<String>,
        actual_type: impl Into<String>,
        state: SchemaGuardState,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            column: column.into(),
            expected_type: expected_type.into(),
            actual_type: actual_type.into(),
            state,
            detail: detail.into(),
            palette: AgenticPalette::default(),
        }
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for SchemaTypeGuardCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Status, "Schema type guard card").value(format!(
                "{} {} {}",
                self.column,
                self.state.label(),
                self.detail
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.state {
            SchemaGuardState::Valid => p.success,
            SchemaGuardState::Coerced => p.warning,
            SchemaGuardState::Blocked => p.error,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        draw_pill(
            renderer,
            rect.x + 8.0,
            rect.y + 7.0,
            &format!("{} {}", self.state.glyph(), self.state.label()),
            color,
            p,
        );
        let col = format!("COLUMN {}", truncate(&self.column, 24));
        renderer.draw_text_raw(&col, rect.x + 8.0, rect.y + 38.0, 11.0, p.text);
        let types = format!("EXPECT {} | GOT {}", self.expected_type, self.actual_type);
        renderer.draw_text_raw(
            &truncate(&types, 52),
            rect.x + 184.0,
            rect.y + 21.0,
            10.0,
            color,
        );
        renderer.draw_text_raw(
            &truncate(&self.detail, 66),
            rect.x + 8.0,
            rect.y + 56.0,
            10.0,
            p.text_muted,
        );
        renderer.pop_clip_rect();
    }
}

// ── 5. Human-Signoff / Lock Toggle ──────────────────────────────────────────

/// Approval/lock state for a section or cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LockState {
    /// Agent passes may edit this target.
    Unlocked,
    /// Human has signed off; later passes cannot overwrite it.
    Locked,
    /// Changes require human re-review before unlock.
    NeedsReview,
}

impl LockState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "unlocked",
            Self::Locked => "locked",
            Self::NeedsReview => "needs-review",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Unlocked => "[ ]",
            Self::Locked => "[x]",
            Self::NeedsReview => "[!]",
        }
    }
}

/// Toggle that freezes approved sections or cells against later agent passes.
#[derive(Clone)]
pub struct HumanSignoffLockToggle {
    /// Section/cell identifier being protected.
    pub target: String,
    /// Current lock state.
    pub state: LockState,
    /// Called when the toggle is pressed; host advances the state.
    pub on_toggle: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for HumanSignoffLockToggle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HumanSignoffLockToggle")
            .field("target", &self.target)
            .field("state", &self.state)
            .field("on_toggle", &self.on_toggle.is_some())
            .finish()
    }
}

impl HumanSignoffLockToggle {
    /// Create a signoff/lock toggle for a section or cell.
    pub fn new(target: impl Into<String>, state: LockState) -> Self {
        Self {
            target: target.into(),
            state,
            on_toggle: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a toggle callback.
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

impl View for HumanSignoffLockToggle {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Switch, "Human signoff lock toggle")
                .value(format!("{} {}", self.target, self.state.label()))
                .checked(matches!(self.state, LockState::Locked)),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.state {
            LockState::Unlocked => p.text_muted,
            LockState::Locked => p.success,
            LockState::NeedsReview => p.warning,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let label = format!(
            "{} {}",
            self.state.glyph(),
            self.state.label().to_uppercase()
        );
        draw_pill(renderer, rect.x + 8.0, rect.y + 7.0, &label, color, p);
        let max_chars = (((rect.width - 176.0) / 6.2).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&self.target, max_chars),
            rect.x + 132.0,
            rect.y + 21.0,
            11.0,
            p.text,
        );
        if let Some(cb) = &self.on_toggle {
            draw_button(
                renderer,
                Rect::new(rect.x + rect.width - 64.0, rect.y + 7.0, 56.0, 20.0),
                "TOGGLE",
                color,
                p,
                Some(cb),
            );
        }
        renderer.pop_clip_rect();
    }
}

// ── 6. Publish / Sync Action Card ───────────────────────────────────────────

/// Gate state for pushing canonical state to an external target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PublishSyncState {
    /// Previewing the diff without writing anything.
    DryRun,
    /// Diff ready; waiting on explicit human approval.
    AwaitingApproval,
    /// Push completed and target is in sync.
    Synced,
}

impl PublishSyncState {
    /// Non-color text label.
    pub fn label(self) -> &'static str {
        match self {
            Self::DryRun => "dry-run",
            Self::AwaitingApproval => "awaiting-approval",
            Self::Synced => "synced",
        }
    }

    /// Rasterization-safe glyph.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::DryRun => "~",
            Self::AwaitingApproval => "!",
            Self::Synced => "+",
        }
    }
}

/// Publish/sync gate card showing the diff behind an external push.
#[derive(Clone)]
pub struct PublishSyncActionCard {
    /// External destination, e.g. `"Shared Brief / Q4"`.
    pub target: String,
    /// Current gate state.
    pub state: PublishSyncState,
    /// Files/artifacts in the pending diff.
    pub diff_files: Vec<String>,
    /// Called to request a dry-run diff.
    pub on_dry_run: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Called to submit for approval.
    pub on_submit: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Called to approve and publish.
    pub on_approve: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Theme-derived palette.
    pub palette: AgenticPalette,
}

impl std::fmt::Debug for PublishSyncActionCard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PublishSyncActionCard")
            .field("target", &self.target)
            .field("state", &self.state)
            .field("diff_files", &self.diff_files)
            .field("on_dry_run", &self.on_dry_run.is_some())
            .field("on_submit", &self.on_submit.is_some())
            .field("on_approve", &self.on_approve.is_some())
            .finish()
    }
}

impl PublishSyncActionCard {
    /// Create a publish/sync gate card.
    pub fn new(
        target: impl Into<String>,
        state: PublishSyncState,
        diff_files: Vec<String>,
    ) -> Self {
        Self {
            target: target.into(),
            state,
            diff_files,
            on_dry_run: None,
            on_submit: None,
            on_approve: None,
            palette: AgenticPalette::default(),
        }
    }

    /// Attach a dry-run callback.
    pub fn on_dry_run(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_dry_run = Some(cb);
        self
    }

    /// Attach a submit-for-approval callback.
    pub fn on_submit(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_submit = Some(cb);
        self
    }

    /// Attach an approve-and-publish callback.
    pub fn on_approve(mut self, cb: Arc<dyn Fn() + Send + Sync>) -> Self {
        self.on_approve = Some(cb);
        self
    }

    /// Override the palette.
    pub fn palette(mut self, palette: AgenticPalette) -> Self {
        self.palette = palette;
        self
    }
}

impl View for PublishSyncActionCard {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        Some(
            AriaProperties::new(AriaRole::Region, "Publish sync action card").value(format!(
                "{} {} ({} diff files)",
                self.target,
                self.state.label(),
                self.diff_files.len()
            )),
        )
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let color = match self.state {
            PublishSyncState::DryRun => p.info,
            PublishSyncState::AwaitingApproval => p.warning,
            PublishSyncState::Synced => p.success,
        };
        renderer.push_clip_rect(rect);
        renderer.fill_rounded_rect(rect, 4.0, p.surface);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);
        let state = format!(
            "{} {}",
            self.state.glyph(),
            self.state.label().to_uppercase()
        );
        draw_pill(renderer, rect.x + 8.0, rect.y + 7.0, &state, color, p);
        let max_target = (((rect.width - 150.0) / 6.2).max(1.0)) as usize;
        renderer.draw_text_raw(
            &truncate(&self.target, max_target),
            rect.x + 156.0,
            rect.y + 21.0,
            11.0,
            p.text,
        );

        // Canonical gate transitions: dry-run previews the diff, submitting
        // requests approval, approval publishes, and synced offers a new dry-run.
        let action = match self.state {
            PublishSyncState::DryRun => (
                "SUBMIT",
                self.on_submit.as_ref().or(self.on_dry_run.as_ref()),
            ),
            PublishSyncState::AwaitingApproval => ("APPROVE", self.on_approve.as_ref()),
            PublishSyncState::Synced => ("DRY-RUN", self.on_dry_run.as_ref()),
        };
        let btn = Rect::new(rect.x + rect.width - 76.0, rect.y + 7.0, 68.0, 20.0);
        if let Some(cb) = action.1 {
            draw_button(renderer, btn, action.0, color, p, Some(cb));
        }

        renderer.draw_line(
            rect.x,
            rect.y + 32.0,
            rect.x + rect.width,
            rect.y + 32.0,
            p.border,
            1.0,
        );
        renderer.draw_text_raw(
            &format!("DIFF ({} FILES)", self.diff_files.len()),
            rect.x + 8.0,
            rect.y + 46.0,
            10.0,
            p.text_muted,
        );
        for (i, file) in self.diff_files.iter().take(3).enumerate() {
            let y = rect.y + 62.0 + i as f32 * 16.0;
            if y + 10.0 > rect.y + rect.height {
                break;
            }
            renderer.draw_text_raw(
                &truncate(&format!("+ {file}"), 62),
                rect.x + 10.0,
                y,
                10.0,
                p.text,
            );
        }
        renderer.pop_clip_rect();
    }
}
