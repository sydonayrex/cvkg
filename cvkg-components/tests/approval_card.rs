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

#[test]
fn approval_card_risk_and_command_preview() {
    let req = ApprovalRequest {
        id: "a2".into(),
        title: "Delete file".into(),
        command_preview: Some("rm -rf /tmp/x".into()),
        reason: "Cleanup".into(),
        risk: RiskLevel::High,
    };
    let card = ApprovalCard::new(req.clone());
    assert_eq!(card.request().risk, RiskLevel::High);
    assert_eq!(
        card.request().command_preview.as_deref(),
        Some("rm -rf /tmp/x")
    );

    let no_cmd = ApprovalCard::new(ApprovalRequest {
        command_preview: None,
        ..req
    });
    assert!(no_cmd.request().command_preview.is_none());
}

#[test]
fn approval_card_decision_enum_is_typed() {
    let opts = ApprovalCard::new(ApprovalRequest {
        id: "a3".into(),
        title: "T".into(),
        command_preview: None,
        reason: "R".into(),
        risk: RiskLevel::Medium,
    })
    .decision_options();
    assert!(opts.contains(&ApprovalDecision::Deny));
    assert!(opts.contains(&ApprovalDecision::AllowAlways));
}
