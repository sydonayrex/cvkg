use cvkg_components::agent_run::{ApprovalRequest, RiskLevel};
use cvkg_components::approval_card::{ApprovalCard, ApprovalDecision};

#[test]
fn approval_card_exposes_decisions() {
    let card = ApprovalCard::new(ApprovalRequest {
        id: "a1".into(),
        title: "Run command".into(),
        command_preview: Some("ls".into()),
        reason: "Needs file list".into(),
        risk: RiskLevel::Low,
    });
    assert_eq!(card.request().id, "a1");
    assert_eq!(
        card.decision_options(),
        vec![
            ApprovalDecision::AllowOnce,
            ApprovalDecision::AllowAlways,
            ApprovalDecision::Deny
        ]
    );
}
