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

/// Reduces [`StreamEvent`]s into typed run and tool state.
///
/// The reducer is intentionally small and additive: unknown events leave state
/// unchanged so callers can layer richer behavior on top without breaking this
/// baseline contract.
#[derive(Debug, Clone, Default)]
pub struct RunEventReducer {
    state: AgentRunState,
    tools: BTreeMap<String, ToolRunState>,
}

impl RunEventReducer {
    /// Returns the current run state.
    pub fn state(&self) -> AgentRunState {
        self.state
    }

    /// Returns the current state for a tool by id, if known.
    pub fn tool_state(&self, id: &str) -> Option<ToolRunState> {
        self.tools.get(id).copied()
    }

    /// Applies a stream event to the run state.
    pub fn apply(&mut self, ev: &StreamEvent) {
        match ev {
            StreamEvent::Delta { .. } => self.state = AgentRunState::Streaming,
            StreamEvent::ToolCall { id, .. } => {
                self.state = AgentRunState::ToolRunning;
                self.tools.insert(id.clone(), ToolRunState::Running);
            }
            StreamEvent::Done => self.state = AgentRunState::Done,
            StreamEvent::Error(_) => self.state = AgentRunState::Error,
            StreamEvent::Unknown { .. } => {}
        }
    }
}
