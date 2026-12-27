//! A2UI v1.0 projection core.
//!
//! Derived from the genui AST (there is no second parser and no A2UI client):
//! evaluated elements are projected to A2UI components, agent-to-renderer
//! envelopes (`createSurface`, `updateComponents`, `updateDataModel`,
//! `deleteSurface`) are emitted, and renderer-to-agent action envelopes are
//! parsed and dispatched into the genui action runtime. The JSON shapes follow
//! `old/a2ui/specification/v1_0/json/`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value as Json, json};

use crate::materialize::to_literal_ast;
use crate::runtime::GenUiRuntime;
use crate::types::{ActionPlan, ActionStep, ElementNode};
use crate::value::Value;

/// The A2UI protocol version this module emits.
pub const A2UI_VERSION: &str = "1.0";

/// An A2UI projection error.
#[derive(Clone, Debug, PartialEq)]
pub enum A2uiError {
    /// A required field is absent.
    MissingField(String),
    /// The envelope is not a known A2UI message.
    UnknownEnvelope,
    /// The envelope is malformed.
    BadEnvelope(String),
    /// The message names a different surface.
    SurfaceMismatch {
        /// The surface expected.
        expected: String,
        /// The surface named.
        got: String,
    },
    /// The version is not 1.0.
    UnsupportedVersion(String),
    /// A component id is not a valid A2UI ComponentId.
    InvalidComponentId(String),
}

impl std::fmt::Display for A2uiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            A2uiError::MissingField(field) => write!(f, "missing A2UI field \"{field}\""),
            A2uiError::UnknownEnvelope => write!(f, "not an A2UI v1.0 message"),
            A2uiError::BadEnvelope(reason) => write!(f, "malformed A2UI message: {reason}"),
            A2uiError::SurfaceMismatch { expected, got } => {
                write!(f, "A2UI surface mismatch: expected {expected}, got {got}")
            }
            A2uiError::UnsupportedVersion(v) => write!(f, "unsupported A2UI version \"{v}\""),
            A2uiError::InvalidComponentId(id) => write!(f, "invalid A2UI component id \"{id}\""),
        }
    }
}

impl std::error::Error for A2uiError {}

// ─────────────────────────────────────────────────────────────────────────────
// Envelopes (agent -> renderer)
// ─────────────────────────────────────────────────────────────────────────────

/// `createSurface`: create a surface, optionally with inline data model.
pub fn create_surface(surface_id: &str, catalog_id: &str, data_model: Option<&Json>) -> Json {
    let mut body = Map::new();
    body.insert("surfaceId".into(), json!(surface_id));
    body.insert("catalogId".into(), json!(catalog_id));
    if let Some(model) = data_model {
        body.insert("dataModel".into(), model.clone());
    }
    json!({ "version": A2UI_VERSION, "createSurface": Json::Object(body) })
}

/// `updateComponents`: replace the component list of a surface.
pub fn update_components(surface_id: &str, components: &[Json]) -> Json {
    json!({
        "version": A2UI_VERSION,
        "updateComponents": { "surfaceId": surface_id, "components": components },
    })
}

/// `updateDataModel`: write (or, with a null value, delete) a data-model path.
pub fn update_data_model(surface_id: &str, path: Option<&str>, value: Json) -> Json {
    let mut body = Map::new();
    body.insert("surfaceId".into(), json!(surface_id));
    if let Some(path) = path {
        body.insert("path".into(), json!(path));
    }
    body.insert("value".into(), value);
    json!({ "version": A2UI_VERSION, "updateDataModel": Json::Object(body) })
}

/// `deleteSurface`.
pub fn delete_surface(surface_id: &str) -> Json {
    json!({
        "version": A2UI_VERSION,
        "deleteSurface": { "surfaceId": surface_id },
    })
}

// ─────────────────────────────────────────────────────────────────────────────
// Projection (genui element -> A2UI components)
// ─────────────────────────────────────────────────────────────────────────────

/// Options for projecting a program.
#[derive(Clone, Debug)]
pub struct ProjectionOptions {
    /// Surface to project into.
    pub surface_id: String,
    /// Catalog id.
    pub catalog_id: String,
    /// Initial data model (state mirrored for `@path` bindings).
    pub data_model: Json,
}

impl Default for ProjectionOptions {
    fn default() -> Self {
        ProjectionOptions {
            surface_id: "main".to_string(),
            catalog_id: "cvkg:genui".to_string(),
            data_model: Json::Object(Map::new()),
        }
    }
}

/// The result of projecting a program: the component list, component ids by
/// statement name, and the envelopes to send.
#[derive(Clone, Debug)]
pub struct Projection {
    /// `updateComponents` component list, root first.
    pub components: Vec<Json>,
    /// Component id for each statement name.
    pub ids: BTreeMap<String, String>,
    /// `createSurface`, `updateComponents`, `updateDataModel` envelopes.
    pub envelopes: Vec<Json>,
}

/// Project an evaluated element tree into A2UI envelopes.
pub fn project_program(root: &ElementNode, options: &ProjectionOptions) -> Projection {
    let mut assigner = IdAssigner::default();
    assigner.used.insert("root".to_string());
    let mut components: Vec<Json> = Vec::new();
    project_into(root, "root", &mut assigner, &mut components);
    let ids = assigner.by_statement.clone();
    let envelopes = vec![
        create_surface(
            &options.surface_id,
            &options.catalog_id,
            Some(&options.data_model),
        ),
        update_components(&options.surface_id, &components),
        update_data_model(&options.surface_id, Some("/"), options.data_model.clone()),
    ];
    Projection {
        components,
        ids,
        envelopes,
    }
}

#[derive(Default)]
struct IdAssigner {
    used: BTreeSet<String>,
    by_statement: BTreeMap<String, String>,
    inline: usize,
}

impl IdAssigner {
    fn assign(&mut self, statement: Option<&str>) -> String {
        let base = match statement {
            Some(name) => sanitize_id(name),
            None => {
                self.inline += 1;
                format!("c{}", self.inline)
            }
        };
        let mut candidate = base.clone();
        let mut n = 1usize;
        while self.used.contains(&candidate) {
            candidate = format!("{base}_{n}");
            n += 1;
        }
        self.used.insert(candidate.clone());
        if let Some(name) = statement {
            self.by_statement
                .insert(name.to_string(), candidate.clone());
        }
        candidate
    }
}

/// Map a statement or component name to an A2UI ComponentId.
fn sanitize_id(raw: &str) -> String {
    let mut out = String::new();
    for (i, c) in raw.chars().enumerate() {
        if c.is_ascii_alphanumeric() || c == '_' {
            if i == 0 && c.is_ascii_digit() {
                out.push('c');
            }
            out.push(c);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() {
        out.push_str("c0");
    }
    out
}

fn project_into(
    element: &ElementNode,
    id: &str,
    assigner: &mut IdAssigner,
    components: &mut Vec<Json>,
) {
    let slot = components.len();
    components.push(Json::Null);
    let mut obj = Map::new();
    obj.insert("id".into(), json!(id));
    obj.insert("component".into(), json!(element.type_name));
    for (key, value) in &element.props {
        obj.insert(key.clone(), project_value(value, assigner, components));
    }
    components[slot] = Json::Object(obj);
}

fn project_value(value: &Value, assigner: &mut IdAssigner, components: &mut Vec<Json>) -> Json {
    match value {
        Value::Element(element) => {
            let id = assigner.assign(element.statement_id.as_deref());
            project_into(element, &id, assigner, components);
            json!(id)
        }
        Value::Array(items) => Json::Array(
            items
                .iter()
                .map(|i| project_value(i, assigner, components))
                .collect(),
        ),
        Value::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), project_value(v, assigner, components)))
                .collect(),
        ),
        Value::Binding { target, .. } => {
            json!({ "@path": format!("/state/{}", target.trim_start_matches('$')) })
        }
        Value::Action(plan) => project_action(plan),
        Value::Ast(node) => json!({ "expr": node.to_json() }),
        other => crate::value::to_json(other),
    }
}

/// Project an action plan to an A2UI `event` object.
pub fn project_action(plan: &ActionPlan) -> Json {
    if plan.steps.len() == 1 {
        return project_step(&plan.steps[0]);
    }
    let steps: Vec<Json> = plan.steps.iter().map(project_step).collect();
    json!({ "event": { "name": "Action", "context": { "steps": steps } } })
}

fn project_step(step: &ActionStep) -> Json {
    match step {
        ActionStep::ContinueConversation { message, context } => {
            let mut ctx = Map::new();
            ctx.insert("message".into(), json!(message));
            if let Some(context) = context {
                ctx.insert("context".into(), crate::value::to_json(context));
            }
            json!({ "event": { "name": "ToAssistant", "context": Json::Object(ctx) } })
        }
        ActionStep::OpenUrl { url } => {
            json!({ "event": { "name": "OpenUrl", "context": { "url": url } } })
        }
        ActionStep::Run { statement_id, .. } => {
            json!({ "event": { "name": "Run", "context": { "statementId": statement_id } } })
        }
        ActionStep::Set { target, .. } => {
            json!({ "event": { "name": "Set", "context": { "target": target } } })
        }
        ActionStep::Reset { targets } => {
            json!({ "event": { "name": "Reset", "context": { "targets": targets } } })
        }
        ActionStep::Custom { name, params } => {
            let context: Map<String, Json> = params
                .iter()
                .map(|(k, v)| (k.clone(), crate::value::to_json(v)))
                .collect();
            json!({ "event": { "name": name, "context": Json::Object(context) } })
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Renderer state
// ─────────────────────────────────────────────────────────────────────────────

/// One A2UI surface as a renderer holds it.
#[derive(Clone, Debug, Default)]
pub struct A2uiSurface {
    /// Surface id.
    pub surface_id: String,
    /// Catalog id.
    pub catalog_id: String,
    /// The data model (a JSON object).
    pub data_model: Json,
    /// The latest component list.
    pub components: Vec<Json>,
}

/// What an agent message changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceChange {
    /// A surface was created.
    Created(String),
    /// Components changed.
    Components(String),
    /// The data model changed.
    DataModel(String),
    /// A surface was deleted.
    Deleted(String),
    /// Nothing changed.
    None,
}

/// Minimal A2UI renderer: surfaces by id, data model updates and actions.
#[derive(Clone, Debug, Default)]
pub struct A2uiRenderer {
    /// Live surfaces.
    pub surfaces: BTreeMap<String, A2uiSurface>,
}

impl A2uiRenderer {
    /// A renderer with no surfaces.
    pub fn new() -> Self {
        Self::default()
    }

    /// Apply one agent-to-renderer message.
    pub fn apply(&mut self, message: &Json) -> Result<SurfaceChange, A2uiError> {
        check_version(message)?;
        if let Some(body) = message.get("createSurface") {
            let surface_id = required_str(body, "surfaceId")?;
            let catalog_id = body
                .get("catalogId")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            if self.surfaces.contains_key(surface_id) {
                return Err(A2uiError::BadEnvelope(format!(
                    "surface \"{surface_id}\" is already active"
                )));
            }
            let data_model = body
                .get("dataModel")
                .cloned()
                .unwrap_or_else(|| Json::Object(Map::new()));
            let components = body
                .get("components")
                .and_then(Json::as_array)
                .cloned()
                .unwrap_or_default();
            self.surfaces.insert(
                surface_id.to_string(),
                A2uiSurface {
                    surface_id: surface_id.to_string(),
                    catalog_id,
                    data_model,
                    components,
                },
            );
            return Ok(SurfaceChange::Created(surface_id.to_string()));
        }
        if let Some(body) = message.get("updateComponents") {
            let surface_id = required_str(body, "surfaceId")?;
            let components = body
                .get("components")
                .and_then(Json::as_array)
                .cloned()
                .ok_or_else(|| A2uiError::MissingField("updateComponents.components".into()))?;
            let surface = self.surface_mut(surface_id)?;
            surface.components = components;
            return Ok(SurfaceChange::Components(surface_id.to_string()));
        }
        if let Some(body) = message.get("updateDataModel") {
            let surface_id = required_str(body, "surfaceId")?;
            let value = body
                .get("value")
                .cloned()
                .ok_or_else(|| A2uiError::MissingField("updateDataModel.value".into()))?;
            let path = body.get("path").and_then(Json::as_str).unwrap_or("/");
            let surface = self.surface_mut(surface_id)?;
            pointer_set(&mut surface.data_model, path, value);
            return Ok(SurfaceChange::DataModel(surface_id.to_string()));
        }
        if let Some(body) = message.get("deleteSurface") {
            let surface_id = required_str(body, "surfaceId")?;
            if self.surfaces.remove(surface_id).is_none() {
                return Ok(SurfaceChange::None);
            }
            return Ok(SurfaceChange::Deleted(surface_id.to_string()));
        }
        Ok(SurfaceChange::None)
    }

    fn surface_mut(&mut self, surface_id: &str) -> Result<&mut A2uiSurface, A2uiError> {
        self.surfaces
            .get_mut(surface_id)
            .ok_or_else(|| A2uiError::SurfaceMismatch {
                expected: surface_id.to_string(),
                got: "<unknown>".to_string(),
            })
    }

    /// Build a renderer-to-agent action envelope for a component event.
    pub fn action_message(
        &self,
        surface_id: &str,
        source_component_id: &str,
        name: &str,
        user_message: Option<&str>,
        context: Json,
        timestamp: &str,
    ) -> Json {
        let mut action = Map::new();
        action.insert("name".into(), json!(name));
        if let Some(message) = user_message {
            action.insert("userMessage".into(), json!(message));
        }
        action.insert("surfaceId".into(), json!(surface_id));
        action.insert("sourceComponentId".into(), json!(source_component_id));
        action.insert("timestamp".into(), json!(timestamp));
        action.insert("context".into(), context);
        json!({ "version": A2UI_VERSION, "action": Json::Object(action) })
    }
}

fn check_version(message: &Json) -> Result<(), A2uiError> {
    match message.get("version").and_then(Json::as_str) {
        Some(A2UI_VERSION) => Ok(()),
        Some(other) => Err(A2uiError::UnsupportedVersion(other.to_string())),
        None => Err(A2uiError::MissingField("version".into())),
    }
}

fn required_str<'a>(body: &'a Json, field: &str) -> Result<&'a str, A2uiError> {
    body.get(field)
        .and_then(Json::as_str)
        .ok_or_else(|| A2uiError::MissingField(field.to_string()))
}

// ─────────────────────────────────────────────────────────────────────────────
// JSON Pointer (RFC 6901)
// ─────────────────────────────────────────────────────────────────────────────

fn pointer_tokens(path: &str) -> Vec<String> {
    if path.is_empty() || path == "/" {
        return Vec::new();
    }
    path.trim_start_matches('/')
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// Read a JSON Pointer path.
pub fn pointer_get<'a>(root: &'a Json, path: &str) -> Option<&'a Json> {
    let mut current = root;
    for token in pointer_tokens(path) {
        current = match current {
            Json::Object(map) => map.get(&token)?,
            Json::Array(items) => items.get(token.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(current)
}

/// Write a JSON Pointer path, creating intermediate objects. A null value
/// deletes the key. Returns true when the document changed.
pub fn pointer_set(root: &mut Json, path: &str, value: Json) -> bool {
    let tokens = pointer_tokens(path);
    if tokens.is_empty() {
        if value.is_null() {
            return false;
        }
        *root = value;
        return true;
    }
    let mut current = root;
    for token in &tokens[..tokens.len() - 1] {
        if !current.is_object() {
            *current = Json::Object(Map::new());
        }
        let Some(map) = current.as_object_mut() else {
            return false;
        };
        current = map
            .entry(token.clone())
            .or_insert_with(|| Json::Object(Map::new()));
    }
    let last = &tokens[tokens.len() - 1];
    if !current.is_object() {
        *current = Json::Object(Map::new());
    }
    let Some(map) = current.as_object_mut() else {
        return false;
    };
    if value.is_null() {
        return map.remove(last).is_some();
    }
    map.insert(last.clone(), value);
    true
}

// ─────────────────────────────────────────────────────────────────────────────
// Renderer -> agent events
// ─────────────────────────────────────────────────────────────────────────────

/// A parsed renderer-to-agent action.
#[derive(Clone, Debug, PartialEq)]
pub struct RendererAction {
    /// Action name.
    pub name: String,
    /// Optional human-readable message.
    pub user_message: Option<String>,
    /// Surface the event came from.
    pub surface_id: String,
    /// Component that triggered it.
    pub source_component_id: String,
    /// Optional catalog override.
    pub catalog_id: Option<String>,
    /// ISO 8601 timestamp.
    pub timestamp: String,
    /// Resolved event context.
    pub context: BTreeMap<String, Json>,
}

/// A parsed renderer-to-agent message.
#[derive(Clone, Debug, PartialEq)]
pub enum RendererEvent {
    /// A user action.
    Action(RendererAction),
    /// A renderer asks the agent to run a function.
    CallAgentFunction {
        /// Surface id.
        surface_id: String,
        /// Call id to copy into the response.
        function_call_id: String,
        /// The resolved function call.
        call_function: Json,
    },
    /// The result of a function the agent called.
    RendererFunctionResponse(Json),
    /// A renderer-side error.
    Error(Json),
}

/// Parse a renderer-to-agent message.
pub fn parse_renderer_message(message: &Json) -> Result<RendererEvent, A2uiError> {
    check_version(message)?;
    if let Some(action) = message.get("action") {
        if let Some(metadata) = action.get("metadata") {
            check_metadata(metadata)?;
        }
        let context = action
            .get("context")
            .and_then(Json::as_object)
            .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        return Ok(RendererEvent::Action(RendererAction {
            name: required_str(action, "name")?.to_string(),
            user_message: action
                .get("userMessage")
                .and_then(Json::as_str)
                .map(str::to_string),
            surface_id: required_str(action, "surfaceId")?.to_string(),
            source_component_id: required_str(action, "sourceComponentId")?.to_string(),
            catalog_id: action
                .get("catalogId")
                .and_then(Json::as_str)
                .map(str::to_string),
            timestamp: required_str(action, "timestamp")?.to_string(),
            context,
        }));
    }
    if let Some(call) = message.get("callAgentFunction") {
        return Ok(RendererEvent::CallAgentFunction {
            surface_id: required_str(call, "surfaceId")?.to_string(),
            function_call_id: required_str(call, "functionCallId")?.to_string(),
            call_function: call.get("callFunction").cloned().unwrap_or(Json::Null),
        });
    }
    if let Some(response) = message.get("rendererFunctionResponse") {
        return Ok(RendererEvent::RendererFunctionResponse(response.clone()));
    }
    if let Some(error) = message.get("error") {
        // The error envelope is a oneOf: exactly one of surfaceId or functionCallId.
        let has_surface = error.get("surfaceId").is_some();
        let has_call = error.get("functionCallId").is_some();
        if has_surface == has_call {
            return Err(A2uiError::BadEnvelope(
                "error needs exactly one of surfaceId or functionCallId".to_string(),
            ));
        }
        if !error.get("code").map(Json::is_string).unwrap_or(false) {
            return Err(A2uiError::MissingField("error.code".into()));
        }
        if !error.get("message").map(Json::is_string).unwrap_or(false) {
            return Err(A2uiError::MissingField("error.message".into()));
        }
        return Ok(RendererEvent::Error(error.clone()));
    }
    Err(A2uiError::UnknownEnvelope)
}

/// `metadata` may hold only `extensions`, whose keys are Unicode identifiers.
fn check_metadata(metadata: &Json) -> Result<(), A2uiError> {
    let Some(map) = metadata.as_object() else {
        return Err(A2uiError::BadEnvelope("metadata must be an object".into()));
    };
    for key in map.keys() {
        if key != "extensions" {
            return Err(A2uiError::BadEnvelope(format!(
                "unrecognized metadata property \"{key}\""
            )));
        }
    }
    if let Some(extensions) = map.get("extensions").and_then(Json::as_object) {
        for key in extensions.keys() {
            if !is_identifier(key) {
                return Err(A2uiError::BadEnvelope(format!(
                    "extension key \"{key}\" is not a Unicode identifier"
                )));
            }
        }
    }
    Ok(())
}

/// UAX #31 identifier approximation: a letter or `_`, then letters, digits or `_`.
fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

/// Dispatch a renderer action into the genui action runtime. Returns true
/// when an action ran.
pub fn dispatch_action(runtime: &mut GenUiRuntime, action: &RendererAction) -> bool {
    let plan = if runtime.has_action(&action.name) {
        let params: Vec<(String, Value)> = runtime
            .action_params(&action.name)
            .into_iter()
            .map(|name| {
                (
                    name.clone(),
                    action
                        .context
                        .get(&name)
                        .map(crate::value::from_json)
                        .unwrap_or(Value::Null),
                )
            })
            .collect();
        ActionPlan::one(ActionStep::Custom {
            name: action.name.clone(),
            params,
        })
    } else {
        match action.name.as_str() {
            "ToAssistant" => ActionPlan::one(ActionStep::ContinueConversation {
                message: action
                    .user_message
                    .clone()
                    .unwrap_or_else(|| action.name.clone()),
                context: action
                    .context
                    .get("context")
                    .cloned()
                    .map(|c| crate::value::from_json(&c)),
            }),
            "OpenUrl" => match action.context.get("url").and_then(Json::as_str) {
                Some(url) => ActionPlan::one(ActionStep::OpenUrl {
                    url: url.to_string(),
                }),
                None => return false,
            },
            "Set" => match (
                action.context.get("target").and_then(Json::as_str),
                action.context.get("value"),
            ) {
                (Some(target), Some(value)) => ActionPlan::one(ActionStep::Set {
                    target: target.to_string(),
                    value: to_literal_ast(&crate::value::from_json(value)),
                }),
                _ => return false,
            },
            "Reset" => {
                let targets: Vec<String> = action
                    .context
                    .get("targets")
                    .and_then(Json::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Json::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                if targets.is_empty() {
                    return false;
                }
                ActionPlan::one(ActionStep::Reset { targets })
            }
            "Run" => match action.context.get("statementId").and_then(Json::as_str) {
                Some(id) => match runtime.statement_ref_type(id) {
                    Some(ref_type) => ActionPlan::one(ActionStep::Run {
                        statement_id: id.to_string(),
                        ref_type,
                    }),
                    None => return false,
                },
                None => return false,
            },
            _ => return false,
        }
    };
    runtime.run_external_plan(plan);
    true
}
