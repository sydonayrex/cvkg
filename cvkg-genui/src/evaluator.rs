//! AST evaluator: resolves expressions to runtime values. Framework-free and
//! side-effect free; actions and queries are represented as deferred plans.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use serde_json::Value as Json;

use crate::ast::{AstNode, BinOp, RefType, UnaryOp};
use crate::builtins::{BUILTIN_STEP_NAMES, is_builtin_function, is_lazy_builtin, is_step};
use crate::types::{ActionPlan, ActionStep, ElementNode};
use crate::validation::{
    Checked, MaterializeCtx, allows_null, get_schema_default_value, validate_schema_value,
};
use crate::value::{
    Value, index, js_string, locale_compare, loose_eq, member, number_to_string, str_to_number,
    to_number, truthy,
};

/// A host function implementation.
pub type HostFunction = Arc<dyn Fn(&[(String, Value)]) -> Result<Value, String> + Send + Sync>;

/// A library function as the evaluator runs it.
#[derive(Clone)]
pub struct RuntimeFunction {
    /// JSON Schema of the params.
    pub params: Json,
    /// Optional JSON Schema of the return value.
    pub returns: Option<Json>,
    /// The host implementation.
    pub call: HostFunction,
}

impl std::fmt::Debug for RuntimeFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeFunction")
            .field("params", &self.params)
            .finish()
    }
}

/// Functions available by name.
pub type FunctionRegistry = BTreeMap<String, RuntimeFunction>;

/// Custom action params schemas by name.
pub type ActionRegistry = BTreeMap<String, Json>;

/// What evaluation reads and reports.
pub trait EvaluationContext {
    /// Read a `$variable` from the state store.
    fn get_state(&self, name: &str) -> Value;
    /// Resolve a statement reference to its evaluated value.
    fn resolve_ref(&mut self, name: &str) -> Value;
    /// Extra `$name` scope (loop variables, `$value`).
    fn extra_scope(&self) -> Option<&BTreeMap<String, Value>> {
        None
    }
    /// A library function by name.
    fn function(&self, name: &str) -> Option<&RuntimeFunction> {
        let _ = name;
        None
    }
    /// A custom action's params schema by name.
    fn action_schema(&self, name: &str) -> Option<&Json> {
        let _ = name;
        None
    }
    /// Report a runtime error (a failing library call, a bad return value).
    fn report_error(&mut self, message: String) {
        let _ = message;
    }
}

/// Options that shape evaluation of component trees.
#[derive(Clone, Copy, Default)]
pub struct EvalOptions<'a> {
    /// Whether the library schema is available (enables binding detection).
    pub schema_ctx: bool,
    /// Bindable props per component.
    pub reactive_props: Option<&'a BTreeMap<String, BTreeSet<String>>>,
}

impl EvalOptions<'_> {
    fn is_reactive(&self, component: &str, prop: &str) -> bool {
        self.reactive_props
            .map(|m| m.get(component).map(|s| s.contains(prop)).unwrap_or(false))
            .unwrap_or(false)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Main evaluation
// ─────────────────────────────────────────────────────────────────────────────

/// Evaluate an AST node to a runtime value.
pub fn evaluate(node: &AstNode, ctx: &mut dyn EvaluationContext, opts: EvalOptions) -> Value {
    match node {
        AstNode::Str(s) => Value::String(s.clone()),
        AstNode::Num(n) => Value::Number(*n),
        AstNode::Bool(b) => Value::Bool(*b),
        AstNode::Null | AstNode::Ph(_) => Value::Null,
        AstNode::StateRef(name) => ctx
            .extra_scope()
            .and_then(|scope| scope.get(name))
            .cloned()
            .unwrap_or_else(|| ctx.get_state(name)),
        AstNode::Ref(name) | AstNode::RuntimeRef { name, .. } => ctx.resolve_ref(name),
        AstNode::Arr(items) => {
            Value::Array(items.iter().map(|item| evaluate(item, ctx, opts)).collect())
        }
        AstNode::Obj(entries) => Value::object(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), evaluate(v, ctx, opts))),
        ),
        AstNode::Comp {
            name,
            args,
            mapped_props,
            ..
        } => {
            if is_builtin_function(name) {
                if is_lazy_builtin(name) {
                    return evaluate_lazy_builtin(name, args, ctx, opts);
                }
                let args = evaluate_args(name, args, mapped_props, ctx, opts);
                return evaluate_builtin_function(name, &args);
            }
            if is_step(name, &[]) {
                return Value::Action(evaluate_action_call(name, args, mapped_props, ctx, opts));
            }
            if let Some(function) = ctx.function(name).cloned() {
                return call_function(name, &function, args, mapped_props, ctx, opts);
            }
            if let Some(schema) = ctx.action_schema(name).cloned() {
                let schema_key = name.clone();
                let args = call_args(args, mapped_props, &schema, ctx, opts);
                if misses_required(&args, &schema) {
                    return Value::Action(ActionPlan::default());
                }
                let params = check_value(
                    Value::Object(args.clone()),
                    &schema,
                    &schema_key,
                    "",
                    ctx,
                    true,
                );
                return match params {
                    Checked::Invalid => Value::Action(ActionPlan::default()),
                    Checked::Keep(Value::Object(params)) => {
                        Value::Action(ActionPlan::one(ActionStep::Custom {
                            name: name.clone(),
                            params,
                        }))
                    }
                    _ => Value::Action(ActionPlan::default()),
                };
            }
            if let Some(mapped) = mapped_props {
                let props = evaluate_component_props(name, mapped, ctx, opts);
                return Value::Element(Box::new(ElementNode {
                    type_name: name.clone(),
                    props,
                    statement_id: None,
                    component_id: None,
                    partial: false,
                    has_dynamic_props: true,
                }));
            }
            Value::Null
        }
        AstNode::BinOp { op, left, right } => {
            if *op == BinOp::And {
                let left = evaluate(left, ctx, opts);
                return if truthy(&left) {
                    evaluate(right, ctx, opts)
                } else {
                    left
                };
            }
            if *op == BinOp::Or {
                let left = evaluate(left, ctx, opts);
                return if truthy(&left) {
                    left
                } else {
                    evaluate(right, ctx, opts)
                };
            }
            let left = evaluate(left, ctx, opts);
            let right = evaluate(right, ctx, opts);
            match op {
                BinOp::Add => {
                    if matches!(left, Value::String(_)) || matches!(right, Value::String(_)) {
                        let l = if left.is_null() {
                            String::new()
                        } else {
                            js_string(&left)
                        };
                        let r = if right.is_null() {
                            String::new()
                        } else {
                            js_string(&right)
                        };
                        Value::String(format!("{l}{r}"))
                    } else {
                        Value::Number(to_number(&left) + to_number(&right))
                    }
                }
                BinOp::Sub => Value::Number(to_number(&left) - to_number(&right)),
                BinOp::Mul => Value::Number(to_number(&left) * to_number(&right)),
                BinOp::Div => {
                    if to_number(&right) == 0.0 {
                        Value::Number(0.0)
                    } else {
                        Value::Number(to_number(&left) / to_number(&right))
                    }
                }
                BinOp::Mod => {
                    if to_number(&right) == 0.0 {
                        Value::Number(0.0)
                    } else {
                        Value::Number(to_number(&left) % to_number(&right))
                    }
                }
                BinOp::Eq => Value::Bool(loose_eq(&left, &right)),
                BinOp::Ne => Value::Bool(!loose_eq(&left, &right)),
                BinOp::Gt => Value::Bool(to_number(&left) > to_number(&right)),
                BinOp::Lt => Value::Bool(to_number(&left) < to_number(&right)),
                BinOp::Ge => Value::Bool(to_number(&left) >= to_number(&right)),
                BinOp::Le => Value::Bool(to_number(&left) <= to_number(&right)),
                BinOp::And | BinOp::Or => unreachable!(),
            }
        }
        AstNode::UnaryOp { op, operand } => {
            let value = evaluate(operand, ctx, opts);
            match op {
                UnaryOp::Not => Value::Bool(!truthy(&value)),
                UnaryOp::Neg => Value::Number(-to_number(&value)),
            }
        }
        AstNode::Ternary { cond, then, else_ } => {
            let cond = evaluate(cond, ctx, opts);
            if truthy(&cond) {
                evaluate(then, ctx, opts)
            } else {
                evaluate(else_, ctx, opts)
            }
        }
        AstNode::Member { obj, field } => {
            let obj = evaluate(obj, ctx, opts);
            member(&obj, field)
        }
        AstNode::Index { obj, index } => {
            let obj = evaluate(obj, ctx, opts);
            let idx = evaluate(index, ctx, opts);
            crate::value::index(&obj, &idx)
        }
        AstNode::Assign { target, value } => Value::Binding {
            target: target.clone(),
            expr: Box::new(value.as_ref().clone()),
        },
    }
}

fn evaluate_args(
    name: &str,
    args: &[AstNode],
    mapped_props: &Option<Vec<(String, AstNode)>>,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> Vec<(String, Value)> {
    let params: Vec<String> = crate::builtins::builtin_call_defs()
        .get(name)
        .map(|d| d.params.iter().map(|p| p.name.clone()).collect())
        .unwrap_or_default();
    let named: Vec<(String, AstNode)> = match mapped_props {
        Some(mapped) => mapped.clone(),
        None => args
            .iter()
            .enumerate()
            .filter_map(|(i, arg)| params.get(i).map(|p| (p.clone(), arg.clone())))
            .collect(),
    };
    named
        .into_iter()
        .map(|(key, node)| (key, evaluate(&node, ctx, opts)))
        .collect()
}

fn arg<'a>(args: &'a [(String, Value)], name: &str) -> Option<&'a Value> {
    args.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn array_arg(args: &[(String, Value)], name: &str) -> Vec<Value> {
    match arg(args, name) {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}

/// Evaluate a built-in function call.
pub fn evaluate_builtin_function(name: &str, args: &[(String, Value)]) -> Value {
    match name {
        "Count" => Value::Number(match arg(args, "array") {
            Some(Value::Array(items)) => items.len() as f64,
            _ => 0.0,
        }),
        "First" => match arg(args, "array") {
            Some(Value::Array(items)) => items.first().cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Last" => match arg(args, "array") {
            Some(Value::Array(items)) => items.last().cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Sum" => Value::Number(array_arg(args, "numbers").iter().map(to_number).sum()),
        "Avg" => {
            let numbers = array_arg(args, "numbers");
            if numbers.is_empty() {
                Value::Number(0.0)
            } else {
                let sum: f64 = numbers.iter().map(to_number).sum();
                Value::Number(sum / numbers.len() as f64)
            }
        }
        "Min" => {
            let numbers = array_arg(args, "numbers");
            if numbers.is_empty() {
                Value::Number(0.0)
            } else {
                Value::Number(numbers.iter().map(to_number).fold(f64::INFINITY, f64::min))
            }
        }
        "Max" => {
            let numbers = array_arg(args, "numbers");
            if numbers.is_empty() {
                Value::Number(0.0)
            } else {
                Value::Number(
                    numbers
                        .iter()
                        .map(to_number)
                        .fold(f64::NEG_INFINITY, f64::max),
                )
            }
        }
        "Sort" => {
            let array = arg(args, "array").cloned().unwrap_or(Value::Null);
            let Value::Array(items) = array else {
                return array;
            };
            let field = arg(args, "field").map(js_string).unwrap_or_default();
            let desc = arg(args, "direction")
                .map(|d| js_string(d) == "desc")
                .unwrap_or(false);
            let mut items = items;
            items.sort_by(|a, b| {
                let av = if field.is_empty() { a.clone() } else { member(a, &field) };
                let bv = if field.is_empty() { b.clone() } else { member(b, &field) };
                let a_numeric = matches!(&av, Value::Number(_))
                    || matches!(&av, Value::String(s) if !s.is_empty() && !str_to_number(s).is_nan());
                let b_numeric = matches!(&bv, Value::Number(_))
                    || matches!(&bv, Value::String(s) if !s.is_empty() && !str_to_number(s).is_nan());
                let ord = if a_numeric && b_numeric {
                    to_number(&av).partial_cmp(&to_number(&bv)).unwrap_or(std::cmp::Ordering::Equal)
                } else {
                    let a_str = if av.is_null() { String::new() } else { js_string(&av) };
                    let b_str = if bv.is_null() { String::new() } else { js_string(&bv) };
                    locale_compare(&a_str, &b_str)
                };
                if desc { ord.reverse() } else { ord }
            });
            Value::Array(items)
        }
        "Filter" => {
            let Value::Array(items) = arg(args, "array").cloned().unwrap_or(Value::Null) else {
                return Value::Array(Vec::new());
            };
            let field = arg(args, "field").map(js_string).unwrap_or_default();
            let operator = arg(args, "operator")
                .map(js_string)
                .unwrap_or_else(|| "==".into());
            let value = arg(args, "value").cloned().unwrap_or(Value::Null);
            Value::Array(
                items
                    .into_iter()
                    .filter(|item| {
                        let v = if field.is_empty() {
                            item.clone()
                        } else {
                            member(item, &field)
                        };
                        match operator.as_str() {
                            "==" => loose_eq(&v, &value),
                            "!=" => !loose_eq(&v, &value),
                            ">" => to_number(&v) > to_number(&value),
                            "<" => to_number(&v) < to_number(&value),
                            ">=" => to_number(&v) >= to_number(&value),
                            "<=" => to_number(&v) <= to_number(&value),
                            "contains" => js_string(&v).contains(&js_string(&value)),
                            _ => false,
                        }
                    })
                    .collect(),
            )
        }
        "Round" => {
            let decimals = arg(args, "decimals").map(to_number).unwrap_or(0.0);
            let factor = 10f64.powf(decimals);
            elementwise(arg(args, "number").cloned().unwrap_or(Value::Null), &|n| {
                // JavaScript Math.round: half rounds up (towards +Infinity).
                (n * factor + 0.5).floor() / factor
            })
        }
        "Abs" => elementwise(arg(args, "number").cloned().unwrap_or(Value::Null), &|n| {
            n.abs()
        }),
        "Floor" => elementwise(arg(args, "number").cloned().unwrap_or(Value::Null), &|n| {
            n.floor()
        }),
        "Ceil" => elementwise(arg(args, "number").cloned().unwrap_or(Value::Null), &|n| {
            n.ceil()
        }),
        _ => Value::Null,
    }
}

fn elementwise(value: Value, f: &dyn Fn(f64) -> f64) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(|i| elementwise(i, f)).collect()),
        other => Value::Number(f(to_number(&other))),
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Lazy builtins and steps
// ─────────────────────────────────────────────────────────────────────────────

fn evaluate_lazy_builtin(
    name: &str,
    args: &[AstNode],
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> Value {
    if name != "Each" {
        return Value::Null;
    }
    if args.len() < 3 {
        return Value::Array(Vec::new());
    }
    let array = evaluate(&args[0], ctx, opts);
    let Value::Array(items) = array else {
        return Value::Array(Vec::new());
    };
    let var_name = match &args[1] {
        AstNode::Ref(n) => Some(n.clone()),
        AstNode::Str(s) => Some(s.clone()),
        _ => None,
    };
    let Some(var_name) = var_name else {
        return Value::Array(Vec::new());
    };
    let template = &args[2];
    let out: Vec<Value> = items
        .into_iter()
        .map(|item| {
            let substituted = substitute_ref(template, &var_name, &item);
            let mut child = ScopedContext {
                inner: ctx,
                scope: BTreeMap::from([(var_name.clone(), item.clone())]),
            };
            let result = evaluate(&substituted, &mut child, opts);
            match result {
                Value::Element(element) => Value::Element(Box::new(evaluate_element_inline(
                    &element, &mut child, opts,
                ))),
                other => other,
            }
        })
        .collect();
    Value::Array(out)
}

/// A context that overlays one loop-variable binding on another.
struct ScopedContext<'a> {
    inner: &'a mut dyn EvaluationContext,
    scope: BTreeMap<String, Value>,
}

impl EvaluationContext for ScopedContext<'_> {
    fn get_state(&self, name: &str) -> Value {
        self.inner.get_state(name)
    }
    fn resolve_ref(&mut self, name: &str) -> Value {
        if let Some(value) = self.scope.get(name) {
            return value.clone();
        }
        self.inner.resolve_ref(name)
    }
    fn extra_scope(&self) -> Option<&BTreeMap<String, Value>> {
        Some(&self.scope)
    }
    fn function(&self, name: &str) -> Option<&RuntimeFunction> {
        self.inner.function(name)
    }
    fn action_schema(&self, name: &str) -> Option<&Json> {
        self.inner.action_schema(name)
    }
    fn report_error(&mut self, message: String) {
        self.inner.report_error(message)
    }
}

/// Replace loop-variable references with literal values so deferred action
/// expressions keep their scope.
fn substitute_ref(node: &AstNode, var_name: &str, value: &Value) -> AstNode {
    match node {
        AstNode::Ref(n) if n == var_name => crate::materialize::to_literal_ast(value),
        AstNode::Member { obj, field } => {
            let sub = substitute_ref(obj, var_name, value);
            if let AstNode::Obj(entries) = &sub
                && let Some((_, v)) = entries.iter().find(|(k, _)| k == field)
            {
                return v.clone();
            }
            AstNode::Member {
                obj: Box::new(sub),
                field: field.clone(),
            }
        }
        AstNode::Index { obj, index } => AstNode::Index {
            obj: Box::new(substitute_ref(obj, var_name, value)),
            index: Box::new(substitute_ref(index, var_name, value)),
        },
        AstNode::BinOp { op, left, right } => AstNode::BinOp {
            op: *op,
            left: Box::new(substitute_ref(left, var_name, value)),
            right: Box::new(substitute_ref(right, var_name, value)),
        },
        AstNode::UnaryOp { op, operand } => AstNode::UnaryOp {
            op: *op,
            operand: Box::new(substitute_ref(operand, var_name, value)),
        },
        AstNode::Ternary { cond, then, else_ } => AstNode::Ternary {
            cond: Box::new(substitute_ref(cond, var_name, value)),
            then: Box::new(substitute_ref(then, var_name, value)),
            else_: Box::new(substitute_ref(else_, var_name, value)),
        },
        AstNode::Arr(items) => AstNode::Arr(
            items
                .iter()
                .map(|i| substitute_ref(i, var_name, value))
                .collect(),
        ),
        AstNode::Obj(entries) => AstNode::Obj(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), substitute_ref(v, var_name, value)))
                .collect(),
        ),
        AstNode::Comp {
            name,
            args,
            mapped_props,
            fn_call,
            component_id,
        } => {
            let sub = |a: &AstNode| substitute_ref(a, var_name, value);
            AstNode::Comp {
                name: name.clone(),
                args: args.iter().map(sub).collect(),
                mapped_props: mapped_props
                    .as_ref()
                    .map(|m| m.iter().map(|(k, v)| (k.clone(), sub(v))).collect()),
                fn_call: *fn_call,
                component_id: component_id.clone(),
            }
        }
        AstNode::Assign { target, value: v } => AstNode::Assign {
            target: target.clone(),
            value: Box::new(substitute_ref(v, var_name, value)),
        },
        other => other.clone(),
    }
}

fn evaluate_action_call(
    name: &str,
    args: &[AstNode],
    mapped_props: &Option<Vec<(String, AstNode)>>,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> ActionPlan {
    if name == "Action" {
        let list = match args.first() {
            Some(first) => evaluate(first, ctx, opts),
            None => Value::Array(Vec::new()),
        };
        let values = match list {
            Value::Array(items) => items,
            other => vec![other],
        };
        let mut steps = Vec::new();
        for value in values {
            if let Value::Action(plan) = value {
                steps.extend(plan.steps);
            }
        }
        return ActionPlan { steps };
    }
    if BUILTIN_STEP_NAMES.contains(&name) {
        let step = match name {
            "Run" => match args.first() {
                Some(AstNode::RuntimeRef { name, ref_type }) => Some(ActionStep::Run {
                    statement_id: name.clone(),
                    ref_type: *ref_type,
                }),
                _ => None,
            },
            "Set" => match (args.first(), args.get(1)) {
                (Some(AstNode::StateRef(target)), Some(value)) => Some(ActionStep::Set {
                    target: target.clone(),
                    value: value.clone(),
                }),
                _ => None,
            },
            "Reset" => {
                let targets: Vec<String> = args
                    .iter()
                    .filter_map(|a| match a {
                        AstNode::StateRef(n) => Some(n.clone()),
                        _ => None,
                    })
                    .collect();
                if targets.is_empty() {
                    None
                } else {
                    Some(ActionStep::Reset { targets })
                }
            }
            "ToAssistant" => {
                let evaluated = evaluate_args(name, args, mapped_props, ctx, opts);
                let message = arg(&evaluated, "message")
                    .map(js_string)
                    .unwrap_or_default();
                let context = match arg(&evaluated, "context") {
                    None | Some(Value::Null) => None,
                    Some(v) => Some(v.clone()),
                };
                Some(ActionStep::ContinueConversation { message, context })
            }
            "OpenUrl" => {
                let evaluated = evaluate_args(name, args, mapped_props, ctx, opts);
                Some(ActionStep::OpenUrl {
                    url: arg(&evaluated, "url").map(js_string).unwrap_or_default(),
                })
            }
            _ => None,
        };
        return match step {
            Some(step) => ActionPlan::one(step),
            None => ActionPlan::default(),
        };
    }
    ActionPlan::default()
}

// ─────────────────────────────────────────────────────────────────────────────
// Library functions and component props
// ─────────────────────────────────────────────────────────────────────────────

/// A library function's or action's arguments: positional by schema order,
/// with explicit nulls for optional params omitted.
fn call_args(
    args: &[AstNode],
    mapped_props: &Option<Vec<(String, AstNode)>>,
    params: &Json,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> Vec<(String, Value)> {
    let names: Vec<String> = params
        .get("properties")
        .and_then(Json::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let named: Vec<(String, AstNode)> = match mapped_props {
        Some(mapped) => mapped.clone(),
        None => args
            .iter()
            .enumerate()
            .filter_map(|(i, a)| names.get(i).map(|n| (n.clone(), a.clone())))
            .collect(),
    };
    let required: Vec<String> = params
        .get("required")
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let mut out: Vec<(String, Value)> = named
        .into_iter()
        .map(|(k, node)| (k, evaluate(&node, ctx, opts)))
        .collect();
    out.retain(|(k, v)| !(v.is_null() && !required.contains(k)));
    out
}

fn call_function(
    name: &str,
    def: &RuntimeFunction,
    args: &[AstNode],
    mapped_props: &Option<Vec<(String, AstNode)>>,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> Value {
    let raw = call_args(args, mapped_props, &def.params, ctx, opts);
    if misses_required(&raw, &def.params) {
        return Value::Null;
    }
    let args = check_value(Value::Object(raw), &def.params, name, "", ctx, false);
    let Checked::Keep(args) = args else {
        return Value::Null;
    };
    let Value::Object(args) = args else {
        return Value::Null;
    };
    let result = match (def.call)(&args) {
        Ok(result) => result,
        Err(message) => {
            ctx.report_error(format!("@{name} threw: {message}"));
            return Value::Null;
        }
    };
    let Some(returns) = &def.returns else {
        return result;
    };
    match check_value(result, returns, name, "/returns", ctx, false) {
        Checked::Keep(v) => v,
        _ => Value::Null,
    }
}

fn misses_required(args: &[(String, Value)], params: &Json) -> bool {
    let required: Vec<&str> = params
        .get("required")
        .and_then(Json::as_array)
        .map(|a| a.iter().filter_map(Json::as_str).collect())
        .unwrap_or_default();
    let properties = params.get("properties");
    required.iter().any(|key| {
        let value = arg(args, key);
        let missing = value.map(Value::is_null).unwrap_or(true);
        if !missing {
            return false;
        }
        let schema = properties
            .and_then(|p| p.get(*key))
            .cloned()
            .unwrap_or(Json::Null);
        let present_null = matches!(value, Some(Value::Null));
        get_schema_default_value(&schema).is_none() && !(present_null && allows_null(&schema))
    })
}

fn check_value(
    value: Value,
    schema: &Json,
    name: &str,
    path: &str,
    ctx: &mut dyn EvaluationContext,
    strict: bool,
) -> Checked {
    let empty = BTreeMap::new();
    let mut mctx = MaterializeCtx::new(&empty, None);
    let checked = validate_schema_value(&value, schema, name, path, &mut mctx);
    let had_errors = !mctx.errors.is_empty();
    for error in mctx.errors {
        ctx.report_error(format!("@{name}: {}", error.message));
    }
    if strict && had_errors {
        Checked::Invalid
    } else {
        checked
    }
}

/// Evaluate an element's props with schema awareness (used for elements produced
/// inside expressions), recursing into nested elements.
pub fn evaluate_element_inline(
    element: &ElementNode,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> ElementNode {
    let mut out = element.clone();
    let mut props = Vec::with_capacity(element.props.len());
    for (key, value) in &element.props {
        let reactive = opts.is_reactive(&element.type_name, key);
        props.push((
            key.clone(),
            evaluate_prop_inline(value, ctx, opts, reactive),
        ));
    }
    out.props = props;
    out
}

/// Evaluate one prop value with schema awareness.
pub fn evaluate_prop_inline(
    value: &Value,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
    reactive: bool,
) -> Value {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
        Value::Binding { target, expr } => {
            if reactive && opts.schema_ctx {
                Value::Binding {
                    target: target.clone(),
                    expr: expr.clone(),
                }
            } else {
                ctx.get_state(target)
            }
        }
        Value::Ast(node) => match node.as_ref() {
            AstNode::StateRef(name) if reactive && opts.schema_ctx => Value::Binding {
                target: name.clone(),
                expr: Box::new(AstNode::StateRef("$value".to_string())),
            },
            _ => {
                let result = evaluate(node, ctx, opts);
                match result {
                    Value::Element(el) => {
                        Value::Element(Box::new(evaluate_element_inline(&el, ctx, opts)))
                    }
                    Value::Array(items) => Value::Array(
                        items
                            .into_iter()
                            .map(|item| match item {
                                Value::Element(el) => Value::Element(Box::new(
                                    evaluate_element_inline(&el, ctx, opts),
                                )),
                                other => other,
                            })
                            .collect(),
                    ),
                    Value::Binding { target, .. } if !(reactive && opts.schema_ctx) => {
                        ctx.get_state(&target)
                    }
                    other => other,
                }
            }
        },
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|v| evaluate_prop_inline(v, ctx, opts, reactive))
                .collect(),
        ),
        Value::Element(el) => Value::Element(Box::new(evaluate_element_inline(el, ctx, opts))),
        Value::Action(_) => value.clone(),
        Value::Object(entries) => {
            let needs = entries.iter().any(|(_, v)| {
                matches!(
                    v,
                    Value::Ast(_)
                        | Value::Element(_)
                        | Value::Action(_)
                        | Value::Binding { .. }
                        | Value::Array(_)
                        | Value::Object(_)
                )
            });
            if needs {
                Value::Object(
                    entries
                        .iter()
                        .map(|(k, v)| (k.clone(), evaluate_prop_inline(v, ctx, opts, reactive)))
                        .collect(),
                )
            } else {
                value.clone()
            }
        }
    }
}

fn evaluate_component_props(
    component: &str,
    mapped: &[(String, AstNode)],
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
) -> Vec<(String, Value)> {
    let mut props: Vec<(String, Value)> = Vec::new();
    for (key, val) in mapped {
        let reactive = opts.is_reactive(component, key);
        let value = match val {
            AstNode::StateRef(name) if reactive && opts.schema_ctx => Value::Binding {
                target: name.clone(),
                expr: Box::new(AstNode::StateRef("$value".to_string())),
            },
            AstNode::StateRef(name) if opts.schema_ctx => ctx.get_state(name),
            AstNode::StateRef(_) => Value::Ast(Box::new(val.clone())),
            _ => evaluate(val, ctx, opts),
        };
        props.push((key.clone(), value));
    }
    props
}

// ─────────────────────────────────────────────────────────────────────────────
// Root evaluation
// ─────────────────────────────────────────────────────────────────────────────

/// Evaluate the entry: `root`, or the component a runtime entry
/// (`rootExpression`) picks. Returns null when nothing renders.
pub fn evaluate_root(
    result: &crate::types::ParseResult,
    ctx: &mut dyn EvaluationContext,
    opts: EvalOptions,
    errors: &mut Vec<crate::types::GenUiError>,
) -> Option<ElementNode> {
    if let Some(root) = &result.root {
        return Some(evaluate_element_inline(root, ctx, opts));
    }
    let expression = result.root_expression.as_ref()?;
    let value = evaluate(expression, ctx, opts);
    match value {
        Value::Element(element) => Some(evaluate_element_inline(&element, ctx, opts)),
        _ => {
            errors.push(crate::types::GenUiError {
                source: crate::types::ErrorSource::Runtime,
                code: crate::types::ErrorCode::NoRoot,
                message: "root does not evaluate to a component".to_string(),
                statement_id: Some("root".to_string()),
                component: None,
                path: None,
                tool_name: None,
                hint: None,
                severity: None,
            });
            None
        }
    }
}

/// Unwrap `{ value, componentType }` form-field entries.
pub fn unwrap_field_value(value: &Value) -> Value {
    match value {
        Value::Object(entries) if entries.iter().any(|(k, _)| k == "value") => entries
            .iter()
            .find(|(k, _)| k == "value")
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::Null),
        other => other.clone(),
    }
}

/// `Number::toString` helper re-exported for hosts.
pub fn format_number(n: f64) -> String {
    number_to_string(n)
}

/// Index helper re-exported for hosts.
pub fn access_index(obj: &Value, idx: &Value) -> Value {
    index(obj, idx)
}

/// Ref type helper re-exported for hosts.
pub fn ref_type_name(ref_type: RefType) -> &'static str {
    match ref_type {
        RefType::Query => "query",
        RefType::Mutation => "mutation",
    }
}
