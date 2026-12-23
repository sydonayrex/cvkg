//! Schema validation, error issue construction and the invalid-value edge rule
//! shared by the parser and evaluator.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;

use crate::ast::AstNode;
use crate::library::{ParamDef, ParamMap};
use crate::types::{ErrorCode, ErrorSource, GenUiError, Severity};
use crate::value::Value;

// ─────────────────────────────────────────────────────────────────────────────
// Schema introspection
// ─────────────────────────────────────────────────────────────────────────────

/// Does a JSON Schema fragment accept `null`?
pub fn allows_null(property: &Json) -> bool {
    let Some(p) = property.as_object() else {
        return false;
    };
    if p.get("type").map(|t| t == "null").unwrap_or(false) {
        return true;
    }
    if let Some(types) = p.get("type").and_then(Json::as_array)
        && types.iter().any(|t| t == "null")
    {
        return true;
    }
    if p.get("const").map(Json::is_null).unwrap_or(false) {
        return true;
    }
    if let Some(values) = p.get("enum").and_then(Json::as_array)
        && values.iter().any(Json::is_null)
    {
        return true;
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(options) = p.get(key).and_then(Json::as_array)
            && options.iter().any(allows_null)
        {
            return true;
        }
    }
    false
}

/// A JSON Schema fragment's `default`, if it has one.
pub fn get_schema_default_value(property: &Json) -> Option<Json> {
    property.as_object().and_then(|p| p.get("default")).cloned()
}

/// The expected type text of a schema fragment, for signatures.
pub fn get_type_from_schema(property: &Json) -> Option<String> {
    let p = property.as_object()?;
    if let Some(Json::String(r)) = p.get("$ref") {
        return r.rsplit('/').next().map(str::to_string);
    }
    let leaf = get_scalar_type_info(property);
    if let Some(values) = &leaf.enum_values {
        return Some(
            values
                .iter()
                .map(|v| serde_json::to_string(v).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("|"),
        );
    }
    if let Some(t) = leaf.expected_type {
        return Some(t.to_string());
    }
    p.get("type").and_then(Json::as_str).map(str::to_string)
}

/// Build `Header(title*: string, variant: "a"|"b")` from compiled params.
pub fn build_params_signature(component: &str, params: &[ParamDef]) -> String {
    let rendered: Vec<String> = params
        .iter()
        .map(|p| {
            let ty = p.schema.as_ref().and_then(get_type_from_schema);
            let marked = if p.required {
                format!("{}*", p.name)
            } else {
                p.name.clone()
            };
            match ty {
                Some(ty) => format!("{marked}: {ty}"),
                None => marked,
            }
        })
        .collect();
    format!("{component}({})", rendered.join(", "))
}

/// `{ $ref: "#/$defs/Name" }` -> `"Name"`.
fn ref_name(schema: &Json) -> Option<String> {
    schema
        .get("$ref")
        .and_then(Json::as_str)
        .map(|r| r.rsplit('/').next().unwrap_or(r).to_string())
}

fn is_composite_schema(schema: &Json) -> bool {
    let Some(s) = schema.as_object() else {
        return false;
    };
    s.contains_key("$ref")
        || s.contains_key("anyOf")
        || s.contains_key("oneOf")
        || s.contains_key("allOf")
}

/// Scalar type/enum info of a JSON Schema leaf.
#[derive(Clone, Debug, Default)]
pub struct ScalarTypeInfo {
    /// Scalar leaf type for a plain string/number/boolean.
    pub expected_type: Option<&'static str>,
    /// Allowed literal values from `enum`/`const`.
    pub enum_values: Option<Vec<Json>>,
}

/// Extract scalar leaf type/enum info from a schema object.
pub fn get_scalar_type_info(schema: &Json) -> ScalarTypeInfo {
    let Some(s) = schema.as_object() else {
        return ScalarTypeInfo::default();
    };
    if let Some(values) = s.get("enum").and_then(Json::as_array) {
        return ScalarTypeInfo {
            expected_type: None,
            enum_values: Some(values.clone()),
        };
    }
    if let Some(v) = s.get("const") {
        return ScalarTypeInfo {
            expected_type: None,
            enum_values: Some(vec![v.clone()]),
        };
    }
    match s.get("type").and_then(Json::as_str) {
        Some("string") => ScalarTypeInfo {
            expected_type: Some("string"),
            enum_values: None,
        },
        Some("number") | Some("integer") => ScalarTypeInfo {
            expected_type: Some("number"),
            enum_values: None,
        },
        Some("boolean") => ScalarTypeInfo {
            expected_type: Some("boolean"),
            enum_values: None,
        },
        _ => ScalarTypeInfo::default(),
    }
}

fn js_type_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "object",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Element(_) => "object",
        Value::Action(_) => "object",
        Value::Ast(_) => "object",
        Value::Binding { .. } => "object",
    }
}

fn check_type_mismatch(value: &Value, info: &ScalarTypeInfo) -> Option<(String, String)> {
    let actual = js_type_of(value);
    if let Some(values) = &info.enum_values {
        if !matches!(actual, "string" | "number" | "boolean") {
            return None;
        }
        let json = crate::value::to_json(value);
        if values.iter().any(|v| v == &json) {
            return None;
        }
        let expected = values
            .iter()
            .map(|v| serde_json::to_string(v).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ");
        return Some((
            format!("one of [{expected}]"),
            serde_json::to_string(&json).unwrap_or_default(),
        ));
    }
    if let Some(expected) = info.expected_type
        && expected != actual
    {
        return Some((expected.to_string(), actual.to_string()));
    }
    None
}

// ─────────────────────────────────────────────────────────────────────────────
// Issues and errors
// ─────────────────────────────────────────────────────────────────────────────

/// A structured validation issue; its message template lives in
/// [`validation_message`].
#[derive(Clone, Debug)]
pub enum ValidationIssue {
    /// Wrong type or enum member.
    TypeMismatch {
        /// Expected type text.
        expected: String,
        /// Actual value text.
        actual: String,
    },
    /// Required prop absent.
    MissingRequired {
        /// Optional signature hint.
        signature: Option<String>,
    },
    /// Required prop is null and not nullable.
    NullRequired {
        /// Optional signature hint.
        signature: Option<String>,
    },
    /// Unknown component name.
    UnknownComponent {
        /// Names the library does have.
        available: Option<Vec<String>>,
    },
    /// `Query`/`Mutation` inline.
    InlineReserved,
    /// Too many positional arguments.
    ExcessArgs {
        /// Declared count.
        declared: usize,
        /// Given count.
        got: usize,
    },
    /// Unknown `@Name`.
    UnknownFunction,
    /// Queries read each other.
    QueryCycle {
        /// The queries in the loop.
        cycle: Vec<String>,
    },
    /// No usable entry.
    NoRoot {
        /// Why.
        reason: NoRootReason,
    },
}

/// Why `no-root` was reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoRootReason {
    /// No entry statement at all.
    Missing,
    /// The entry does not evaluate to a component.
    NotComponent,
    /// A fallback entry rendered.
    Fallback,
}

fn validation_message(component: &str, path: &str, issue: &ValidationIssue) -> String {
    match issue {
        ValidationIssue::TypeMismatch { expected, actual } => {
            format!("field \"{path}\" expects {expected} but got {actual}")
        }
        ValidationIssue::MissingRequired { signature } => format!(
            "missing required field \"{path}\"{}",
            signature
                .as_ref()
                .map(|s| format!(" — signature: {s}"))
                .unwrap_or_default()
        ),
        ValidationIssue::NullRequired { signature } => format!(
            "required field \"{path}\" cannot be null{}",
            signature
                .as_ref()
                .map(|s| format!(" — signature: {s}"))
                .unwrap_or_default()
        ),
        ValidationIssue::UnknownComponent { available } => format!(
            "Unknown component \"{component}\" — not found in catalog or builtins{}",
            available
                .as_ref()
                .filter(|a| !a.is_empty())
                .map(|a| format!(". Available components: {}", a.join(", ")))
                .unwrap_or_default()
        ),
        ValidationIssue::InlineReserved => format!(
            "{component}() must be declared as a top-level statement, not used inline as a value"
        ),
        ValidationIssue::ExcessArgs { declared, got } => format!(
            "{component} takes {declared} arg(s), got {got} ({} excess dropped)",
            got.saturating_sub(*declared)
        ),
        ValidationIssue::UnknownFunction => format!(
            "Unknown function \"@{component}\": not a built-in or action step. The call evaluates to null"
        ),
        ValidationIssue::QueryCycle { cycle } => format!(
            "Queries {} read each other's results, so none of them can run first. They do not run",
            cycle.join(", ")
        ),
        ValidationIssue::NoRoot { reason } => match reason {
            NoRootReason::NotComponent => "root does not evaluate to a component".to_string(),
            NoRootReason::Fallback => format!(
                "No root statement. Rendering the first statement that calls the root component {component}"
            ),
            NoRootReason::Missing => {
                if component.is_empty() {
                    "No root statement".to_string()
                } else {
                    format!(
                        "No root statement, and no statement calls the root component {component}"
                    )
                }
            }
        },
    }
}

/// Append a validation error derived from a structured issue.
pub fn push_validation_issue(
    ctx: &mut MaterializeCtx,
    component: &str,
    path: &str,
    issue: ValidationIssue,
) {
    let code = match &issue {
        ValidationIssue::TypeMismatch { .. } => ErrorCode::TypeMismatch,
        ValidationIssue::MissingRequired { .. } => ErrorCode::MissingRequired,
        ValidationIssue::NullRequired { .. } => ErrorCode::NullRequired,
        ValidationIssue::UnknownComponent { .. } => ErrorCode::UnknownComponent,
        ValidationIssue::InlineReserved => ErrorCode::InlineReserved,
        ValidationIssue::ExcessArgs { .. } => ErrorCode::ExcessArgs,
        ValidationIssue::UnknownFunction => ErrorCode::UnknownFunction,
        ValidationIssue::QueryCycle { .. } => ErrorCode::QueryCycle,
        ValidationIssue::NoRoot { .. } => ErrorCode::NoRoot,
    };
    let severity = match &issue {
        ValidationIssue::NoRoot {
            reason: NoRootReason::Fallback,
        } => Some(Severity::Warning),
        _ => None,
    };
    let hint = match &issue {
        ValidationIssue::MissingRequired {
            signature: Some(signature),
        }
        | ValidationIssue::NullRequired {
            signature: Some(signature),
        } => Some(format!("Signature: {signature} * marks required")),
        ValidationIssue::UnknownComponent {
            available: Some(available),
        } if !available.is_empty() => {
            Some(format!("Available components: {}", available.join(", ")))
        }
        ValidationIssue::InlineReserved => Some(format!(
            "Declare as a top-level statement: myVar = {component}(...)"
        )),
        _ => None,
    };
    ctx.errors.push(GenUiError {
        source: ErrorSource::Parser,
        code,
        message: validation_message(component, path, &issue),
        statement_id: ctx.current_statement_id.clone(),
        component: if component.is_empty() {
            None
        } else {
            Some(component.to_string())
        },
        path: if path.is_empty() {
            None
        } else {
            Some(path.to_string())
        },
        tool_name: None,
        hint,
        severity,
    });
}

// ─────────────────────────────────────────────────────────────────────────────
// Materialization context
// ─────────────────────────────────────────────────────────────────────────────

/// The context threaded through materialization.
pub struct MaterializeCtx<'a> {
    /// Statement expressions by name.
    pub syms: &'a BTreeMap<String, AstNode>,
    /// The library's parameter map.
    pub cat: Option<&'a ParamMap>,
    /// Accumulated validation errors.
    pub errors: Vec<GenUiError>,
    /// Unresolved reference names, in encounter order.
    pub unres: Vec<String>,
    /// Statements currently being materialized (cycle detection).
    pub visited: BTreeSet<String>,
    /// True while the input is incomplete.
    pub partial: bool,
    /// The statement whose materialization is running (error attribution).
    pub current_statement_id: Option<String>,
    /// Value statements not yet reached; the leftovers are orphans.
    pub unreached: Option<BTreeSet<String>>,
    /// Per-pass memo of resolved value refs.
    pub memo_value: BTreeMap<String, Value>,
    /// Per-pass memo of resolved expression refs.
    pub memo_expr: BTreeMap<String, AstNode>,
}

impl<'a> MaterializeCtx<'a> {
    /// A fresh context.
    pub fn new(syms: &'a BTreeMap<String, AstNode>, cat: Option<&'a ParamMap>) -> Self {
        MaterializeCtx {
            syms,
            cat,
            errors: Vec::new(),
            unres: Vec::new(),
            visited: BTreeSet::new(),
            partial: false,
            current_statement_id: None,
            unreached: None,
            memo_value: BTreeMap::new(),
            memo_expr: BTreeMap::new(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Invalid-value resolution and recursive validation
// ─────────────────────────────────────────────────────────────────────────────

/// The result of validating a value against a schema.
#[derive(Clone, Debug, PartialEq)]
pub enum Checked {
    /// Keep the value (possibly a cleaned copy).
    Keep(Value),
    /// The value is invalid at a required edge.
    Invalid,
    /// Drop the optional value.
    Omit,
}

/// Resolve an invalid edge: default, then required-ness.
pub fn resolve_invalid_value(required: bool, default: Option<&Json>) -> Checked {
    if let Some(default) = default {
        return Checked::Keep(crate::value::from_json(default));
    }
    if required {
        Checked::Invalid
    } else {
        Checked::Omit
    }
}

fn validate_element_position(_element: &crate::types::ElementNode, schema: &Json) -> bool {
    if is_composite_schema(schema) {
        return false;
    }
    let Some(s) = schema.as_object() else {
        return false;
    };
    s.get("type").and_then(Json::as_str).is_some()
        || s.get("enum").map(Json::is_array).unwrap_or(false)
        || s.contains_key("const")
}

fn slot_ref_names(schema: &Json) -> Vec<Option<String>> {
    let options = schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(Json::as_array)
        .cloned()
        .unwrap_or_else(|| vec![schema.clone()]);
    options.iter().map(ref_name).collect()
}

fn is_only_component_slot(schema: &Json, ctx: &MaterializeCtx) -> bool {
    let names = slot_ref_names(schema);
    names.iter().all(|n| {
        n.as_ref()
            .map(|n| {
                ctx.cat
                    .map(|c| c.components.contains_key(n))
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    })
}

fn set_key(obj: &mut Vec<(String, Value)>, key: &str, value: Value) {
    if let Some(slot) = obj.iter_mut().find(|(k, _)| k == key) {
        slot.1 = value;
    } else {
        obj.push((key.to_string(), value));
    }
}

/// Recursively validate a materialized value against a JSON Schema fragment,
/// reporting every violation with a JSON-pointer path.
pub fn validate_schema_value(
    value: &Value,
    schema: &Json,
    component: &str,
    path: &str,
    ctx: &mut MaterializeCtx,
) -> Checked {
    if !schema.is_object() {
        return Checked::Keep(value.clone());
    }
    if matches!(value, Value::Null) {
        return Checked::Keep(value.clone());
    }
    if matches!(value, Value::Ast(_)) {
        return Checked::Keep(value.clone());
    }
    if let Value::Element(element) = value {
        if validate_element_position(element, schema) {
            push_validation_issue(
                ctx,
                component,
                path,
                ValidationIssue::TypeMismatch {
                    expected: schema
                        .get("type")
                        .and_then(Json::as_str)
                        .unwrap_or("a literal value")
                        .to_string(),
                    actual: format!("component \"{}\"", element.type_name),
                },
            );
            return Checked::Invalid;
        }
        return Checked::Keep(value.clone());
    }
    if is_composite_schema(schema) {
        if !is_only_component_slot(schema, ctx) {
            return Checked::Keep(value.clone());
        }
        let expected = slot_ref_names(schema)
            .into_iter()
            .map(|n| n.unwrap_or_default())
            .collect::<Vec<_>>()
            .join(" | ");
        let actual = match value {
            Value::Array(_) => "array".to_string(),
            Value::Object(_) => "plain object".to_string(),
            other => js_type_of(other).to_string(),
        };
        push_validation_issue(
            ctx,
            component,
            path,
            ValidationIssue::TypeMismatch { expected, actual },
        );
        return Checked::Invalid;
    }

    match schema.get("type").and_then(Json::as_str) {
        Some("object") => validate_object_value(value, schema, component, path, ctx),
        Some("array") => validate_array_value(value, schema, component, path, ctx),
        _ => {
            if validate_leaf_value(value, schema, component, path, ctx) {
                Checked::Invalid
            } else {
                Checked::Keep(value.clone())
            }
        }
    }
}

fn validate_object_value(
    value: &Value,
    schema: &Json,
    component: &str,
    path: &str,
    ctx: &mut MaterializeCtx,
) -> Checked {
    let Value::Object(obj) = value else {
        push_validation_issue(
            ctx,
            component,
            path,
            ValidationIssue::TypeMismatch {
                expected: "object".to_string(),
                actual: js_type_of(value).to_string(),
            },
        );
        return Checked::Invalid;
    };
    let Some(s) = schema.as_object() else {
        return Checked::Keep(value.clone());
    };
    let props = s
        .get("properties")
        .and_then(Json::as_object)
        .cloned()
        .unwrap_or_default();
    let required: Vec<String> = s
        .get("required")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut out: Option<Vec<(String, Value)>> = None;
    let mut invalid = false;

    if !ctx.partial {
        for key in &required {
            let present = obj.iter().any(|(k, _)| k == key);
            let key_schema = props
                .get(key)
                .cloned()
                .or_else(|| s.get("additionalProperties").cloned())
                .unwrap_or(Json::Null);
            let current = obj.iter().find(|(k, _)| k == key).map(|(_, v)| v);
            if present && current == Some(&Value::Null) && allows_null(&key_schema) {
                continue;
            }
            if !present || matches!(current, Some(Value::Null)) {
                if let Some(fallback) = get_schema_default_value(&key_schema) {
                    let target = out.get_or_insert_with(|| obj.clone());
                    set_key(target, key, crate::value::from_json(&fallback));
                    continue;
                }
                push_validation_issue(
                    ctx,
                    component,
                    &format!("{path}/{key}"),
                    if present {
                        ValidationIssue::NullRequired { signature: None }
                    } else {
                        ValidationIssue::MissingRequired { signature: None }
                    },
                );
                invalid = true;
            }
        }
    }

    for (key, sub_schema) in &props {
        let Some((_, current)) = obj.iter().find(|(k, _)| k == key) else {
            continue;
        };
        let next = validate_schema_value(
            current,
            sub_schema,
            component,
            &format!("{path}/{key}"),
            ctx,
        );
        let next = match next {
            Checked::Invalid => {
                match resolve_invalid_value(
                    required.iter().any(|r| r == key),
                    get_schema_default_value(sub_schema).as_ref(),
                ) {
                    Checked::Invalid => {
                        invalid = true;
                        continue;
                    }
                    other => other,
                }
            }
            other => other,
        };
        match next {
            Checked::Keep(v) if &v == current => {}
            Checked::Keep(v) => {
                let target = out.get_or_insert_with(|| obj.clone());
                set_key(target, key, v);
            }
            Checked::Omit => {
                let target = out.get_or_insert_with(|| obj.clone());
                target.retain(|(k, _)| k != key);
            }
            Checked::Invalid => unreachable!(),
        }
    }

    if invalid {
        Checked::Invalid
    } else {
        Checked::Keep(out.map(Value::Object).unwrap_or_else(|| value.clone()))
    }
}

fn validate_array_value(
    value: &Value,
    schema: &Json,
    component: &str,
    path: &str,
    ctx: &mut MaterializeCtx,
) -> Checked {
    let Value::Array(items) = value else {
        push_validation_issue(
            ctx,
            component,
            path,
            ValidationIssue::TypeMismatch {
                expected: "array".to_string(),
                actual: js_type_of(value).to_string(),
            },
        );
        return Checked::Invalid;
    };
    let Some(s) = schema.as_object() else {
        return Checked::Keep(value.clone());
    };
    let Some(items_schema) = s.get("items") else {
        return Checked::Keep(value.clone());
    };
    if !items_schema.is_object() {
        return Checked::Keep(value.clone());
    }
    let mut out: Option<Vec<Value>> = None;
    for (i, item) in items.iter().enumerate() {
        let next =
            validate_schema_value(item, items_schema, component, &format!("{path}/{i}"), ctx);
        let changed = match &next {
            Checked::Keep(v) => v != item,
            _ => true,
        };
        if changed && out.is_none() {
            out = Some(items[..i].to_vec());
        }
        if let Some(out) = &mut out {
            match next {
                Checked::Keep(v) => out.push(v),
                Checked::Invalid | Checked::Omit => {}
            }
        }
    }
    Checked::Keep(out.map(Value::Array).unwrap_or_else(|| value.clone()))
}

fn validate_leaf_value(
    value: &Value,
    schema: &Json,
    component: &str,
    path: &str,
    ctx: &mut MaterializeCtx,
) -> bool {
    let leaf = get_scalar_type_info(schema);
    if leaf.expected_type.is_none() && leaf.enum_values.is_none() {
        return false;
    }
    if leaf.enum_values.is_some() && ctx.partial {
        return false;
    }
    if let Some((expected, actual)) = check_type_mismatch(value, &leaf) {
        push_validation_issue(
            ctx,
            component,
            path,
            ValidationIssue::TypeMismatch { expected, actual },
        );
        return true;
    }
    false
}
