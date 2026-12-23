//! The canonical Appendix B tree summary: components as `{type, props}`,
//! actions as `{actions: [...]}`, bindings as `{$binding}`.

use serde_json::{Value as Json, json};

use crate::ast::AstNode;
use crate::types::ElementNode;
use crate::value::Value;

/// Summarize an element, evaluating deferred action values with `ev`.
pub fn summarize_element(el: &ElementNode, ev: &mut dyn FnMut(&AstNode) -> Value) -> Json {
    let mut props = serde_json::Map::new();
    for (key, value) in &el.props {
        let summarized = summarize(value, ev);
        if !summarized.is_null() {
            props.insert(key.clone(), summarized);
        }
    }
    json!({ "type": el.type_name, "props": Json::Object(props) })
}

/// Summarize any language value.
pub fn summarize(value: &Value, ev: &mut dyn FnMut(&AstNode) -> Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Number(n) => crate::value::to_json(&Value::Number(*n)),
        Value::String(s) => json!(s),
        Value::Array(items) => Json::Array(items.iter().map(|i| summarize(i, ev)).collect()),
        Value::Element(el) => summarize_element(el, ev),
        Value::Action(plan) => plan.to_summary_json_with(ev),
        Value::Binding { target, .. } => json!({ "$binding": target }),
        Value::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), summarize(v, ev)))
                .collect(),
        ),
        Value::Ast(node) => summarize(&ev(node), ev),
    }
}
