//! Shared typed run-state model for agentic UI surfaces.
//!
//! Provides a small, deterministic reducer that maps [`StreamEvent`]s into a
//! typed run/tool lifecycle used by transcript, tool-card, and approval UIs.

use std::collections::BTreeMap;

use crate::streaming::StreamEvent;

/// High-level lifecycle state of an agent run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AgentRunState {
    /// No run in progress.
    #[default]
    Idle,
    /// The model is reasoning but not yet emitting visible output.
    Thinking,
    /// The model is streaming user-visible text.
    Streaming,
    /// A tool invocation is currently running.
    ToolRunning,
    /// Execution is paused pending an approval decision.
    WaitingApproval,
    /// The run completed successfully.
    Done,
    /// The run ended with an error.
    Error,
    /// The run was cancelled.
    Cancelled,
}

/// Lifecycle state of a single tool invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolRunState {
    /// The tool call is known but not yet started.
    Queued,
    /// The tool is currently executing.
    Running,
    /// The tool is blocked on approval.
    WaitingApproval,
    /// The tool completed successfully.
    Succeeded,
    /// The tool failed.
    Failed,
    /// The tool was cancelled.
    Cancelled,
}

/// Risk classification for an approval request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLevel {
    /// Low-risk action.
    Low,
    /// Medium-risk action.
    Medium,
    /// High-risk action.
    High,
}

/// A pending approval request surfaced to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalRequest {
    /// Stable identifier for the request.
    pub id: String,
    /// Short human-readable title.
    pub title: String,
    /// Optional command or action preview.
    pub command_preview: Option<String>,
    /// Why approval is required.
    pub reason: String,
    /// Assessed risk level.
    pub risk: RiskLevel,
}

/// A full record of a tool invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolRun {
    /// Stable tool-call identifier.
    pub id: String,
    /// Tool name.
    pub name: String,
    /// JSON arguments payload.
    pub args: serde_json::Value,
    /// Current lifecycle state.
    pub state: ToolRunState,
    /// Captured output, if any.
    pub output: Option<String>,
    /// Process exit code, if known.
    pub exit_code: Option<i32>,
    /// Associated approval request id, if any.
    pub approval_id: Option<String>,
}

impl ToolRun {
    /// Returns the arguments serialized as a JSON string.
    pub fn args_text(&self) -> String {
        self.args.to_string()
    }
}

/// A transcript-level block produced by reducer events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptBlock {
    /// Assistant-authored text (coalesced from deltas).
    AssistantText(String),
    /// A tool call record, referenced by id.
    ToolCall {
        /// Tool-call identifier.
        id: String,
    },
    /// A system notice (e.g. an error).
    SystemNotice(String),
}

/// Reduces [`StreamEvent`]s into typed run and tool state.
///
/// The reducer is intentionally small and additive: unknown events leave state
/// unchanged so callers can layer richer behavior on top without breaking this
/// baseline contract.
#[derive(Debug, Clone, Default)]
pub struct RunEventReducer {
    state: AgentRunState,
    tools: BTreeMap<String, ToolRun>,
    blocks: Vec<TranscriptBlock>,
}

impl RunEventReducer {
    /// Forces the reducer into the [`AgentRunState::Cancelled`] state.
    ///
    /// This is used by [`RunController`] to reflect a user-initiated cancel.
    pub fn mark_cancelled(&mut self) {
        self.state = AgentRunState::Cancelled;
    }
}

/// Controls an agent run, wrapping a [`RunEventReducer`] with cancel/retry hooks.
///
/// The controller owns the reducer and exposes a small control surface. `cancel()`
/// forces the reported state to [`AgentRunState::Cancelled`].
#[derive(Debug, Clone, Default)]
pub struct RunController {
    reducer: RunEventReducer,
    cancelled: bool,
}

impl RunController {
    /// Returns a shared reference to the inner reducer.
    pub fn reducer(&self) -> &RunEventReducer {
        &self.reducer
    }

    /// Returns a mutable reference to the inner reducer.
    pub fn reducer_mut(&mut self) -> &mut RunEventReducer {
        &mut self.reducer
    }

    /// Cancels the run, causing [`Self::state`] to report [`AgentRunState::Cancelled`].
    pub fn cancel(&mut self) {
        self.cancelled = true;
        self.reducer.mark_cancelled();
    }

    /// Returns the current run state, honoring cancellation.
    pub fn state(&self) -> AgentRunState {
        if self.cancelled {
            AgentRunState::Cancelled
        } else {
            self.reducer.state()
        }
    }
}

impl RunEventReducer {
    /// Returns the current run state.
    pub fn state(&self) -> AgentRunState {
        self.state
    }

    /// Returns the current state for a tool by id, if known.
    pub fn tool_state(&self, id: &str) -> Option<ToolRunState> {
        self.tools.get(id).map(|tool| tool.state)
    }

    /// Returns the full tool run record by id, if known.
    pub fn tool_run(&self, id: &str) -> Option<&ToolRun> {
        self.tools.get(id)
    }

    /// Returns the transcript blocks produced so far.
    pub fn blocks(&self) -> &[TranscriptBlock] {
        &self.blocks
    }

    /// Applies a stream event to the run state.
    pub fn apply(&mut self, ev: &StreamEvent) {
        match ev {
            StreamEvent::Delta { text } => {
                self.state = AgentRunState::Streaming;
                match self.blocks.last_mut() {
                    Some(TranscriptBlock::AssistantText(existing)) => existing.push_str(text),
                    _ => self
                        .blocks
                        .push(TranscriptBlock::AssistantText(text.clone())),
                }
            }
            StreamEvent::ToolCall { id, name, args } => {
                self.state = AgentRunState::ToolRunning;
                let entry = self.tools.entry(id.clone()).or_insert_with(|| ToolRun {
                    id: id.clone(),
                    name: name.clone(),
                    args: args.clone(),
                    state: ToolRunState::Running,
                    output: None,
                    exit_code: None,
                    approval_id: None,
                });
                entry.name = name.clone();
                entry.args = args.clone();
                entry.state = ToolRunState::Running;
                self.blocks
                    .push(TranscriptBlock::ToolCall { id: id.clone() });
            }
            StreamEvent::Done => self.state = AgentRunState::Done,
            StreamEvent::Error(msg) => {
                self.state = AgentRunState::Error;
                self.blocks
                    .push(TranscriptBlock::SystemNotice(msg.to_string()));
            }
            StreamEvent::Unknown { .. } => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContextUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
    pub cache_read_tokens: u32,
    pub cache_write_tokens: u32,
    pub window_tokens: u32,
    pub estimated_cost_usd: Option<f32>,
}
impl ContextUsage {
    pub fn total_tokens(&self) -> u32 {
        self.input_tokens.saturating_add(self.output_tokens)
    }
    pub fn percent_used(&self) -> u8 {
        if self.window_tokens == 0 {
            return 0;
        }
        ((self.total_tokens().min(self.window_tokens) as u64 * 100) / self.window_tokens as u64)
            as u8
    }
    pub fn is_full(&self) -> bool {
        self.window_tokens > 0 && self.total_tokens() >= self.window_tokens
    }
}
