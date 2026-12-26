//! Small design-system and agentic-IDE components: source chips, linter palettes,
//! streaming affordances, task ledgers, artifact previews, and thread switching.

pub mod artifact_pane;
pub mod citation_chip;
pub(crate) mod interaction;
pub mod json_inspector;
pub mod linter_palette;
pub mod log_viewer;
pub mod reasoning_accordion;
pub mod rich_text_editor;
pub mod split_button;
pub mod streaming_bubble;
pub mod task_ledger;
pub mod thread_switcher;

pub use artifact_pane::{
    ARTIFACT_DIVIDER_WIDTH, ARTIFACT_KEY_STEP, ARTIFACT_MAX_RATIO, ARTIFACT_MIN_RATIO,
    ArtifactPane, ArtifactState, clamp_split_ratio, split_ratio_state_key,
};
pub use citation_chip::CitationChip;
pub use json_inspector::{JsonInspector, flatten_json, matches_query};
pub use linter_palette::{
    LinterColorScheme, LinterPalette, LinterRole, color_for, draw_squiggle, glyph_for,
    render_linter_legend, role_from_severity,
};
pub use log_viewer::{LogEntry, LogLevel, LogViewer, filter_entries};
pub use reasoning_accordion::{
    ReasoningAccordion, ReasoningState, ReasoningStep, fmt_elapsed, toggle_reasoning,
};
pub use rich_text_editor::{RichSpan, RichSpanKind, RichTextEditor, spans_to_plain};
pub use split_button::SplitButton;
pub use streaming_bubble::{BubbleActions, BubbleState, StreamingMessageBubble};
pub use task_ledger::{TaskLedger, TaskStatus, TaskStep, status_glyph};
pub use thread_switcher::{ThreadEntry, ThreadSwitcher, group_by_branch};
