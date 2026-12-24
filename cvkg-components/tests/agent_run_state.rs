use cvkg_components::agent_run::{AgentRunState, RunEventReducer, ToolRunState};
use cvkg_components::streaming::{StreamError, StreamEvent};

#[test]
fn stream_events_drive_run_state() {
    let mut r = RunEventReducer::default();
    assert_eq!(r.state(), AgentRunState::Idle);
    r.apply(&StreamEvent::Delta { text: "hi".into() });
    assert_eq!(r.state(), AgentRunState::Streaming);
    r.apply(&StreamEvent::ToolCall {
        id: "t1".into(),
        name: "shell".into(),
        args: serde_json::json!({"cmd":"ls"}),
    });
    assert_eq!(r.tool_state("t1"), Some(ToolRunState::Running));
    r.apply(&StreamEvent::Done);
    assert_eq!(r.state(), AgentRunState::Done);
}

#[test]
fn tool_run_records_args_and_status() {
    let mut r = RunEventReducer::default();
    r.apply(&StreamEvent::ToolCall {
        id: "t1".into(),
        name: "shell".into(),
        args: serde_json::json!({"cmd":"ls"}),
    });
    let tool = r.tool_run("t1").expect("tool");
    assert_eq!(tool.name, "shell");
    assert_eq!(tool.state, ToolRunState::Running);
    assert_eq!(tool.args_text(), r#"{"cmd":"ls"}"#);
}

use cvkg_components::agent_run::TranscriptBlock;

#[test]
fn delta_creates_assistant_text_block() {
    let mut r = RunEventReducer::default();
    r.apply(&StreamEvent::Delta {
        text: "hello".into(),
    });
    r.apply(&StreamEvent::Delta {
        text: " world".into(),
    });
    assert!(
        matches!(r.blocks().last(), Some(TranscriptBlock::AssistantText(t)) if t == "hello world")
    );
}

#[test]
fn tool_call_event_appends_tool_call_block() {
    let mut r = RunEventReducer::default();
    r.apply(&StreamEvent::ToolCall {
        id: "t1".into(),
        name: "shell".into(),
        args: serde_json::json!({"cmd":"ls"}),
    });
    assert!(matches!(
        r.blocks().last(),
        Some(TranscriptBlock::ToolCall { id }) if id == "t1"
    ));
}

#[test]
fn error_event_appends_system_notice_block() {
    let mut r = RunEventReducer::default();
    r.apply(&StreamEvent::Error(StreamError::Cancelled));
    assert!(matches!(
        r.blocks().last(),
        Some(TranscriptBlock::SystemNotice(_))
    ));
}

use cvkg_components::agent_run::ContextUsage;

#[test]
fn context_usage_reports_percent() {
    let u = ContextUsage {
        input_tokens: 2_000,
        output_tokens: 500,
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        window_tokens: 10_000,
        estimated_cost_usd: Some(0.01),
    };
    assert_eq!(u.percent_used(), 25);
    assert!(!u.is_full());
}

use cvkg_components::agent_run::RunController;

#[test]
fn controller_cancel_sets_cancelled() {
    let mut c = RunController::default();
    c.cancel();
    assert_eq!(c.state(), AgentRunState::Cancelled);
}
