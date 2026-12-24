use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};

#[test]
fn session_list_exposes_entries() {
    let list = SessionList::new(vec![SessionEntry {
        id: "s1".into(),
        title: "Fix tests".into(),
        status: SessionStatus::Running,
        updated_label: "2m".into(),
        unread: true,
    }]);
    assert_eq!(list.len(), 1);
    assert_eq!(list.entries()[0].status, SessionStatus::Running);
}

#[test]
fn session_list_empty_and_unread_mix() {
    let empty = SessionList::new(vec![]);
    assert_eq!(empty.len(), 0);
    assert!(empty.entries().is_empty());

    let list = SessionList::new(vec![
        SessionEntry {
            id: "s1".into(),
            title: "A".into(),
            status: SessionStatus::Idle,
            updated_label: "1h".into(),
            unread: false,
        },
        SessionEntry {
            id: "s2".into(),
            title: "B".into(),
            status: SessionStatus::WaitingApproval,
            updated_label: "now".into(),
            unread: true,
        },
        SessionEntry {
            id: "s3".into(),
            title: "C".into(),
            status: SessionStatus::Error,
            updated_label: "3m".into(),
            unread: true,
        },
    ]);
    let unread: Vec<_> = list
        .entries()
        .iter()
        .filter(|e| e.unread)
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(unread, vec!["s2", "s3"]);
}

#[test]
fn session_status_variants_are_distinct() {
    assert_ne!(SessionStatus::Running, SessionStatus::Done);
    assert_ne!(SessionStatus::WaitingApproval, SessionStatus::Error);
}

#[test]
fn session_list_selected_marks_active_entry() {
    let list = SessionList::new(vec![SessionEntry {
        id: "s1".into(),
        title: "A".into(),
        status: SessionStatus::Running,
        updated_label: "now".into(),
        unread: false,
    }]);
    assert_eq!(list.selected_id(), None);
    let list = list.selected("s1");
    assert_eq!(list.selected_id(), Some("s1"));
    assert_eq!(list.selected_id(), list.selected_id());
}
