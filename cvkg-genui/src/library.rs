//! The component library: component/function/action descriptors, JSON Schema
//! output and compilation into the positional parameter map used by the parser
//! and evaluator.

use std::collections::BTreeMap;

use serde_json::{Value as Json, json};

use crate::builtins::builtin_calls;
use crate::validation::{allows_null, get_schema_default_value};

pub use crate::types::{CallDef, CallKind, ComponentParams, ParamDef, ParamMap};

/// A component declaration.
#[derive(Clone, Debug)]
pub struct ComponentSpec {
    /// Component name (PascalCase).
    pub name: String,
    /// Short description shown in the prompt.
    pub description: String,
    /// Pre-built prompt signature: `Card(children: Component[], title?: string)`.
    pub signature: Option<String>,
    /// JSON Schema object of the component's props (property order is positional).
    pub params: Json,
}

/// A custom function declaration.
#[derive(Clone, Debug)]
pub struct FunctionSpec {
    /// Function name, called as `@Name(...)`.
    pub name: String,
    /// Description shown in the prompt.
    pub description: String,
    /// JSON Schema object of the function's params.
    pub params: Json,
    /// Optional JSON Schema of the return value.
    pub returns: Option<Json>,
}

/// A custom action declaration.
#[derive(Clone, Debug)]
pub struct ActionSpec {
    /// Action name, used as `@Name(...)` in an action position.
    pub name: String,
    /// Description shown in the prompt.
    pub description: String,
    /// JSON Schema object of the action's params.
    pub params: Json,
}

/// A named group of components for the prompt.
#[derive(Clone, Debug)]
pub struct ComponentGroup {
    /// Group heading.
    pub name: String,
    /// Component names, in order.
    pub components: Vec<String>,
    /// Optional notes printed after the group.
    pub notes: Vec<String>,
}

/// Options for prompt generation.
#[derive(Clone, Debug, Default)]
pub struct PromptOptions {
    /// Replaces the default preamble.
    pub preamble: Option<String>,
    /// Extra rules appended at the end.
    pub additional_rules: Vec<String>,
    /// Examples for static/layout prompts.
    pub examples: Vec<String>,
    /// Examples for tool-backed prompts.
    pub tool_examples: Vec<String>,
    /// Tools available to `Query()`.
    pub tools: Vec<crate::prompt::ToolDescriptor>,
    /// Emit edit-mode instructions.
    pub edit_mode: bool,
    /// Emit inline-mode instructions.
    pub inline_mode: bool,
    /// Force the tool-call sections on or off (default: on when tools exist).
    pub tool_calls: Option<bool>,
    /// Force the binding sections on or off (default: follows tool calls).
    pub bindings: Option<bool>,
    /// Force the built-in function list on or off.
    pub builtin_functions: Option<bool>,
}

/// A declared generative-UI library.
#[derive(Clone, Debug, Default)]
pub struct GenUiLibrary {
    /// Optional public library id.
    pub id: Option<String>,
    /// Root component name used for the fallback entry.
    pub root: Option<String>,
    /// Components in declaration order.
    pub components: Vec<ComponentSpec>,
    /// Custom functions.
    pub functions: Vec<FunctionSpec>,
    /// Custom actions.
    pub actions: Vec<ActionSpec>,
    /// Optional prompt grouping of components.
    pub component_groups: Vec<ComponentGroup>,
    /// The exact JSON schema this library was loaded from, when it was.
    schema: Option<Json>,
}

impl GenUiLibrary {
    /// An empty library.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a component.
    pub fn with_component(mut self, component: ComponentSpec) -> Self {
        self.components.push(component);
        self
    }

    /// Add a function.
    pub fn with_function(mut self, function: FunctionSpec) -> Self {
        self.functions.push(function);
        self
    }

    /// Add an action.
    pub fn with_action(mut self, action: ActionSpec) -> Self {
        self.actions.push(action);
        self
    }

    /// Set the root component.
    pub fn with_root(mut self, root: impl Into<String>) -> Self {
        self.root = Some(root.into());
        self
    }

    /// Load a library from a serialized library document: `{root, schema,
    /// components}` where `schema` is the OpenUI-style JSON schema and
    /// `components` maps names to `{signature, description}`.
    pub fn from_library_json(doc: &Json) -> Self {
        let root = doc.get("root").and_then(Json::as_str).map(str::to_string);
        let schema = doc.get("schema").cloned();
        let mut components = Vec::new();
        if let Some(map) = doc.get("components").and_then(Json::as_object) {
            for (name, spec) in map {
                components.push(ComponentSpec {
                    name: name.clone(),
                    description: spec
                        .get("description")
                        .and_then(Json::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    signature: spec
                        .get("signature")
                        .and_then(Json::as_str)
                        .map(str::to_string),
                    params: schema
                        .as_ref()
                        .and_then(|s| s.get("$defs"))
                        .and_then(|d| d.get(name))
                        .cloned()
                        .unwrap_or(Json::Null),
                });
            }
        }
        GenUiLibrary {
            id: doc.get("id").and_then(Json::as_str).map(str::to_string),
            root,
            components,
            functions: Vec::new(),
            actions: Vec::new(),
            component_groups: Vec::new(),
            schema,
        }
    }

    /// The library's JSON schema. `$defs` holds every component (and named data
    /// type), `properties` lists component names, and `functions`/`actions`
    /// hold call schemas.
    pub fn to_json_schema(&self) -> Json {
        if let Some(schema) = &self.schema {
            return schema.clone();
        }
        let mut defs = serde_json::Map::new();
        let mut properties = serde_json::Map::new();
        for component in &self.components {
            defs.insert(component.name.clone(), component.params.clone());
            properties.insert(
                component.name.clone(),
                json!({ "$ref": format!("#/$defs/{}", component.name) }),
            );
        }
        let mut out = serde_json::Map::new();
        out.insert("$defs".into(), Json::Object(defs));
        out.insert("properties".into(), Json::Object(properties));
        if !self.functions.is_empty() {
            let mut functions = serde_json::Map::new();
            for f in &self.functions {
                let mut entry = serde_json::Map::new();
                if !f.description.is_empty() {
                    entry.insert("description".into(), json!(f.description));
                }
                entry.insert("params".into(), f.params.clone());
                if let Some(returns) = &f.returns {
                    entry.insert("returns".into(), returns.clone());
                }
                functions.insert(f.name.clone(), Json::Object(entry));
            }
            out.insert("functions".into(), Json::Object(functions));
        }
        if !self.actions.is_empty() {
            let mut actions = serde_json::Map::new();
            for a in &self.actions {
                let mut entry = serde_json::Map::new();
                if !a.description.is_empty() {
                    entry.insert("description".into(), json!(a.description));
                }
                entry.insert("params".into(), a.params.clone());
                actions.insert(a.name.clone(), Json::Object(entry));
            }
            out.insert("actions".into(), Json::Object(actions));
        }
        Json::Object(out)
    }

    /// Compile the library for the parser, marking bindable props reactive
    /// from the component signatures.
    pub fn compile(&self) -> ParamMap {
        let mut map = compile_schema(&self.to_json_schema());
        for component in &self.components {
            let Some(signature) = &component.signature else {
                continue;
            };
            let bindable = binding_prop_names(signature);
            if let Some(params) = map.components.get_mut(&component.name) {
                for param in &mut params.params {
                    if bindable.contains(&param.name) {
                        param.reactive = true;
                    }
                }
            }
        }
        map
    }

    /// The full system prompt for this library.
    pub fn prompt(&self, options: &PromptOptions) -> String {
        let spec = crate::prompt::PromptSpec {
            id: self.id.clone(),
            root: self.root.clone(),
            components: self
                .components
                .iter()
                .map(|c| {
                    (
                        c.name.clone(),
                        crate::prompt::ComponentPromptSpec {
                            signature: c
                                .signature
                                .clone()
                                .unwrap_or_else(|| signature_from_schema(&c.name, &c.params)),
                            description: if c.description.is_empty() {
                                None
                            } else {
                                Some(c.description.clone())
                            },
                        },
                    )
                })
                .collect(),
            functions: self
                .functions
                .iter()
                .map(|f| {
                    (
                        f.name.clone(),
                        crate::prompt::ComponentPromptSpec {
                            signature: signature_from_schema(&f.name, &f.params),
                            description: if f.description.is_empty() {
                                None
                            } else {
                                Some(f.description.clone())
                            },
                        },
                    )
                })
                .collect(),
            actions: self
                .actions
                .iter()
                .map(|a| {
                    (
                        a.name.clone(),
                        crate::prompt::ComponentPromptSpec {
                            signature: signature_from_schema(&a.name, &a.params),
                            description: if a.description.is_empty() {
                                None
                            } else {
                                Some(a.description.clone())
                            },
                        },
                    )
                })
                .collect(),
            component_groups: self.component_groups.clone(),
            schema: Some(self.to_json_schema()),
            tools: options.tools.clone(),
            edit_mode: options.edit_mode,
            inline_mode: options.inline_mode,
            tool_calls: options.tool_calls,
            bindings: options.bindings,
            builtin_functions: options.builtin_functions,
            preamble: options.preamble.clone(),
            examples: options.examples.clone(),
            tool_examples: options.tool_examples.clone(),
            additional_rules: options.additional_rules.clone(),
        };
        crate::prompt::generate_prompt(&spec)
    }
}

/// The names of props whose signature prints `$binding<`, from a component signature.
pub fn binding_prop_names(signature: &str) -> std::collections::BTreeSet<String> {
    let mut names = std::collections::BTreeSet::new();
    let marker = "$binding<";
    let mut from = 0usize;
    while let Some(at) = signature[from..].find(marker) {
        let at = from + at;
        // Walk backwards over "name?: " to the prop name.
        let before = signature[..at].trim_end();
        if let Some(before) = before.strip_suffix(':') {
            let before = before.trim_end().trim_end_matches('?').trim_end();
            let start = before
                .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
                .map(|i| i + 1)
                .unwrap_or(0);
            if start < before.len() {
                names.insert(before[start..].to_string());
            }
        }
        from = at + marker.len();
    }
    names
}

/// Compile a library JSON schema into the positional parameter map.
pub fn compile_schema(schema: &Json) -> ParamMap {
    let mut map = ParamMap::default();
    let components: Option<std::collections::BTreeSet<String>> =
        schema.get("properties").and_then(Json::as_object).map(|o| {
            o.keys()
                .cloned()
                .collect::<std::collections::BTreeSet<String>>()
        });
    let defs_obj = schema.get("$defs").and_then(Json::as_object);
    let action_names: std::collections::BTreeSet<String> =
        ["ActionExpression", "OpenUrl", "ToAssistant"]
            .into_iter()
            .map(str::to_string)
            .chain(
                schema
                    .get("actions")
                    .and_then(Json::as_object)
                    .map(|o| o.keys().cloned().collect::<Vec<String>>())
                    .unwrap_or_default(),
            )
            .collect();

    // Named data types: $defs entries that are not components.
    let mut data_defs: BTreeMap<String, Json> = BTreeMap::new();
    if let Some(defs) = defs_obj {
        for (name, body) in defs {
            if is_hoisted_recursive(name) {
                continue;
            }
            let is_data = match &components {
                Some(names) => !names.contains(name),
                None => action_names.contains(name),
            };
            if is_data {
                data_defs.insert(format!("#/$defs/{name}"), body.clone());
            }
        }
        for (name, def) in defs {
            if is_hoisted_recursive(name) {
                continue;
            }
            let skip = match &components {
                Some(names) => !names.contains(name),
                None => data_defs.contains_key(&format!("#/$defs/{name}")),
            };
            if skip {
                continue;
            }
            map.components.insert(
                name.clone(),
                ComponentParams {
                    params: compile_params(def, &data_defs),
                },
            );
        }
    }

    map.call_defs = builtin_calls();
    if let Some(functions) = schema.get("functions").and_then(Json::as_object) {
        for (name, def) in functions {
            let params = def.get("params").unwrap_or(&Json::Null);
            map.call_defs.insert(
                name.clone(),
                CallDef {
                    kind: CallKind::Function,
                    params: compile_params(params, &data_defs),
                    builtin: false,
                    lazy: false,
                },
            );
        }
    }
    if let Some(actions) = schema.get("actions").and_then(Json::as_object) {
        for (name, def) in actions {
            let params = def.get("params").unwrap_or(&Json::Null);
            map.call_defs.insert(
                name.clone(),
                CallDef {
                    kind: CallKind::Action,
                    params: compile_params(params, &data_defs),
                    builtin: false,
                    lazy: false,
                },
            );
        }
    }
    map
}

fn is_hoisted_recursive(name: &str) -> bool {
    let rest = name.strip_prefix("__schema").unwrap_or("");
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

/// `[{ $ref: "#/$defs/Format", default: "x" }]` inlines the referenced body
/// while keeping the keys beside the `$ref`.
fn inline_data_refs(node: &Json, defs: &BTreeMap<String, Json>, seen: &mut Vec<String>) -> Json {
    let Some(obj) = node.as_object() else {
        return node.clone();
    };
    if let Some(Json::String(r)) = obj.get("$ref") {
        if defs.contains_key(r) && !seen.iter().any(|s| s == r) {
            seen.push(r.clone());
            let mut body = inline_data_refs(&defs[r], defs, seen);
            seen.pop();
            if let Some(body_obj) = body.as_object_mut() {
                for (k, v) in obj {
                    if k != "$ref" {
                        body_obj.insert(k.clone(), v.clone());
                    }
                }
            }
            return body;
        }
        return node.clone();
    }
    match node {
        Json::Array(items) => Json::Array(
            items
                .iter()
                .map(|i| inline_data_refs(i, defs, seen))
                .collect(),
        ),
        Json::Object(map) => Json::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), inline_data_refs(v, defs, seen)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn compile_params(def: &Json, defs: &BTreeMap<String, Json>) -> Vec<ParamDef> {
    let properties = def.get("properties").and_then(Json::as_object);
    let required: Vec<String> = def
        .get("required")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let Some(properties) = properties else {
        return Vec::new();
    };
    properties
        .iter()
        .map(|(name, prop)| {
            let schema = if defs.is_empty() {
                prop.clone()
            } else {
                inline_data_refs(prop, defs, &mut Vec::new())
            };
            ParamDef {
                name: name.clone(),
                required: required.iter().any(|r| r == name),
                default_value: get_schema_default_value(&schema),
                schema: Some(schema),
                reactive: false,
            }
        })
        .collect()
}

// ─────────────────────────────────────────────────────────────────────────────
// Signature derivation from JSON Schema
// ─────────────────────────────────────────────────────────────────────────────

/// A prompt signature (name(a: T, b?: U)) derived from a JSON Schema object.
/// `is_call` inlines named data types, as function and action schemas do.
pub fn signature_from_schema(name: &str, schema: &Json) -> String {
    let properties = schema.get("properties").and_then(Json::as_object);
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    let Some(properties) = properties else {
        return format!("{name}()");
    };
    let params: Vec<String> = properties
        .iter()
        .map(|(key, prop)| {
            let ty = json_type_text(prop);
            let opt = if required.contains(&key.as_str()) {
                ""
            } else {
                "?"
            };
            match ty {
                Some(ty) => format!("{key}{opt}: {ty}"),
                None => format!("{key}{opt}"),
            }
        })
        .collect();
    format!("{name}({})", params.join(", "))
}

/// The prompt type text of a JSON Schema fragment.
pub fn json_type_text(node: &Json) -> Option<String> {
    let obj = node.as_object()?;
    if let Some(Json::String(r)) = obj.get("$ref") {
        let name = r.rsplit('/').next().unwrap_or(r);
        if is_call_action_ref(name) {
            return Some(format!("@{name}"));
        }
        return Some(name.to_string());
    }
    if let Some(options) = obj
        .get("anyOf")
        .or_else(|| obj.get("oneOf"))
        .and_then(Json::as_array)
    {
        let mut types: Vec<String> = Vec::new();
        for o in options {
            if let Some(t) = json_type_text(o)
                && !types.contains(&t)
            {
                types.push(t);
            }
        }
        if !types.is_empty() {
            return Some(types.join(" | "));
        }
    }
    if let Some(values) = obj.get("enum").and_then(Json::as_array) {
        return Some(
            values
                .iter()
                .map(|v| serde_json::to_string(v).unwrap_or_default())
                .collect::<Vec<_>>()
                .join(" | "),
        );
    }
    if let Some(Json::String(t)) = obj.get("type") {
        return Some(match t.as_str() {
            "integer" => "number".to_string(),
            "array" => {
                let inner = obj
                    .get("items")
                    .and_then(json_type_text)
                    .unwrap_or_else(|| "any".to_string());
                if has_top_level_union(&inner) {
                    format!("({inner})[]")
                } else {
                    format!("{inner}[]")
                }
            }
            "object" => {
                if let Some(props) = obj.get("properties").and_then(Json::as_object)
                    && !props.is_empty()
                {
                    let required: Vec<&str> = obj
                        .get("required")
                        .and_then(Json::as_array)
                        .map(|a| a.iter().filter_map(Json::as_str).collect())
                        .unwrap_or_default();
                    let fields: Vec<String> = props
                        .iter()
                        .map(|(k, v)| {
                            let opt = if required.contains(&k.as_str()) {
                                ""
                            } else {
                                "?"
                            };
                            match json_type_text(v) {
                                Some(t) => format!("{k}{opt}: {t}"),
                                None => format!("{k}{opt}"),
                            }
                        })
                        .collect();
                    return Some(format!("{{{}}}", fields.join(", ")));
                }
                if let Some(extra) = obj.get("additionalProperties")
                    && extra.is_object()
                {
                    return Some(format!(
                        "Record<string, {}>",
                        json_type_text(extra).unwrap_or_else(|| "any".into())
                    ));
                }
                "object".to_string()
            }
            other => other.to_string(),
        });
    }
    if obj.contains_key("const") {
        return Some(serde_json::to_string(&obj["const"]).unwrap_or_default());
    }
    let _ = allows_null(node);
    Some("any".to_string())
}

fn is_call_action_ref(name: &str) -> bool {
    matches!(name, "OpenUrl" | "ToAssistant")
}

/// True when a type string has a `|` outside quotes and brackets.
pub fn has_top_level_union(ty: &str) -> bool {
    let mut depth = 0i32;
    let mut quoted = false;
    let mut chars = ty.chars();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '\\' {
                chars.next();
            } else if ch == '"' {
                quoted = false;
            }
            continue;
        }
        match ch {
            '"' => quoted = true,
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' | '>' => depth -= 1,
            '|' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

impl ParamMap {
    /// Bindable props per component, derived from compiled parameter flags.
    pub fn reactive_props(&self) -> BTreeMap<String, std::collections::BTreeSet<String>> {
        let mut out: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
        for (name, component) in &self.components {
            let bindable: std::collections::BTreeSet<String> = component
                .params
                .iter()
                .filter(|p| p.reactive)
                .map(|p| p.name.clone())
                .collect();
            if !bindable.is_empty() {
                out.insert(name.clone(), bindable);
            }
        }
        out
    }
}
