#[allow(dead_code)]
#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::highlight::HighlightProvider;
use cvkg_components::ide_seams::{
    DebugAdapter, FileDropHandler, LanguageServer, NoopDebugAdapter, NoopFileDropHandler,
    NoopLanguageServer, NoopSearchBackend, NoopWorkspaceFS, SearchBackend, WorkspaceFS,
};
use cvkg_core::ide::file_model::{
    Breakpoint, Diagnostic, DiagnosticSeverity, SearchMatch, StackFrame, WorkspaceFile,
};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Compile-time proof that every no-op seam satisfies its trait and the
/// trait itself is object-safe and thread-safe for host applications.
fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn noop_types_are_send_sync_and_satisfy_their_traits() {
    assert_send_sync::<NoopWorkspaceFS>();
    assert_send_sync::<NoopLanguageServer>();
    assert_send_sync::<NoopDebugAdapter>();
    assert_send_sync::<NoopSearchBackend>();
    assert_send_sync::<NoopFileDropHandler>();

    let _: &dyn WorkspaceFS = &NoopWorkspaceFS;
    let _: &dyn LanguageServer = &NoopLanguageServer;
    let _: &dyn DebugAdapter = &NoopDebugAdapter;
    let _: &dyn SearchBackend = &NoopSearchBackend;
    let _: &dyn FileDropHandler = &NoopFileDropHandler;
}

#[test]
fn noop_workspace_fs_reports_unsupported_for_every_operation() {
    let fs = NoopWorkspaceFS;
    let path = Path::new("proj/src/main.rs");

    let read_err = fs.read(path).expect_err("noop read must fail");
    assert_eq!(read_err.kind(), ErrorKind::Unsupported);
    assert!(read_err.to_string().contains("no workspace FS attached"));

    let write_err = fs.write(path, "content").expect_err("noop write must fail");
    assert_eq!(write_err.kind(), ErrorKind::Unsupported);

    let list_err = fs.list(Path::new("proj")).expect_err("noop list must fail");
    assert_eq!(list_err.kind(), ErrorKind::Unsupported);

    let watch_err = fs
        .watch(Box::new(|_| {}))
        .expect_err("noop watch must fail");
    assert_eq!(watch_err.kind(), ErrorKind::Unsupported);
}

#[test]
fn noop_language_server_returns_empty_or_none_results() {
    let ls = NoopLanguageServer;
    let path = Path::new("proj/src/main.rs");

    let diagnostics: Vec<Diagnostic> = ls.diagnostics(path);
    assert!(diagnostics.is_empty());
    assert!(ls.completions(path, 1, 1).is_empty());
    assert_eq!(ls.hover(path, 1, 1), None);
    assert_eq!(ls.definition(path, 1, 1), None);

    let provider: Box<dyn HighlightProvider> = ls.semantic_tokens(path);
    assert!(provider.spans("fn main() {}").is_empty() || provider.spans("fn main() {}").len() == 1);
}

#[test]
fn noop_debug_adapter_has_no_breakpoints_stack_or_variables() {
    let mut dbg = NoopDebugAdapter;
    assert!(dbg.breakpoints().is_empty());
    assert!(dbg.call_stack().is_empty());
    assert!(dbg.variables().is_empty());

    dbg.set_breakpoint(Breakpoint {
        path: PathBuf::from("proj/src/main.rs"),
        line: 7,
        enabled: true,
    });
    dbg.continue_execution();

    assert!(dbg.breakpoints().is_empty());
    assert!(dbg.call_stack().is_empty());
}

#[test]
fn noop_search_backend_and_drop_handler_are_inert() {
    let backend = NoopSearchBackend;
    let matches: Vec<SearchMatch> = backend.search("needle", Path::new("proj"));
    assert!(matches.is_empty());

    NoopFileDropHandler.handle_drop(&[PathBuf::from("proj/src/main.rs")]);
}

/// A host backend implementation proves the seams are implementable outside
/// `cvkg-components` without depending on CVKG internals.
#[test]
fn host_can_implement_all_five_seams() {
    struct MemoryFS;
    impl WorkspaceFS for MemoryFS {
        fn read(&self, _path: &Path) -> std::io::Result<String> {
            Ok("fn main() {}".into())
        }
        fn write(&self, _path: &Path, _content: &str) -> std::io::Result<()> {
            Ok(())
        }
        fn list(&self, _dir: &Path) -> std::io::Result<Vec<WorkspaceFile>> {
            Ok(vec![])
        }
        fn watch(&self, _cb: Box<dyn Fn(Vec<PathBuf>) + Send + Sync>) -> std::io::Result<()> {
            Ok(())
        }
    }
    struct FixedLS;
    impl LanguageServer for FixedLS {
        fn diagnostics(&self, _path: &Path) -> Vec<Diagnostic> {
            vec![Diagnostic {
                path: PathBuf::from("a.rs"),
                line: 1,
                column: 1,
                message: "error".into(),
                severity: DiagnosticSeverity::Error,
            }]
        }
        fn completions(&self, _path: &Path, _line: u32, _column: u32) -> Vec<String> {
            vec!["main".into()]
        }
        fn hover(&self, _path: &Path, _line: u32, _column: u32) -> Option<String> {
            Some("hover".into())
        }
        fn definition(
            &self,
            _path: &Path,
            _line: u32,
            _column: u32,
        ) -> Option<(PathBuf, u32, u32)> {
            Some((PathBuf::from("b.rs"), 2, 3))
        }
        fn semantic_tokens(&self, _path: &Path) -> Box<dyn HighlightProvider> {
            Box::new(cvkg_components::highlight::NoopHighlightProvider)
        }
    }
    struct FixedDAP;
    impl DebugAdapter for FixedDAP {
        fn breakpoints(&self) -> Vec<Breakpoint> {
            vec![Breakpoint {
                path: PathBuf::from("a.rs"),
                line: 5,
                enabled: true,
            }]
        }
        fn set_breakpoint(&mut self, _bp: Breakpoint) {}
        fn call_stack(&self) -> Vec<StackFrame> {
            vec![StackFrame {
                name: "main".into(),
                path: PathBuf::from("a.rs"),
                line: 5,
            }]
        }
        fn variables(&self) -> Vec<(String, String)> {
            vec![("x".into(), "42".into())]
        }
        fn continue_execution(&mut self) {}
    }
    struct FixedSearch;
    impl SearchBackend for FixedSearch {
        fn search(&self, _query: &str, _root: &Path) -> Vec<SearchMatch> {
            vec![]
        }
    }
    struct FixedDrop;
    impl FileDropHandler for FixedDrop {
        fn handle_drop(&self, _paths: &[PathBuf]) {}
    }

    let fs = MemoryFS;
    assert_eq!(fs.read(Path::new("a.rs")).unwrap(), "fn main() {}");
    let ls = FixedLS;
    assert_eq!(ls.diagnostics(Path::new("a.rs")).len(), 1);
    assert_eq!(ls.completions(Path::new("a.rs"), 1, 1), vec!["main"]);
    assert!(ls.hover(Path::new("a.rs"), 1, 1).is_some());
    assert!(ls.definition(Path::new("a.rs"), 1, 1).is_some());
    assert_eq!(ls.semantic_tokens(Path::new("a.rs")).spans("hi").len(), 1);
    let dap = FixedDAP;
    assert_eq!(dap.breakpoints().len(), 1);
    assert_eq!(dap.call_stack()[0].name, "main");
    assert_eq!(dap.variables()[0].1, "42");
    FixedSearch.search("a", Path::new("."));
    FixedDrop.handle_drop(&[]);
}
