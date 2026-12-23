//! Runs the `interactions.json` half of the OpenUI 1.0 cases: mounts each
//! program, replays clicks/typing/tool results through the headless runtime,
//! and compares host events, state and tool calls.

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use common::{FixtureLibrary, case_dirs, fixtures_dir, read_files};
use cvkg_genui::library::GenUiLibrary;
use cvkg_genui::query::GenUiToolRegistry;
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};
use cvkg_genui::types::ActionEvent;
use cvkg_genui::value::to_json;
use serde_json::Value as Json;

fn json_same(a: &Json, b: &Json) -> bool {
    a == b
}

fn register_tool(
    tools: &mut GenUiToolRegistry,
    calls: &Arc<Mutex<Vec<Json>>>,
    name: &str,
    result: &Json,
) {
    let calls = Arc::clone(calls);
    let name = name.to_string();
    let result = result.clone();
    tools.register(
        name.clone(),
        move |args: &[(String, cvkg_genui::value::Value)]| {
            let args_json = to_json(&cvkg_genui::value::Value::Object(args.to_vec()));
            calls
                .lock()
                .unwrap()
                .push(serde_json::json!({ "tool": name, "args": args_json }));
            Ok(cvkg_genui::value::from_json(&result))
        },
    );
}

fn run_case(
    library: &GenUiLibrary,
    fixture_library: &FixtureLibrary,
    files: &BTreeMap<String, String>,
) -> Vec<String> {
    let input = files.get("input.oui").map(String::as_str).unwrap_or("");
    let interactions: Json = serde_json::from_str(files.get("interactions.json").unwrap()).unwrap();
    let steps: Vec<Json> = interactions["interactions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let expected = &interactions["expected"];

    let mut config = GenUiRuntimeConfig::from_library(library);
    config.functions = fixture_library.functions.clone();
    config.actions = fixture_library.actions.clone();
    let mut tools = GenUiToolRegistry::new();
    let calls: Arc<Mutex<Vec<Json>>> = Arc::new(Mutex::new(Vec::new()));

    let mut i = 0;
    while i < steps.len() {
        let Some(tool) = steps[i].get("tool").and_then(Json::as_str) else {
            break;
        };
        register_tool(&mut tools, &calls, tool, &steps[i]["result"]);
        i += 1;
    }

    let mut runtime = GenUiRuntime::new(config, tools);
    runtime.load(input);

    let mut diffs: Vec<String> = Vec::new();
    for (step_index, step) in steps[i..].iter().enumerate() {
        if let Some(tool) = step.get("tool").and_then(Json::as_str) {
            register_tool(runtime.tools_mut(), &calls, tool, &step["result"]);
            continue;
        }
        if let Some(click) = step.get("click").and_then(Json::as_str) {
            if !runtime.click(click) {
                diffs.push(format!(
                    "step {}: nothing rendered for {click}",
                    i + step_index
                ));
                break;
            }
            continue;
        }
        if let Some(typed) = step.get("type").and_then(Json::as_array) {
            let id = typed[0].as_str().unwrap_or_default();
            let text = typed[1].as_str().unwrap_or_default();
            if !runtime.type_into(id, text) {
                diffs.push(format!(
                    "step {}: nothing rendered for {id}",
                    i + step_index
                ));
                break;
            }
        }
    }

    // Events compare on the keys each expected entry lists; null means absent or null.
    let events: Vec<Json> = runtime
        .take_events()
        .iter()
        .map(ActionEvent::to_json)
        .collect();
    let want = expected["events"].as_array().cloned().unwrap_or_default();
    if want.len() != events.len() {
        diffs.push(format!("events: expected {expected:?}, got {events:?}"));
    } else {
        for (k, wanted) in want.iter().enumerate() {
            let Some(wanted_obj) = wanted.as_object() else {
                diffs.push(format!("events[{k}]: bad expectation {wanted}"));
                continue;
            };
            for (key, v) in wanted_obj {
                let got = events[k].get(key).cloned().unwrap_or(Json::Null);
                if !json_same(&got, v) {
                    diffs.push(format!("events[{k}].{key}: expected {v}, got {got}"));
                }
            }
        }
    }

    // State compares key by key against the raw store.
    if let Some(state) = expected.get("state").and_then(Json::as_object) {
        for (key, v) in state {
            let got = runtime.state().get(key).map(to_json).unwrap_or(Json::Null);
            if !json_same(&got, v) {
                diffs.push(format!("state {key}: expected {v}, got {got}"));
            }
        }
    }

    // Consecutive identical tool calls count once.
    if let Some(expected_calls) = expected.get("toolCalls") {
        let raw = calls.lock().unwrap().clone();
        let mut deduped: Vec<Json> = Vec::new();
        for call in raw {
            if deduped.last() != Some(&call) {
                deduped.push(call);
            }
        }
        if !json_same(&Json::Array(deduped.clone()), expected_calls) {
            diffs.push(format!(
                "toolCalls: expected {expected_calls}, got {:?}",
                Json::Array(deduped)
            ));
        }
    }

    diffs
}

#[test]
fn openui_interactions() {
    let library = GenUiLibrary::from_library_json(
        &serde_json::from_str(
            &std::fs::read_to_string(fixtures_dir().join("library.json")).unwrap(),
        )
        .unwrap(),
    );
    let fixture_library = FixtureLibrary::load();
    let mut failures: Vec<String> = Vec::new();
    let mut count = 0usize;
    for area in [
        "grammar",
        "entry",
        "errors",
        "evaluation",
        "state",
        "actions",
        "editing",
        "streaming",
    ] {
        for dir in case_dirs(area) {
            if !dir.join("interactions.json").exists() {
                continue;
            }
            let id = format!("{area}/{}", dir.file_name().unwrap().to_string_lossy());
            let files = read_files(&dir);
            count += 1;
            let diffs = run_case(&library, &fixture_library, &files);
            if !diffs.is_empty() {
                failures.push(format!("{id}\n  {}", diffs.join("\n  ")));
            }
        }
    }
    assert!(count > 0, "no interaction cases found");
    assert!(
        failures.is_empty(),
        "{} case(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
