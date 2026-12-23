//! The program runtime: parse, state initialization, query/mutation sync,
//! tree evaluation and interaction dispatch (typing into fields, clicking
//! buttons, running action plans). Rendering stays a host concern.

use std::collections::{BTreeMap, BTreeSet};

use crate::evaluator::{
    ActionRegistry, EvalOptions, EvaluationContext, FunctionRegistry, RuntimeFunction, evaluate,
    evaluate_root, unwrap_field_value,
};
use crate::library::{GenUiLibrary, ParamMap};
use crate::parser::{StreamParser, parse};
use crate::query::{GenUiToolRegistry, MutationResult, QueryManager};
use crate::types::{ActionEvent, ActionPlan, ActionStep, ElementNode, GenUiError, ParseResult};
use crate::value::{Value, js_string, to_json};

/// Static configuration for a runtime: the compiled library, bindable props,
/// host functions and action schemas.
#[derive(Clone, Default)]
pub struct GenUiRuntimeConfig {
    /// Compiled library parameter map.
    pub param_map: ParamMap,
    /// Root component name for the fallback entry.
    pub root_name: Option<String>,
    /// Bindable props per component.
    pub reactive_props: BTreeMap<String, BTreeSet<String>>,
    /// Host function implementations.
    pub functions: FunctionRegistry,
    /// Custom action params schemas.
    pub actions: ActionRegistry,
}

impl GenUiRuntimeConfig {
    /// Build from a declared library, deriving bindable props from its
    /// signatures and custom action schemas from its JSON schema.
    pub fn from_library(library: &GenUiLibrary) -> Self {
        let mut reactive: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for component in &library.components {
            if let Some(signature) = &component.signature {
                let bindable = crate::library::binding_prop_names(signature);
                if !bindable.is_empty() {
                    reactive.insert(component.name.clone(), bindable);
                }
            }
        }
        let schema = library.to_json_schema();
        let actions = schema
            .get("actions")
            .and_then(serde_json::Value::as_object)
            .map(|o| {
                o.iter()
                    .map(|(k, v)| {
                        (
                            k.clone(),
                            v.get("params").cloned().unwrap_or(serde_json::Value::Null),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        GenUiRuntimeConfig {
            param_map: library.compile(),
            root_name: library.root.clone(),
            reactive_props: reactive,
            functions: FunctionRegistry::new(),
            actions,
        }
    }

    /// Register a host function.
    pub fn with_function(mut self, name: impl Into<String>, function: RuntimeFunction) -> Self {
        self.functions.insert(name.into(), function);
        self
    }
}

/// One live generative-UI program.
pub struct GenUiRuntime {
    config: GenUiRuntimeConfig,
    tools: GenUiToolRegistry,
    state: crate::state::GenUiState,
    queries: QueryManager,
    result: ParseResult,
    root: Option<ElementNode>,
    events: Vec<ActionEvent>,
    runtime_errors: Vec<GenUiError>,
    stream: Option<StreamParser>,
}

impl GenUiRuntime {
    /// Create a runtime; call [`GenUiRuntime::load`] to parse and evaluate.
    pub fn new(config: GenUiRuntimeConfig, tools: GenUiToolRegistry) -> Self {
        GenUiRuntime {
            config,
            tools,
            state: crate::state::GenUiState::new(),
            queries: QueryManager::new(),
            result: ParseResult::default(),
            root: None,
            events: Vec::new(),
            runtime_errors: Vec::new(),
            stream: None,
        }
    }

    /// The state store.
    pub fn state(&self) -> &crate::state::GenUiState {
        &self.state
    }

    /// The state store, for host writes.
    pub fn state_mut(&mut self) -> &mut crate::state::GenUiState {
        &mut self.state
    }

    /// The tool registry.
    pub fn tools_mut(&mut self) -> &mut GenUiToolRegistry {
        &mut self.tools
    }

    /// The query manager.
    pub fn queries(&self) -> &QueryManager {
        &self.queries
    }

    /// The latest parse result.
    pub fn parse_result(&self) -> &ParseResult {
        &self.result
    }

    /// The evaluated root, if one rendered.
    pub fn root(&self) -> Option<&ElementNode> {
        self.root.as_ref()
    }

    /// Runtime errors from the last evaluation.
    pub fn runtime_errors(&self) -> &[GenUiError] {
        &self.runtime_errors
    }

    /// Parse and evaluate a complete program.
    pub fn load(&mut self, program: &str) {
        self.result = parse(
            program,
            &self.config.param_map,
            self.config.root_name.as_deref(),
        );
        self.stream = None;
        self.apply(false);
    }

    /// Push a stream chunk; on the final chunk pass `complete`.
    pub fn push(&mut self, chunk: &str, complete: bool) {
        let parser = self.stream.get_or_insert_with(|| {
            StreamParser::new(self.config.param_map.clone(), self.config.root_name.clone())
        });
        self.result = parser.push(chunk, complete);
        self.apply(!complete);
    }

    /// Initialize state and (once the stream is complete) sync queries and
    /// mutations, then evaluate the tree.
    fn apply(&mut self, streaming: bool) {
        self.state
            .initialize(&self.result.state_declarations, &BTreeMap::new());
        if !streaming {
            self.sync_queries();
            self.sync_mutations();
        }
        self.evaluate_tree();
    }

    fn eval_context(&self) -> RuntimeEval {
        let mut refs: BTreeMap<String, Value> = BTreeMap::new();
        for query in &self.result.query_statements {
            refs.insert(
                query.statement_id.clone(),
                self.queries.get_result(&query.statement_id),
            );
        }
        for mutation in &self.result.mutation_statements {
            let value = self
                .queries
                .get_mutation_result(&mutation.statement_id)
                .unwrap_or_else(idle_mutation)
                .to_value();
            refs.insert(mutation.statement_id.clone(), value);
        }
        RuntimeEval {
            state: self.state.snapshot(),
            refs,
            functions: self.config.functions.clone(),
            actions: self.config.actions.clone(),
            extra_scope: None,
            errors: Vec::new(),
        }
    }

    fn eval_options(&self) -> EvalOptions<'_> {
        EvalOptions {
            schema_ctx: true,
            reactive_props: Some(&self.config.reactive_props),
        }
    }

    fn sync_queries(&mut self) {
        let statements = self.result.query_statements.clone();
        let mut ctx = self.eval_context();
        self.queries
            .evaluate_statements(&statements, &mut ctx, &mut self.tools);
        self.collect_errors(ctx.errors);
        // A query that reads another's result re-evaluates once that result
        // arrives, with a fresh context so its arguments see the new data.
        for _ in 0..=statements.len() {
            let stale = self.queries.stale_readers(&statements);
            if stale.is_empty() {
                break;
            }
            let mut ctx = self.eval_context();
            self.queries
                .evaluate_subset(&stale, &mut ctx, &mut self.tools);
            self.collect_errors(ctx.errors);
        }
    }

    fn sync_mutations(&mut self) {
        let mut ctx = self.eval_context();
        let nodes: Vec<(String, String)> = self
            .result
            .mutation_statements
            .iter()
            .map(|mutation| {
                let tool = mutation
                    .tool_ast
                    .as_ref()
                    .map(|ast| js_string(&evaluate(ast, &mut ctx, EvalOptions::default())))
                    .unwrap_or_default();
                (mutation.statement_id.clone(), tool)
            })
            .collect();
        self.collect_errors(ctx.errors);
        self.queries.register_mutations(&nodes);
    }

    fn evaluate_tree(&mut self) {
        let mut ctx = self.eval_context();
        let opts = self.eval_options();
        let mut errors: Vec<GenUiError> = Vec::new();
        self.root = evaluate_root(&self.result, &mut ctx, opts, &mut errors);
        errors.extend(ctx.errors.iter().map(|m| runtime_error(m)));
        self.runtime_errors = errors;
    }

    fn collect_errors(&mut self, errors: Vec<String>) {
        self.runtime_errors
            .extend(errors.iter().map(|m| runtime_error(m)));
    }

    /// Write a field value: page-level without a form, nested under the form name otherwise.
    pub fn set_field(
        &mut self,
        form_name: Option<&str>,
        component_type: Option<&str>,
        name: &str,
        value: Value,
    ) {
        let wrapped = Value::Object(vec![
            ("value".to_string(), value),
            (
                "componentType".to_string(),
                component_type
                    .map(|t| Value::String(t.to_string()))
                    .unwrap_or(Value::Null),
            ),
        ]);
        match form_name {
            None => {
                self.state.write(name, wrapped);
            }
            Some(form) => {
                let raw = self.state.read(form);
                let mut entries = match raw {
                    Value::Object(entries) => entries,
                    _ => Vec::new(),
                };
                if let Some(slot) = entries.iter_mut().find(|(k, _)| k == name) {
                    slot.1 = wrapped;
                } else {
                    entries.push((name.to_string(), wrapped));
                }
                self.state.write(form, Value::Object(entries));
            }
        }
        self.on_state_changed();
    }

    /// Type text into the component with this statement id, as an Input or
    /// Select would. Returns false when it does not render.
    pub fn type_into(&mut self, statement_id: &str, text: &str) -> bool {
        self.set_component_value(statement_id, Value::String(text.to_string()))
    }

    /// Write a value into a component's bindable prop: a `$variable` binding
    /// writes the state, any other field writes `{value, componentType}` into
    /// the nearest form (or the page level). Returns false when it does not
    /// render.
    pub fn set_component_value(&mut self, statement_id: &str, value: Value) -> bool {
        let Some(found) = self.find(statement_id) else {
            return false;
        };
        let element = found.element.clone();
        let form_name = found.form_name.clone();
        let name = element.prop("name").map(js_string).unwrap_or_default();
        let prop = element.prop("value").cloned().unwrap_or(Value::Null);
        match prop {
            Value::Binding { target, expr } => {
                let mut ctx = self.eval_context();
                ctx.extra_scope = Some(BTreeMap::from([("$value".to_string(), value)]));
                let next = evaluate(&expr, &mut ctx, EvalOptions::default());
                self.collect_errors(ctx.errors);
                self.state.write(&target, next);
                self.on_state_changed();
                true
            }
            _ => {
                let component_type = element.type_name.to_lowercase();
                self.set_field(form_name.as_deref(), Some(&component_type), &name, value);
                true
            }
        }
    }

    /// Click the Button with this statement id. Returns false when it does
    /// not render.
    pub fn click(&mut self, statement_id: &str) -> bool {
        let Some(found) = self.find(statement_id) else {
            return false;
        };
        let element = found.element.clone();
        let form_name = found.form_name.clone();
        let label = element.prop("label").map(js_string).unwrap_or_default();
        let action = element.prop("action").cloned();
        self.trigger_action(&label, form_name.as_deref(), action);
        true
    }

    /// Dispatch an action the way a component does: a plan runs in order, a
    /// missing action sends the label, and a plain list is data, not a plan.
    pub fn trigger_action(&mut self, label: &str, form_name: Option<&str>, action: Option<Value>) {
        match action {
            Some(Value::Action(plan)) => self.run_plan(&plan, form_name),
            Some(other) => {
                // Legacy `{type, params}` action objects (and plain action lists).
                let action_type = other
                    .get("type")
                    .map(js_string)
                    .unwrap_or_else(|| "continue_conversation".to_string());
                if self.config.actions.contains_key(&action_type) {
                    return;
                }
                let params = match other.get("params") {
                    Some(Value::Object(entries)) => entries.clone(),
                    _ => Vec::new(),
                };
                self.events.push(ActionEvent {
                    event_type: action_type,
                    params,
                    human_friendly_message: label.to_string(),
                    form_state: Some(self.form_payload(form_name)),
                    form_name: form_name.map(str::to_string),
                });
            }
            None => {
                self.events.push(ActionEvent {
                    event_type: "continue_conversation".to_string(),
                    params: Vec::new(),
                    human_friendly_message: label.to_string(),
                    form_state: Some(self.form_payload(form_name)),
                    form_name: form_name.map(str::to_string),
                });
            }
        }
    }

    fn run_plan(&mut self, plan: &ActionPlan, form_name: Option<&str>) {
        for step in plan.steps.clone() {
            match step {
                ActionStep::Run {
                    statement_id,
                    ref_type,
                } => match ref_type {
                    crate::ast::RefType::Mutation => {
                        let args = self.mutation_args(&statement_id);
                        let Some(args) = args else {
                            return;
                        };
                        if !self
                            .queries
                            .fire_mutation(&statement_id, &args, &mut self.tools)
                        {
                            return;
                        }
                    }
                    crate::ast::RefType::Query => {
                        self.queries
                            .invalidate(Some(&[statement_id]), &mut self.tools);
                    }
                },
                ActionStep::ContinueConversation { message, context } => {
                    let params = match context {
                        Some(context) => vec![("context".to_string(), context)],
                        None => Vec::new(),
                    };
                    self.events.push(ActionEvent {
                        event_type: "continue_conversation".to_string(),
                        params,
                        human_friendly_message: message,
                        form_state: Some(self.form_payload(form_name)),
                        form_name: form_name.map(str::to_string),
                    });
                }
                ActionStep::OpenUrl { url } => {
                    self.events.push(ActionEvent {
                        event_type: "open_url".to_string(),
                        params: vec![("url".to_string(), Value::String(url))],
                        human_friendly_message: String::new(),
                        form_state: Some(self.form_payload(form_name)),
                        form_name: form_name.map(str::to_string),
                    });
                }
                ActionStep::Custom { name, params } => {
                    self.events.push(ActionEvent {
                        event_type: name,
                        params,
                        human_friendly_message: String::new(),
                        form_state: Some(self.form_payload(form_name)),
                        form_name: form_name.map(str::to_string),
                    });
                }
                ActionStep::Set { target, value } => {
                    let mut ctx = self.eval_context();
                    let evaluated = evaluate(&value, &mut ctx, EvalOptions::default());
                    self.collect_errors(ctx.errors);
                    self.state.write(&target, evaluated);
                }
                ActionStep::Reset { targets } => {
                    for target in targets {
                        let default = self
                            .result
                            .state_declarations
                            .get(&target)
                            .cloned()
                            .unwrap_or(Value::Null);
                        self.state.set(&target, default, true);
                    }
                }
            }
        }
        // A state change re-syncs queries, as a re-render would.
        self.sync_queries();
        self.evaluate_tree();
    }

    fn mutation_args(&self, statement_id: &str) -> Option<Vec<(String, Value)>> {
        let mutation = self
            .result
            .mutation_statements
            .iter()
            .find(|m| m.statement_id == statement_id)?;
        let mut ctx = self.eval_context();
        let args = mutation
            .args_ast
            .as_ref()
            .map(|ast| evaluate(ast, &mut ctx, EvalOptions::default()))
            .unwrap_or(Value::Null);
        match args {
            Value::Object(entries) => Some(entries),
            _ => Some(Vec::new()),
        }
    }

    /// The form state an event carries: the named form's fields, or the whole store.
    pub fn form_payload(&self, form_name: Option<&str>) -> Value {
        if let Some(form) = form_name
            && let Some(raw @ Value::Object(_)) = self.state.get(form)
        {
            return Value::Object(vec![(form.to_string(), raw.clone())]);
        }
        Value::Object(self.state.snapshot().into_iter().collect())
    }

    fn on_state_changed(&mut self) {
        self.sync_queries();
        self.evaluate_tree();
    }

    fn find(&self, statement_id: &str) -> Option<Found<'_>> {
        find_element(self.root.as_ref()?, statement_id, None)
    }

    /// Drain the action events produced so far.
    pub fn take_events(&mut self) -> Vec<ActionEvent> {
        std::mem::take(&mut self.events)
    }

    /// Whether a custom action is declared.
    pub fn has_action(&self, name: &str) -> bool {
        self.config.actions.contains_key(name)
    }

    /// A custom action's parameter names, in schema order.
    pub fn action_params(&self, name: &str) -> Vec<String> {
        self.config
            .actions
            .get(name)
            .and_then(|schema| schema.get("properties"))
            .and_then(serde_json::Value::as_object)
            .map(|props| props.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Whether a statement is a query or mutation.
    pub fn statement_ref_type(&self, statement_id: &str) -> Option<crate::ast::RefType> {
        if self
            .result
            .mutation_statements
            .iter()
            .any(|m| m.statement_id == statement_id)
        {
            return Some(crate::ast::RefType::Mutation);
        }
        if self
            .result
            .query_statements
            .iter()
            .any(|q| q.statement_id == statement_id)
        {
            return Some(crate::ast::RefType::Query);
        }
        None
    }

    /// Run a plan built outside the parser (an A2UI action envelope).
    pub fn run_external_plan(&mut self, plan: ActionPlan) {
        self.run_plan(&plan, None);
    }

    /// The events produced so far.
    pub fn events(&self) -> &[ActionEvent] {
        &self.events
    }

    /// Advance query refresh timers by `elapsed_seconds` and re-evaluate.
    /// Hosts call this from their frame or timer loop.
    pub fn tick(&mut self, elapsed_seconds: f64) {
        self.queries.tick(elapsed_seconds, &mut self.tools);
        self.evaluate_tree();
    }

    /// The reserved query/mutation state object.
    pub fn query_state(&self) -> Value {
        let snapshot = self.queries.snapshot();
        Value::Object(vec![
            (
                "__openui_loading".to_string(),
                Value::Array(
                    snapshot
                        .loading
                        .iter()
                        .cloned()
                        .map(Value::String)
                        .collect(),
                ),
            ),
            (
                "__openui_refetching".to_string(),
                Value::Array(
                    snapshot
                        .refetching
                        .iter()
                        .cloned()
                        .map(Value::String)
                        .collect(),
                ),
            ),
            (
                "__openui_errors".to_string(),
                Value::Array(
                    snapshot
                        .errors
                        .iter()
                        .map(|e| crate::value::from_json(&e.to_json()))
                        .collect(),
                ),
            ),
        ])
    }
}

/// An element found in the evaluated tree, with its enclosing form.
struct Found<'a> {
    element: &'a ElementNode,
    form_name: Option<String>,
}

fn find_element<'a>(
    element: &'a ElementNode,
    statement_id: &str,
    form_name: Option<&str>,
) -> Option<Found<'a>> {
    if element.statement_id.as_deref() == Some(statement_id) {
        return Some(Found {
            element,
            form_name: form_name.map(str::to_string),
        });
    }
    let mut child_form = form_name.map(str::to_string);
    if element.type_name == "Form"
        && let Some(Value::String(name)) = element.prop("name")
    {
        child_form = Some(name.clone());
    }
    for (_, value) in &element.props {
        if let Some(found) = find_in_value(value, statement_id, child_form.as_deref()) {
            return Some(found);
        }
    }
    None
}

fn find_in_value<'a>(
    value: &'a Value,
    statement_id: &str,
    form_name: Option<&str>,
) -> Option<Found<'a>> {
    match value {
        Value::Element(element) => find_element(element, statement_id, form_name),
        Value::Array(items) => items
            .iter()
            .find_map(|item| find_in_value(item, statement_id, form_name)),
        _ => None,
    }
}

fn idle_mutation() -> MutationResult {
    MutationResult::default()
}

fn runtime_error(message: &str) -> GenUiError {
    GenUiError {
        source: crate::types::ErrorSource::Runtime,
        code: crate::types::ErrorCode::RuntimeError,
        message: message.to_string(),
        statement_id: None,
        component: None,
        path: None,
        tool_name: None,
        hint: None,
        severity: None,
    }
}

/// The evaluator context over a runtime snapshot. It owns its data so the
/// runtime can keep mutating its stores while evaluation runs.
struct RuntimeEval {
    state: BTreeMap<String, Value>,
    refs: BTreeMap<String, Value>,
    functions: FunctionRegistry,
    actions: ActionRegistry,
    extra_scope: Option<BTreeMap<String, Value>>,
    errors: Vec<String>,
}

impl EvaluationContext for RuntimeEval {
    fn get_state(&self, name: &str) -> Value {
        self.state
            .get(name)
            .map(unwrap_field_value)
            .unwrap_or(Value::Null)
    }

    fn resolve_ref(&mut self, name: &str) -> Value {
        self.refs.get(name).cloned().unwrap_or(Value::Null)
    }

    fn extra_scope(&self) -> Option<&BTreeMap<String, Value>> {
        self.extra_scope.as_ref()
    }

    fn function(&self, name: &str) -> Option<&RuntimeFunction> {
        self.functions.get(name)
    }

    fn action_schema(&self, name: &str) -> Option<&serde_json::Value> {
        self.actions.get(name)
    }

    fn report_error(&mut self, message: String) {
        self.errors.push(message);
    }
}

/// Convenience: a runtime value from JSON.
pub fn value_from_json(json: &serde_json::Value) -> Value {
    crate::value::from_json(json)
}

/// Convenience: a runtime value to JSON.
pub fn value_to_json(value: &Value) -> serde_json::Value {
    to_json(value)
}
