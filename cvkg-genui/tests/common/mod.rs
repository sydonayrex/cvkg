//! Shared helpers for the OpenUI 1.0 conformance and interaction tests.

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cvkg_genui::ast::AstNode;
use cvkg_genui::evaluator::{
    ActionRegistry, EvalOptions, EvaluationContext, FunctionRegistry, RuntimeFunction, evaluate,
    evaluate_root,
};
use cvkg_genui::library::{GenUiLibrary, ParamMap};
use cvkg_genui::parser::{StreamParser, parse};
use cvkg_genui::query::idle_mutation_value;
use cvkg_genui::state::GenUiState;
use cvkg_genui::summary::summarize_element;
use cvkg_genui::types::{ElementNode, GenUiError, ParseResult};
use cvkg_genui::value::{Value, js_string, to_json};
use serde_json::Value as Json;

/// The fixture root (`tests/fixtures/1.0`).
pub fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/1.0")
}

/// Sorted case directories of an area.
pub fn case_dirs(area: &str) -> Vec<PathBuf> {
    let dir = fixtures_dir().join(area);
    let mut out: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .filter_map(|entry| {
            let entry = entry.ok()?;
            entry.file_type().ok()?.is_dir().then(|| entry.path())
        })
        .collect();
    out.sort();
    out
}

/// Every file of a case folder as text.
pub fn read_files(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_file() {
            let name = entry.file_name().to_string_lossy().to_string();
            out.insert(name, fs::read_to_string(entry.path()).unwrap());
        }
    }
    out
}

/// A fixture library loaded from `library.json`.
pub struct FixtureLibrary {
    /// Root component name.
    pub root: Option<String>,
    /// Compiled parameter map (with reactive marks).
    pub param_map: ParamMap,
    /// Bindable props per component.
    pub reactive: BTreeMap<String, BTreeSet<String>>,
    /// Host function implementations.
    pub functions: FunctionRegistry,
    /// Custom action param schemas.
    pub actions: ActionRegistry,
}

impl FixtureLibrary {
    /// Load `library.json` from the fixture root.
    pub fn load() -> Self {
        let doc: Json =
            serde_json::from_str(&fs::read_to_string(fixtures_dir().join("library.json")).unwrap())
                .unwrap();
        let library = GenUiLibrary::from_library_json(&doc);
        let param_map = library.compile();
        let reactive = param_map.reactive_props();

        let mut functions = FunctionRegistry::new();
        let upper = &doc["schema"]["functions"]["Upper"];
        functions.insert(
            "Upper".to_string(),
            RuntimeFunction {
                params: upper["params"].clone(),
                returns: upper.get("returns").cloned(),
                call: Arc::new(|args: &[(String, Value)]| {
                    let text = args
                        .iter()
                        .find(|(k, _)| k == "text")
                        .map(|(_, v)| js_string(v))
                        .unwrap_or_default();
                    Ok(Value::String(text.to_uppercase()))
                }),
            },
        );

        let mut actions = ActionRegistry::new();
        if let Some(map) = doc["schema"].get("actions").and_then(Json::as_object) {
            for (name, def) in map {
                actions.insert(name.clone(), def["params"].clone());
            }
        }

        FixtureLibrary {
            root: library.root,
            param_map,
            reactive,
            functions,
            actions,
        }
    }

    /// The evaluation options for this library.
    pub fn eval_options(&self) -> EvalOptions<'_> {
        EvalOptions {
            schema_ctx: true,
            reactive_props: Some(&self.reactive),
        }
    }

    /// Batch-parse a program.
    pub fn parse(&self, text: &str) -> ParseResult {
        parse(text, &self.param_map, self.root.as_deref())
    }

    /// A streaming parser for this library.
    pub fn streaming(&self) -> StreamParser {
        StreamParser::new(self.param_map.clone(), self.root.clone())
    }

    /// Evaluate a parse result to the canonical Appendix B JSON, plus the
    /// evaluated element tree for round-trip checks.
    pub fn evaluate_result(&self, result: &ParseResult) -> (Json, Option<ElementNode>) {
        let mut state = GenUiState::new();
        state.initialize(&result.state_declarations, &BTreeMap::new());
        let defaults: BTreeMap<String, Option<AstNode>> = result
            .query_statements
            .iter()
            .map(|q| (q.statement_id.clone(), q.defaults_ast.clone()))
            .collect();
        let mutations: BTreeSet<String> = result
            .mutation_statements
            .iter()
            .map(|m| m.statement_id.clone())
            .collect();
        let mut ctx = FixtureEval {
            state: state.snapshot(),
            defaults,
            mutations,
            functions: &self.functions,
            actions: &self.actions,
            extra_scope: None,
            errors: Vec::new(),
        };
        let opts = self.eval_options();
        let mut runtime_errors: Vec<GenUiError> = Vec::new();
        let tree = evaluate_root(result, &mut ctx, opts, &mut runtime_errors);
        let root = match &tree {
            Some(element) => summarize_element(element, &mut |ast| evaluate(ast, &mut ctx, opts)),
            None => Json::Null,
        };

        let mut error_objects: Vec<Json> =
            result.meta.errors.iter().map(GenUiError::to_json).collect();
        error_objects.extend(runtime_errors.iter().map(GenUiError::to_json));
        let errors: Vec<Json> = error_objects
            .iter()
            .map(|error| {
                let mut map = serde_json::Map::new();
                map.insert("code".into(), error["code"].clone());
                if let Some(statement) = error.get("statementId") {
                    map.insert("statementId".into(), statement.clone());
                }
                Json::Object(map)
            })
            .collect();
        let state_json = to_json(&Value::Object(
            result
                .state_declarations
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ));
        let canonical = serde_json::json!({
            "root": root,
            "errors": errors,
            "errorObjects": error_objects,
            "unresolved": result.meta.unresolved,
            "orphans": result.meta.orphaned,
            "incomplete": result.meta.incomplete,
            "state": state_json,
        });
        (canonical, tree)
    }
}

/// Evaluation context for the level-1 fixture check: state declarations only,
/// query references read their defaults, mutations read idle.
struct FixtureEval<'a> {
    state: BTreeMap<String, Value>,
    defaults: BTreeMap<String, Option<AstNode>>,
    mutations: BTreeSet<String>,
    functions: &'a FunctionRegistry,
    actions: &'a ActionRegistry,
    extra_scope: Option<BTreeMap<String, Value>>,
    errors: Vec<String>,
}

impl EvaluationContext for FixtureEval<'_> {
    fn get_state(&self, name: &str) -> Value {
        self.state.get(name).cloned().unwrap_or(Value::Null)
    }

    fn resolve_ref(&mut self, name: &str) -> Value {
        if let Some(default) = self.defaults.get(name).cloned() {
            return match default {
                Some(ast) => evaluate(&ast, self, EvalOptions::default()),
                None => Value::Null,
            };
        }
        if self.mutations.contains(name) {
            return idle_mutation_value();
        }
        Value::Null
    }

    fn extra_scope(&self) -> Option<&BTreeMap<String, Value>> {
        self.extra_scope.as_ref()
    }

    fn function(&self, name: &str) -> Option<&RuntimeFunction> {
        self.functions.get(name)
    }

    fn action_schema(&self, name: &str) -> Option<&Json> {
        self.actions.get(name)
    }

    fn report_error(&mut self, message: String) {
        self.errors.push(message);
    }
}

/// Expected entries each claim an actual entry agreeing on the listed keys.
/// Entries listing more keys claim first; a missing actual key reads as null.
pub fn claims(expected: &[Json], actual: &[Json]) -> bool {
    let mut pool: Vec<Json> = actual.to_vec();
    let mut sorted: Vec<&Json> = expected.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.as_object().map(|o| o.len()).unwrap_or(0)));
    for wanted in sorted {
        let Some(wanted_obj) = wanted.as_object() else {
            return false;
        };
        let position = pool.iter().position(|candidate| {
            let candidate_obj = candidate.as_object();
            wanted_obj.iter().all(|(key, value)| {
                let got = candidate_obj
                    .and_then(|o| o.get(key))
                    .cloned()
                    .unwrap_or(Json::Null);
                got == *value
            })
        });
        match position {
            Some(i) => {
                pool.remove(i);
            }
            None => return false,
        }
    }
    true
}

/// Deduplicate and sort a list of names for set comparison.
pub fn as_set(value: &Json) -> Json {
    match value {
        Json::Array(items) => {
            let mut set: BTreeSet<String> = BTreeSet::new();
            for item in items {
                set.insert(item.to_string());
            }
            Json::Array(set.into_iter().map(Json::String).collect())
        }
        other => other.clone(),
    }
}
