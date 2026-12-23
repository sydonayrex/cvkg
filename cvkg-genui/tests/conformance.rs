//! Runs the ported OpenUI 1.0 conformance fixtures with the same comparison
//! rules as OpenUI's own runner: `root` exactly, `errors` as a multiset,
//! `unresolved`/`orphans` as sets, streaming both after the last chunk and as
//! a batch parse, and round-trip cases serialize + re-parse.

mod common;

use common::{FixtureLibrary, as_set, case_dirs, claims, read_files};
use cvkg_genui::merge::merge_statements;
use cvkg_genui::serialize::json_to_openui;
use cvkg_genui::types::ParseResult;
use cvkg_genui::validation_rules::run_validation_case;
use serde_json::Value as Json;

fn statement_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.split('\n') {
        let mut end = 0usize;
        if line.starts_with('$') {
            end = 1;
        }
        while line[end..]
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric() || c == '_')
            .unwrap_or(false)
        {
            end += 1;
        }
        if end == 0 || (end == 1 && line.starts_with('$')) {
            continue;
        }
        let rest = line[end..].trim_start();
        if rest.starts_with('=') && !rest.starts_with("==") {
            out.push(line[..end].to_string());
        }
    }
    out
}

fn check(
    id: &str,
    expected: &Json,
    library: &FixtureLibrary,
    result: &ParseResult,
    statements: Option<Vec<String>>,
) -> Vec<String> {
    let (mut actual, tree) = library.evaluate_result(result);
    if let Some(statements) = statements {
        actual["statements"] = serde_json::json!(statements);
    }
    let mut diffs = Vec::new();
    let keys = [
        "root",
        "errors",
        "unresolved",
        "orphans",
        "incomplete",
        "state",
        "statements",
        "errorObjects",
    ];
    let optional = ["state", "statements", "errorObjects"];
    for key in keys {
        let expected_has = expected.get(key).is_some();
        if !expected_has && optional.contains(&key) {
            continue;
        }
        let want = expected.get(key).cloned().unwrap_or(Json::Null);
        let got = actual.get(key).cloned().unwrap_or(Json::Null);
        let ok = match key {
            "errors" => {
                let w = want.as_array().cloned().unwrap_or_default();
                let g = got.as_array().cloned().unwrap_or_default();
                w.len() == g.len() && claims(&w, &g)
            }
            "unresolved" | "orphans" => as_set(&want) == as_set(&got),
            "errorObjects" => {
                let w = want.as_array().cloned().unwrap_or_default();
                let g = got.as_array().cloned().unwrap_or_default();
                claims(&w, &g)
            }
            _ => want == got,
        };
        if !ok {
            diffs.push(format!("{key}: expected {want}, got {got}"));
        }
    }

    if id.contains("-roundtrip-")
        && let Some(tree) = &tree {
            let text = json_to_openui(tree, &library.param_map, None);
            let (again, _) = library.evaluate_result(&library.parse(&text));
            if again["root"] != expected["root"] {
                diffs.push(format!("roundtrip: {text} parses to {}", again["root"]));
            }
        }
    diffs
}

fn run_validation(text: &str) -> Vec<String> {
    let doc: Json = serde_json::from_str(text).unwrap();
    let mut diffs = Vec::new();
    for (i, case) in doc["cases"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        let valid = case["valid"].as_bool().unwrap_or(false);
        if !run_validation_case(&case["rules"], &case["value"], valid) {
            diffs.push(format!("case {i}: {case}"));
        }
    }
    diffs
}

fn run_case(
    library: &FixtureLibrary,
    id: &str,
    files: &std::collections::BTreeMap<String, String>,
) -> Vec<String> {
    if let Some(validation) = files.get("validation.json") {
        return run_validation(validation);
    }
    let expected: Json = serde_json::from_str(files.get("expected.json").unwrap()).unwrap();

    if let Some(chunks_text) = files.get("chunks.json") {
        let chunks: Vec<String> = serde_json::from_str(chunks_text).unwrap();
        let mut parser = library.streaming();
        for (i, chunk) in chunks.iter().enumerate() {
            parser.push(chunk, i == chunks.len() - 1);
        }
        let streamed = parser.get_result(true);
        let mut diffs: Vec<String> = check(id, &expected, library, &streamed, None)
            .into_iter()
            .map(|d| format!("streamed {d}"))
            .collect();
        let batch = library.parse(&chunks.join(""));
        diffs.extend(
            check(id, &expected, library, &batch, None)
                .into_iter()
                .map(|d| format!("batch {d}")),
        );
        return diffs;
    }

    if let Some(patch) = files.get("patch.oui") {
        let existing = files.get("input.oui").map(String::as_str).unwrap_or("");
        let merged = merge_statements(existing, patch, "root");
        let statements = statement_names(&merged);
        let result = library.parse(&merged);
        return check(id, &expected, library, &result, Some(statements));
    }

    let input = files.get("input.oui").map(String::as_str).unwrap_or("");
    check(id, &expected, library, &library.parse(input), None)
}

fn run_area(area: &str) {
    let library = FixtureLibrary::load();
    let mut failures: Vec<String> = Vec::new();
    let mut count = 0usize;
    for dir in case_dirs(area) {
        let id = format!("{area}/{}", dir.file_name().unwrap().to_string_lossy());
        let files = read_files(&dir);
        count += 1;
        let diffs = run_case(&library, &id, &files);
        if !diffs.is_empty() {
            failures.push(format!("{id}\n  {}", diffs.join("\n  ")));
        }
    }
    assert!(count > 0, "no fixture cases in {area}");
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

macro_rules! area_tests {
    ($($name:ident => $area:expr),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                run_area($area);
            }
        )*
    };
}

area_tests! {
    grammar => "grammar",
    entry => "entry",
    errors => "errors",
    evaluation => "evaluation",
    state => "state",
    actions => "actions",
    editing => "editing",
    streaming => "streaming",
}
