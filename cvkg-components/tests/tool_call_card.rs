use cvkg_components::agent_run::{ToolRun, ToolRunState};
use cvkg_components::tool_call_card::ToolCallCard;
use serde_json::json;

#[test]
fn tool_call_card_exposes_run_state() {
    let run = ToolRun {
        id: "t1".into(),
        name: "shell".into(),
        args: json!({"cmd":"ls"}),
        state: ToolRunState::Running,
        output: None,
        exit_code: None,
        approval_id: None,
    };
    let card = ToolCallCard::new(run.clone()).collapsed(true);
    assert_eq!(card.run().name, "shell");
    assert!(card.is_collapsed());
}
