//! A2UI v1.0 projection core: envelope shapes, component ids, data-model
//! updates, surface lifecycle and renderer action parsing/dispatch.

mod common;

use common::{FixtureLibrary, fixtures_dir};
use cvkg_genui::a2ui::{
    A2uiRenderer, ProjectionOptions, RendererEvent, SurfaceChange, delete_surface, dispatch_action,
    parse_renderer_message, pointer_get, pointer_set, project_program, update_components,
    update_data_model,
};
use cvkg_genui::library::GenUiLibrary;
use cvkg_genui::query::GenUiToolRegistry;
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};
use serde_json::{Value as Json, json};

fn is_component_id(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

fn fixture_library() -> (GenUiLibrary, FixtureLibrary) {
    let doc: Json = serde_json::from_str(
        &std::fs::read_to_string(fixtures_dir().join("library.json")).unwrap(),
    )
    .unwrap();
    (
        GenUiLibrary::from_library_json(&doc),
        FixtureLibrary::load(),
    )
}

fn evaluated_tree() -> cvkg_genui::types::ElementNode {
    let library = FixtureLibrary::load();
    let program = r#"
root = Stack([card, form])
card = Card("Details", [Text("Body", "body"), btn])
btn = Button("Save", Action([@ToAssistant("Saved", {id: 1})]))
$name = "Ada"
form = Form("contact", [field])
field = Input("email", "Email", $name)
"#;
    let result = library.parse(program);
    let (_, tree) = library.evaluate_result(&result);
    tree.expect("root renders")
}

#[test]
fn projects_genui_program_to_a2ui_envelopes() {
    let tree = evaluated_tree();
    let options = ProjectionOptions {
        surface_id: "surface-1".to_string(),
        catalog_id: "cvkg:test".to_string(),
        data_model: json!({ "state": { "name": "Ada" } }),
    };
    let projection = project_program(&tree, &options);
    assert_eq!(projection.envelopes.len(), 3);

    // createSurface
    let create = &projection.envelopes[0];
    assert_eq!(create["version"], "1.0");
    assert_eq!(create["createSurface"]["surfaceId"], "surface-1");
    assert_eq!(create["createSurface"]["catalogId"], "cvkg:test");
    assert_eq!(create["createSurface"]["dataModel"]["state"]["name"], "Ada");

    // updateComponents: one root, unique valid ids, a component name each.
    let update = &projection.envelopes[1];
    assert_eq!(update["version"], "1.0");
    assert_eq!(update["updateComponents"]["surfaceId"], "surface-1");
    let components = update["updateComponents"]["components"].as_array().unwrap();
    assert!(!components.is_empty());
    let ids: Vec<&str> = components
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids.iter().filter(|id| **id == "root").count(), 1);
    let unique: std::collections::BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(unique.len(), ids.len(), "component ids are unique");
    for component in components {
        assert!(is_component_id(component["id"].as_str().unwrap()));
        assert!(component["component"].is_string());
        assert_ne!(component["component"], "Surface");
    }
    // The button's action is projected as an event.
    let button = components
        .iter()
        .find(|c| c["component"] == "Button")
        .expect("button projected");
    assert_eq!(button["action"]["event"]["name"], "ToAssistant");

    // updateDataModel
    let data = &projection.envelopes[2];
    assert_eq!(data["version"], "1.0");
    assert_eq!(data["updateDataModel"]["surfaceId"], "surface-1");
    assert_eq!(data["updateDataModel"]["path"], "/");
}

#[test]
fn applies_envelopes_and_data_model_updates() {
    let tree = evaluated_tree();
    let options = ProjectionOptions {
        data_model: json!({ "user": { "name": "Ada" } }),
        ..ProjectionOptions::default()
    };
    let projection = project_program(&tree, &options);
    let mut renderer = A2uiRenderer::new();
    assert_eq!(
        renderer.apply(&projection.envelopes[0]).unwrap(),
        SurfaceChange::Created("main".to_string())
    );
    assert_eq!(
        renderer.apply(&projection.envelopes[1]).unwrap(),
        SurfaceChange::Components("main".to_string())
    );
    assert_eq!(
        renderer.apply(&projection.envelopes[2]).unwrap(),
        SurfaceChange::DataModel("main".to_string())
    );

    // A path update writes, a null value deletes.
    let write = update_data_model("main", Some("/user/age"), json!(42));
    renderer.apply(&write).unwrap();
    assert_eq!(
        renderer.surfaces["main"].data_model["user"]["age"],
        json!(42)
    );
    let delete = update_data_model("main", Some("/user/age"), Json::Null);
    renderer.apply(&delete).unwrap();
    assert!(
        renderer.surfaces["main"].data_model["user"]
            .get("age")
            .is_none()
    );

    // Unknown surfaces are errors, not panics.
    assert!(renderer.apply(&update_components("nope", &[])).is_err());

    // deleteSurface removes it.
    assert_eq!(
        renderer.apply(&delete_surface("main")).unwrap(),
        SurfaceChange::Deleted("main".to_string())
    );
    assert!(renderer.surfaces.is_empty());
}

#[test]
fn json_pointer_read_write() {
    let mut doc = json!({ "a": { "b": [10, 20] }, "x/y": 1 });
    assert_eq!(pointer_get(&doc, "/a/b/1"), Some(&json!(20)));
    assert_eq!(pointer_get(&doc, "/x~1y"), Some(&json!(1)));
    assert_eq!(pointer_get(&doc, "/missing"), None);
    assert!(pointer_set(&mut doc, "/a/c", json!("new")));
    assert_eq!(doc["a"]["c"], "new");
    assert!(pointer_set(&mut doc, "/a/c", Json::Null));
    assert!(doc["a"].get("c").is_none());
}

#[test]
fn parses_and_dispatches_renderer_actions() {
    let (library, fixture) = fixture_library();
    let mut config = GenUiRuntimeConfig::from_library(&library);
    config.functions = fixture.functions.clone();
    config.actions = fixture.actions.clone();
    let mut runtime = GenUiRuntime::new(config, GenUiToolRegistry::new());
    runtime.load(r#"root = Stack([copy]) copy = Button("Copy", @CopyToClipboard("hi"))"#);

    let mut renderer = A2uiRenderer::new();
    renderer
        .apply(&json!({
            "version": "1.0",
            "createSurface": { "surfaceId": "s1", "catalogId": "cvkg:test" }
        }))
        .unwrap();
    let envelope = renderer.action_message(
        "s1",
        "copy",
        "CopyToClipboard",
        Some("Copy"),
        json!({ "text": "hi" }),
        "2026-12-23T00:00:00Z",
    );
    // Required fields from renderer_to_agent.json.
    assert_eq!(envelope["version"], "1.0");
    let action = &envelope["action"];
    for field in [
        "name",
        "surfaceId",
        "sourceComponentId",
        "timestamp",
        "context",
    ] {
        assert!(action.get(field).is_some(), "missing {field}");
    }

    let RendererEvent::Action(parsed) = parse_renderer_message(&envelope).unwrap() else {
        panic!("expected an action event");
    };
    assert_eq!(parsed.name, "CopyToClipboard");
    assert!(dispatch_action(&mut runtime, &parsed));
    let events = runtime.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, "CopyToClipboard");
    assert_eq!(events[0].params[0].0, "text");

    // A ToAssistant envelope maps to a continue_conversation event.
    let to_assistant = renderer.action_message(
        "s1",
        "btn",
        "ToAssistant",
        Some("Saved"),
        json!({ "context": { "id": 1 } }),
        "2026-12-23T00:00:00Z",
    );
    let RendererEvent::Action(parsed) = parse_renderer_message(&to_assistant).unwrap() else {
        panic!("expected an action event");
    };
    assert!(dispatch_action(&mut runtime, &parsed));
    let events = runtime.take_events();
    assert_eq!(events[0].event_type, "continue_conversation");
    assert_eq!(events[0].human_friendly_message, "Saved");
}

#[test]
fn rejects_malformed_renderer_messages() {
    assert!(parse_renderer_message(&json!({ "version": "2.0", "action": {} })).is_err());
    assert!(
        parse_renderer_message(&json!({ "version": "1.0", "action": { "name": "x" } })).is_err()
    );
    assert!(parse_renderer_message(&json!({ "version": "1.0" })).is_err());
}

#[test]
fn renderer_message_cases_from_the_v1_0_suite() {
    // The official renderer_to_agent.json cases: every `valid` entry parses,
    // every invalid one is rejected.
    let doc: Json =
        serde_json::from_str(include_str!("fixtures/a2ui/renderer_messages.json")).unwrap();
    for case in doc["tests"].as_array().unwrap() {
        let valid = case["valid"].as_bool().unwrap();
        let parsed = parse_renderer_message(&case["data"]);
        assert_eq!(
            parsed.is_ok(),
            valid,
            "{}: {:?}",
            case["description"].as_str().unwrap_or(""),
            parsed.err()
        );
    }
}
