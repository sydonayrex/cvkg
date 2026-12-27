//! Schema-aware materialization: resolves references, maps positional
//! arguments to named props, validates them, applies defaults and lowers
//! literals to plain values while preserving runtime expressions as AST.

use crate::ast::AstNode;
use crate::builtins::{RESERVED_CALLS, get_call_defs, is_reserved_call};
use crate::types::CallKind;
use crate::types::{ElementNode, ParamDef};
use crate::validation::{
    Checked, MaterializeCtx, ValidationIssue, build_params_signature, push_validation_issue,
    validate_schema_value,
};
use crate::value::Value;

/// True when a materialized value still contains an AST node that needs
/// runtime evaluation, walking into arrays, elements and plain objects.
pub fn contains_dynamic_value(value: &Value) -> bool {
    match value {
        Value::Ast(_) => true,
        Value::Array(items) => items.iter().any(contains_dynamic_value),
        Value::Element(element) => {
            element.has_dynamic_props
                || element.props.iter().any(|(_, v)| contains_dynamic_value(v))
        }
        Value::Object(entries) => {
            // A `{steps: [...]}` literal is evaluated too, so data cannot pose
            // as custom action steps.
            if let Some((_, steps)) = entries.iter().find(|(k, _)| k == "steps")
                && matches!(steps, Value::Array(_))
            {
                return true;
            }
            entries.iter().any(|(_, v)| contains_dynamic_value(v))
        }
        _ => false,
    }
}

/// Tag an element with the statement it came from. An element already tagged
/// with another statement is a shared memoized node reached through an alias;
/// copy it.
pub fn with_statement_id(element: &ElementNode, id: &str) -> ElementNode {
    match &element.statement_id {
        None => {
            let mut copy = element.clone();
            copy.statement_id = Some(id.to_string());
            copy
        }
        Some(existing) if existing == id => element.clone(),
        Some(_) => {
            let mut copy = element.clone();
            copy.statement_id = Some(id.to_string());
            copy
        }
    }
}

/// Run `f` with the context's current statement id set to `id`.
pub fn with_statement<R>(
    ctx: &mut MaterializeCtx,
    id: &str,
    f: impl FnOnce(&mut MaterializeCtx) -> R,
) -> R {
    let prev = ctx.current_statement_id.replace(id.to_string());
    let out = f(ctx);
    ctx.current_statement_id = prev;
    out
}

fn is_runtime_call(name: &str, ctx: &MaterializeCtx) -> bool {
    get_call_defs(ctx.cat).contains_key(name) || is_reserved_call(name)
}

fn is_component_call(node: &AstNode) -> bool {
    match node {
        AstNode::Comp { name, fn_call, .. } => {
            !*fn_call && !crate::builtins::is_builtin(name) && !is_reserved_call(name)
        }
        _ => false,
    }
}

/// The literal value of an AST node, when it is one.
pub fn literal_value(node: &AstNode) -> Option<Value> {
    match node {
        AstNode::Str(s) => Some(Value::String(s.clone())),
        AstNode::Num(n) => Some(Value::Number(*n)),
        AstNode::Bool(b) => Some(Value::Bool(*b)),
        AstNode::Null => Some(Value::Null),
        AstNode::Arr(items) => {
            let mut out = Vec::new();
            for item in items {
                out.push(literal_value(item)?);
            }
            Some(Value::Array(out))
        }
        AstNode::Obj(entries) => {
            let mut out = Vec::new();
            for (k, v) in entries {
                out.push((k.clone(), literal_value(v)?));
            }
            Some(Value::object(out))
        }
        _ => None,
    }
}

/// Convert a plain value back to an equivalent literal AST.
pub fn to_literal_ast(value: &Value) -> AstNode {
    match value {
        Value::Null => AstNode::Null,
        Value::Bool(b) => AstNode::Bool(*b),
        Value::Number(n) => AstNode::Num(*n),
        Value::String(s) => AstNode::Str(s.clone()),
        Value::Array(items) => AstNode::Arr(items.iter().map(to_literal_ast).collect()),
        Value::Object(entries) => AstNode::Obj(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), to_literal_ast(v)))
                .collect(),
        ),
        _ => AstNode::Null,
    }
}

fn name_args(args: &[AstNode], params: &[ParamDef]) -> Vec<(String, AstNode)> {
    let mut named = Vec::new();
    for (i, param) in params.iter().enumerate() {
        let Some(arg) = args.get(i) else {
            break;
        };
        named.push((param.name.clone(), arg.clone()));
    }
    named
}

fn get_named<'a>(named: &'a [(String, AstNode)], name: &str) -> Option<&'a AstNode> {
    named.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

fn set_named(named: &mut Vec<(String, AstNode)>, name: &str, value: AstNode) {
    if let Some(slot) = named.iter_mut().find(|(k, _)| k == name) {
        slot.1 = value;
    } else {
        named.push((name.to_string(), value));
    }
}

fn remove_named(named: &mut Vec<(String, AstNode)>, name: &str) {
    named.retain(|(k, _)| k != name);
}

fn map_call_args(
    name: &str,
    args: &[AstNode],
    def: &crate::types::CallDef,
    ctx: &mut MaterializeCtx,
) -> Option<Vec<(String, AstNode)>> {
    let params = &def.params;
    if args.len() > params.len() {
        push_validation_issue(
            ctx,
            name,
            "",
            ValidationIssue::ExcessArgs {
                declared: params.len(),
                got: args.len(),
            },
        );
    }
    let mut mapped = name_args(args, params);
    let mut invalid = false;
    let errors_before = ctx.errors.len();
    for p in params {
        let arg = get_named(&mapped, &p.name).cloned();
        let lit = match &arg {
            Some(arg) => match literal_value(arg) {
                Some(v) => Some(v),
                None => continue,
            },
            None => Some(Value::Null),
        };
        let lit = lit.unwrap_or(Value::Null);
        // A missing argument reads as undefined; only null is a language value.
        let missing = arg.is_none();
        if missing || lit.is_null() {
            if !p.required || p.default_value.is_some() {
                continue;
            }
            if arg.is_some()
                && lit.is_null()
                && p.schema
                    .as_ref()
                    .map(crate::validation::allows_null)
                    .unwrap_or(false)
            {
                continue;
            }
            push_validation_issue(
                ctx,
                name,
                &format!("/{}", p.name),
                if arg.is_some() {
                    ValidationIssue::NullRequired {
                        signature: Some(build_params_signature(name, params)),
                    }
                } else {
                    ValidationIssue::MissingRequired {
                        signature: Some(build_params_signature(name, params)),
                    }
                },
            );
            invalid = true;
            continue;
        }
        let Some(schema) = &p.schema else {
            continue;
        };
        let next = validate_schema_value(&lit, schema, name, &format!("/{}", p.name), ctx);
        let next = match next {
            Checked::Invalid => {
                crate::validation::resolve_invalid_value(p.required, p.default_value.as_ref())
            }
            other => other,
        };
        match next {
            Checked::Invalid => invalid = true,
            Checked::Omit => remove_named(&mut mapped, &p.name),
            Checked::Keep(v) => {
                if !crate::value::deep_eq(&v, &lit) {
                    set_named(&mut mapped, &p.name, to_literal_ast(&v));
                }
            }
        }
    }
    // An action never runs with a value the model did not write.
    if def.kind == CallKind::Action && ctx.errors.len() > errors_before {
        invalid = true;
    }
    if invalid { None } else { Some(mapped) }
}

fn materialize_call(
    node: &AstNode,
    ctx: &mut MaterializeCtx,
    materialize_arg: &mut dyn FnMut(&mut MaterializeCtx, &AstNode) -> AstNode,
) -> AstNode {
    let AstNode::Comp { name, args, .. } = node else {
        return node.clone();
    };
    let args: Vec<AstNode> = args.iter().map(|a| materialize_arg(ctx, a)).collect();
    let def = get_call_defs(ctx.cat).get(name).cloned();
    let Some(def) = def else {
        let mut out = node.clone();
        if let AstNode::Comp { args: slot, .. } = &mut out {
            *slot = args;
        }
        return out;
    };
    if def.lazy {
        let mut out = node.clone();
        if let AstNode::Comp { args: slot, .. } = &mut out {
            *slot = args;
        }
        return out;
    }
    let mapped = if def.builtin {
        Some(name_args(&args, &def.params))
    } else {
        map_call_args(name, &args, &def, ctx)
    };
    match mapped {
        Some(mapped) => {
            let mut out = node.clone();
            if let AstNode::Comp {
                args: slot,
                mapped_props,
                ..
            } = &mut out
            {
                *slot = args;
                *mapped_props = Some(mapped);
            }
            out
        }
        None => {
            if def.kind == CallKind::Action {
                AstNode::comp("Action", vec![AstNode::Arr(Vec::new())])
            } else {
                AstNode::Null
            }
        }
    }
}

fn materialize_lazy_builtin(
    node: &AstNode,
    ctx: &mut MaterializeCtx,
    scoped_refs: &std::collections::BTreeSet<String>,
) -> Option<AstNode> {
    let AstNode::Comp { name, args, .. } = node else {
        return None;
    };
    let def = get_call_defs(ctx.cat).get(name)?;
    if def.kind != CallKind::Function || !def.lazy || args.len() < 3 {
        return None;
    }
    let var_arg = &args[1];
    let var_name = match var_arg {
        AstNode::Ref(n) => n.clone(),
        AstNode::Str(s) => s.clone(),
        _ => return None,
    };
    let mut next_scoped = scoped_refs.clone();
    next_scoped.insert(var_name);
    let mut recursed = Vec::with_capacity(args.len());
    for (i, arg) in args.iter().enumerate() {
        if i == 1 {
            recursed.push(arg.clone());
        } else {
            recursed.push(materialize_expr_internal(arg, ctx, &next_scoped));
        }
    }
    let mut out = node.clone();
    if let AstNode::Comp { args: slot, .. } = &mut out {
        *slot = recursed;
    }
    Some(out)
}

fn materialize_expr_internal(
    node: &AstNode,
    ctx: &mut MaterializeCtx,
    scoped_refs: &std::collections::BTreeSet<String>,
) -> AstNode {
    match node {
        AstNode::Ref(n) => {
            if scoped_refs.contains(n) {
                node.clone()
            } else {
                resolve_ref_expr(n, ctx)
            }
        }
        AstNode::Ph(_) => node.clone(),
        AstNode::Comp { name, fn_call, .. } => {
            if *fn_call && !is_runtime_call(name, ctx) {
                push_validation_issue(ctx, name, "", ValidationIssue::UnknownFunction);
                return AstNode::Null;
            }
            if let Some(lazy) = materialize_lazy_builtin(node, ctx, scoped_refs) {
                return lazy;
            }
            if is_runtime_call(name, ctx) {
                return materialize_call(node, ctx, &mut |ctx, a| {
                    materialize_expr_internal(a, ctx, scoped_refs)
                });
            }
            let AstNode::Comp { args, .. } = node else {
                unreachable!()
            };
            let recursed_args: Vec<AstNode> = args
                .iter()
                .map(|a| materialize_expr_internal(a, ctx, scoped_refs))
                .collect();
            if let Some(def) = ctx.cat.and_then(|cat| cat.components.get(name)).cloned() {
                let mut mapped = Vec::new();
                for (i, param) in def.params.iter().enumerate() {
                    if let Some(arg) = recursed_args.get(i) {
                        mapped.push((param.name.clone(), arg.clone()));
                    }
                }
                let mut out = node.clone();
                if let AstNode::Comp {
                    args: slot,
                    mapped_props,
                    ..
                } = &mut out
                {
                    *slot = recursed_args;
                    *mapped_props = Some(mapped);
                }
                return out;
            }
            let available: Option<Vec<String>> =
                ctx.cat.map(|c| c.components.keys().cloned().collect());
            push_validation_issue(
                ctx,
                name,
                "",
                ValidationIssue::UnknownComponent { available },
            );
            let mut out = node.clone();
            if let AstNode::Comp { args: slot, .. } = &mut out {
                *slot = recursed_args;
            }
            out
        }
        AstNode::Arr(items) => AstNode::Arr(
            items
                .iter()
                .map(|e| materialize_expr_internal(e, ctx, scoped_refs))
                .collect(),
        ),
        AstNode::Obj(entries) => AstNode::Obj(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), materialize_expr_internal(v, ctx, scoped_refs)))
                .collect(),
        ),
        AstNode::BinOp { op, left, right } => AstNode::BinOp {
            op: *op,
            left: Box::new(materialize_expr_internal(left, ctx, scoped_refs)),
            right: Box::new(materialize_expr_internal(right, ctx, scoped_refs)),
        },
        AstNode::UnaryOp { op, operand } => AstNode::UnaryOp {
            op: *op,
            operand: Box::new(materialize_expr_internal(operand, ctx, scoped_refs)),
        },
        AstNode::Ternary { cond, then, else_ } => AstNode::Ternary {
            cond: Box::new(materialize_expr_internal(cond, ctx, scoped_refs)),
            then: Box::new(materialize_expr_internal(then, ctx, scoped_refs)),
            else_: Box::new(materialize_expr_internal(else_, ctx, scoped_refs)),
        },
        AstNode::Member { obj, field } => AstNode::Member {
            obj: Box::new(materialize_expr_internal(obj, ctx, scoped_refs)),
            field: field.clone(),
        },
        AstNode::Index { obj, index } => AstNode::Index {
            obj: Box::new(materialize_expr_internal(obj, ctx, scoped_refs)),
            index: Box::new(materialize_expr_internal(index, ctx, scoped_refs)),
        },
        AstNode::Assign { target, value } => AstNode::Assign {
            target: target.clone(),
            value: Box::new(materialize_expr_internal(value, ctx, scoped_refs)),
        },
        _ => node.clone(),
    }
}

/// Normalize an AST node for use inside runtime expressions.
pub fn materialize_expr(node: &AstNode, ctx: &mut MaterializeCtx) -> AstNode {
    materialize_expr_internal(node, ctx, &std::collections::BTreeSet::new())
}

fn resolve_ref_expr(name: &str, ctx: &mut MaterializeCtx) -> AstNode {
    if ctx.visited.contains(name) {
        ctx.unres.push(name.to_string());
        return AstNode::Ph(name.to_string());
    }
    let Some(target) = ctx.syms.get(name).cloned() else {
        ctx.unres.push(name.to_string());
        return AstNode::Ph(name.to_string());
    };
    if let Some(unreached) = &mut ctx.unreached {
        unreached.remove(name);
    }
    if let AstNode::Comp { name: call, .. } = &target
        && is_reserved_call(call)
    {
        return AstNode::RuntimeRef {
            name: name.to_string(),
            ref_type: if call == RESERVED_CALLS[1] {
                crate::ast::RefType::Mutation
            } else {
                crate::ast::RefType::Query
            },
        };
    }
    if let Some(memo) = ctx.memo_expr.get(name) {
        return memo.clone();
    }
    ctx.visited.insert(name.to_string());
    let unres_before = ctx.unres.len();
    let value = with_statement(ctx, name, |ctx| materialize_expr(&target, ctx));
    ctx.visited.remove(name);
    if ctx.unres.len() == unres_before {
        ctx.memo_expr.insert(name.to_string(), value.clone());
    }
    value
}

fn resolve_ref_value(name: &str, ctx: &mut MaterializeCtx) -> Value {
    if ctx.visited.contains(name) {
        ctx.unres.push(name.to_string());
        return Value::Null;
    }
    let Some(target) = ctx.syms.get(name).cloned() else {
        ctx.unres.push(name.to_string());
        return Value::Null;
    };
    if let Some(unreached) = &mut ctx.unreached {
        unreached.remove(name);
    }
    if let AstNode::Comp { name: call, .. } = &target
        && is_reserved_call(call)
    {
        return Value::Ast(Box::new(AstNode::RuntimeRef {
            name: name.to_string(),
            ref_type: if call == RESERVED_CALLS[1] {
                crate::ast::RefType::Mutation
            } else {
                crate::ast::RefType::Query
            },
        }));
    }
    if let Some(memo) = ctx.memo_value.get(name) {
        return memo.clone();
    }
    ctx.visited.insert(name.to_string());
    let unres_before = ctx.unres.len();
    let value = with_statement(ctx, name, |ctx| {
        let mut value = materialize_value(&target, ctx);
        if let Value::Element(element) = &value {
            value = Value::Element(Box::new(with_statement_id(element, name)));
        }
        value
    });
    ctx.visited.remove(name);
    if ctx.unres.len() == unres_before {
        ctx.memo_value.insert(name.to_string(), value.clone());
    }
    value
}

/// Schema-aware materialization of a statement expression to a value.
pub fn materialize_value(node: &AstNode, ctx: &mut MaterializeCtx) -> Value {
    match node {
        AstNode::Ref(n) => resolve_ref_value(n, ctx),
        AstNode::Str(s) => Value::String(s.clone()),
        AstNode::Num(n) => Value::Number(*n),
        AstNode::Bool(b) => Value::Bool(*b),
        AstNode::Null | AstNode::Ph(_) => Value::Null,
        AstNode::Arr(items) => {
            let mut out = Vec::new();
            for item in items {
                if matches!(item, AstNode::Ph(_)) {
                    continue;
                }
                let from_comp_or_ref = matches!(item, AstNode::Comp { .. } | AstNode::Ref(_));
                let value = materialize_value(item, ctx);
                if matches!(value, Value::Null) && from_comp_or_ref {
                    continue;
                }
                out.push(value);
            }
            Value::Array(out)
        }
        AstNode::Obj(entries) => Value::object(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), materialize_value(v, ctx))),
        ),
        AstNode::Comp {
            name,
            args,
            fn_call,
            component_id,
            ..
        } => {
            if *fn_call && !is_runtime_call(name, ctx) {
                push_validation_issue(ctx, name, "", ValidationIssue::UnknownFunction);
                return Value::Null;
            }
            if is_reserved_call(name) {
                push_validation_issue(ctx, name, "", ValidationIssue::InlineReserved);
                return Value::Null;
            }
            if is_runtime_call(name, ctx) {
                if let Some(lazy) =
                    materialize_lazy_builtin(node, ctx, &std::collections::BTreeSet::new())
                {
                    return Value::Ast(Box::new(lazy));
                }
                let call = materialize_call(node, ctx, &mut |ctx, a| materialize_expr(a, ctx));
                return match call {
                    AstNode::Null => Value::Null,
                    other => Value::Ast(Box::new(other)),
                };
            }
            let def = ctx.cat.and_then(|c| c.components.get(name)).cloned();
            let mut props: Vec<(String, Value)> = Vec::new();
            if let Some(def) = &def {
                let mut drop_component = false;
                for (i, param) in def.params.iter().enumerate() {
                    let Some(arg) = args.get(i) else {
                        break;
                    };
                    let value = materialize_value(arg, ctx);
                    props.push((param.name.clone(), value.clone()));
                    let Some(schema) = &param.schema else {
                        continue;
                    };
                    let next = validate_schema_value(
                        &value,
                        schema,
                        name,
                        &format!("/{}", param.name),
                        ctx,
                    );
                    let next = match next {
                        Checked::Invalid => {
                            match crate::validation::resolve_invalid_value(
                                param.required,
                                param.default_value.as_ref(),
                            ) {
                                Checked::Invalid => {
                                    drop_component = true;
                                    continue;
                                }
                                Checked::Omit => {
                                    props.retain(|(k, _)| k != &param.name);
                                    continue;
                                }
                                Checked::Keep(v) => Checked::Keep(v),
                            }
                        }
                        other => other,
                    };
                    match next {
                        Checked::Keep(v) => {
                            if let Some(slot) = props.iter_mut().find(|(k, _)| k == &param.name) {
                                slot.1 = v;
                            }
                        }
                        Checked::Omit => props.retain(|(k, _)| k != &param.name),
                        Checked::Invalid => unreachable!(),
                    }
                }
                if args.len() > def.params.len() {
                    push_validation_issue(
                        ctx,
                        name,
                        "",
                        ValidationIssue::ExcessArgs {
                            declared: def.params.len(),
                            got: args.len(),
                        },
                    );
                }
                let prop = |props: &Vec<(String, Value)>, key: &str| -> Option<Value> {
                    props.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
                };
                let missing: Vec<&ParamDef> = def
                    .params
                    .iter()
                    .filter(|p| {
                        p.required
                            && match prop(&props, &p.name) {
                                None => true,
                                Some(Value::Null) => !p
                                    .schema
                                    .as_ref()
                                    .map(crate::validation::allows_null)
                                    .unwrap_or(false),
                                _ => false,
                            }
                    })
                    .collect();
                if !missing.is_empty() {
                    let mut still_invalid = Vec::new();
                    for p in missing {
                        if let Some(default) = &p.default_value {
                            let default = crate::value::from_json(default);
                            if let Some(slot) = props.iter_mut().find(|(k, _)| k == &p.name) {
                                slot.1 = default;
                            } else {
                                props.push((p.name.clone(), default));
                            }
                        } else {
                            still_invalid.push(p);
                        }
                    }
                    if !still_invalid.is_empty() {
                        for p in still_invalid {
                            let present = props.iter().any(|(k, _)| k == &p.name);
                            push_validation_issue(
                                ctx,
                                name,
                                &format!("/{}", p.name),
                                if present {
                                    ValidationIssue::NullRequired {
                                        signature: Some(build_params_signature(name, &def.params)),
                                    }
                                } else {
                                    ValidationIssue::MissingRequired {
                                        signature: Some(build_params_signature(name, &def.params)),
                                    }
                                },
                            );
                        }
                        return Value::Null;
                    }
                }
                if drop_component {
                    return Value::Null;
                }
            } else {
                let available: Option<Vec<String>> =
                    ctx.cat.map(|c| c.components.keys().cloned().collect());
                push_validation_issue(
                    ctx,
                    name,
                    "",
                    ValidationIssue::UnknownComponent { available },
                );
                return Value::Null;
            }
            let has_dynamic = props.iter().any(|(_, v)| contains_dynamic_value(v));
            Value::Element(Box::new(ElementNode {
                type_name: name.clone(),
                props,
                statement_id: None,
                component_id: component_id.clone(),
                partial: ctx.partial,
                has_dynamic_props: has_dynamic,
            }))
        }
        other => Value::Ast(Box::new(materialize_expr(other, ctx))),
    }
}

/// True when a node is a plain (non-call, non-reserved) component call.
pub fn is_plain_component_call(node: &AstNode) -> bool {
    is_component_call(node)
}
