//! Element tree -> source text serializer, the inverse of parse +
//! materialization, used to "eject" a live program and by round-trip tests.

use crate::ast::AstNode;
use crate::builtins::get_call_defs;
use crate::library::ParamMap;
use crate::types::{ActionPlan, ActionStep, ElementNode};
use crate::value::Value;

fn precedence(op: &str) -> u8 {
    match op {
        "||" => 2,
        "&&" => 3,
        "==" | "!=" => 4,
        ">" | "<" | ">=" | "<=" => 5,
        "+" | "-" => 6,
        "*" | "/" | "%" => 7,
        _ => 0,
    }
}

/// Statements collected while walking the tree, children before parents.
#[derive(Default)]
struct StatementCollector {
    statements: Vec<(String, String)>,
    registered: std::collections::BTreeSet<String>,
}

impl StatementCollector {
    fn register(&mut self, id: &str, text: String) {
        if self.registered.insert(id.to_string()) {
            self.statements.push((id.to_string(), text));
        }
    }

    fn has(&self, id: &str) -> bool {
        self.registered.contains(id)
    }
}

/// Serialize an AST node, `@`-prefixing library call names.
pub fn serialize_ast_node(
    node: &AstNode,
    calls: &std::collections::BTreeMap<String, crate::types::CallDef>,
) -> String {
    match node {
        AstNode::Str(s) => serde_json::to_string(s).unwrap_or_default(),
        AstNode::Num(n) => crate::value::number_to_string(*n),
        AstNode::Bool(b) => b.to_string(),
        AstNode::Null => "null".to_string(),
        AstNode::Ph(n)
        | AstNode::Ref(n)
        | AstNode::StateRef(n)
        | AstNode::RuntimeRef { name: n, .. } => n.clone(),
        AstNode::Arr(items) => {
            let inner: Vec<String> = items.iter().map(|i| serialize_ast_node(i, calls)).collect();
            format!("[{}]", inner.join(", "))
        }
        AstNode::Obj(entries) => {
            let inner: Vec<String> = entries
                .iter()
                .map(|(k, v)| {
                    let key = if is_plain_key(k) {
                        k.clone()
                    } else {
                        serde_json::to_string(k).unwrap_or_default()
                    };
                    format!("{key}: {}", serialize_ast_node(v, calls))
                })
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        AstNode::BinOp { op, left, right } => {
            let prec = precedence(op.as_str());
            format!(
                "{} {} {}",
                operand(left, prec, calls),
                op.as_str(),
                operand(right, prec + 1, calls)
            )
        }
        AstNode::UnaryOp { op, operand: inner } => {
            let op = match op {
                crate::ast::UnaryOp::Not => "!",
                crate::ast::UnaryOp::Neg => "-",
            };
            format!("{op}{}", operand(inner, 8, calls))
        }
        AstNode::Ternary { cond, then, else_ } => format!(
            "{} ? {} : {}",
            operand(cond, 2, calls),
            operand(then, 2, calls),
            operand(else_, 2, calls)
        ),
        AstNode::Member { obj, field } => format!("{}.{}", operand(obj, 9, calls), field),
        AstNode::Index { obj, index } => {
            format!(
                "{}[{}]",
                operand(obj, 9, calls),
                serialize_ast_node(index, calls)
            )
        }
        AstNode::Assign { target, value } => {
            format!("{target} = {}", serialize_ast_node(value, calls))
        }
        AstNode::Comp { name, args, .. } => {
            let inner: Vec<String> = args.iter().map(|a| serialize_ast_node(a, calls)).collect();
            if calls.contains_key(name) && name != "Action" {
                format!("@{name}({})", inner.join(", "))
            } else {
                format!("{name}({})", inner.join(", "))
            }
        }
    }
}

fn is_plain_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

fn operand(
    node: &AstNode,
    min: u8,
    calls: &std::collections::BTreeMap<String, crate::types::CallDef>,
) -> String {
    let inner = serialize_ast_node(node, calls);
    let prec = match node {
        AstNode::Ternary { .. } => 1,
        AstNode::BinOp { op, .. } => precedence(op.as_str()),
        AstNode::UnaryOp { .. } => 8,
        _ => 10,
    };
    if prec < min {
        format!("({inner})")
    } else {
        inner
    }
}

fn serialize_value(
    value: &Value,
    param_map: &ParamMap,
    collector: &mut StatementCollector,
) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => crate::value::number_to_string(*n),
        Value::String(s) => serde_json::to_string(s).unwrap_or_default(),
        Value::Element(element) => serialize_element_value(element, param_map, collector),
        Value::Ast(node) => serialize_ast_node(node, get_call_defs(Some(param_map))),
        Value::Binding { target, .. } => target.clone(),
        Value::Action(plan) => serialize_action(plan),
        Value::Array(items) => {
            let inner: Vec<String> = items
                .iter()
                .map(|i| serialize_value(i, param_map, collector))
                .collect();
            format!("[{}]", inner.join(", "))
        }
        Value::Object(entries) => {
            let inner: Vec<String> = entries
                .iter()
                .map(|(k, v)| {
                    let key = if is_plain_key(k) {
                        k.clone()
                    } else {
                        serde_json::to_string(k).unwrap_or_default()
                    };
                    format!("{key}: {}", serialize_value(v, param_map, collector))
                })
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
    }
}

fn serialize_action(plan: &ActionPlan) -> String {
    if plan.steps.len() == 1 {
        return serialize_step(&plan.steps[0]);
    }
    let steps: Vec<String> = plan.steps.iter().map(serialize_step).collect();
    format!("Action([{}])", steps.join(", "))
}

fn serialize_step(step: &ActionStep) -> String {
    match step {
        ActionStep::Run { statement_id, .. } => format!("@Run({statement_id})"),
        ActionStep::ContinueConversation { message, context } => {
            let msg = serde_json::to_string(message).unwrap_or_default();
            match context {
                Some(ctx) => format!("@ToAssistant({msg}, {})", serialize_plain_value(ctx)),
                None => format!("@ToAssistant({msg})"),
            }
        }
        ActionStep::OpenUrl { url } => {
            format!(
                "@OpenUrl({})",
                serde_json::to_string(url).unwrap_or_default()
            )
        }
        ActionStep::Set { target, value } => {
            let calls = std::collections::BTreeMap::new();
            format!("@Set({target}, {})", serialize_ast_node(value, &calls))
        }
        ActionStep::Reset { targets } => format!("@Reset({})", targets.join(", ")),
        ActionStep::Custom { name, params } => {
            let args: Vec<String> = params
                .iter()
                .map(|(_, v)| serialize_plain_value(v))
                .collect();
            format!("@{name}({})", args.join(", "))
        }
    }
}

/// A plain value as source, for action arguments.
fn serialize_plain_value(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => crate::value::number_to_string(*n),
        Value::String(s) => serde_json::to_string(s).unwrap_or_default(),
        Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(serialize_plain_value).collect();
            format!("[{}]", inner.join(", "))
        }
        Value::Object(entries) => {
            let inner: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{k}: {}", serialize_plain_value(v)))
                .collect();
            format!("{{{}}}", inner.join(", "))
        }
        Value::Ast(node) => serialize_ast_node(node, &std::collections::BTreeMap::new()),
        other => format!("\"{}\"", crate::value::js_string(other)),
    }
}

fn serialize_element_value(
    node: &ElementNode,
    param_map: &ParamMap,
    collector: &mut StatementCollector,
) -> String {
    if let Some(id) = &node.statement_id {
        if !collector.has(id) {
            let expr = serialize_element_expr(node, param_map, collector);
            collector.register(id, format!("{id} = {expr}"));
        }
        return id.clone();
    }
    serialize_element_expr(node, param_map, collector)
}

fn serialize_element_expr(
    node: &ElementNode,
    param_map: &ParamMap,
    collector: &mut StatementCollector,
) -> String {
    let Some(def) = param_map.component(&node.type_name) else {
        let fallback: Vec<String> = node
            .props
            .iter()
            .map(|(_, v)| serialize_value(v, param_map, collector))
            .collect();
        return format!("{}({})", node.type_name, fallback.join(", "));
    };

    let mut args: Vec<String> = Vec::new();
    for param in &def.params {
        let value = node.prop(&param.name).cloned().unwrap_or(Value::Null);
        args.push(serialize_value(&value, param_map, collector));
    }
    while let Some(last) = args.last() {
        if last != "null" {
            break;
        }
        let index = args.len() - 1;
        let Some(param) = def.params.get(index) else {
            break;
        };
        if param.required {
            break;
        }
        args.pop();
    }
    format!("{}({})", node.type_name, args.join(", "))
}

/// Convert an element tree back to source text.
pub fn json_to_openui(
    root: &ElementNode,
    param_map: &ParamMap,
    state_declarations: Option<&std::collections::BTreeMap<String, Value>>,
) -> String {
    let mut collector = StatementCollector::default();
    let root_expr = serialize_element_expr(root, param_map, &mut collector);
    let root_id = root
        .statement_id
        .clone()
        .unwrap_or_else(|| "root".to_string());

    let mut lines: Vec<String> = vec![format!("{root_id} = {root_expr}")];
    for (id, text) in &collector.statements {
        if id == &root_id {
            continue;
        }
        lines.push(text.clone());
    }
    if let Some(state) = state_declarations {
        for (name, value) in state {
            if matches!(value, Value::Null) {
                continue;
            }
            lines.push(format!(
                "{name} = {}",
                serialize_value(value, param_map, &mut collector)
            ));
        }
    }
    lines.join("\n")
}
