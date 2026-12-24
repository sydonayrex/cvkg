use cvkg_components::diff::{DiffLineKind, FileStatus, parse_unified_diff};
use cvkg_components::diff_view::DiffView;

#[test]
fn parses_unified_diff_file_and_hunk() {
    let src = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/b.txt\n@@ -1,2 +1,2 @@\n-old\n+new\n same\n";
    let doc = parse_unified_diff(src);
    assert_eq!(doc.files.len(), 1);
    assert_eq!(doc.files[0].status, FileStatus::Modified);
    assert_eq!(doc.files[0].hunks.len(), 1);
    assert!(matches!(
        doc.files[0].hunks[0].lines[0].kind,
        DiffLineKind::Remove
    ));
    assert!(matches!(
        doc.files[0].hunks[0].lines[1].kind,
        DiffLineKind::Add
    ));
}

#[test]
fn diff_view_builds_from_document() {
    let src = "diff --git a/a.txt b/a.txt\n--- a/a.txt\n+++ b/b.txt\n@@ -1 +1 @@\n-old\n+new\n";
    let doc = parse_unified_diff(src);
    let view = DiffView::new(doc);
    assert_eq!(view.file_count(), 1);
}

#[test]
fn parses_multiple_plain_unified_files() {
    let src = "--- a/one.txt\n+++ b/one.txt\n@@ -1 +1 @@\n-a\n+b\n--- a/two.txt\n+++ b/two.txt\n@@ -1 +1 @@\n-c\n+d\n";
    let doc = parse_unified_diff(src);
    assert_eq!(doc.files.len(), 2);
    assert_eq!(doc.files[0].new_path, "one.txt");
    assert_eq!(doc.files[1].new_path, "two.txt");
}

#[test]
fn preserves_mode_marker_status() {
    let src = "diff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n";
    let doc = parse_unified_diff(src);
    assert_eq!(doc.files.len(), 1);
    assert_eq!(doc.files[0].status, FileStatus::Added);
}

#[test]
fn parses_added_and_deleted_files() {
    let added = "diff --git a/new.txt b/new.txt\nnew file mode 100644\n--- /dev/null\n+++ b/new.txt\n@@ -0,0 +1 @@\n+hi\n";
    let doc = parse_unified_diff(added);
    assert_eq!(doc.files[0].status, FileStatus::Added);
    assert_eq!(doc.files[0].hunks[0].lines[0].new_no, Some(1));
    assert_eq!(doc.files[0].hunks[0].lines[0].old_no, None);

    let deleted = "diff --git a/old.txt b/old.txt\ndeleted file mode 100644\n--- a/old.txt\n+++ /dev/null\n@@ -1 +0,0 @@\n-bye\n";
    let doc = parse_unified_diff(deleted);
    assert_eq!(doc.files[0].status, FileStatus::Deleted);
    assert_eq!(doc.files[0].hunks[0].lines[0].kind, DiffLineKind::Remove);
}

#[test]
fn diff_view_counts_multiple_files() {
    let src = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1 +1 @@\n-a\n+b\ndiff --git a/c b/c\n--- a/c\n+++ b/c\n@@ -1 +1 @@\n-c\n+d\n";
    let view = DiffView::new(parse_unified_diff(src));
    assert_eq!(view.file_count(), 2);
}
