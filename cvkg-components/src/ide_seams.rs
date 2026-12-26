//! Narrow app-layer protocol seams for filesystem, language server, debugger, search, and file drop backends.
//!
//! CVKG supplies the interactive widgets and these `Send + Sync` traits; actual
//! LSP/DAP/ripgrep/git/PTY implementations live in the host application. Keeping
//! the seams here lets a host plug in real backends without pulling process
//! management or I/O concerns into `cvkg-core` or `cvkg-components`.
//!
//! Each trait has a `Noop*` implementation that is inert (or returns
//! `Unsupported` for fallible filesystem calls) so views can be rendered and
//! tested before a backend is attached.

use crate::highlight::{HighlightProvider, NoopHighlightProvider};
use cvkg_core::ide::file_model::{Breakpoint, Diagnostic, SearchMatch, StackFrame, WorkspaceFile};
use std::io::{self, Error, ErrorKind};
use std::path::{Path, PathBuf};

/// Shared error message returned by every fallible operation on [`NoopWorkspaceFS`].
const NO_WORKSPACE_FS: &str = "no workspace FS attached";

/// Filesystem service used by the project tree and editor to load workspace content.
///
/// Paths are workspace paths as understood by the host backend; `list` returns
/// a tree of [`WorkspaceFile`] entries and `watch` registers a callback invoked
/// with changed paths whenever the backend observes a filesystem event.
pub trait WorkspaceFS: Send + Sync {
    /// Read the UTF-8 contents of `path`.
    fn read(&self, path: &Path) -> io::Result<String>;
    /// Write `content` to `path`, creating or replacing it.
    fn write(&self, path: &Path, content: &str) -> io::Result<()>;
    /// List the entries directly under `dir` as workspace tree nodes.
    fn list(&self, dir: &Path) -> io::Result<Vec<WorkspaceFile>>;
    /// Subscribe to filesystem change notifications for the workspace.
    fn watch(&self, cb: Box<dyn Fn(Vec<PathBuf>) + Send + Sync>) -> io::Result<()>;
}

/// Language-intelligence service backed by an app-layer LSP or analyzer.
///
/// Line and column arguments are 1-based, matching [`Diagnostic`] and
/// [`cvkg_core::ide::file_model::Breakpoint`].
pub trait LanguageServer: Send + Sync {
    /// Return all diagnostics currently known for `path`.
    fn diagnostics(&self, path: &Path) -> Vec<Diagnostic>;
    /// Return completion labels appropriate for the cursor at `(line, column)`.
    fn completions(&self, path: &Path, line: u32, column: u32) -> Vec<String>;
    /// Return hover documentation for the symbol at `(line, column)`.
    fn hover(&self, path: &Path, line: u32, column: u32) -> Option<String>;
    /// Return the `(path, line, column)` definition target of the symbol at the cursor.
    fn definition(&self, path: &Path, line: u32, column: u32) -> Option<(PathBuf, u32, u32)>;
    /// Return semantic-token highlight spans for `path`.
    fn semantic_tokens(&self, path: &Path) -> Box<dyn HighlightProvider>;
}

/// Debug-adapter service backed by an app-layer DAP client.
///
/// Breakpoints, call frames, and variables are plain data so CVKG views never
/// need to know the wire protocol or the debuggee's runtime.
pub trait DebugAdapter: Send + Sync {
    /// Return the currently installed breakpoints.
    fn breakpoints(&self) -> Vec<Breakpoint>;
    /// Install or replace a breakpoint.
    fn set_breakpoint(&mut self, bp: Breakpoint);
    /// Return the call stack of the paused thread, innermost frame first.
    fn call_stack(&self) -> Vec<StackFrame>;
    /// Return `(name, value)` pairs for the visible variables scope.
    fn variables(&self) -> Vec<(String, String)>;
    /// Resume execution from the current paused state.
    fn continue_execution(&mut self);
}

/// Workspace text-search service backed by an app-layer search engine.
pub trait SearchBackend: Send + Sync {
    /// Return non-overlapping hits for `query` under `root`.
    fn search(&self, query: &str, root: &Path) -> Vec<SearchMatch>;
}

/// Consumer of files dropped onto the docking shell.
///
/// Multiple dropped files arrive as separate events; CVKG does not aggregate
/// them and passes each single-path slice to the handler.
pub trait FileDropHandler: Send + Sync {
    /// Handle the dropped `paths` in the host application.
    fn handle_drop(&self, paths: &[PathBuf]);
}

/// Detached [`WorkspaceFS`] returning `Unsupported` for every fallible call.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopWorkspaceFS;

impl WorkspaceFS for NoopWorkspaceFS {
    /// Always returns `ErrorKind::Unsupported` with `"no workspace FS attached"`.
    fn read(&self, _path: &Path) -> io::Result<String> {
        Err(Error::new(ErrorKind::Unsupported, NO_WORKSPACE_FS))
    }

    /// Always returns `ErrorKind::Unsupported` with `"no workspace FS attached"`.
    fn write(&self, _path: &Path, _content: &str) -> io::Result<()> {
        Err(Error::new(ErrorKind::Unsupported, NO_WORKSPACE_FS))
    }

    /// Always returns `ErrorKind::Unsupported` with `"no workspace FS attached"`.
    fn list(&self, _dir: &Path) -> io::Result<Vec<WorkspaceFile>> {
        Err(Error::new(ErrorKind::Unsupported, NO_WORKSPACE_FS))
    }

    /// Always returns `ErrorKind::Unsupported` with `"no workspace FS attached"`.
    fn watch(&self, _cb: Box<dyn Fn(Vec<PathBuf>) + Send + Sync>) -> io::Result<()> {
        Err(Error::new(ErrorKind::Unsupported, NO_WORKSPACE_FS))
    }
}

/// Detached [`LanguageServer`] returning no diagnostics, completions, hover,
/// or definitions and a monochrome [`NoopHighlightProvider`].
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopLanguageServer;

impl LanguageServer for NoopLanguageServer {
    /// Returns an empty diagnostic list.
    fn diagnostics(&self, _path: &Path) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// Returns an empty completion list.
    fn completions(&self, _path: &Path, _line: u32, _column: u32) -> Vec<String> {
        Vec::new()
    }

    /// Always returns `None`.
    fn hover(&self, _path: &Path, _line: u32, _column: u32) -> Option<String> {
        None
    }

    /// Always returns `None`.
    fn definition(&self, _path: &Path, _line: u32, _column: u32) -> Option<(PathBuf, u32, u32)> {
        None
    }

    /// Returns a monochrome highlight provider.
    fn semantic_tokens(&self, _path: &Path) -> Box<dyn HighlightProvider> {
        Box::new(NoopHighlightProvider)
    }
}

/// Detached [`DebugAdapter`] with empty state and no-op mutation methods.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopDebugAdapter;

impl DebugAdapter for NoopDebugAdapter {
    /// Returns an empty breakpoint list.
    fn breakpoints(&self) -> Vec<Breakpoint> {
        Vec::new()
    }

    /// Ignores the breakpoint.
    fn set_breakpoint(&mut self, _bp: Breakpoint) {}

    /// Returns an empty call stack.
    fn call_stack(&self) -> Vec<StackFrame> {
        Vec::new()
    }

    /// Returns an empty variable list.
    fn variables(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// Does nothing.
    fn continue_execution(&mut self) {}
}

/// Detached [`SearchBackend`] returning no matches.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopSearchBackend;

impl SearchBackend for NoopSearchBackend {
    /// Returns an empty match list.
    fn search(&self, _query: &str, _root: &Path) -> Vec<SearchMatch> {
        Vec::new()
    }
}

/// Detached [`FileDropHandler`] that ignores dropped paths.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopFileDropHandler;

impl FileDropHandler for NoopFileDropHandler {
    /// Ignores `paths`.
    fn handle_drop(&self, _paths: &[PathBuf]) {}
}

// ── App-layer media backend seam (Wave 8) ────────────────────────────────────

/// Playback state reported by an app-layer [`MediaBackend`].
///
/// `position` is normalized to `0.0..=1.0`; `duration` is in seconds and may
/// be `0.0` when the source duration is unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MediaTransport {
    /// Whether the backend is currently advancing playback.
    pub playing: bool,
    /// Normalized playback position (`0.0..=1.0`).
    pub position: f32,
    /// Total source duration in seconds.
    pub duration: f32,
}

/// A geospatial point/feature in WGS84 degrees, ready for GeoJSON binding by
/// the host application.
///
/// CVKG never parses GeoJSON or performs projection math in core; the host
/// backend supplies normalized-ready `(lon, lat)` pairs and the `Map` view
/// projects them into its rect.
#[derive(Debug, Clone, PartialEq)]
pub struct GeoFeature {
    /// Stable feature identifier used for selection callbacks.
    pub id: String,
    /// Human-readable label drawn beside the marker.
    pub label: String,
    /// Longitude in degrees.
    pub lon: f32,
    /// Latitude in degrees.
    pub lat: f32,
}

/// Narrow app-layer seam for audio/video playback, PCM-derived waveform
/// extraction, and GeoJSON-ready geospatial feature binding.
///
/// Keeping decoding and transport in the host avoids adding `symphonia`,
/// `rodio`, or GeoJSON parsers to `cvkg-core` / `cvkg-components` while giving
/// `Audio`, `Video`, and `Map` real, testable data and control surfaces.
pub trait MediaBackend: Send + Sync {
    /// Begin or resume playback of `source`.
    fn play(&self, source: &str);
    /// Pause the active source.
    fn pause(&self);
    /// Seek the active source to normalized `ratio` (clamped to `0.0..=1.0`).
    fn seek(&self, ratio: f32);
    /// Current transport state for `source`.
    fn transport(&self, source: &str) -> MediaTransport;
    /// Return `buckets` normalized (`0.0..=1.0`) amplitude peaks derived from
    /// the decoded PCM of `source`.
    fn waveform(&self, source: &str, buckets: usize) -> Vec<f32>;
    /// Return geospatial features for `source` (e.g. a GeoJSON `<Point>` layer).
    fn features(&self, source: &str) -> Vec<GeoFeature>;
}

/// Detached [`MediaBackend`] with inert transport and empty data.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopMediaBackend;

impl MediaBackend for NoopMediaBackend {
    /// Does nothing.
    fn play(&self, _source: &str) {}
    /// Does nothing.
    fn pause(&self) {}
    /// Does nothing.
    fn seek(&self, _ratio: f32) {}
    /// Returns a stopped transport at position zero.
    fn transport(&self, _source: &str) -> MediaTransport {
        MediaTransport::default()
    }
    /// Returns no waveform peaks.
    fn waveform(&self, _source: &str, _buckets: usize) -> Vec<f32> {
        Vec::new()
    }
    /// Returns no geospatial features.
    fn features(&self, _source: &str) -> Vec<GeoFeature> {
        Vec::new()
    }
}
