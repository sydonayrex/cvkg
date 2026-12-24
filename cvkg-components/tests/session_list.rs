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
