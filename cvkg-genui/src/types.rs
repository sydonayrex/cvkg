//! Core data types shared across the pipeline: parsed elements, structured
//! errors, parse results, library parameter maps and deferred action plans.

use serde_json::{Value as Json, json};

use crate::ast::{AstNode, RefType};
use crate::value::Value;

// ─────────────────────────────────────────────────────────────────────────────
// Elements
// ─────────────────────────────────────────────────────────────────────────────

/// A parsed component invocation with positional arguments mapped to named
/// props. Props keep their insertion order.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementNode {
    /// Component name as defined in the library (e.g. `Table`).
    pub type_name: String,
    /// Named props produced by positional-to-named mapping.
    pub props: Vec<(String, Value)>,
    /// Source statement name (absent for inline components).
    pub statement_id: Option<String>,
    /// The call's id: its statement's name, or `name.n` for the nth call
    /// inside statement `name`.
    pub component_id: Option<String>,
    /// True while the parser has not received all tokens for this node.
    pub partial: bool,
    /// False when every prop is a static literal; absent is treated as true.
    pub has_dynamic_props: bool,
}

impl ElementNode {
    /// Read a prop by name.
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    /// Read a prop mutably by name.
    pub fn prop_mut(&mut self, name: &str) -> Option<&mut Value> {
        self.props
            .iter_mut()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// Set a prop, keeping its position when it already exists.
    pub fn set_prop(&mut self, name: impl Into<String>, value: Value) {
        let name = name.into();
        if let Some(slot) = self.props.iter_mut().find(|(k, _)| *k == name) {
            slot.1 = value;
        } else {
            self.props.push((name, value));
        }
    }

    /// Remove a prop.
    pub fn remove_prop(&mut self, name: &str) -> Option<Value> {
        self.props
            .iter()
            .position(|(k, _)| k == name)
            .map(|i| self.props.remove(i).1)
    }

    /// The canonical Appendix B summary of this element (without evaluation
    /// context: surviving expressions read as null).
    pub fn to_summary_json(&self) -> Json {
        crate::summary::summarize_element(self, &mut |_| Value::Null)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Errors
// ─────────────────────────────────────────────────────────────────────────────

/// Where an error originated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorSource {
    /// Parsing, validation or entry selection.
    Parser,
    /// Prop or expression evaluation.
    Runtime,
    /// A query tool call.
    Query,
    /// A mutation tool call.
    Mutation,
}

impl ErrorSource {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorSource::Parser => "parser",
            ErrorSource::Runtime => "runtime",
            ErrorSource::Query => "query",
            ErrorSource::Mutation => "mutation",
        }
    }
}

/// Machine-readable error codes of the pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorCode {
    /// Component not in the library.
    UnknownComponent,
    /// Required prop absent.
    MissingRequired,
    /// Required prop is null and the schema does not allow null.
    NullRequired,
    /// Argument does not match the prop's type or enum.
    TypeMismatch,
    /// More arguments than props.
    ExcessArgs,
    /// `Query`/`Mutation` in a value position.
    InlineReserved,
    /// `@Name` is not a built-in, action or custom function.
    UnknownFunction,
    /// Queries read each other's results.
    QueryCycle,
    /// No usable entry.
    NoRoot,
    /// The response has text but yields no statements.
    ParseFailed,
    /// The parser itself failed.
    ParseException,
    /// Evaluating an expression threw.
    RuntimeError,
    /// A component renderer threw.
    RenderError,
    /// Unknown tool name.
    ToolNotFound,
    /// A tool call failed.
    ToolError,
    /// An MCP tool call failed.
    McpError,
}

impl ErrorCode {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::UnknownComponent => "unknown-component",
            ErrorCode::MissingRequired => "missing-required",
            ErrorCode::NullRequired => "null-required",
            ErrorCode::TypeMismatch => "type-mismatch",
            ErrorCode::ExcessArgs => "excess-args",
            ErrorCode::InlineReserved => "inline-reserved",
            ErrorCode::UnknownFunction => "unknown-function",
            ErrorCode::QueryCycle => "query-cycle",
            ErrorCode::NoRoot => "no-root",
            ErrorCode::ParseFailed => "parse-failed",
            ErrorCode::ParseException => "parse-exception",
            ErrorCode::RuntimeError => "runtime-error",
            ErrorCode::RenderError => "render-error",
            ErrorCode::ToolNotFound => "tool-not-found",
            ErrorCode::ToolError => "tool-error",
            ErrorCode::McpError => "mcp-error",
        }
    }
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A structured, model-friendly error (spec section 8.3).
#[derive(Clone, Debug, PartialEq)]
pub struct GenUiError {
    /// Where it originated.
    pub source: ErrorSource,
    /// Machine-readable code.
    pub code: ErrorCode,
    /// Human/LLM-readable description.
    pub message: String,
    /// The statement to patch.
    pub statement_id: Option<String>,
    /// Component type name.
    pub component: Option<String>,
    /// JSON-pointer prop path.
    pub path: Option<String>,
    /// Tool name for query/mutation errors.
    pub tool_name: Option<String>,
    /// Actionable fix context.
    pub hint: Option<String>,
    /// `warning` when the program still renders.
    pub severity: Option<Severity>,
}

/// Error severity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// The program still renders.
    Warning,
}

impl Severity {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        "warning"
    }
}

impl GenUiError {
    /// Build a parser error with just a code and message.
    pub fn parser(code: ErrorCode, message: impl Into<String>) -> Self {
        GenUiError {
            source: ErrorSource::Parser,
            code,
            message: message.into(),
            statement_id: None,
            component: None,
            path: None,
            tool_name: None,
            hint: None,
            severity: None,
        }
    }

    /// The JSON shape of section 8.3, omitting absent fields.
    pub fn to_json(&self) -> Json {
        let mut map = serde_json::Map::new();
        map.insert("source".into(), json!(self.source.as_str()));
        map.insert("code".into(), json!(self.code.as_str()));
        map.insert("message".into(), json!(self.message));
        if let Some(v) = &self.statement_id {
            map.insert("statementId".into(), json!(v));
        }
        if let Some(v) = &self.component {
            map.insert("component".into(), json!(v));
        }
        if let Some(v) = &self.path {
            map.insert("path".into(), json!(v));
        }
        if let Some(v) = &self.tool_name {
            map.insert("toolName".into(), json!(v));
        }
        if let Some(v) = &self.hint {
            map.insert("hint".into(), json!(v));
        }
        if let Some(v) = self.severity {
            map.insert("severity".into(), json!(v.as_str()));
        }
        Json::Object(map)
    }
}

impl std::fmt::Display for GenUiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}/{}: {}",
            self.source.as_str(),
            self.code,
            self.message
        )
    }
}

impl std::error::Error for GenUiError {}

// ─────────────────────────────────────────────────────────────────────────────
// Query / mutation metadata
// ─────────────────────────────────────────────────────────────────────────────

/// Extracted info about a `Query()` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryStatement {
    /// Statement name holding the query.
    pub statement_id: String,
    /// First positional arg: the tool name.
    pub tool_ast: Option<AstNode>,
    /// Second positional arg: the arguments object.
    pub args_ast: Option<AstNode>,
    /// Third positional arg: defaults shown before the first fetch.
    pub defaults_ast: Option<AstNode>,
    /// Fourth positional arg: refresh interval in seconds.
    pub refresh_ast: Option<AstNode>,
    /// `$variables` the args read.
    pub deps: Vec<String>,
    /// Queries whose results this query reads.
    pub wait_for: Vec<String>,
}

/// Extracted info about a `Mutation()` statement.
#[derive(Clone, Debug, PartialEq)]
pub struct MutationStatement {
    /// Statement name holding the mutation.
    pub statement_id: String,
    /// First positional arg: the tool name.
    pub tool_ast: Option<AstNode>,
    /// Second positional arg: the arguments object.
    pub args_ast: Option<AstNode>,
}

// ─────────────────────────────────────────────────────────────────────────────
// Parse results
// ─────────────────────────────────────────────────────────────────────────────

/// Metadata produced with every parse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseMeta {
    /// True when the input ended inside an unclosed string or bracket.
    pub incomplete: bool,
    /// Names referenced but not defined.
    pub unresolved: Vec<String>,
    /// Value statements unreachable from the entry.
    pub orphaned: Vec<String>,
    /// Number of `name = expression` statements parsed.
    pub statement_count: usize,
    /// Prop validation errors.
    pub errors: Vec<GenUiError>,
}

/// The output of one parse.
#[derive(Clone, Debug, PartialEq)]
pub struct ParseResult {
    /// The entry component, when the entry materialized to one.
    pub root: Option<ElementNode>,
    /// Set when the entry picks a component at runtime (`root = $t ? A : B`).
    pub root_expression: Option<AstNode>,
    /// Parse metadata.
    pub meta: ParseMeta,
    /// `$variable` declarations with their materialized defaults.
    pub state_declarations: std::collections::BTreeMap<String, Value>,
    /// `Query()` statements.
    pub query_statements: Vec<QueryStatement>,
    /// `Mutation()` statements.
    pub mutation_statements: Vec<MutationStatement>,
    /// The statement map as parsed (name -> expression), for merge/serialize.
    pub statements: Vec<(String, AstNode)>,
}

impl Default for ParseResult {
    fn default() -> Self {
        ParseResult {
            root: None,
            root_expression: None,
            meta: ParseMeta {
                incomplete: true,
                ..ParseMeta::default()
            },
            state_declarations: std::collections::BTreeMap::new(),
            query_statements: Vec::new(),
            mutation_statements: Vec::new(),
            statements: Vec::new(),
        }
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Library parameter maps
// ─────────────────────────────────────────────────────────────────────────────

/// One positional parameter of a component, function or action.
#[derive(Clone, Debug)]
pub struct ParamDef {
    /// Parameter name.
    pub name: String,
    /// Whether the schema requires it.
    pub required: bool,
    /// Schema default, used when a required value is missing or null.
    pub default_value: Option<Json>,
    /// Raw JSON Schema fragment.
    pub schema: Option<Json>,
    /// True for bindable props (`$binding<T>` in the library signature).
    pub reactive: bool,
}

/// What a call name is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallKind {
    /// A function: `@Name(...)`.
    Function,
    /// An action step: `@Name(...)` in an action position.
    Action,
}

/// How a call name is validated and evaluated.
#[derive(Clone, Debug)]
pub struct CallDef {
    /// Function or action.
    pub kind: CallKind,
    /// Positional parameters.
    pub params: Vec<ParamDef>,
    /// Built-ins coerce their args and skip schema validation.
    pub builtin: bool,
    /// Lazy calls receive their arguments unevaluated (`@Each`, `Action`, `@Set`, ...).
    pub lazy: bool,
}

/// A component's parameters in positional order.
#[derive(Clone, Debug, Default)]
pub struct ComponentParams {
    /// Parameters in positional order.
    pub params: Vec<ParamDef>,
}

/// Component parameters plus the call registry, keyed by name.
#[derive(Clone, Debug, Default)]
pub struct ParamMap {
    /// Components by name.
    pub components: std::collections::BTreeMap<String, ComponentParams>,
    /// Functions, actions and built-ins by name.
    pub call_defs: std::collections::BTreeMap<String, CallDef>,
}

impl ParamMap {
    /// A component's parameters.
    pub fn component(&self, name: &str) -> Option<&ComponentParams> {
        self.components.get(name)
    }

    /// A call definition.
    pub fn call(&self, name: &str) -> Option<&CallDef> {
        self.call_defs.get(name)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Actions
// ─────────────────────────────────────────────────────────────────────────────

/// One step of an action plan.
#[derive(Clone, Debug, PartialEq)]
pub enum ActionStep {
    /// `@Run(ref)`: run a mutation or refetch a query.
    Run {
        /// The query or mutation statement.
        statement_id: String,
        /// Which kind it is.
        ref_type: RefType,
    },
    /// `@ToAssistant(message, context?)`.
    ContinueConversation {
        /// The message.
        message: String,
        /// Optional hidden context.
        context: Option<Value>,
    },
    /// `@OpenUrl(url)`.
    OpenUrl {
        /// The URL.
        url: String,
    },
    /// `@Set($target, value)`; the value is evaluated when the action runs.
    Set {
        /// State name (with `$`).
        target: String,
        /// Unevaluated value expression.
        value: AstNode,
    },
    /// `@Reset($a, $b, ...)`.
    Reset {
        /// State names to restore.
        targets: Vec<String>,
    },
    /// A custom library action.
    Custom {
        /// Action name.
        name: String,
        /// Arguments keyed by the action's parameter names.
        params: Vec<(String, Value)>,
    },
}

/// An ordered sequence of steps produced by an action expression.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ActionPlan {
    /// The steps.
    pub steps: Vec<ActionStep>,
}

impl ActionPlan {
    /// A one-step plan.
    pub fn one(step: ActionStep) -> Self {
        ActionPlan { steps: vec![step] }
    }

    /// The Appendix B summary: `{actions: [{action, args}]}`.
    pub fn to_summary_json(&self) -> Json {
        self.to_summary_json_with(&mut |_| Value::Null)
    }

    /// The Appendix B summary, evaluating `Set` values with `ev`.
    pub fn to_summary_json_with(&self, ev: &mut dyn FnMut(&AstNode) -> Value) -> Json {
        let actions: Vec<Json> = self
            .steps
            .iter()
            .map(|step| match step {
                ActionStep::ContinueConversation { message, context } => match context {
                    None | Some(Value::Null) => {
                        json!({"action": "ToAssistant", "args": [message]})
                    }
                    Some(ctx) => json!({"action": "ToAssistant", "args": [message, crate::value::to_json(ctx)]}),
                },
                ActionStep::OpenUrl { url } => json!({"action": "OpenUrl", "args": [url]}),
                ActionStep::Set { target, value } => {
                    let evaluated = ev(value);
                    json!({"action": "Set", "args": [target, crate::value::to_json(&evaluated)]})
                }
                ActionStep::Reset { targets } => json!({"action": "Reset", "args": targets}),
                ActionStep::Run { statement_id, .. } => {
                    json!({"action": "Run", "args": [statement_id]})
                }
                ActionStep::Custom { name, params } => {
                    let args: Vec<Json> = params
                        .iter()
                        .map(|(_, v)| crate::value::to_json(v))
                        .collect();
                    json!({"action": name, "args": args})
                }
            })
            .collect();
        json!({ "actions": actions })
    }
}

/// A host-facing action event (spec section 6.3).
#[derive(Clone, Debug, PartialEq)]
pub struct ActionEvent {
    /// Action type: `continue_conversation`, `open_url`, or a custom action name.
    pub event_type: String,
    /// Action-specific parameters.
    pub params: Vec<(String, Value)>,
    /// Chat-visible message.
    pub human_friendly_message: String,
    /// Form state when the action ran.
    pub form_state: Option<Value>,
    /// Nearest enclosing form name.
    pub form_name: Option<String>,
}

impl ActionEvent {
    /// The JSON shape of section 6.3, omitting absent fields.
    pub fn to_json(&self) -> Json {
        let mut map = serde_json::Map::new();
        map.insert("type".into(), json!(self.event_type));
        map.insert(
            "humanFriendlyMessage".into(),
            json!(self.human_friendly_message),
        );
        let params: serde_json::Map<String, Json> = self
            .params
            .iter()
            .map(|(k, v)| (k.clone(), crate::value::to_json(v)))
            .collect();
        map.insert("params".into(), Json::Object(params));
        if let Some(form_name) = &self.form_name {
            map.insert("formName".into(), json!(form_name));
        }
        if let Some(form_state) = &self.form_state {
            map.insert("formState".into(), crate::value::to_json(form_state));
        }
        Json::Object(map)
    }
}
