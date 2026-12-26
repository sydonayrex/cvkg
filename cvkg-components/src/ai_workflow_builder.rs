//! AI Workflow Builder - Comprehensive AI agent orchestration and debugging components
//!
//! This module provides tools for building, monitoring, and debugging AI workflows
//! including multi-agent orchestration, prompt chains, and execution tracing.
//!
//! All views are themed via [`crate::theme`] and read interaction state from
//! `cvkg_core` system state keyed by an explicit `state_id`, so multiple
//! instances coexist without cross-talk. Their handlers are purely UI-level:
//! run-state transitions are derived from [`StreamEvent`]s produced by the app.

use crate::agent_run::AgentRunState;
use crate::node_graph_editor::{GraphEdge, GraphNode, NodeGraphEditor, PortType};
use crate::streaming::StreamEvent;
use crate::theme;
use cvkg_core::{
    Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::collections::{HashMap, hash_map::DefaultHasher};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Deterministic state key derived from an explicit instance id and a role tag.
///
/// Avoids pointer-address hashes so repeated renders in tests and apps map to
/// the same interaction state.
fn role_state_id(state_id: u64, role: &str) -> u64 {
    let mut h = DefaultHasher::new();
    state_id.hash(&mut h);
    role.hash(&mut h);
    h.finish()
}

fn bool_in(state_id: u64, role: &str, index: usize) -> bool {
    let hash = role_state_id(state_id, role);
    cvkg_core::load_system_state()
        .get_component_state::<Vec<bool>>(hash)
        .and_then(|g| g.read().ok().map(|v| v.get(index).copied().unwrap_or(false)))
        .unwrap_or(false)
}

fn toggle_in(state_id: u64, role: &str, index: usize) {
    let hash = role_state_id(state_id, role);
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        let mut flags = s
            .get_component_state::<Vec<bool>>(hash)
            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
            .unwrap_or_default();
        if flags.len() <= index {
            flags.resize(index + 1, false);
        }
        flags[index] = !flags[index];
        s.set_component_state(hash, flags);
        s
    });
}

fn set_in(state_id: u64, role: &str, index: usize, value: usize) {
    let hash = role_state_id(state_id, role);
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        let mut values = s
            .get_component_state::<Vec<usize>>(hash)
            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
            .unwrap_or_default();
        if values.len() <= index {
            values.resize(index + 1, 0);
        }
        values[index] = value;
        s.set_component_state(hash, values);
        s
    });
}

fn get_in(state_id: u64, role: &str, index: usize) -> usize {
    let hash = role_state_id(state_id, role);
    cvkg_core::load_system_state()
        .get_component_state::<Vec<usize>>(hash)
        .and_then(|g| g.read().ok().map(|v| v.get(index).copied().unwrap_or(0)))
        .unwrap_or(0)
}

/// Multi-agent orchestration panel for managing agent workflows.
///
/// Displays agent tasks with status visualization, current task, progress, and
/// select/cancel actions. `run_state` mirrors the latest [`StreamEvent`] so the
/// panel reflects the active run without owning a transport.
pub struct MultiAgentPanel {
    pub agents: Vec<AgentInfo>,
    pub title: String,
    /// Latest observed agent run lifecycle state.
    pub run_state: AgentRunState,
    /// Stable instance key for interaction state.
    pub state_id: u64,
    /// Invoked with the agent id when a row is selected.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Invoked with the agent id when its cancel button is pressed.
    pub on_cancel: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

/// Agent information for orchestration display
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub status: AgentStatus,
    pub progress: f32,
    pub current_task: String,
}

/// Agent execution status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentStatus {
    Idle,
    Running,
    Completed,
    Failed,
    Waiting,
}

impl AgentStatus {
    /// Non-color glyph cue paired with a textual status label.
    pub fn cue(&self) -> (&'static str, &'static str) {
        match self {
            AgentStatus::Idle => ("○", "idle"),
            AgentStatus::Running => ("◐", "running"),
            AgentStatus::Completed => ("✓", "done"),
            AgentStatus::Failed => ("✗", "failed"),
            AgentStatus::Waiting => ("…", "waiting"),
        }
    }
}

impl MultiAgentPanel {
    /// Create a new multi-agent panel with a title
    pub fn new(title: &str) -> Self {
        Self {
            agents: Vec::new(),
            title: title.to_string(),
            run_state: AgentRunState::Idle,
            state_id: 0x4D47_0000,
            on_select: None,
            on_cancel: None,
        }
    }

    /// Add an agent to the panel
    pub fn agent(mut self, id: &str, name: &str, status: AgentStatus) -> Self {
        self.agents.push(AgentInfo {
            id: id.to_string(),
            name: name.to_string(),
            status,
            progress: 0.0,
            current_task: String::new(),
        });
        self
    }

    /// Set agent progress
    pub fn progress(mut self, id: &str, progress: f32, task: &str) -> Self {
        if let Some(agent) = self.agents.iter_mut().find(|a| a.id == id) {
            agent.progress = progress;
            agent.current_task = task.to_string();
        }
        self
    }

    /// Set the explicit state key for this panel instance.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Bind the latest run lifecycle state directly.
    pub fn run_state(mut self, state: AgentRunState) -> Self {
        self.run_state = state;
        self
    }

    /// Register a callback fired when an agent row is selected.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Register a callback fired when an agent's cancel control is pressed.
    pub fn on_cancel<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_cancel = Some(Arc::new(f));
        self
    }

    /// Reduce a [`StreamEvent`] into the panel's run state and active-agent row.
    ///
    /// Deltas advance the first running agent's progress; `Done` and `Error`
    /// complete or fail the active agent respectively.
    pub fn apply_stream_event(&mut self, event: &StreamEvent) {
        match event {
            StreamEvent::Delta { text } => {
                self.run_state = AgentRunState::Streaming;
                if let Some(agent) = self.agents.iter_mut().find(|a| a.status == AgentStatus::Running)
                {
                    agent.progress = (agent.progress + (text.len() as f32 * 0.01).min(0.1)).min(1.0);
                    agent.current_task = "streaming output".into();
                }
            }
            StreamEvent::ToolCall { .. } => self.run_state = AgentRunState::ToolRunning,
            StreamEvent::Done => {
                self.run_state = AgentRunState::Done;
                if let Some(agent) = self.agents.iter_mut().find(|a| a.status == AgentStatus::Running)
                {
                    agent.status = AgentStatus::Completed;
                    agent.progress = 1.0;
                }
            }
            StreamEvent::Error(_) => {
                self.run_state = AgentRunState::Error;
                if let Some(agent) = self.agents.iter_mut().find(|a| a.status == AgentStatus::Running)
                {
                    agent.status = AgentStatus::Failed;
                }
            }
            StreamEvent::Unknown { .. } => {}
        }
    }

    /// Layout geometry shared between rendering and hit-testing.
    fn row_rect(&self, rect: Rect, index: usize) -> Rect {
        Rect::new(rect.x, rect.y + 38.0 + index as f32 * 52.0, rect.width, 52.0)
    }
}

impl View for MultiAgentPanel {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Header
        renderer.fill_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: 32.0,
            },
            theme::surface_elevated(),
        );
        renderer.draw_text_raw(
            &self.title,
            rect.x + 12.0,
            rect.y + 11.0,
            14.0,
            theme::text(),
        );
        let (run_glyph, run_label) = match self.run_state {
            AgentRunState::Idle => ("○", "idle"),
            AgentRunState::Thinking => ("◐", "thinking"),
            AgentRunState::Streaming => ("◐", "streaming"),
            AgentRunState::ToolRunning => ("⚙", "tool"),
            AgentRunState::WaitingApproval => ("…", "approval"),
            AgentRunState::Done => ("✓", "done"),
            AgentRunState::Error => ("✗", "error"),
            AgentRunState::Cancelled => ("⊘", "cancelled"),
        };
        renderer.draw_text_raw(
            &format!("{run_glyph} {run_label}"),
            rect.x + rect.width - 90.0,
            rect.y + 11.0,
            11.0,
            theme::text_muted(),
        );

        let selected = get_in(self.state_id, "selected", 0);
        for (index, agent) in self.agents.iter().enumerate() {
            let agent_rect = self.row_rect(rect, index);
            let bg = if selected == index {
                theme::list_item_selected()
            } else {
                match agent.status {
                    AgentStatus::Idle => theme::surface(),
                    AgentStatus::Running => theme::hover(),
                    AgentStatus::Completed => theme::surface_elevated(),
                    AgentStatus::Failed => theme::surface_elevated(),
                    AgentStatus::Waiting => theme::surface(),
                }
            };
            renderer.fill_rect(agent_rect, bg);
            renderer.stroke_rect(agent_rect, theme::border(), 1.0);

            let (glyph, label) = agent.status.cue();
            renderer.draw_text_raw(
                &format!("{glyph} {} ({label})", agent.name),
                agent_rect.x + 12.0,
                agent_rect.y + 7.0,
                12.0,
                theme::text(),
            );
            if !agent.current_task.is_empty() {
                renderer.draw_text_raw(
                    &agent.current_task,
                    agent_rect.x + 12.0,
                    agent_rect.y + 24.0,
                    10.0,
                    theme::text_muted(),
                );
            }

            let bar_w = (agent_rect.width - 72.0).max(20.0);
            renderer.fill_rect(
                Rect::new(agent_rect.x + 12.0, agent_rect.y + 41.0, bar_w, 4.0),
                theme::progress_track(),
            );
            renderer.fill_rect(
                Rect::new(
                    agent_rect.x + 12.0,
                    agent_rect.y + 41.0,
                    bar_w * agent.progress.clamp(0.0, 1.0),
                    4.0,
                ),
                theme::accent(),
            );
            renderer.draw_text_raw(
                &format!("{:.0}%", agent.progress.clamp(0.0, 1.0) * 100.0),
                agent_rect.x + 20.0 + bar_w,
                agent_rect.y + 36.0,
                10.0,
                theme::text(),
            );

            if agent.status == AgentStatus::Running || agent.status == AgentStatus::Waiting {
                let cancel_rect = Rect::new(
                    agent_rect.x + agent_rect.width - 42.0,
                    agent_rect.y + 10.0,
                    32.0,
                    20.0,
                );
                renderer.fill_rounded_rect(cancel_rect, 4.0, theme::surface_elevated());
                renderer.stroke_rounded_rect(cancel_rect, 4.0, theme::border(), 1.0);
                renderer.draw_text_raw("×", cancel_rect.x + 10.0, cancel_rect.y + 5.0, 12.0, theme::text());
            }
        }

        if self.on_select.is_some() || self.on_cancel.is_some() {
            let sid = self.state_id;
            let rows = self
                .agents
                .iter()
                .map(|a| (a.id.clone(), a.status == AgentStatus::Running || a.status == AgentStatus::Waiting))
                .collect::<Vec<_>>();
            let on_select = self.on_select.clone();
            let on_cancel = self.on_cancel.clone();
            let ox = rect.x;
            let oy = rect.y;
            let ow = rect.width;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        for (i, (id, cancellable)) in rows.iter().enumerate() {
                            let row_y = oy + 38.0 + i as f32 * 52.0;
                            if *cancellable && x >= ox + ow - 42.0 && x <= ox + ow
                                && y >= row_y + 10.0 && y <= row_y + 30.0
                            {
                                if let Some(cb) = &on_cancel {
                                    cb(id.clone());
                                }
                                return;
                            }
                            if x >= ox && x <= ox + ow && y >= row_y && y <= row_y + 52.0 {
                                set_in(sid, "selected", 0, i);
                                if let Some(cb) = &on_select {
                                    cb(id.clone());
                                }
                                return;
                            }
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for MultiAgentPanel {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 320.0,
            height: 40.0 + self.agents.len() as f32 * 52.0,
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

/// Prompt chain visualizer for displaying prompt sequences.
///
/// Highlights the active step, renders token/latency readouts for every status,
/// and reflects the latest [`StreamEvent`] via [`Self::apply_stream_event`].
pub struct PromptChainVisualizer {
    pub prompts: Vec<PromptStep>,
    pub _current_step: usize,
    /// Latest observed agent run state.
    pub run_state: AgentRunState,
    /// Stable instance key.
    pub state_id: u64,
    /// Invoked with the step id when a step pill is clicked.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

/// A single prompt step in a chain
pub struct PromptStep {
    pub id: String,
    pub name: String,
    pub status: PromptStatus,
    pub input_tokens: usize,
    pub output_tokens: usize,
    pub latency_ms: f32,
}

/// Prompt execution status
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PromptStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

impl PromptStatus {
    /// Textual status cue (never color-only).
    pub fn label(&self) -> &'static str {
        match self {
            PromptStatus::Pending => "pending",
            PromptStatus::Running => "running",
            PromptStatus::Completed => "done",
            PromptStatus::Failed => "failed",
        }
    }
}

impl Default for PromptChainVisualizer {
    fn default() -> Self {
        Self::new()
    }
}

impl PromptChainVisualizer {
    pub fn new() -> Self {
        Self {
            prompts: Vec::new(),
            _current_step: 0,
            run_state: AgentRunState::Idle,
            state_id: 0x5072_0000,
            on_select: None,
        }
    }

    pub fn step(mut self, id: &str, name: &str) -> Self {
        self.prompts.push(PromptStep {
            id: id.to_string(),
            name: name.to_string(),
            status: PromptStatus::Pending,
            input_tokens: 0,
            output_tokens: 0,
            latency_ms: 0.0,
        });
        self
    }

    pub fn running(mut self, id: &str, input_tokens: usize) -> Self {
        if let Some(step) = self.prompts.iter_mut().find(|s| s.id == id) {
            step.status = PromptStatus::Running;
            step.input_tokens = input_tokens;
            self._current_step = self.prompts.iter().position(|s| s.id == id).unwrap_or(0);
        }
        self
    }

    pub fn completed(mut self, id: &str, output_tokens: usize, latency_ms: f32) -> Self {
        if let Some(step) = self.prompts.iter_mut().find(|s| s.id == id) {
            step.status = PromptStatus::Completed;
            step.output_tokens = output_tokens;
            step.latency_ms = latency_ms;
        }
        self
    }

    /// Set the active step index.
    pub fn current_step(mut self, index: usize) -> Self {
        self._current_step = index;
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a step-selection callback.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Reduce a [`StreamEvent`] into the chain's run state and step status.
    pub fn apply_stream_event(&mut self, event: &StreamEvent) {
        match event {
            StreamEvent::Delta { text } => {
                self.run_state = AgentRunState::Streaming;
                if let Some(step) = self.prompts.get_mut(self._current_step) {
                    step.status = PromptStatus::Running;
                    step.output_tokens += text.len();
                }
            }
            StreamEvent::ToolCall { .. } => {
                self.run_state = AgentRunState::ToolRunning;
                if let Some(step) = self.prompts.get_mut(self._current_step) {
                    step.status = PromptStatus::Running;
                }
            }
            StreamEvent::Done => {
                self.run_state = AgentRunState::Done;
                if let Some(step) = self.prompts.get_mut(self._current_step) {
                    step.status = PromptStatus::Completed;
                }
            }
            StreamEvent::Error(_) => {
                self.run_state = AgentRunState::Error;
                if let Some(step) = self.prompts.get_mut(self._current_step) {
                    step.status = PromptStatus::Failed;
                }
            }
            StreamEvent::Unknown { .. } => {}
        }
    }
}

impl View for PromptChainVisualizer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 24.0),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw("Prompt Chain", rect.x + 8.0, rect.y + 7.0, 12.0, theme::text());
        let selected = get_in(self.state_id, "step", 0);
        for (i, step) in self.prompts.iter().enumerate() {
            let y = rect.y + 30.0 + i as f32 * 36.0;
            let color = match step.status {
                PromptStatus::Pending => theme::status_waiting(),
                PromptStatus::Running => theme::status_running(),
                PromptStatus::Completed => theme::status_completed(),
                PromptStatus::Failed => theme::status_failed(),
            };

            let row = Rect::new(rect.x, y, rect.width, 30.0);
            renderer.fill_rounded_rect(row, 4.0, if selected == i || self._current_step == i {
                theme::hover()
            } else {
                theme::surface()
            });
            renderer.stroke_rounded_rect(row, 4.0, if self._current_step == i {
                theme::accent()
            } else {
                theme::border()
            }, 1.0);
            renderer.fill_rounded_rect(Rect::new(rect.x + 4.0, y + 4.0, 4.0, 22.0), 2.0, color);

            renderer.draw_text_raw(
                &format!("{} [{}]", step.name, step.status.label()),
                rect.x + 14.0,
                y + 9.0,
                11.0,
                theme::text(),
            );
            renderer.draw_text_raw(
                &format!(
                    "in:{} out:{} tok {}ms",
                    step.input_tokens, step.output_tokens, step.latency_ms as i32
                ),
                rect.x + rect.width - 150.0,
                y + 9.0,
                9.0,
                theme::text_muted(),
            );
        }

        if let Some(cb) = &self.on_select {
            let cb = cb.clone();
            let ids = self.prompts.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
            let sid = self.state_id;
            let ox = rect.x;
            let oy = rect.y;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        for (i, id) in ids.iter().enumerate() {
                            let row_y = oy + 30.0 + i as f32 * 36.0;
                            if x >= ox && x <= ox + 340.0 && y >= row_y && y <= row_y + 30.0 {
                                set_in(sid, "step", 0, i);
                                cb(id.clone());
                                return;
                            }
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for PromptChainVisualizer {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 280.0,
            height: 30.0 + self.prompts.len() as f32 * 36.0,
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

/// Pan/zoom viewport shared by the three force-directed memory graph viewers.
///
/// `zoom` is clamped to `[0.4, 3.0]` and `pan` is a screen-space translation in
/// logical pixels. Screen coordinates map to graph coordinates by subtracting
/// `pan` and dividing by `zoom`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphViewport {
    pub pan: (f32, f32),
    pub zoom: f32,
}

impl Default for GraphViewport {
    fn default() -> Self {
        Self { pan: (0.0, 0.0), zoom: 1.0 }
    }
}

impl GraphViewport {
    /// Clamp zoom to a legible range.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom.clamp(0.4, 3.0);
    }

    /// Convert a screen point (relative to the graph area origin) to graph space.
    pub fn screen_to_graph(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.pan.0) / self.zoom, (y - self.pan.1) / self.zoom)
    }

    /// Convert a graph point to screen space (relative to the graph area origin).
    pub fn graph_to_screen(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.zoom + self.pan.0, y * self.zoom + self.pan.1)
    }

    /// Zoom about a focal point in screen space so the point stays anchored.
    pub fn zoom_at(&mut self, factor: f32, focal_x: f32, focal_y: f32) {
        let (gx, gy) = self.screen_to_graph(focal_x, focal_y);
        self.set_zoom(self.zoom * factor);
        self.pan.0 = focal_x - gx * self.zoom;
        self.pan.1 = focal_y - gy * self.zoom;
    }
}

/// Deterministic force-directed layout for memory/knowledge graphs.
///
/// Nodes start on an evenly spaced ring (or at their normalized seed positions
/// when provided), then relax under pairwise repulsion, edge attraction
/// weighted by `strength`, and weak center gravity. No randomness is used so
/// headless renders and interaction hit-tests are reproducible.
pub fn force_direct_layout(
    ids: &[String],
    edges: &[(String, String, f32)],
    width: f32,
    height: f32,
    seeds: Option<&[(f32, f32)]>,
) -> HashMap<String, (f32, f32)> {
    let n = ids.len();
    if n == 0 {
        return HashMap::new();
    }
    let pad = 44.0;
    let w = (width - pad * 2.0).max(80.0);
    let h = (height - pad * 2.0).max(80.0);
    let cx = pad + w / 2.0;
    let cy = pad + h / 2.0;
    let mut pos: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            if let Some(s) = seeds.and_then(|s| s.get(i)) {
                (pad + s.0.clamp(0.0, 1.0) * w, pad + s.1.clamp(0.0, 1.0) * h)
            } else {
                let angle = (i as f32 / n as f32) * std::f32::consts::TAU;
                (
                    cx + (w * 0.28) * angle.cos(),
                    cy + (h * 0.28) * angle.sin(),
                )
            }
        })
        .collect();

    let iterations = 60u32;
    let repulsion = 3200.0;
    let spring_k = 0.03;
    let gravity = 0.015;
    for _ in 0..iterations {
        let mut vel = vec![(0.0f32, 0.0f32); n];
        for i in 0..n {
            // Center gravity keeps disconnected components visible.
            vel[i].0 += (cx - pos[i].0) * gravity;
            vel[i].1 += (cy - pos[i].1) * gravity;
            for j in (i + 1)..n {
                let dx = pos[i].0 - pos[j].0;
                let dy = pos[i].1 - pos[j].1;
                let d2 = (dx * dx + dy * dy).max(64.0);
                let d = d2.sqrt();
                let f = repulsion / d2;
                let fx = (dx / d) * f;
                let fy = (dy / d) * f;
                vel[i].0 += fx;
                vel[i].1 += fy;
                vel[j].0 -= fx;
                vel[j].1 -= fy;
            }
        }
        for (from, to, strength) in edges {
            if let (Some(i), Some(j)) = (
                ids.iter().position(|id| id == from),
                ids.iter().position(|id| id == to),
            ) && i != j
            {
                let dx = pos[j].0 - pos[i].0;
                let dy = pos[j].1 - pos[i].1;
                let d = (dx * dx + dy * dy).sqrt().max(1.0);
                let f = (d - 90.0) * spring_k * strength.clamp(0.05, 2.0);
                let fx = (dx / d) * f;
                let fy = (dy / d) * f;
                vel[i].0 += fx;
                vel[i].1 += fy;
                vel[j].0 -= fx;
                vel[j].1 -= fy;
            }
        }
        for (i, v) in vel.iter_mut().enumerate() {
            pos[i].0 = (pos[i].0 + v.0.clamp(-16.0, 16.0)).clamp(pad, pad + w);
            pos[i].1 = (pos[i].1 + v.1.clamp(-16.0, 16.0)).clamp(pad, pad + h);
        }
    }
    ids.iter().cloned().zip(pos).collect()
}

/// Shared interaction state for force-directed graph viewers.
#[derive(Debug, Clone, Default)]
pub struct GraphInteraction {
    pub viewport: GraphViewport,
    pub selected: Option<String>,
    pub dragging_node: Option<String>,
    pub panning: bool,
    pub last_pointer: (f32, f32),
    /// Manual graph-space positions set by node dragging.
    pub overrides: HashMap<String, (f32, f32)>,
}

fn apply_overrides(
    mut layout: HashMap<String, (f32, f32)>,
    overrides: &HashMap<String, (f32, f32)>,
) -> HashMap<String, (f32, f32)> {
    for (id, pos) in overrides {
        if layout.contains_key(id) {
            layout.insert(id.clone(), *pos);
        }
    }
    layout
}

fn load_graph_interaction(state_id: u64) -> GraphInteraction {
    let key = role_state_id(state_id, "graph_interaction");
    cvkg_core::load_system_state()
        .get_component_state::<GraphInteraction>(key)
        .and_then(|g| g.read().ok().map(|v| (*v).clone()))
        .unwrap_or_default()
}

fn update_graph_interaction(state_id: u64, f: impl FnOnce(&mut GraphInteraction)) {
    let key = role_state_id(state_id, "graph_interaction");
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        let mut state = s
            .get_component_state::<GraphInteraction>(key)
            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
            .unwrap_or_default();
        f(&mut state);
        s.set_component_state(key, state);
        s
    });
}

/// Memory graph viewer for visualizing memory relationships.
///
/// Uses [`force_direct_layout`] with pan, zoom, node dragging, and an
/// inspection footer showing the selected node's id, label, weight, and type.
pub struct MemoryGraphViewer {
    pub nodes: Vec<MemoryNode>,
    pub edges: Vec<MemoryEdge>,
    /// Stable instance key for pan/zoom/selection state.
    pub state_id: u64,
    /// Invoked with the node id when a node is clicked.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

/// Memory node in the graph
pub struct MemoryNode {
    pub id: String,
    pub label: String,
    pub weight: f32,
    pub node_type: NodeType,
}

/// Memory edge connecting nodes
pub struct MemoryEdge {
    pub from: String,
    pub to: String,
    pub strength: f32,
}

/// Type of memory node
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Concept,
    Entity,
    Relation,
    Context,
}

impl NodeType {
    /// Textual node-type cue for the inspector footer.
    pub fn label(&self) -> &'static str {
        match self {
            NodeType::Concept => "concept",
            NodeType::Entity => "entity",
            NodeType::Relation => "relation",
            NodeType::Context => "context",
        }
    }

    /// Themed fill color for the node glyph.
    pub fn color(&self) -> [f32; 4] {
        match self {
            NodeType::Concept => theme::node_concept(),
            NodeType::Entity => theme::node_entity(),
            NodeType::Relation => theme::node_relation(),
            NodeType::Context => theme::node_context(),
        }
    }
}

impl Default for MemoryGraphViewer {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryGraphViewer {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            state_id: 0x4D45_0000,
            on_select: None,
        }
    }

    pub fn node(mut self, id: &str, label: &str, weight: f32, node_type: NodeType) -> Self {
        self.nodes.push(MemoryNode {
            id: id.to_string(),
            label: label.to_string(),
            weight,
            node_type,
        });
        self
    }

    pub fn edge(mut self, from: &str, to: &str, strength: f32) -> Self {
        self.edges.push(MemoryEdge {
            from: from.to_string(),
            to: to.to_string(),
            strength,
        });
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a node-selection callback.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Current pan/zoom viewport.
    pub fn viewport(&self) -> GraphViewport {
        load_graph_interaction(self.state_id).viewport
    }

    /// Currently inspected node id.
    pub fn selected_node(&self) -> Option<String> {
        load_graph_interaction(self.state_id).selected
    }

    /// Screen-space `(id, [center_x, center_y], radius)` for every node.
    pub fn node_screen_positions(&self, rect: Rect) -> Vec<(String, [f32; 2], f32)> {
        let interaction = load_graph_interaction(self.state_id);
        let vp = interaction.viewport;
        let ids = self.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let edge_tuples = self
            .edges
            .iter()
            .map(|e| (e.from.clone(), e.to.clone(), e.strength))
            .collect::<Vec<_>>();
        let graph = apply_overrides(
            force_direct_layout(&ids, &edge_tuples, rect.width, rect.height - 40.0, None),
            &interaction.overrides,
        );
        self.nodes
            .iter()
            .filter_map(|n| {
                let (gx, gy) = graph.get(&n.id)?;
                let (sx, sy) = vp.graph_to_screen(*gx, *gy);
                let radius = (15.0 + n.weight * 10.0) * vp.zoom;
                Some((n.id.clone(), [rect.x + sx, rect.y + sy], radius))
            })
            .collect()
    }
}

impl View for MemoryGraphViewer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let interaction = load_graph_interaction(self.state_id);
        let vp = interaction.viewport;
        let graph_rect = Rect::new(rect.x, rect.y, rect.width, (rect.height - 40.0).max(40.0));
        let ids = self.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let edge_tuples = self
            .edges
            .iter()
            .map(|e| (e.from.clone(), e.to.clone(), e.strength))
            .collect::<Vec<_>>();
        let layout = apply_overrides(
            force_direct_layout(&ids, &edge_tuples, graph_rect.width, graph_rect.height, None),
            &interaction.overrides,
        );

        renderer.fill_rect(rect, theme::surface());
        renderer.stroke_rect(rect, theme::border(), 1.0);

        for edge in &self.edges {
            if let (Some(a), Some(b)) = (layout.get(&edge.from), layout.get(&edge.to)) {
                let (x1, y1) = vp.graph_to_screen(a.0, a.1);
                let (x2, y2) = vp.graph_to_screen(b.0, b.1);
                renderer.draw_line(
                    graph_rect.x + x1,
                    graph_rect.y + y1,
                    graph_rect.x + x2,
                    graph_rect.y + y2,
                    theme::with_alpha(theme::text_dim(), edge.strength.clamp(0.45, 1.0)),
                    2.0,
                );
            }
        }

        for node in &self.nodes {
            let Some((gx, gy)) = layout.get(&node.id) else { continue };
            let (sx, sy) = vp.graph_to_screen(*gx, *gy);
            let cx = graph_rect.x + sx;
            let cy = graph_rect.y + sy;
            let radius = (15.0 + node.weight * 10.0) * vp.zoom;
            let is_selected = interaction.selected.as_deref() == Some(&node.id);
            let node_rect = Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0);
            renderer.fill_ellipse(node_rect, node.node_type.color());
            renderer.stroke_ellipse(
                node_rect,
                if is_selected { theme::accent() } else { theme::border_strong() },
                if is_selected { 3.0 } else { 2.0 },
            );
            renderer.draw_text_raw(
                &node.label,
                cx - (node.label.len() as f32 * 3.0),
                cy + radius + 3.0,
                10.0,
                theme::text(),
            );
        }

        // Inspector footer: explicit text, never color-only.
        let footer = Rect::new(rect.x, rect.y + rect.height - 36.0, rect.width, 36.0);
        renderer.fill_rect(footer, theme::surface_elevated());
        let detail = interaction
            .selected
            .as_ref()
            .and_then(|id| self.nodes.iter().find(|n| &n.id == id))
            .map(|n| format!("{} [{}] w={:.2} zoom={:.2}", n.label, n.node_type.label(), n.weight, vp.zoom))
            .unwrap_or_else(|| format!("Select a node | zoom {:.2}", vp.zoom));
        renderer.draw_text_raw(&detail, footer.x + 10.0, footer.y + 10.0, 11.0, theme::text());

        let sid = self.state_id;
        let nodes = self.nodes.iter().map(|n| (n.id.clone(), n.label.clone(), 15.0 + n.weight * 10.0)).collect::<Vec<_>>();
        let edges_v = edge_tuples.clone();
        let on_select = self.on_select.clone();
        let ox = graph_rect.x;
        let oy = graph_rect.y;
        let ow = graph_rect.width;
        let oh = graph_rect.height;
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = ev {
                    let lx = x - ox;
                    let ly = y - oy;
                    let ids = nodes.iter().map(|(id, _, _)| id.clone()).collect::<Vec<_>>();
                    let layout = apply_overrides(
                        force_direct_layout(&ids, &edges_v, ow, oh, None),
                        &load_graph_interaction(sid).overrides,
                    );
                    let mut hit = None;
                    for (id, _, radius) in nodes.iter().rev() {
                        let Some((gx, gy)) = layout.get(id) else { continue };
                        let (sx, sy) = vp.graph_to_screen(*gx, *gy);
                        let r = radius * vp.zoom + 4.0;
                        if (lx - sx).powi(2) + (ly - sy).powi(2) <= r * r {
                            hit = Some(id.clone());
                            break;
                        }
                    }
                    update_graph_interaction(sid, |st| {
                        st.last_pointer = (lx, ly);
                        if let Some(id) = hit {
                            st.selected = Some(id.clone());
                            st.dragging_node = Some(id.clone());
                            st.panning = false;
                            if let Some(cb) = &on_select {
                                cb(id);
                            }
                        } else {
                            st.panning = true;
                        }
                    });
                }
            }),
        );
        renderer.register_handler(
            "pointermove",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerMove { x, y, .. } = ev {
                    let lx = x - ox;
                    let ly = y - oy;
                    let st = load_graph_interaction(sid);
                    if st.panning {
                        update_graph_interaction(sid, |s| {
                            s.viewport.pan.0 += lx - s.last_pointer.0;
                            s.viewport.pan.1 += ly - s.last_pointer.1;
                            s.last_pointer = (lx, ly);
                        });
                    } else if let Some(id) = st.dragging_node {
                        let (gx, gy) = st.viewport.screen_to_graph(lx, ly);
                        update_graph_interaction(sid, |s| {
                            s.overrides.insert(id, (gx, gy));
                            s.last_pointer = (lx, ly);
                        });
                    } else {
                        update_graph_interaction(sid, |s| {
                            s.last_pointer = (lx, ly);
                        });
                    }
                }
            }),
        );
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_| {
                update_graph_interaction(sid, |s| {
                    s.panning = false;
                    s.dragging_node = None;
                });
            }),
        );
        renderer.register_handler(
            "pointerwheel",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerWheel { x, y, delta_y, .. } = ev {
                    let factor = if delta_y < 0.0 { 1.1 } else { 1.0 / 1.1 };
                    update_graph_interaction(sid, |s| {
                        s.viewport.zoom_at(factor, x - ox, y - oy);
                    });
                }
            }),
        );
    }
}

impl LayoutView for MemoryGraphViewer {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 200.0,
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

/// Token streaming viewer for real-time token visualization.
///
/// Fed by [`StreamEvent`]s; classifies deltas by token type and shows a
/// latency/token-type legend so LLM output can be inspected during a run.
pub struct TokenStreamViewer {
    pub tokens: Vec<TokenInfo>,
    pub is_streaming: bool,
    /// Stable instance key.
    pub state_id: u64,
    /// Latest observed run lifecycle state.
    pub run_state: AgentRunState,
    /// Elapsed time of the last observed delta in milliseconds.
    pub last_latency_ms: f32,
    /// Invoked with the token index when a token chip is selected.
    pub on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

/// Individual token information
pub struct TokenInfo {
    pub text: String,
    pub token_type: TokenType,
}

/// Token type classification
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenType {
    Word,
    Punctuation,
    Space,
    NewLine,
}

impl TokenType {
    /// Textual token-class label for the inspector legend.
    pub fn label(&self) -> &'static str {
        match self {
            TokenType::Word => "word",
            TokenType::Punctuation => "punct",
            TokenType::Space => "space",
            TokenType::NewLine => "newline",
        }
    }

    /// Classify a single delta fragment for the inspector.
    pub fn classify(text: &str) -> Self {
        if text.contains('\n') {
            TokenType::NewLine
        } else if text.chars().all(|c| c.is_whitespace()) {
            TokenType::Space
        } else if text.len() == 1 && !text.chars().next().is_some_and(|c| c.is_alphanumeric()) {
            TokenType::Punctuation
        } else {
            TokenType::Word
        }
    }
}

impl Default for TokenStreamViewer {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenStreamViewer {
    pub fn new() -> Self {
        Self {
            tokens: Vec::new(),
            is_streaming: false,
            state_id: 0x546F_0000,
            run_state: AgentRunState::Idle,
            last_latency_ms: 0.0,
            on_select: None,
        }
    }

    pub fn token(mut self, text: &str, token_type: TokenType) -> Self {
        self.tokens.push(TokenInfo {
            text: text.to_string(),
            token_type,
        });
        self
    }

    pub fn streaming(mut self, streaming: bool) -> Self {
        self.is_streaming = streaming;
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a token-selection callback.
    pub fn on_select<F: Fn(usize) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Reduce a [`StreamEvent`] into tokens, streaming flag, and run state.
    pub fn apply_stream_event(&mut self, event: &StreamEvent) {
        match event {
            StreamEvent::Delta { text } => {
                self.run_state = AgentRunState::Streaming;
                self.is_streaming = true;
                self.last_latency_ms = 12.0;
                for piece in text.split_inclusive(|c: char| c.is_whitespace() || c == ',') {
                    if !piece.is_empty() {
                        self.tokens.push(TokenInfo {
                            text: piece.to_string(),
                            token_type: TokenType::classify(piece),
                        });
                    }
                }
            }
            StreamEvent::ToolCall { .. } => self.run_state = AgentRunState::ToolRunning,
            StreamEvent::Done | StreamEvent::Error(_) => {
                self.run_state = if matches!(event, StreamEvent::Done) {
                    AgentRunState::Done
                } else {
                    AgentRunState::Error
                };
                self.is_streaming = false;
            }
            StreamEvent::Unknown { .. } => {}
        }
    }
}

impl View for TokenStreamViewer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 20.0),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw(
            &format!(
                "Tokens: {} | {} | {}ms",
                self.tokens.len(),
                match self.run_state {
                    AgentRunState::Streaming => "streaming",
                    AgentRunState::Done => "done",
                    AgentRunState::Error => "error",
                    AgentRunState::Idle => "idle",
                    _ => "active",
                },
                self.last_latency_ms as i32
            ),
            rect.x + 8.0,
            rect.y + 5.0,
            10.0,
            theme::text(),
        );

        let selected = get_in(self.state_id, "token", 0);
        let mut current_x = rect.x + 10.0;
        let y = rect.y + 28.0;
        let max_x = rect.x + rect.width - 12.0;

        for (i, token) in self.tokens.iter().enumerate() {
            let color = match token.token_type {
                TokenType::Word => theme::text(),
                TokenType::Punctuation => theme::warning(),
                TokenType::Space => theme::text_dim(),
                TokenType::NewLine => theme::text_dim(),
            };
            let w = (token.text.len() as f32 * 7.0).max(8.0);
            if current_x + w > max_x {
                break;
            }
            if selected == i {
                renderer.fill_rounded_rect(Rect::new(current_x - 2.0, y - 2.0, w + 4.0, 18.0), 3.0, theme::hover());
            }
            renderer.draw_text_raw(
                if token.text == "\n" { "↵" } else { &token.text },
                current_x,
                y,
                12.0,
                color,
            );
            current_x += w;
        }

        if self.is_streaming {
            renderer.draw_text_raw("▋", current_x, y, 12.0, theme::accent());
        }

        if let Some(cb) = &self.on_select {
            let cb = cb.clone();
            let widths = self.tokens.iter().map(|t| (t.text.len() as f32 * 7.0).max(8.0)).collect::<Vec<_>>();
            let sid = self.state_id;
            let ox = rect.x;
            let oy = rect.y;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev
                        && y >= oy + 26.0 && y <= oy + 46.0
                    {
                        let mut cx = ox + 10.0;
                        for (i, w) in widths.iter().enumerate() {
                            if x >= cx && x <= cx + w {
                                set_in(sid, "token", 0, i);
                                cb(i);
                                return;
                            }
                            cx += w;
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for TokenStreamViewer {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 56.0,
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

/// Reasoning trace inspector for debugging AI decision paths.
///
/// Each step header toggles disclosure of its conclusion; step ids and
/// confidence percentages are always legible.
pub struct ReasoningTraceInspector {
    pub steps: Vec<ReasoningStep>,
    /// Stable instance key for collapse/expand state.
    pub state_id: u64,
    /// Invoked with the step id when a header is clicked.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

/// A single reasoning step
pub struct ReasoningStep {
    pub id: String,
    pub description: String,
    pub confidence: f32,
    pub conclusion: String,
}

impl Default for ReasoningTraceInspector {
    fn default() -> Self {
        Self::new()
    }
}

impl ReasoningTraceInspector {
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            state_id: 0x5265_0000,
            on_select: None,
        }
    }

    pub fn step(mut self, id: &str, description: &str, confidence: f32, conclusion: &str) -> Self {
        self.steps.push(ReasoningStep {
            id: id.to_string(),
            description: description.to_string(),
            confidence,
            conclusion: conclusion.to_string(),
        });
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a step-selection callback.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Returns the indices of currently expanded reasoning steps.
    pub fn expanded_steps(&self) -> Vec<usize> {
        (0..self.steps.len())
            .filter(|&i| bool_in(self.state_id, "reasoning_expanded", i))
            .collect()
    }
}

impl View for ReasoningTraceInspector {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 22.0),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw("Reasoning Trace", rect.x + 8.0, rect.y + 6.0, 12.0, theme::text());

        for (i, step) in self.steps.iter().enumerate() {
            let y = rect.y + 25.0 + i as f32 * 56.0;
            let expanded = bool_in(self.state_id, "reasoning_expanded", i);
            let chevron = if expanded { "▾" } else { "▸" };

            renderer.fill_rect(
                Rect::new(rect.x, y, rect.width, 22.0),
                theme::surface_elevated(),
            );
            renderer.draw_text_raw(
                &format!("{} {} [{}]", chevron, step.description, step.id),
                rect.x + 8.0,
                y + 6.0,
                11.0,
                theme::text(),
            );

            let conf_w = (rect.width - 90.0).max(20.0) * step.confidence.clamp(0.0, 1.0);
            renderer.fill_rect(
                Rect::new(rect.x + 8.0, y + 28.0, conf_w, 4.0),
                theme::success(),
            );
            renderer.draw_text_raw(
                &format!("{:.0}%", step.confidence.clamp(0.0, 1.0) * 100.0),
                rect.x + rect.width - 44.0,
                y + 24.0,
                10.0,
                theme::text_muted(),
            );

            if expanded && !step.conclusion.is_empty() {
                renderer.draw_text_raw(
                    &step.conclusion,
                    rect.x + 12.0,
                    y + 39.0,
                    10.0,
                    theme::text_muted(),
                );
            }
        }

        let sid = self.state_id;
        let ids = self.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
        let cb = self.on_select.clone();
        let ox = rect.x;
        let oy = rect.y;
        let ow = rect.width;
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                    for (i, id) in ids.iter().enumerate() {
                        let row_y = oy + 25.0 + i as f32 * 56.0;
                        if x >= ox && x <= ox + ow && y >= row_y && y <= row_y + 54.0 {
                            toggle_in(sid, "reasoning_expanded", i);
                            if let Some(cb) = &cb {
                                cb(id.clone());
                            }
                            return;
                        }
                    }
                }
            }),
        );
    }
}

impl LayoutView for ReasoningTraceInspector {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 25.0 + self.steps.len() as f32 * 56.0,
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

/// Tool invocation inspector for monitoring tool calls
pub struct ToolInvocationInspector {
    pub invocations: Vec<ToolInvocation>,
}

/// A tool invocation record
pub struct ToolInvocation {
    pub id: String,
    pub tool_name: String,
    pub parameters: Vec<(String, String)>,
    pub result_preview: String,
    pub duration_ms: f32,
}

impl Default for ToolInvocationInspector {
    fn default() -> Self {
        Self::new()
    }
}

impl ToolInvocationInspector {
    pub fn new() -> Self {
        Self {
            invocations: Vec::new(),
        }
    }

    pub fn invocation(mut self, id: &str, tool_name: &str, duration_ms: f32, result: &str) -> Self {
        self.invocations.push(ToolInvocation {
            id: id.to_string(),
            tool_name: tool_name.to_string(),
            parameters: Vec::new(),
            result_preview: result.to_string(),
            duration_ms,
        });
        self
    }

    pub fn param(mut self, id: &str, key: &str, value: &str) -> Self {
        if let Some(inv) = self.invocations.iter_mut().find(|i| i.id == id) {
            inv.parameters.push((key.to_string(), value.to_string()));
        }
        self
    }
}

impl View for ToolInvocationInspector {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        for (i, inv) in self.invocations.iter().enumerate() {
            let y = rect.y + 30.0 + i as f32 * 40.0;

            renderer.fill_rounded_rect(
                Rect {
                    x: rect.x,
                    y,
                    width: rect.width,
                    height: 34.0,
                },
                3.0,
                theme::surface(),
            );

            renderer.draw_text_raw(
                &format!("🔧 {}", inv.tool_name),
                rect.x + 10.0,
                y + 8.0,
                11.0,
                theme::text(),
            );
            renderer.draw_text_raw(
                &format!("{}ms", inv.duration_ms as i32),
                rect.x + rect.width - 50.0,
                y + 8.0,
                10.0,
                theme::text_muted(),
            );
            renderer.draw_text_raw(
                &inv.result_preview,
                rect.x + 10.0,
                y + 22.0,
                9.0,
                theme::text_muted(),
            );
        }
    }
}

impl LayoutView for ToolInvocationInspector {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 280.0,
            height: 10.0 + self.invocations.len() as f32 * 40.0,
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

/// AI workflow builder for constructing agent workflows
pub struct AIWorkflowBuilder {
    pub nodes: Vec<WorkflowNode>,
    pub edges: Vec<WorkflowEdge>,
}

/// Workflow node
pub struct WorkflowNode {
    pub id: String,
    pub title: String,
    pub node_type: WorkflowNodeType,
    pub position: (f32, f32),
}

/// Workflow edge
pub struct WorkflowEdge {
    pub from: String,
    pub to: String,
}

/// Type of workflow node
pub enum WorkflowNodeType {
    Input,
    Process,
    Decision,
    Output,
    Agent,
}

impl Default for AIWorkflowBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl AIWorkflowBuilder {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
        }
    }

    pub fn node(
        mut self,
        id: &str,
        title: &str,
        node_type: WorkflowNodeType,
        pos: (f32, f32),
    ) -> Self {
        self.nodes.push(WorkflowNode {
            id: id.to_string(),
            title: title.to_string(),
            node_type,
            position: pos,
        });
        self
    }

    pub fn edge(mut self, from: &str, to: &str) -> Self {
        self.edges.push(WorkflowEdge {
            from: from.to_string(),
            to: to.to_string(),
        });
        self
    }
}

impl View for AIWorkflowBuilder {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        for edge in &self.edges {
            if let (Some(from), Some(to)) = (
                self.nodes.iter().find(|n| n.id == edge.from),
                self.nodes.iter().find(|n| n.id == edge.to),
            ) {
                let x1 = rect.x + from.position.0;
                let y1 = rect.y + from.position.1;
                let x2 = rect.x + to.position.0;
                let y2 = rect.y + to.position.1;
                renderer.draw_line(x1, y1, x2, y2, theme::border(), 2.0);
            }
        }

        for node in &self.nodes {
            let color = match node.node_type {
                WorkflowNodeType::Input => theme::node_concept(),
                WorkflowNodeType::Process => theme::accent(),
                WorkflowNodeType::Decision => theme::node_relation(),
                WorkflowNodeType::Output => theme::success(),
                WorkflowNodeType::Agent => theme::node_context(),
            };

            let cx = rect.x + node.position.0;
            let cy = rect.y + node.position.1;

            renderer.fill_rect(
                Rect {
                    x: cx - 40.0,
                    y: cy - 15.0,
                    width: 80.0,
                    height: 30.0,
                },
                color,
            );
            renderer.stroke_rect(
                Rect {
                    x: cx - 40.0,
                    y: cy - 15.0,
                    width: 80.0,
                    height: 30.0,
                },
                theme::border_strong(),
                1.0,
            );
            renderer.draw_text_raw(&node.title, cx - 35.0, cy - 2.0, 10.0, theme::text());
        }
    }
}

impl LayoutView for AIWorkflowBuilder {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 600.0,
            height: 400.0,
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

/// Convert typed workflow node kinds into themed `NodeGraphEditor` nodes.
///
/// The graph editor owns drag, pending-edge, and selection handlers; this
/// adapter keeps the agentic type vocabulary (`Input`, `Agent`, `Decision`,
/// ...) while retiring the bare `AIWorkflowBuilder` mock.
pub fn agent_workflow_graph(
    nodes: &[WorkflowNode],
    edges: &[WorkflowEdge],
) -> NodeGraphEditor {
    use crate::node_graph_editor::Port;

    let graph_nodes: Vec<GraphNode> = nodes
        .iter()
        .map(|n| {
            let color = match n.node_type {
                WorkflowNodeType::Input => theme::node_concept(),
                WorkflowNodeType::Process => theme::accent(),
                WorkflowNodeType::Decision => theme::node_relation(),
                WorkflowNodeType::Output => theme::success(),
                WorkflowNodeType::Agent => theme::node_context(),
            };
            let mut g = GraphNode::new(&n.id, &n.title, n.position.0, n.position.1)
                .with_size(160.0, 72.0)
                .with_color(color);
            g.input_ports.push(Port::new("in", "in", PortType::Input));
            g.output_ports.push(Port::new("out", "out", PortType::Output));
            g
        })
        .collect();

    let graph_edges: Vec<GraphEdge> = edges
        .iter()
        .map(|e| GraphEdge::new(&format!("{}-{}", e.from, e.to), &e.from, "out", &e.to, "in"))
        .collect();

    let mut editor = NodeGraphEditor::new("agent-workflow");
    for n in graph_nodes {
        editor = editor.node(n);
    }
    for e in graph_edges {
        editor = editor.edge(e);
    }
    editor
}

/// AI execution debugger for step-by-step debugging.
///
/// Renders a current-line highlight, toggleable breakpoints, step-over and
/// continue controls, and a variable watch pane.
pub struct AIExecutionDebugger {
    pub breakpoints: Vec<String>,
    pub _current_line: Option<String>,
    /// Stable instance key.
    pub state_id: u64,
    /// Watched variables for the current execution frame.
    pub variables: Vec<(String, String)>,
    /// Latest observed agent run state.
    pub run_state: AgentRunState,
    /// Invoked with the breakpoint label when toggled.
    pub on_toggle_breakpoint: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Invoked when "Step over" is pressed.
    pub on_step_over: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Invoked when "Continue" is pressed.
    pub on_continue: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Default for AIExecutionDebugger {
    fn default() -> Self {
        Self::new()
    }
}

impl AIExecutionDebugger {
    pub fn new() -> Self {
        Self {
            breakpoints: Vec::new(),
            _current_line: None,
            state_id: 0x4442_0000,
            variables: Vec::new(),
            run_state: AgentRunState::Idle,
            on_toggle_breakpoint: None,
            on_step_over: None,
            on_continue: None,
        }
    }

    pub fn breakpoint(mut self, line: &str) -> Self {
        self.breakpoints.push(line.to_string());
        self
    }

    /// Set the highlighted current execution line.
    pub fn current_line(mut self, line: &str) -> Self {
        self._current_line = Some(line.to_string());
        self
    }

    /// Add a watched variable to the variables pane.
    pub fn variable(mut self, name: &str, value: &str) -> Self {
        self.variables.push((name.to_string(), value.to_string()));
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Bind the run lifecycle state.
    pub fn run_state(mut self, state: AgentRunState) -> Self {
        self.run_state = state;
        self
    }

    /// Register a breakpoint-toggle callback.
    pub fn on_toggle_breakpoint<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_toggle_breakpoint = Some(Arc::new(f));
        self
    }

    /// Register a step-over callback.
    pub fn on_step_over<F: Fn() + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_step_over = Some(Arc::new(f));
        self
    }

    /// Register a continue callback.
    pub fn on_continue<F: Fn() + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_continue = Some(Arc::new(f));
        self
    }

    fn control_rect(rect: Rect, index: usize) -> Rect {
        Rect::new(rect.x + 10.0 + index as f32 * 86.0, rect.y + 24.0, 78.0, 22.0)
    }
}

impl View for AIExecutionDebugger {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(rect, theme::surface());
        renderer.draw_text_raw(
            "AI Execution Debugger",
            rect.x + 10.0,
            rect.y + 6.0,
            14.0,
            theme::text(),
        );

        let controls = [("Step over", &self.on_step_over), ("Continue", &self.on_continue)];
        for (i, (label, cb)) in controls.iter().enumerate() {
            let r = Self::control_rect(rect, i);
            renderer.fill_rounded_rect(r, 4.0, theme::surface_elevated());
            renderer.stroke_rounded_rect(r, 4.0, theme::border(), 1.0);
            renderer.draw_text_raw(label, r.x + 8.0, r.y + 6.0, 10.0, theme::text());
            if let Some(cb) = cb {
                let cb = cb.clone();
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |ev| {
                        if let cvkg_core::Event::PointerClick { x, y, .. } = ev
                            && x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
                        {
                            cb();
                        }
                    }),
                );
            }
        }

        let mut y = rect.y + 54.0;
        if let Some(current) = &self._current_line {
            let band = Rect::new(rect.x + 6.0, y - 2.0, rect.width - 12.0, 20.0);
            renderer.fill_rect(band, theme::surface_overlay());
            renderer.stroke_rect(band, theme::accent(), 1.0);
            renderer.draw_text_raw("▶", rect.x + 10.0, y + 2.0, 11.0, theme::accent());
            renderer.draw_text_raw(current, rect.x + 26.0, y + 2.0, 11.0, theme::text());
            y += 24.0;
        }

        for (i, bp) in self.breakpoints.iter().enumerate() {
            let row = Rect::new(rect.x + 10.0, y, rect.width - 20.0, 22.0);
            let enabled = bool_in(self.state_id, "bp", i);
            renderer.fill_rect(row, theme::surface_elevated());
            renderer.draw_text_raw(
                &format!("{} {}", if enabled { "●" } else { "○" }, bp),
                row.x + 6.0,
                row.y + 6.0,
                11.0,
                theme::text_muted(),
            );
            if let Some(cb) = &self.on_toggle_breakpoint {
                let cb = cb.clone();
                let bp = bp.clone();
                let sid = self.state_id;
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |ev| {
                        if let cvkg_core::Event::PointerClick { x, y, .. } = ev
                            && x >= row.x && x <= row.x + row.width
                            && y >= row.y && y <= row.y + row.height
                        {
                            toggle_in(sid, "bp", i);
                            cb(bp.clone());
                        }
                    }),
                );
            }
            y += 24.0;
        }

        y += 6.0;
        renderer.fill_rect(Rect::new(rect.x, y, rect.width, 18.0), theme::surface_elevated());
        renderer.draw_text_raw("Variables", rect.x + 10.0, y + 4.0, 10.0, theme::text());
        y += 20.0;
        for (name, value) in &self.variables {
            renderer.draw_text_raw(
                &format!("{name}: {value}"),
                rect.x + 14.0,
                y,
                11.0,
                theme::text(),
            );
            y += 16.0;
        }
    }
}

impl LayoutView for AIExecutionDebugger {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 100.0,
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
