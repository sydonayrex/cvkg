use cvkg_components::agent_run::{AgentRunState, RunEventReducer, ToolRunState};
use cvkg_components::streaming::StreamEvent;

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
