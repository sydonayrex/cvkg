//! Unified diff parser and model types.
//!
//! Provides a small, dependency-free representation of unified diffs that can be
//! rendered by UI components. The parser is best-effort and tolerant of common
//! git-style unified diff output.

/// Top-level parsed diff document.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DiffDocument {
    /// Files contained in the diff.
    pub files: Vec<DiffFile>,
}

/// A single file section in a unified diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffFile {
    /// Old path as reported by the diff (or `/dev/null` for additions).
    pub old_path: String,
    /// New path as reported by the diff (or `/dev/null` for deletions).
    pub new_path: String,
    /// Best-effort file status.
    pub status: FileStatus,
    /// Hunks belonging to this file.
    pub hunks: Vec<DiffHunk>,
}

/// A diff hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffHunk {
    /// Starting line in the old file (1-based).
    pub old_start: u32,
    /// Line count in the old file.
    pub old_count: u32,
    /// Starting line in the new file (1-based).
    pub new_start: u32,
    /// Line count in the new file.
    pub new_count: u32,
    /// Raw hunk header line (without trailing newline).
    pub header: String,
    /// Lines in the hunk.
    pub lines: Vec<DiffLine>,
}

/// A single line inside a hunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    /// Line kind.
    pub kind: DiffLineKind,
    /// Line text, excluding the leading diff marker.
    pub text: String,
    /// Line number in the old file, when applicable.
    pub old_no: Option<u32>,
    /// Line number in the new file, when applicable.
    pub new_no: Option<u32>,
}

/// Best-effort file status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
}

/// Kind of a diff line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Add,
    Remove,
}

/// Parse a unified diff string into a [`DiffDocument`].
///
/// The parser recognizes common git-style unified diff markers:
/// `diff --git`, `---`, `+++`, `@@`, and line prefixes (` `, `+`, `-`).
/// Unknown lines outside hunks are ignored.
pub fn parse_unified_diff(src: &str) -> DiffDocument {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut current_file: Option<DiffFile> = None;
    let mut current_hunk: Option<DiffHunkState> = None;

    for line in src.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            flush_hunk(&mut current_file, &mut current_hunk);
            flush_file(&mut files, &mut current_file);
            let (old_path, new_path) = parse_git_header_paths(rest);
            let status = if !old_path.is_empty() && !new_path.is_empty() && old_path != new_path {
                FileStatus::Renamed
            } else {
                FileStatus::Modified
            };
            current_file = Some(DiffFile {
                old_path,
                new_path,
                status,
                hunks: Vec::new(),
            });
            continue;
        }

        if line.starts_with("rename from ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Renamed;
                file.old_path = line.trim_start_matches("rename from ").to_string();
            }
            continue;
        }
        if line.starts_with("rename to ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Renamed;
                file.new_path = line.trim_start_matches("rename to ").to_string();
            }
            continue;
        }
        if line.starts_with("copy from ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Copied;
                file.old_path = line.trim_start_matches("copy from ").to_string();
            }
            continue;
        }
        if line.starts_with("copy to ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Copied;
                file.new_path = line.trim_start_matches("copy to ").to_string();
            }
            continue;
        }
        if line.starts_with("new file mode ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Added;
            }
            continue;
        }
        if line.starts_with("deleted file mode ") {
            if let Some(file) = current_file.as_mut() {
                file.status = FileStatus::Deleted;
            }
            continue;
        }

        if line.starts_with("--- ") {
            flush_hunk(&mut current_file, &mut current_hunk);
            let path = parse_path_marker(line, "--- ");
            // Plain unified diffs (no `diff --git`) separate files with a new
            // `---` section after the previous file already has hunks.
            let start_new_file = current_file.as_ref().is_some_and(|f| !f.hunks.is_empty());
            if start_new_file {
                flush_file(&mut files, &mut current_file);
            }
            if current_file.is_none() {
                current_file = Some(DiffFile {
                    old_path: path.clone(),
                    new_path: String::new(),
                    status: FileStatus::Modified,
                    hunks: Vec::new(),
                });
            }
            if let Some(file) = current_file.as_mut() {
                file.old_path = path;
                update_status_from_paths(file);
            }
            continue;
        }

        if line.starts_with("+++ ") {
            let path = parse_path_marker(line, "+++ ");
            if current_file.is_none() {
                current_file = Some(DiffFile {
                    old_path: String::new(),
                    new_path: path.clone(),
                    status: FileStatus::Modified,
                    hunks: Vec::new(),
                });
            }
            if let Some(file) = current_file.as_mut() {
                file.new_path = path;
                update_status_from_paths(file);
            }
            continue;
        }

        if line.starts_with("@@ ") {
            flush_hunk(&mut current_file, &mut current_hunk);
            if let Some((old_start, old_count, new_start, new_count)) = parse_hunk_header(line) {
                // Ensure we have a file container for bare hunks.
                if current_file.is_none() {
                    current_file = Some(DiffFile {
                        old_path: String::new(),
                        new_path: String::new(),
                        status: FileStatus::Modified,
                        hunks: Vec::new(),
                    });
                }
                current_hunk = Some(DiffHunkState {
                    old_start,
                    old_count,
                    new_start,
                    new_count,
                    header: line.to_string(),
                    lines: Vec::new(),
                    old_no: old_start,
                    new_no: new_start,
                });
            }
            continue;
        }

        if let Some(hunk) = current_hunk.as_mut() {
            // "\ No newline at end of file" - ignore but don't break hunk.
            if line.starts_with("\\ No newline at end of file") {
                continue;
            }
            if let Some(first) = line.as_bytes().first().copied() {
                match first {
                    b' ' => {
                        let text = line.get(1..).unwrap_or("").to_string();
                        hunk.lines.push(DiffLine {
                            kind: DiffLineKind::Context,
                            text,
                            old_no: Some(hunk.old_no),
                            new_no: Some(hunk.new_no),
                        });
                        hunk.old_no = hunk.old_no.saturating_add(1);
                        hunk.new_no = hunk.new_no.saturating_add(1);
                    }
                    b'+' => {
                        let text = line.get(1..).unwrap_or("").to_string();
                        hunk.lines.push(DiffLine {
                            kind: DiffLineKind::Add,
                            text,
                            old_no: None,
                            new_no: Some(hunk.new_no),
                        });
                        hunk.new_no = hunk.new_no.saturating_add(1);
                    }
                    b'-' => {
                        let text = line.get(1..).unwrap_or("").to_string();
                        hunk.lines.push(DiffLine {
                            kind: DiffLineKind::Remove,
                            text,
                            old_no: Some(hunk.old_no),
                            new_no: None,
                        });
                        hunk.old_no = hunk.old_no.saturating_add(1);
                    }
                    _ => {
                        // Unknown line inside hunk; ignore.
                    }
                }
            } else {
                // Empty line inside a hunk is treated as an empty context line.
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Context,
                    text: String::new(),
                    old_no: Some(hunk.old_no),
                    new_no: Some(hunk.new_no),
                });
                hunk.old_no = hunk.old_no.saturating_add(1);
                hunk.new_no = hunk.new_no.saturating_add(1);
            }
            continue;
        }
    }

    flush_hunk(&mut current_file, &mut current_hunk);
    flush_file(&mut files, &mut current_file);

    DiffDocument { files }
}

#[derive(Debug, Clone)]
struct DiffHunkState {
    old_start: u32,
    old_count: u32,
    new_start: u32,
    new_count: u32,
    header: String,
    lines: Vec<DiffLine>,
    old_no: u32,
    new_no: u32,
}

fn flush_hunk(current_file: &mut Option<DiffFile>, current_hunk: &mut Option<DiffHunkState>) {
    if let (Some(file), Some(hunk)) = (current_file.as_mut(), current_hunk.take()) {
        file.hunks.push(DiffHunk {
            old_start: hunk.old_start,
            old_count: hunk.old_count,
            new_start: hunk.new_start,
            new_count: hunk.new_count,
            header: hunk.header,
            lines: hunk.lines,
        });
    }
}

fn flush_file(files: &mut Vec<DiffFile>, current_file: &mut Option<DiffFile>) {
    if let Some(file) = current_file.take() {
        files.push(file);
    }
}

fn parse_git_header_paths(rest: &str) -> (String, String) {
    // Format is usually: "a/old b/new". Paths may contain spaces; use " b/" as split hint.
    let mut parts = rest.rsplitn(2, " b/");
    let new_part = parts.next().unwrap_or(rest).trim();
    let old_part = parts.next().unwrap_or(rest).trim();
    let old_path = old_part.strip_prefix("a/").unwrap_or(old_part).to_string();
    let new_path = if rest.contains(" b/") {
        new_part.to_string()
    } else {
        new_part.strip_prefix("b/").unwrap_or(new_part).to_string()
    };
    (old_path, new_path)
}

fn parse_path_marker(line: &str, prefix: &str) -> String {
    let raw = line.strip_prefix(prefix).unwrap_or(line).trim();
    if raw == "/dev/null" {
        return raw.to_string();
    }
    // Strip "a/" or "b/" prefixes if present, keep rest.
    let trimmed = raw
        .strip_prefix("a/")
        .or_else(|| raw.strip_prefix("b/"))
        .unwrap_or(raw);
    // Paths may be followed by a tab and timestamp; take first token-ish segment.
    trimmed.split('\t').next().unwrap_or(trimmed).to_string()
}

fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    // Example: "@@ -1,2 +3,4 @@" or "@@ -1 +1 @@"
    let inner = line.strip_prefix("@@ ")?;
    let end = inner.find(" @@")?;
    let range = &inner[..end];
    let mut parts = range.split_whitespace();
    let old = parts.next()?; // -l,s
    let new = parts.next()?; // +l,s
    let (old_start, old_count) = parse_range(old.strip_prefix('-')?)?;
    let (new_start, new_count) = parse_range(new.strip_prefix('+')?)?;
    Some((old_start, old_count, new_start, new_count))
}

fn parse_range(s: &str) -> Option<(u32, u32)> {
    let mut it = s.split(',');
    let start = it.next()?.parse::<u32>().ok()?;
    let count = match it.next() {
        Some(c) => c.parse::<u32>().ok()?,
        None => 1,
    };
    Some((start, count))
}

fn update_status_from_paths(file: &mut DiffFile) {
    // Respect explicit status markers.
    if matches!(
        file.status,
        FileStatus::Copied | FileStatus::Renamed | FileStatus::Added | FileStatus::Deleted
    ) {
        return;
    }
    let old_dev = file.old_path == "/dev/null";
    let new_dev = file.new_path == "/dev/null";
    if old_dev && !new_dev {
        file.status = FileStatus::Added;
        return;
    }
    if !old_dev && new_dev {
        file.status = FileStatus::Deleted;
        return;
    }
    // Respect explicit rename status.
    if matches!(file.status, FileStatus::Renamed) {
        return;
    }
    file.status = FileStatus::Modified;
}
