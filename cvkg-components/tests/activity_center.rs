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

#[test]
fn activity_center_empty_and_levels() {
    let empty = ActivityCenter::new(vec![]);
    assert_eq!(empty.len(), 0);
    assert_eq!(empty.unread_count(), 0);

    let c = ActivityCenter::new(vec![
        ActivityItem {
            id: "1".into(),
            kind: ActivityKind::Approval,
            level: ActivityLevel::Warning,
            title: "Approve".into(),
            detail: "cmd".into(),
            unread: true,
        },
        ActivityItem {
            id: "2".into(),
            kind: ActivityKind::BackgroundTask,
            level: ActivityLevel::Success,
            title: "Done".into(),
            detail: "ok".into(),
            unread: false,
        },
        ActivityItem {
            id: "3".into(),
            kind: ActivityKind::Info,
            level: ActivityLevel::Info,
            title: "Note".into(),
            detail: "x".into(),
            unread: true,
        },
    ]);
    assert_eq!(c.unread_count(), 2);
    assert_eq!(c.items()[0].kind, ActivityKind::Approval);
    assert_eq!(c.items()[1].level, ActivityLevel::Success);
}
