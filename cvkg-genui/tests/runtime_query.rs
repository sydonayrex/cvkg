//! Query/Mutation lifecycle, tool resolution and refresh ticks through the
//! headless runtime.

mod common;

use std::sync::{Arc, Mutex};

use common::FixtureLibrary;
use cvkg_genui::query::{GenUiToolRegistry, MutationStatus, ToolError};
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};
use cvkg_genui::types::ErrorCode;
use cvkg_genui::value::Value;
use serde_json::Value as Json;

fn config(fixture: &FixtureLibrary) -> GenUiRuntimeConfig {
    GenUiRuntimeConfig {
        param_map: fixture.param_map.clone(),
        root_name: fixture.root.clone(),
        reactive_props: fixture.reactive.clone(),
        functions: fixture.functions.clone(),
        actions: fixture.actions.clone(),
    }
}

fn calls() -> Arc<Mutex<Vec<Json>>> {
    Arc::new(Mutex::new(Vec::new()))
}

fn register(tools: &mut GenUiToolRegistry, log: &Arc<Mutex<Vec<Json>>>, name: &str, result: Json) {
    let log = Arc::clone(log);
    let name = name.to_string();
    tools.register(name.clone(), move |args: &[(String, Value)]| {
        log.lock().unwrap().push(serde_json::json!({
            "tool": name,
            "args": cvkg_genui::value::to_json(&Value::Object(args.to_vec())),
        }));
        Ok(cvkg_genui::value::from_json(&result))
    });
}

#[test]
fn query_runs_on_mount_and_refreshes_on_tick() {
    let fixture = FixtureLibrary::load();
    let mut tools = GenUiToolRegistry::new();
    let log = calls();
    register(
        &mut tools,
        &log,
        "listTickets",
        serde_json::json!({"rows": []}),
    );
    let mut runtime = GenUiRuntime::new(config(&fixture), tools);
    runtime.load(
        r#"root = Stack([m])
m = Metric("n", @Count(t.rows))
t = Query("listTickets", {}, {rows: []}, 5)"#,
    );
    assert_eq!(log.lock().unwrap().len(), 1, "query runs on load");
    runtime.tick(4.0);
    assert_eq!(log.lock().unwrap().len(), 1, "not due yet");
    runtime.tick(1.0);
    assert_eq!(log.lock().unwrap().len(), 2, "refresh interval reached");
    assert_eq!(
        runtime.queries().get_result("t").get("rows"),
        Some(&Value::Array(Vec::new()))
    );
}

#[test]
fn missing_tool_is_a_structured_error_and_keeps_defaults() {
    let fixture = FixtureLibrary::load();
    let mut tools = GenUiToolRegistry::new();
    tools.register("other", |_args| Ok(Value::Null));
    let mut runtime = GenUiRuntime::new(config(&fixture), tools);
    runtime.load(
        r#"root = Stack([m])
m = Metric("n", @Count(t.rows))
t = Query("missing", {}, {rows: []})"#,
    );
    let errors = &runtime.queries().snapshot().errors;
    assert!(errors.iter().any(|e| e.code == ErrorCode::ToolNotFound));
    let error = errors
        .iter()
        .find(|e| e.code == ErrorCode::ToolNotFound)
        .unwrap();
    assert_eq!(error.statement_id.as_deref(), Some("t"));
    assert_eq!(error.tool_name.as_deref(), Some("missing"));
    assert!(
        error
            .hint
            .as_deref()
            .unwrap_or("")
            .contains("Available tools: other")
    );
    assert_eq!(
        runtime.queries().get_result("t"),
        Value::Object(vec![("rows".to_string(), Value::Array(Vec::new())),])
    );
}

#[test]
fn mutation_runs_only_through_run_and_reports_its_result() {
    let fixture = FixtureLibrary::load();
    let mut tools = GenUiToolRegistry::new();
    let log = calls();
    register(
        &mut tools,
        &log,
        "createTicket",
        serde_json::json!({"id": 7}),
    );
    let mut runtime = GenUiRuntime::new(config(&fixture), tools);
    runtime.load(
        r#"$title = "Bug"
root = Stack([b])
b = Button("Go", Action([@Run(m), @ToAssistant("done")]))
m = Mutation("createTicket", {title: $title})"#,
    );
    assert!(
        log.lock().unwrap().is_empty(),
        "mutations do not run on load"
    );
    assert_eq!(
        runtime.queries().get_mutation_result("m").unwrap().status,
        MutationStatus::Idle
    );
    assert!(runtime.click("b"));
    assert_eq!(log.lock().unwrap().len(), 1);
    assert_eq!(log.lock().unwrap()[0]["args"]["title"], "Bug");
    let result = runtime.queries().get_mutation_result("m").unwrap();
    assert_eq!(result.status, MutationStatus::Success);
    assert_eq!(result.data.get("id"), Some(&Value::Number(7.0)));
    let events = runtime.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, "continue_conversation");
}

#[test]
fn failed_mutation_stops_the_plan() {
    let fixture = FixtureLibrary::load();
    let mut runtime = GenUiRuntime::new(config(&fixture), GenUiToolRegistry::new());
    runtime.load(
        r#"root = Stack([b])
b = Button("Go", Action([@Run(m), @ToAssistant("done")]))
m = Mutation("missing", {})"#,
    );
    assert!(runtime.click("b"));
    assert!(
        runtime.take_events().is_empty(),
        "no event after a failed mutation"
    );
    assert!(
        runtime
            .queries()
            .snapshot()
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::ToolNotFound)
    );
}

#[test]
fn tool_errors_are_typed() {
    let mut tools = GenUiToolRegistry::new();
    tools.register("boom", |_args| Err(ToolError::Failed("kaput".into())));
    let error = tools.call("boom", &[]).unwrap_err();
    assert_eq!(error, ToolError::Failed("kaput".into()));
    let error = tools.call("nope", &[]).unwrap_err();
    assert!(matches!(error, ToolError::NotFound { .. }));
}

#[test]
fn queries_reading_each_other_report_a_cycle() {
    let fixture = FixtureLibrary::load();
    let result = fixture.parse(
        r#"root = Stack([Text("x")])
a = Query("t", {x: b}, {})
b = Query("t", {y: a}, {})"#,
    );
    let cycle = result
        .meta
        .errors
        .iter()
        .find(|e| e.code == ErrorCode::QueryCycle);
    assert!(
        cycle.is_some(),
        "expected query-cycle, got {:?}",
        result.meta.errors
    );
}

#[test]
fn state_change_reruns_a_query_with_new_args() {
    let fixture = FixtureLibrary::load();
    let mut tools = GenUiToolRegistry::new();
    let log = calls();
    register(
        &mut tools,
        &log,
        "listTickets",
        serde_json::json!({"rows": []}),
    );
    let mut runtime = GenUiRuntime::new(config(&fixture), tools);
    runtime.load(
        r#"$status = "open"
root = Stack([filter])
filter = Input("status", "Status", $status)
tickets = Query("listTickets", {status: $status}, {rows: []})"#,
    );
    assert_eq!(log.lock().unwrap()[0]["args"]["status"], "open");
    assert!(runtime.type_into("filter", "closed"));
    let logged = log.lock().unwrap();
    assert_eq!(logged.len(), 2);
    assert_eq!(logged[1]["args"]["status"], "closed");
    assert_eq!(
        runtime.state().read("$status"),
        Value::String("closed".into())
    );
}

#[test]
fn a_query_reading_another_querys_result_runs_after_it() {
    let fixture = FixtureLibrary::load();
    let mut tools = GenUiToolRegistry::new();
    let log = calls();
    register(&mut tools, &log, "first", serde_json::json!({"n": 2}));
    register(&mut tools, &log, "second", serde_json::json!({"ok": true}));
    let mut runtime = GenUiRuntime::new(config(&fixture), tools);
    runtime.load(
        r#"root = Stack([Text("x")])
a = Query("first", {}, {n: 0})
b = Query("second", {n: a.n}, {n: 0})"#,
    );
    let logged = log.lock().unwrap();
    let second = logged
        .iter()
        .find(|call| call["tool"] == "second")
        .expect("dependent query ran");
    assert_eq!(
        second["args"]["n"], 2,
        "reader sees the dependency's result"
    );
}
