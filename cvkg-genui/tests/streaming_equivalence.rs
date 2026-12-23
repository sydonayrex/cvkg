//! Spec section 4: streaming equals parsing. Every fixture program is fed one
//! character (and three characters) at a time through the streaming parser,
//! then the final result is compared with a batch parse of the same text.

mod common;

use common::{FixtureLibrary, as_set, case_dirs, claims, read_files};
use serde_json::Value as Json;

fn compare(id: &str, expected: &Json, got: &Json) -> Vec<String> {
    let mut diffs = Vec::new();
    for key in ["root", "incomplete", "state"] {
        let want = expected.get(key).cloned().unwrap_or(Json::Null);
        let actual = got.get(key).cloned().unwrap_or(Json::Null);
        if want != actual {
            diffs.push(format!("{id} {key}: batch {want}, streamed {actual}"));
        }
    }
    let w = expected
        .get("errors")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    let g = got
        .get("errors")
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_default();
    if w.len() != g.len() || !claims(&w, &g) {
        diffs.push(format!("{id} errors: batch {w:?}, streamed {g:?}"));
    }
    for key in ["unresolved", "orphans"] {
        let w = as_set(&expected.get(key).cloned().unwrap_or(Json::Null));
        let g = as_set(&got.get(key).cloned().unwrap_or(Json::Null));
        if w != g {
            diffs.push(format!("{id} {key}: batch {w}, streamed {g}"));
        }
    }
    diffs
}

fn stream(library: &FixtureLibrary, text: &str, step: usize) -> Json {
    let mut parser = library.streaming();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    while index < chars.len() {
        let end = (index + step).min(chars.len());
        let chunk: String = chars[index..end].iter().collect();
        parser.push(&chunk, end == chars.len());
        index = end;
    }
    if chars.is_empty() {
        parser.push("", true);
    }
    let result = parser.get_result(true);
    library.evaluate_result(&result).0
}

#[test]
fn streaming_equals_batch_for_every_fixture_program() {
    let library = FixtureLibrary::load();
    let mut failures: Vec<String> = Vec::new();
    let mut count = 0usize;
    for area in [
        "grammar",
        "entry",
        "errors",
        "evaluation",
        "state",
        "actions",
        "streaming",
    ] {
        for dir in case_dirs(area) {
            let files = read_files(&dir);
            let id = format!("{area}/{}", dir.file_name().unwrap().to_string_lossy());
            let program = if let Some(chunks) = files.get("chunks.json") {
                let chunks: Vec<String> = serde_json::from_str(chunks).unwrap();
                chunks.join("")
            } else if let Some(input) = files.get("input.oui") {
                input.clone()
            } else {
                continue;
            };
            if files.contains_key("patch.oui") {
                continue;
            }
            count += 1;
            let batch = library.evaluate_result(&library.parse(&program)).0;
            for step in [1usize, 3] {
                let streamed = stream(&library, &program, step);
                failures.extend(compare(&format!("{id} (step {step})"), &batch, &streamed));
            }
        }
    }
    assert!(count > 0, "no programs found");
    assert!(
        failures.is_empty(),
        "{} streaming/batch difference(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}
