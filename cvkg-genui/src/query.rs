//! Minimal tool registry and synchronous query/mutation lifecycle.
//!
//! Queries fetch on evaluation and again when their arguments change; the
//! previous result stays visible until new data arrives. Mutations run only
//! through `@Run` and reject a second run while loading. There is no cache
//! layer, retry policy or executor abstraction beyond this.

use std::collections::BTreeMap;

use crate::evaluator::{EvalOptions, EvaluationContext, evaluate};
use crate::types::{ErrorCode, ErrorSource, GenUiError, QueryStatement};
use crate::value::{Value, js_string, to_json};

/// A tool call failure.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolError {
    /// No tool with that name; carries the names that exist.
    NotFound {
        /// The missing tool.
        tool: String,
        /// Tools the registry does have.
        available: Vec<String>,
    },
    /// The tool ran and failed.
    Failed(String),
    /// An MCP transport/tool error.
    Mcp(String),
}

impl ToolError {
    /// The structured query/mutation error for this failure.
    pub fn to_error(
        &self,
        source: ErrorSource,
        statement_id: &str,
        component: &str,
        tool_name: &str,
    ) -> GenUiError {
        match self {
            ToolError::NotFound { tool, available } => GenUiError {
                source,
                code: ErrorCode::ToolNotFound,
                message: format!("{component} tool \"{tool}\" not found"),
                statement_id: Some(statement_id.to_string()),
                component: Some(component.to_string()),
                path: None,
                tool_name: Some(tool_name.to_string()),
                hint: if available.is_empty() {
                    None
                } else {
                    Some(format!("Available tools: {}", available.join(", ")))
                },
                severity: None,
            },
            ToolError::Failed(message) => GenUiError {
                source,
                code: ErrorCode::ToolError,
                message: format!("{component} \"{tool_name}\" failed: {message}"),
                statement_id: Some(statement_id.to_string()),
                component: Some(component.to_string()),
                path: None,
                tool_name: Some(tool_name.to_string()),
                hint: None,
                severity: None,
            },
            ToolError::Mcp(message) => GenUiError {
                source,
                code: ErrorCode::McpError,
                message: format!("{component} \"{tool_name}\" returned an error: {message}"),
                statement_id: Some(statement_id.to_string()),
                component: Some(component.to_string()),
                path: None,
                tool_name: Some(tool_name.to_string()),
                hint: None,
                severity: None,
            },
        }
    }
}

/// A host tool implementation.
pub type ToolCallback =
    Box<dyn FnMut(&[(String, Value)]) -> Result<Value, ToolError> + Send + Sync>;

/// Tools available to `Query()` and `Mutation()` by name (case-sensitive).
#[derive(Default)]
pub struct GenUiToolRegistry {
    tools: BTreeMap<String, ToolCallback>,
}

impl std::fmt::Debug for GenUiToolRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GenUiToolRegistry")
            .field("tools", &self.tools.keys())
            .finish()
    }
}

impl GenUiToolRegistry {
    /// An empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register or replace a tool.
    pub fn register(
        &mut self,
        name: impl Into<String>,
        callback: impl FnMut(&[(String, Value)]) -> Result<Value, ToolError> + Send + Sync + 'static,
    ) {
        self.tools.insert(name.into(), Box::new(callback));
    }

    /// The tool names, sorted.
    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }

    /// Whether a tool exists.
    pub fn contains(&self, name: &str) -> bool {
        self.tools.contains_key(name)
    }

    /// Call a tool, or fail with the available names.
    pub fn call(&mut self, name: &str, args: &[(String, Value)]) -> Result<Value, ToolError> {
        let Some(tool) = self.tools.get_mut(name) else {
            return Err(ToolError::NotFound {
                tool: name.to_string(),
                available: self.tools.keys().cloned().collect(),
            });
        };
        tool(args)
    }
}

/// Mutation lifecycle status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MutationStatus {
    /// Never run (or reset).
    Idle,
    /// Running.
    Loading,
    /// Finished successfully.
    Success,
    /// Finished with an error.
    Error,
}

impl MutationStatus {
    /// The wire spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            MutationStatus::Idle => "idle",
            MutationStatus::Loading => "loading",
            MutationStatus::Success => "success",
            MutationStatus::Error => "error",
        }
    }
}

/// A mutation's observable result, read through its reference.
#[derive(Clone, Debug, PartialEq)]
pub struct MutationResult {
    /// Lifecycle status.
    pub status: MutationStatus,
    /// Response data on success.
    pub data: Value,
    /// Error message on failure.
    pub error: Value,
}

impl Default for MutationResult {
    fn default() -> Self {
        MutationResult {
            status: MutationStatus::Idle,
            data: Value::Null,
            error: Value::Null,
        }
    }
}

impl MutationResult {
    /// The `{status, data, error}` object expressions read.
    pub fn to_value(&self) -> Value {
        Value::Object(vec![
            (
                "status".to_string(),
                Value::String(self.status.as_str().to_string()),
            ),
            ("data".to_string(), self.data.clone()),
            ("error".to_string(), self.error.clone()),
        ])
    }
}

/// One query statement as the manager tracks it.
#[derive(Clone, Debug)]
pub struct QueryNode {
    /// Statement name.
    pub statement_id: String,
    /// Evaluated tool name.
    pub tool_name: String,
    /// Evaluated arguments.
    pub args: Value,
    /// Evaluated defaults.
    pub defaults: Value,
    /// Refresh interval in seconds (host-driven; this manager runs synchronously).
    pub refresh_interval: Option<f64>,
    /// Queries whose results this one reads.
    pub wait_for: Vec<String>,
}

#[derive(Clone, Debug)]
struct QueryEntry {
    tool_name: String,
    args: Value,
    defaults: Value,
    cache_key: String,
    loading: bool,
    ever_fetched: bool,
    wait_for: Vec<String>,
    error: Option<GenUiError>,
    refresh_interval: f64,
    since_refresh: f64,
}

#[derive(Clone, Debug)]
struct CacheEntry {
    data: Option<Value>,
    in_flight: bool,
    failure: Option<GenUiError>,
}

/// The snapshot of query/mutation state exposed to expressions and hosts.
#[derive(Clone, Debug, Default)]
pub struct QuerySnapshot {
    /// Queries waiting or fetching.
    pub loading: Vec<String>,
    /// Queries fetching again after a first result.
    pub refetching: Vec<String>,
    /// Query and mutation errors.
    pub errors: Vec<GenUiError>,
}

/// Tracks query and mutation lifecycles for one program.
#[derive(Default)]
pub struct QueryManager {
    queries: BTreeMap<String, QueryEntry>,
    mutations: BTreeMap<String, MutationEntry>,
    cache: BTreeMap<String, CacheEntry>,
    snapshot: QuerySnapshot,
    /// Per reader: the results it read when its node was built.
    seen: BTreeMap<String, BTreeMap<String, Value>>,
}

#[derive(Clone, Debug, Default)]
struct MutationEntry {
    tool_name: String,
    result: MutationResult,
    error: Option<GenUiError>,
}

fn cache_key(tool: &str, args: &Value) -> String {
    format!(
        "{tool}::{}",
        serde_json::to_string(&to_json(args)).unwrap_or_default()
    )
}

impl QueryManager {
    /// A manager with no queries.
    pub fn new() -> Self {
        Self::default()
    }

    /// The current snapshot.
    pub fn snapshot(&self) -> &QuerySnapshot {
        &self.snapshot
    }

    /// Evaluate and apply parsed query statements.
    pub fn evaluate_statements(
        &mut self,
        statements: &[QueryStatement],
        ctx: &mut dyn EvaluationContext,
        tools: &mut GenUiToolRegistry,
    ) {
        let nodes = self.build_nodes(statements, ctx);
        self.apply_nodes(nodes, tools, true);
    }

    /// Re-evaluate the queries whose waited-on results changed since their
    /// node was built. The runtime calls this with a fresh evaluation context
    /// so a reader's arguments see the dependency's new result.
    pub fn stale_readers(&self, statements: &[QueryStatement]) -> Vec<QueryStatement> {
        statements
            .iter()
            .filter(|statement| {
                statement.wait_for.iter().any(|id| {
                    let now = self.get_data(id);
                    let before = self
                        .seen
                        .get(&statement.statement_id)
                        .and_then(|seen| seen.get(id))
                        .cloned();
                    now != before
                })
            })
            .cloned()
            .collect()
    }

    /// Apply a subset of statements again (dependency re-evaluation).
    pub fn evaluate_subset(
        &mut self,
        statements: &[QueryStatement],
        ctx: &mut dyn EvaluationContext,
        tools: &mut GenUiToolRegistry,
    ) {
        let nodes = self.build_nodes(statements, ctx);
        self.apply_nodes(nodes, tools, false);
    }

    fn build_nodes(
        &mut self,
        statements: &[QueryStatement],
        ctx: &mut dyn EvaluationContext,
    ) -> Vec<QueryNode> {
        let mut nodes = Vec::new();
        for statement in statements {
            let tool_name = statement
                .tool_ast
                .as_ref()
                .map(|ast| js_string(&evaluate(ast, ctx, EvalOptions::default())))
                .unwrap_or_default();
            let args = statement
                .args_ast
                .as_ref()
                .map(|ast| evaluate(ast, ctx, EvalOptions::default()))
                .unwrap_or(Value::Null);
            let defaults = statement
                .defaults_ast
                .as_ref()
                .map(|ast| evaluate(ast, ctx, EvalOptions::default()))
                .unwrap_or(Value::Null);
            let refresh_interval = statement.refresh_ast.as_ref().and_then(|ast| {
                match evaluate(ast, ctx, EvalOptions::default()) {
                    Value::Number(n) => Some(n),
                    _ => None,
                }
            });
            let mut reads = BTreeMap::new();
            for id in &statement.wait_for {
                reads.insert(id.clone(), self.get_data(id).unwrap_or(Value::Null));
            }
            self.seen.insert(statement.statement_id.clone(), reads);
            nodes.push(QueryNode {
                statement_id: statement.statement_id.clone(),
                tool_name,
                args,
                defaults,
                refresh_interval,
                wait_for: statement.wait_for.clone(),
            });
        }
        nodes
    }

    fn apply_nodes(&mut self, nodes: Vec<QueryNode>, tools: &mut GenUiToolRegistry, prune: bool) {
        if prune {
            let active: std::collections::BTreeSet<String> =
                nodes.iter().map(|n| n.statement_id.clone()).collect();
            let removed: Vec<String> = self
                .queries
                .keys()
                .filter(|id| !active.contains(*id))
                .cloned()
                .collect();
            for id in removed {
                self.queries.remove(&id);
            }
        }

        // Whether a query's inputs are available is read once per round: a
        // dependency that resolves during this round wakes its readers on the
        // next one (stale_readers), as an async fetch would.
        let waiting_before: Vec<bool> = nodes
            .iter()
            .map(|node| node.wait_for.iter().any(|dep| self.get_data(dep).is_none()))
            .collect();
        for (node, waiting) in nodes.into_iter().zip(waiting_before) {
            let key = cache_key(&node.tool_name, &node.args);
            match self.queries.get_mut(&node.statement_id) {
                Some(existing) => {
                    existing.tool_name = node.tool_name;
                    existing.args = node.args;
                    existing.defaults = node.defaults;
                    existing.cache_key = key.clone();
                    existing.wait_for = node.wait_for.clone();
                    existing.refresh_interval = node.refresh_interval.unwrap_or(0.0);
                }
                None => {
                    self.queries.insert(
                        node.statement_id.clone(),
                        QueryEntry {
                            tool_name: node.tool_name,
                            args: node.args,
                            defaults: node.defaults,
                            cache_key: key.clone(),
                            loading: false,
                            ever_fetched: false,
                            wait_for: node.wait_for.clone(),
                            error: None,
                            refresh_interval: node.refresh_interval.unwrap_or(0.0),
                            since_refresh: 0.0,
                        },
                    );
                }
            }
            if waiting {
                continue;
            }
            let settled = self
                .cache
                .get(&key)
                .map(|e| e.data.is_some() || e.failure.is_some())
                .unwrap_or(false);
            let in_flight = self.cache.get(&key).map(|e| e.in_flight).unwrap_or(false);
            if !settled && !in_flight {
                self.execute_fetch(&key, &node.statement_id, tools);
            }
        }
        self.rebuild_snapshot();
    }

    /// Fetch a query's cache key synchronously.
    fn execute_fetch(&mut self, key: &str, statement_id: &str, tools: &mut GenUiToolRegistry) {
        let Some(query) = self.queries.get(statement_id).cloned() else {
            return;
        };
        let tool_name = query.tool_name.clone();
        let args = query.args.clone();
        let entry = self.cache.entry(key.to_string()).or_insert(CacheEntry {
            data: None,
            in_flight: true,
            failure: None,
        });
        entry.in_flight = true;
        if let Some(q) = self.queries.get_mut(statement_id) {
            q.loading = true;
        }
        self.rebuild_snapshot();

        let args_entries = match &args {
            Value::Object(entries) => entries.clone(),
            _ => Vec::new(),
        };
        let outcome = tools.call(&tool_name, &args_entries);

        let entry = self.cache.entry(key.to_string()).or_insert(CacheEntry {
            data: None,
            in_flight: false,
            failure: None,
        });
        entry.in_flight = false;
        match outcome {
            Ok(data) => {
                entry.data = Some(data);
                entry.failure = None;
                if let Some(q) = self.queries.get_mut(statement_id) {
                    q.ever_fetched = true;
                    q.error = None;
                }
            }
            Err(error) => {
                let structured =
                    error.to_error(ErrorSource::Query, statement_id, "Query", &tool_name);
                entry.failure = Some(structured.clone());
                if let Some(q) = self.queries.get_mut(statement_id) {
                    q.error = Some(structured);
                }
            }
        }
        if let Some(q) = self.queries.get_mut(statement_id) {
            q.loading = false;
        }
        self.rebuild_snapshot();
    }

    fn get_data(&self, statement_id: &str) -> Option<Value> {
        let query = self.queries.get(statement_id)?;
        self.cache
            .get(&query.cache_key)
            .and_then(|entry| entry.data.clone())
    }

    /// The latest result, or the defaults before the first fetch.
    pub fn get_result(&self, statement_id: &str) -> Value {
        let Some(query) = self.queries.get(statement_id) else {
            return Value::Null;
        };
        self.get_data(statement_id)
            .unwrap_or_else(|| query.defaults.clone())
    }

    /// The tool name and args a query was last evaluated with.
    pub fn get_call(&self, statement_id: &str) -> Option<(String, Value)> {
        self.queries
            .get(statement_id)
            .map(|q| (q.tool_name.clone(), q.args.clone()))
    }

    /// Whether a query is waiting or fetching.
    pub fn is_loading(&self, statement_id: &str) -> bool {
        self.queries
            .get(statement_id)
            .map(|q| q.loading || q.wait_for.iter().any(|dep| self.is_loading(dep)))
            .unwrap_or(false)
    }

    /// Refetch these queries (or all of them) with their current arguments.
    pub fn invalidate(&mut self, statement_ids: Option<&[String]>, tools: &mut GenUiToolRegistry) {
        let ids: Vec<String> = match statement_ids {
            Some(ids) => ids.to_vec(),
            None => self.queries.keys().cloned().collect(),
        };
        for id in ids {
            let Some(query) = self.queries.get(&id) else {
                continue;
            };
            let key = query.cache_key.clone();
            self.execute_fetch(&key, &id, tools);
        }
        self.rebuild_snapshot();
    }

    /// Advance the refresh timers by `elapsed_seconds`, refetching queries whose
    /// `refreshSeconds` interval is due. Hosts call this from their frame or
    /// timer loop; there is no background thread here.
    pub fn tick(&mut self, elapsed_seconds: f64, tools: &mut GenUiToolRegistry) {
        let due: Vec<String> = self
            .queries
            .iter_mut()
            .filter_map(|(id, query)| {
                if query.refresh_interval.is_nan() || query.refresh_interval <= 0.0 {
                    return None;
                }
                query.since_refresh += elapsed_seconds;
                if query.since_refresh >= query.refresh_interval {
                    query.since_refresh = 0.0;
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();
        for id in due {
            if let Some(query) = self.queries.get(&id) {
                let key = query.cache_key.clone();
                self.execute_fetch(&key, &id, tools);
            }
        }
    }

    /// Register mutation statements (removing ones no longer present).
    pub fn register_mutations(&mut self, nodes: &[(String, String)]) {
        let active: std::collections::BTreeSet<&str> =
            nodes.iter().map(|(id, _)| id.as_str()).collect();
        let stale: Vec<String> = self
            .mutations
            .keys()
            .filter(|id| !active.contains(id.as_str()))
            .cloned()
            .collect();
        for id in stale {
            self.mutations.remove(&id);
        }
        for (id, tool_name) in nodes {
            match self.mutations.get_mut(id) {
                Some(existing) => {
                    if &existing.tool_name != tool_name {
                        existing.tool_name = tool_name.clone();
                        existing.result = MutationResult::default();
                        existing.error = None;
                    }
                }
                None => {
                    self.mutations.insert(
                        id.clone(),
                        MutationEntry {
                            tool_name: tool_name.clone(),
                            result: MutationResult::default(),
                            error: None,
                        },
                    );
                }
            }
        }
        self.rebuild_snapshot();
    }

    /// Run a mutation. Returns true on success; false when it is unknown,
    /// already loading, or the tool failed.
    pub fn fire_mutation(
        &mut self,
        statement_id: &str,
        evaluated_args: &[(String, Value)],
        tools: &mut GenUiToolRegistry,
    ) -> bool {
        let Some(mutation) = self.mutations.get(statement_id).cloned() else {
            return false;
        };
        if mutation.result.status == MutationStatus::Loading {
            return false;
        }
        if let Some(entry) = self.mutations.get_mut(statement_id) {
            entry.result.status = MutationStatus::Loading;
            entry.result.data = Value::Null;
            entry.result.error = Value::Null;
        }
        self.rebuild_snapshot();

        let outcome = tools.call(&mutation.tool_name, evaluated_args);
        let Some(entry) = self.mutations.get_mut(statement_id) else {
            return false;
        };
        match outcome {
            Ok(data) => {
                entry.result = MutationResult {
                    status: MutationStatus::Success,
                    data,
                    error: Value::Null,
                };
                entry.error = None;
                self.rebuild_snapshot();
                true
            }
            Err(error) => {
                let structured = error.to_error(
                    ErrorSource::Mutation,
                    statement_id,
                    "Mutation",
                    &mutation.tool_name,
                );
                entry.result = MutationResult {
                    status: MutationStatus::Error,
                    data: Value::Null,
                    error: Value::String(structured.message.clone()),
                };
                entry.error = Some(structured);
                self.rebuild_snapshot();
                false
            }
        }
    }

    /// A mutation's result, if the mutation exists.
    pub fn get_mutation_result(&self, statement_id: &str) -> Option<MutationResult> {
        self.mutations.get(statement_id).map(|m| m.result.clone())
    }

    fn rebuild_snapshot(&mut self) {
        let mut snapshot = QuerySnapshot::default();
        for (id, query) in &self.queries {
            if query.loading || query.wait_for.iter().any(|dep| self.is_loading(dep)) {
                snapshot.loading.push(id.clone());
                if query.ever_fetched {
                    snapshot.refetching.push(id.clone());
                }
            }
            if let Some(error) = &query.error {
                snapshot.errors.push(error.clone());
            }
        }
        for mutation in self.mutations.values() {
            if let Some(error) = &mutation.error {
                snapshot.errors.push(error.clone());
            }
        }
        self.snapshot = snapshot;
    }
}

/// The idle mutation object expressions read before a mutation has run.
pub fn idle_mutation_value() -> Value {
    MutationResult::default().to_value()
}
