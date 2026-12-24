use cvkg_components::agent_run::{ToolRun, ToolRunState};
use cvkg_components::tool_call_card::ToolCallCard;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn sample_run() -> ToolRun {
    ToolRun {
        id: "t1".into(),
        name: "shell".into(),
        args: json!({"cmd":"ls"}),
        state: ToolRunState::Running,
        output: None,
        exit_code: None,
        approval_id: None,
    }
}

#[test]
fn tool_call_card_exposes_run_state() {
    let card = ToolCallCard::new(sample_run()).collapsed(true);
    assert_eq!(card.run().name, "shell");
    assert_eq!(card.run().state, ToolRunState::Running);
    assert!(card.is_collapsed());
}

#[test]
fn tool_call_card_toggle_emits_next_state() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    let card = ToolCallCard::new(sample_run())
        .collapsed(true)
        .on_toggle(move |next| seen2.lock().expect("lock").push(next));
    card.emit_toggle();
    assert_eq!(*seen.lock().expect("lock"), vec![false]);
}

#[test]
fn tool_call_card_shows_details_when_expanded() {
    let mut run = sample_run();
    run.state = ToolRunState::Failed;
    run.output = Some("permission denied".into());
    run.exit_code = Some(1);
    let collapsed = ToolCallCard::new(run.clone()).collapsed(true);
    let expanded = ToolCallCard::new(run).collapsed(false);
    assert!(collapsed.is_collapsed());
    assert!(!expanded.is_collapsed());
    assert_eq!(expanded.run().exit_code, Some(1));
    assert_eq!(expanded.run().output.as_deref(), Some("permission denied"));
}
