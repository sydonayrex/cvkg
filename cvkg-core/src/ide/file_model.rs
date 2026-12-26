//! Pure workspace data types and tree operations for IDE components.
//!
//! The types here are the shared vocabulary between CVKG's UI widgets and the
//! host application's language, debug, search, and filesystem backends. All
//! operations are deterministic and side-effect free unless explicitly named
//! as a mutating update.

use std::path::{Path, PathBuf};

/// Version-control / working-tree state of a workspace entry.
///
/// Shared by the project tree badges and git-status providers so that UI code
/// does not need to know which backend produced the state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileStatus {
    /// No local changes relative to the tracked baseline.
    Clean,
    /// Tracked file with uncommitted edits.
    Modified,
    /// Newly staged or added file.
    Added,
    /// Tracked file removed from disk.
    Deleted,
    /// Present on disk but not tracked.
    Untracked,
    /// Merge conflict requiring resolution.
    Conflict,
}

/// A file or directory in the workspace tree.
///
/// Directories carry their descendants in `children`; files have an empty
/// `children` vector. `path` is the workspace-relative identity used by
/// [`find_file`] and [`set_file_status`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceFile {
    /// Path identifying this entry within the workspace.
    pub path: PathBuf,
    /// Display name of this entry (without parent components).
    pub name: String,
    /// Whether this entry is a directory with child entries.
    pub is_dir: bool,
    /// Current working-tree status of this entry.
    pub status: FileStatus,
    /// Nested entries for directories; always empty for files.
    pub children: Vec<WorkspaceFile>,
}

/// Severity of a language-server or compiler diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    /// Prevents compilation or execution.
    Error,
    /// Potentially problematic but non-fatal.
    Warning,
    /// Informational note.
    Info,
    /// Minor suggestion or hint.
    Hint,
}

/// A diagnostic attached to a 1-based line and column of a workspace file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// File the diagnostic belongs to.
    pub path: PathBuf,
    /// 1-based line number in that file.
    pub line: u32,
    /// 1-based column number in that file.
    pub column: u32,
    /// Human-readable diagnostic message.
    pub message: String,
    /// Severity used for gutter markers and problems-panel grouping.
    pub severity: DiagnosticSeverity,
}

/// One hit from a workspace text search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchMatch {
    /// File containing the match.
    pub path: PathBuf,
    /// 1-based line number of the match.
    pub line: u32,
    /// 1-based column number of the match.
    pub column: u32,
    /// Matched text or surrounding snippet.
    pub text: String,
}

/// A debugger breakpoint on a specific file and line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breakpoint {
    /// File the breakpoint is set in.
    pub path: PathBuf,
    /// 1-based line number of the breakpoint.
    pub line: u32,
    /// Whether the debug adapter should stop at this breakpoint.
    pub enabled: bool,
}

/// One frame of a paused debug call stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackFrame {
    /// Function or frame label shown in the call-stack panel.
    pub name: String,
    /// Source file for this frame.
    pub path: PathBuf,
    /// 1-based line number for this frame.
    pub line: u32,
}

/// Aggregate in-memory state of an opened workspace.
///
/// This struct is a pure container; backends own persistence and updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceModel {
    /// Root directory and nested tree of workspace entries.
    pub root: WorkspaceFile,
    /// Diagnostics collected across all files.
    pub diagnostics: Vec<Diagnostic>,
    /// Breakpoints set by the user.
    pub breakpoints: Vec<Breakpoint>,
}

/// Recursively locates the entry whose `path` equals `path` below `root`.
///
/// Returns `None` when no entry matches; comparison is by full `Path` equality,
/// so callers must pass paths in the same form as the tree (relative or
/// absolute).
pub fn find_file<'a>(root: &'a WorkspaceFile, path: &Path) -> Option<&'a WorkspaceFile> {
    if path_matches(root, path) {
        return Some(root);
    }
    root.children
        .iter()
        .find_map(|child| find_file(child, path))
}

/// Shared identity predicate for tree lookups.
///
/// Keeping path matching in one place ensures `find_file` and
/// `set_file_status` always agree on what it means for an entry to match `path`.
fn path_matches(entry: &WorkspaceFile, path: &Path) -> bool {
    entry.path == path
}

/// Sorts a slice of workspace entries in display order.
///
/// Contract: directories come before files, then case-insensitive `name`, then
/// `path` as a stable tie-breaker. Sorting is stable for fully equal keys.
pub fn sort_files(files: &mut [WorkspaceFile]) {
    files.sort_by(|a, b| {
        (!a.is_dir, a.name.to_lowercase(), &a.path).cmp(&(
            !b.is_dir,
            b.name.to_lowercase(),
            &b.path,
        ))
    });
}

/// Updates the `status` of the entry matching `path` in place.
///
/// Returns `true` when the entry was found and updated, `false` when no entry
/// in the tree has that path.
pub fn set_file_status(root: &mut WorkspaceFile, path: &Path, status: FileStatus) -> bool {
    if path_matches(root, path) {
        root.status = status;
        return true;
    }
    root.children
        .iter_mut()
        .any(|child| set_file_status(child, path, status.clone()))
}

/// Returns diagnostics whose `path` equals `path`, preserving input order.
///
/// Used by gutter and problems-panel consumers to render per-file diagnostics
/// without scanning the whole workspace on every frame.
pub fn diagnostics_for<'a>(diagnostics: &'a [Diagnostic], path: &Path) -> Vec<&'a Diagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.path == path)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// Builds the fixture tree used across the file-model tests:
    /// `proj/src/main.rs`, `proj/src/lib.rs`, `proj/README.md`, `proj/Zebra.txt`.
    fn fixture_tree() -> WorkspaceFile {
        WorkspaceFile {
            path: PathBuf::from("proj"),
            name: "proj".into(),
            is_dir: true,
            status: FileStatus::Clean,
            children: vec![
                WorkspaceFile {
                    path: PathBuf::from("proj/src"),
                    name: "src".into(),
                    is_dir: true,
                    status: FileStatus::Clean,
                    children: vec![
                        WorkspaceFile {
                            path: PathBuf::from("proj/src/main.rs"),
                            name: "main.rs".into(),
                            is_dir: false,
                            status: FileStatus::Clean,
                            children: vec![],
                        },
                        WorkspaceFile {
                            path: PathBuf::from("proj/src/lib.rs"),
                            name: "lib.rs".into(),
                            is_dir: false,
                            status: FileStatus::Modified,
                            children: vec![],
                        },
                    ],
                },
                WorkspaceFile {
                    path: PathBuf::from("proj/README.md"),
                    name: "README.md".into(),
                    is_dir: false,
                    status: FileStatus::Untracked,
                    children: vec![],
                },
                WorkspaceFile {
                    path: PathBuf::from("proj/Zebra.txt"),
                    name: "Zebra.txt".into(),
                    is_dir: false,
                    status: FileStatus::Clean,
                    children: vec![],
                },
            ],
        }
    }

    fn fixture_diagnostics() -> Vec<Diagnostic> {
        vec![
            Diagnostic {
                path: PathBuf::from("proj/src/main.rs"),
                line: 10,
                column: 4,
                message: "unused variable".into(),
                severity: DiagnosticSeverity::Warning,
            },
            Diagnostic {
                path: PathBuf::from("proj/src/main.rs"),
                line: 12,
                column: 1,
                message: "cannot find value".into(),
                severity: DiagnosticSeverity::Error,
            },
            Diagnostic {
                path: PathBuf::from("proj/src/lib.rs"),
                line: 3,
                column: 2,
                message: "deprecated".into(),
                severity: DiagnosticSeverity::Hint,
            },
        ]
    }

    #[test]
    fn find_file_locates_nested_and_root_entries() {
        let root = fixture_tree();
        assert_eq!(
            find_file(&root, Path::new("proj/src/main.rs"))
                .expect("nested file must be found")
                .name,
            "main.rs"
        );
        assert!(find_file(&root, Path::new("proj/src")).unwrap().is_dir);
        assert_eq!(find_file(&root, Path::new("proj")).unwrap().name, "proj");
        assert!(find_file(&root, Path::new("proj/src/missing.rs")).is_none());
        assert!(find_file(&root, Path::new("other/main.rs")).is_none());
    }

    #[test]
    fn sort_files_orders_dirs_first_then_case_insensitive_name_then_path() {
        let mut files = vec![
            WorkspaceFile {
                path: PathBuf::from("proj/Zebra.txt"),
                name: "Zebra.txt".into(),
                is_dir: false,
                status: FileStatus::Clean,
                children: vec![],
            },
            WorkspaceFile {
                path: PathBuf::from("proj/apple.rs"),
                name: "apple.rs".into(),
                is_dir: false,
                status: FileStatus::Clean,
                children: vec![],
            },
            WorkspaceFile {
                path: PathBuf::from("proj/src"),
                name: "src".into(),
                is_dir: true,
                status: FileStatus::Clean,
                children: vec![],
            },
            WorkspaceFile {
                path: PathBuf::from("proj/alpha.rs"),
                name: "Alpha.rs".into(),
                is_dir: false,
                status: FileStatus::Clean,
                children: vec![],
            },
        ];
        sort_files(&mut files);
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, vec!["src", "Alpha.rs", "apple.rs", "Zebra.txt"]);
    }

    #[test]
    fn sort_files_breaks_name_ties_by_path() {
        let mut files = vec![
            WorkspaceFile {
                path: PathBuf::from("b/same.rs"),
                name: "same.rs".into(),
                is_dir: false,
                status: FileStatus::Clean,
                children: vec![],
            },
            WorkspaceFile {
                path: PathBuf::from("a/same.rs"),
                name: "same.rs".into(),
                is_dir: false,
                status: FileStatus::Clean,
                children: vec![],
            },
        ];
        sort_files(&mut files);
        assert_eq!(files[0].path, Path::new("a/same.rs"));
        assert_eq!(files[1].path, Path::new("b/same.rs"));
    }

    #[test]
    fn set_file_status_updates_existing_file_only() {
        let mut root = fixture_tree();
        assert!(set_file_status(
            &mut root,
            Path::new("proj/src/main.rs"),
            FileStatus::Conflict
        ));
        assert_eq!(
            find_file(&root, Path::new("proj/src/main.rs"))
                .unwrap()
                .status,
            FileStatus::Conflict
        );
        assert!(!set_file_status(
            &mut root,
            Path::new("proj/src/missing.rs"),
            FileStatus::Deleted
        ));
        assert_eq!(
            find_file(&root, Path::new("proj/src/lib.rs"))
                .unwrap()
                .status,
            FileStatus::Modified
        );
    }

    #[test]
    fn diagnostics_for_filters_by_exact_path_and_order() {
        let diagnostics = fixture_diagnostics();
        let found = diagnostics_for(&diagnostics, Path::new("proj/src/main.rs"));
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].line, 10);
        assert_eq!(found[1].severity, DiagnosticSeverity::Error);
        assert!(diagnostics_for(&diagnostics, Path::new("proj/nope.rs")).is_empty());
    }

    #[test]
    fn workspace_model_holds_tree_diagnostics_and_breakpoints() {
        let model = WorkspaceModel {
            root: fixture_tree(),
            diagnostics: fixture_diagnostics(),
            breakpoints: vec![Breakpoint {
                path: PathBuf::from("proj/src/main.rs"),
                line: 10,
                enabled: true,
            }],
        };
        assert_eq!(model.breakpoints.len(), 1);
        assert_eq!(
            diagnostics_for(&model.diagnostics, &model.breakpoints[0].path).len(),
            2
        );
    }
}
