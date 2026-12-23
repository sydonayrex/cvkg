//! Built-in functions, action steps and reserved call names.
//!
//! Built-ins are looked up before library calls. `Query` and `Mutation` are
//! reserved statement forms, `Action` is an expression form, and none of them
//! is a component.

use crate::library::{CallDef, CallKind, ParamDef};
use crate::types::ParamMap;

/// Reserved statement-level call names.
pub const RESERVED_CALLS: [&str; 2] = ["Query", "Mutation"];

/// True for `Query` or `Mutation`.
pub fn is_reserved_call(name: &str) -> bool {
    RESERVED_CALLS.contains(&name)
}

/// Built-in function names, in prompt order.
pub const BUILTIN_FUNCTION_NAMES: [&str; 14] = [
    "Count", "First", "Last", "Sum", "Avg", "Min", "Max", "Sort", "Filter", "Round", "Abs",
    "Floor", "Ceil", "Each",
];

/// Built-in action step names, in prompt order.
pub const BUILTIN_STEP_NAMES: [&str; 5] = ["Run", "ToAssistant", "OpenUrl", "Set", "Reset"];

/// A parameter with no schema: any value, not required.
fn any_param(name: &str) -> ParamDef {
    ParamDef {
        name: name.to_string(),
        required: false,
        default_value: None,
        schema: None,
        reactive: false,
    }
}

/// The built-in call registry: functions, steps and `Action`.
pub fn builtin_calls() -> std::collections::BTreeMap<String, CallDef> {
    let mut map = std::collections::BTreeMap::new();
    let function_params: [(&str, &[&str]); 14] = [
        ("Count", &["array"]),
        ("First", &["array"]),
        ("Last", &["array"]),
        ("Sum", &["numbers"]),
        ("Avg", &["numbers"]),
        ("Min", &["numbers"]),
        ("Max", &["numbers"]),
        ("Sort", &["array", "field", "direction"]),
        ("Filter", &["array", "field", "operator", "value"]),
        ("Round", &["number", "decimals"]),
        ("Abs", &["number"]),
        ("Floor", &["number"]),
        ("Ceil", &["number"]),
        ("Each", &["array", "varName", "template"]),
    ];
    for (name, params) in function_params {
        map.insert(
            name.to_string(),
            CallDef {
                kind: CallKind::Function,
                params: params.iter().map(|p| any_param(p)).collect(),
                builtin: true,
                lazy: name == "Each",
            },
        );
    }
    let step_params: [(&str, &[&str]); 5] = [
        ("Run", &["ref"]),
        ("ToAssistant", &["message", "context"]),
        ("OpenUrl", &["url"]),
        ("Set", &["variable", "value"]),
        ("Reset", &["variable"]),
    ];
    for (name, params) in step_params {
        map.insert(
            name.to_string(),
            CallDef {
                kind: CallKind::Action,
                params: params.iter().map(|p| any_param(p)).collect(),
                builtin: true,
                lazy: matches!(name, "Run" | "Set" | "Reset"),
            },
        );
    }
    map.insert(
        "Action".to_string(),
        CallDef {
            kind: CallKind::Action,
            params: vec![ParamDef {
                required: true,
                ..any_param("steps")
            }],
            builtin: true,
            lazy: true,
        },
    );
    map
}

/// True for a built-in function, step or `Action` (not a component).
pub fn is_builtin(name: &str) -> bool {
    BUILTIN_FUNCTION_NAMES.contains(&name) || BUILTIN_STEP_NAMES.contains(&name) || name == "Action"
}

/// True for a step call: a built-in step, `Action`, or a custom action.
pub fn is_step(name: &str, actions: &[String]) -> bool {
    BUILTIN_STEP_NAMES.contains(&name) || name == "Action" || actions.iter().any(|a| a == name)
}

/// True for a lazy built-in that receives raw arguments.
pub fn is_lazy_builtin(name: &str) -> bool {
    matches!(name, "Each" | "Run" | "Set" | "Reset" | "Action")
}

/// True for a built-in function that coerces its arguments.
pub fn is_builtin_function(name: &str) -> bool {
    BUILTIN_FUNCTION_NAMES.contains(&name)
}

/// The call registry for a library: built-ins plus its functions and actions.
pub fn get_call_defs(param_map: Option<&ParamMap>) -> &std::collections::BTreeMap<String, CallDef> {
    match param_map {
        Some(map) => &map.call_defs,
        None => builtin_call_defs(),
    }
}

/// The built-in call registry, built once.
pub fn builtin_call_defs() -> &'static std::collections::BTreeMap<String, CallDef> {
    static DEFS: std::sync::OnceLock<std::collections::BTreeMap<String, CallDef>> =
        std::sync::OnceLock::new();
    DEFS.get_or_init(builtin_calls)
}
