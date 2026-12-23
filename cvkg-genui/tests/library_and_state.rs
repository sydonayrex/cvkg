//! Library declaration, schema compilation, prompt generation and the state
//! store's pristine-default rules.

use std::collections::BTreeMap;

use cvkg_genui::library::{ComponentSpec, GenUiLibrary, PromptOptions, binding_prop_names};
use cvkg_genui::state::GenUiState;
use cvkg_genui::value::Value;
use serde_json::json;

fn demo_library() -> GenUiLibrary {
    GenUiLibrary::new()
        .with_root("Page")
        .with_component(ComponentSpec {
            name: "Page".into(),
            description: "A page".into(),
            signature: Some("Page(children: any[], title?: string)".into()),
            params: json!({
                "type": "object",
                "properties": {
                    "children": { "type": "array", "items": {} },
                    "title": { "type": "string" }
                },
                "required": ["children"]
            }),
        })
        .with_component(ComponentSpec {
            name: "Field".into(),
            description: "An input".into(),
            signature: Some("Field(name: string, value?: $binding<string>)".into()),
            params: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "value": { "type": "string" }
                },
                "required": ["name"]
            }),
        })
}

#[test]
fn compiles_params_in_schema_order_and_marks_bindings() {
    let library = demo_library();
    let map = library.compile();
    let page = map.component("Page").unwrap();
    assert_eq!(
        page.params
            .iter()
            .map(|p| p.name.as_str())
            .collect::<Vec<_>>(),
        ["children", "title"]
    );
    assert!(page.params[0].required);
    let field = map.component("Field").unwrap();
    assert!(
        field
            .params
            .iter()
            .find(|p| p.name == "value")
            .unwrap()
            .reactive
    );
    assert!(
        !field
            .params
            .iter()
            .find(|p| p.name == "name")
            .unwrap()
            .reactive
    );
    assert!(map.call("Count").is_some());
    assert!(map.call("ToAssistant").is_some());
}

#[test]
fn binding_names_are_read_from_signatures() {
    let names = binding_prop_names(
        "Input(name: string, value?: $binding<string>, other: $binding<number>)",
    );
    assert_eq!(names.into_iter().collect::<Vec<_>>(), ["other", "value"]);
}

#[test]
fn json_schema_output_has_defs_and_calls() {
    let library = demo_library();
    let schema = library.to_json_schema();
    assert!(schema["$defs"]["Page"].is_object());
    assert_eq!(schema["properties"]["Field"]["$ref"], "#/$defs/Field");
}

#[test]
fn prompt_generation_is_deterministic_and_complete() {
    let library = demo_library();
    let options = PromptOptions::default();
    let first = library.prompt(&options);
    let second = library.prompt(&options);
    assert_eq!(first, second);
    assert!(first.contains("root = Page(...)"), "names the root");
    assert!(first.contains("## Component Signatures"));
    assert!(first.contains("Page(children: any[], title?: string) — A page"));
    assert!(first.contains("Field(name: string, value?: $binding<string>)"));
    assert!(
        !first.contains("## Built-in Functions"),
        "no expressions by default"
    );
    let with_functions = library.prompt(&PromptOptions {
        builtin_functions: Some(true),
        ..PromptOptions::default()
    });
    assert!(with_functions.contains("## Built-in Functions"));
    assert!(with_functions.contains("@Count(array: any[]) → number"));
    assert!(first.contains("## Final Verification"));
    assert!(
        !first.contains("## Query — Live Data Fetching"),
        "no tools, no query section"
    );
}

#[test]
fn state_defaults_are_pristine_and_user_values_survive() {
    let mut state = GenUiState::new();
    let defaults = BTreeMap::from([("$a".to_string(), Value::Number(1.0))]);
    state.initialize(&defaults, &BTreeMap::new());
    assert_eq!(state.read("$a"), Value::Number(1.0));
    assert!(state.is_pristine("$a"));
    let rev = state.revision();

    // A later parse replaces a pristine default.
    let defaults2 = BTreeMap::from([("$a".to_string(), Value::Number(2.0))]);
    state.initialize(&defaults2, &BTreeMap::new());
    assert_eq!(state.read("$a"), Value::Number(2.0));
    assert!(state.revision() > rev);

    // A user value is never overwritten.
    state.write("$a", Value::Number(9.0));
    state.initialize(&defaults, &BTreeMap::new());
    assert_eq!(state.read("$a"), Value::Number(9.0));

    // Keys are never deleted by initialization.
    state.initialize(&BTreeMap::new(), &BTreeMap::new());
    assert!(state.contains("$a"));
}

#[test]
fn state_bridges_to_cvkg_core() {
    let mut state = GenUiState::new();
    state.write("$x", Value::String("hello".into()));
    let host = state.to_cvkg_state();
    assert_eq!(host.get().get("$x"), Some(&Value::String("hello".into())));
    let mut other = GenUiState::new();
    other.sync_from_cvkg(&host);
    assert_eq!(other.read("$x"), Value::String("hello".into()));
}
