//! Generative-UI inspection wired into the existing DevTools surfaces.
//!
//! Holds one live generative-UI program, parses and evaluates it through
//! [`cvkg_genui::runtime::GenUiRuntime`], publishes a JSON snapshot for the
//! dashboard, and can eject the current tree back to source. It adds no new
//! event sink: the snapshot is a local observation, like the graph metrics.

use std::sync::RwLock;

use cvkg_genui::library::{GenUiLibrary, ParamMap};
use cvkg_genui::query::GenUiToolRegistry;
use cvkg_genui::runtime::{GenUiRuntime, GenUiRuntimeConfig};
use cvkg_genui::serialize::json_to_openui;
use cvkg_genui::value::{Value, from_json, to_json};
use serde_json::{Value as Json, json};

/// The last published generative-UI snapshot, read by the dashboard and the
/// DevTools panel.
static GENUI_SNAPSHOT: RwLock<Option<Json>> = RwLock::new(None);

/// Publish a snapshot for the DevTools surfaces.
pub fn publish_genui_snapshot(snapshot: Json) {
    if let Ok(mut slot) = GENUI_SNAPSHOT.write() {
        *slot = Some(snapshot);
    }
}

/// Read the last published snapshot.
pub fn genui_snapshot() -> Option<Json> {
    GENUI_SNAPSHOT.read().ok().and_then(|slot| slot.clone())
}

/// Escape text for the dashboard HTML.
fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One live generative-UI program with its parse/evaluation state.
pub struct GenUiInspection {
    runtime: GenUiRuntime,
    param_map: ParamMap,
    program: String,
}

impl GenUiInspection {
    /// Parse and evaluate a program for a library.
    pub fn new(library: &GenUiLibrary, program: &str) -> Self {
        let config = GenUiRuntimeConfig::from_library(library);
        let param_map = config.param_map.clone();
        let mut runtime = GenUiRuntime::new(config, GenUiToolRegistry::new());
        runtime.load(program);
        let inspection = GenUiInspection {
            runtime,
            param_map,
            program: program.to_string(),
        };
        inspection.publish();
        inspection
    }

    /// The runtime.
    pub fn runtime(&self) -> &GenUiRuntime {
        &self.runtime
    }

    /// The mutable runtime (state writes, actions).
    pub fn runtime_mut(&mut self) -> &mut GenUiRuntime {
        &mut self.runtime
    }

    /// The current source text.
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Merge a patch program into the live one and reparse.
    pub fn apply_patch(&mut self, patch: &str) {
        self.program = cvkg_genui::merge::merge_statements(&self.program, patch, "root");
        self.runtime.load(&self.program);
        self.publish();
    }

    /// Write a state value.
    pub fn set_state(&mut self, name: &str, value: Json) {
        self.runtime.state_mut().write(name, from_json(&value));
        self.publish();
    }

    /// Serialize the current rendered tree back to source.
    pub fn eject(&self) -> String {
        match self.runtime.root() {
            Some(root) => json_to_openui(
                root,
                &self.param_map,
                Some(&self.runtime.parse_result().state_declarations),
            ),
            None => self.program.clone(),
        }
    }

    /// Readable error lines: code, statement id and path.
    pub fn error_lines(&self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .runtime
            .parse_result()
            .meta
            .errors
            .iter()
            .map(|error| {
                format!(
                    "{}{}{}: {}",
                    error.code,
                    error
                        .statement_id
                        .as_ref()
                        .map(|id| format!(" [{id}]"))
                        .unwrap_or_default(),
                    error
                        .path
                        .as_ref()
                        .map(|path| format!(" {path}"))
                        .unwrap_or_default(),
                    error.message
                )
            })
            .collect();
        lines.extend(self.runtime.runtime_errors().iter().map(|error| {
            format!(
                "{}{}: {}",
                error.code,
                error
                    .statement_id
                    .as_ref()
                    .map(|id| format!(" [{id}]"))
                    .unwrap_or_default(),
                error.message
            )
        }));
        lines
    }

    /// A JSON snapshot of the program, state, query/mutation status and errors.
    pub fn summary(&self) -> Json {
        let result = self.runtime.parse_result();
        let state = to_json(&Value::Object(
            self.runtime.state().snapshot().into_iter().collect(),
        ));
        let queries = self.runtime.queries().snapshot();
        json!({
            "program": self.program,
            "statements": result.statements.iter().map(|(name, _)| name.clone()).collect::<Vec<_>>(),
            "state": state,
            "root": self.runtime.root().is_some(),
            "incomplete": result.meta.incomplete,
            "queryStatements": result.query_statements.iter().map(|q| q.statement_id.clone()).collect::<Vec<_>>(),
            "mutationStatements": result.mutation_statements.iter().map(|m| m.statement_id.clone()).collect::<Vec<_>>(),
            "queries": {
                "loading": queries.loading,
                "refetching": queries.refetching,
                "errors": queries.errors.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
            },
            "errors": result.meta.errors.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
        })
    }

    /// Publish the current snapshot.
    pub fn publish(&self) {
        publish_genui_snapshot(self.summary());
    }
}

/// The dashboard fragment for the latest snapshot, or an empty string when no
/// program is active.
pub fn dashboard_fragment() -> String {
    let Some(snapshot) = genui_snapshot() else {
        return String::new();
    };
    let program = snapshot["program"].as_str().unwrap_or("");
    let state = snapshot["state"].to_string();
    let errors = snapshot["errors"]
        .as_array()
        .map(|errors| {
            errors
                .iter()
                .map(|error| {
                    format!(
                        "{} {} {}",
                        error["code"].as_str().unwrap_or(""),
                        error["statementId"].as_str().unwrap_or(""),
                        error["path"].as_str().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let statements = snapshot["statements"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Json::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let queries = snapshot["queries"].to_string();
    format!(
        "<section id=\"genui\" style=\"padding:1rem;border-top:1px solid #333\">\
<h2>Generative UI</h2>\
<p><strong>Statements:</strong> {}</p>\
<p><strong>Queries:</strong> {}</p>\
<pre style=\"white-space:pre-wrap\">{}</pre>\
<pre style=\"white-space:pre-wrap;color:#8ff\">{}</pre>\
<pre style=\"white-space:pre-wrap;color:#f88\">{}</pre>\
</section>",
        html_escape(&statements),
        html_escape(&queries),
        html_escape(program),
        html_escape(&state),
        html_escape(&errors),
    )
}
