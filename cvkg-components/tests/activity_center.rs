use cvkg_components::activity_center::{ActivityCenter, ActivityItem, ActivityKind, ActivityLevel};

#[test]
fn activity_center_counts_unread() {
    let c = ActivityCenter::new(vec![
        ActivityItem {
            id: "1".into(),
            kind: ActivityKind::AgentRun,
            level: ActivityLevel::Info,
            title: "Run".into(),
            detail: "started".into(),
            unread: true,
        },
        ActivityItem {
            id: "2".into(),
            kind: ActivityKind::Error,
            level: ActivityLevel::Error,
            title: "Fail".into(),
            detail: "oops".into(),
            unread: false,
        },
    ]);
    assert_eq!(c.len(), 2);
    assert_eq!(c.unread_count(), 1);
}
