//! Source preprocessing (fences, comments), the batch parser and the streaming
//! parser. Entry selection, orphans, state defaults and query/mutation
//! extraction live here; expression lowering lives in
//! [`crate::materialize`].

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{AstNode, RefType};
use crate::builtins::{RESERVED_CALLS, is_builtin, is_reserved_call};
use crate::evaluator::{EvalOptions, EvaluationContext, evaluate};
use crate::expressions::parse_expression;
use crate::library::ParamMap;
use crate::materialize::{materialize_expr, materialize_value};
use crate::statements::{RawStmt, auto_close, split};
use crate::tokens::{TokenKind, tokenize};
use crate::types::{GenUiError, MutationStatement, ParseMeta, ParseResult, QueryStatement};
use crate::validation::{MaterializeCtx, NoRootReason, ValidationIssue, push_validation_issue};
use crate::value::Value;

// ─────────────────────────────────────────────────────────────────────────────
// Typed statements
// ─────────────────────────────────────────────────────────────────────────────

/// A `Query(...)`/`Mutation(...)` call shape.
#[derive(Clone, Debug)]
pub struct CallNode {
    /// `Query` or `Mutation`.
    pub callee: String,
    /// Positional arguments.
    pub args: Vec<AstNode>,
}

/// A classified statement.
#[derive(Clone, Debug)]
pub enum Statement {
    /// A plain value statement.
    Value {
        /// Statement name.
        id: String,
        /// Its expression.
        expr: AstNode,
    },
    /// A `$name = ...` state declaration.
    State {
        /// State name with `$`.
        id: String,
        /// Its default expression.
        init: AstNode,
    },
    /// A `Query(...)` statement.
    Query {
        /// Statement name.
        id: String,
        /// The call shape.
        call: CallNode,
        /// The full expression.
        expr: AstNode,
    },
    /// A `Mutation(...)` statement.
    Mutation {
        /// Statement name.
        id: String,
        /// The call shape.
        call: CallNode,
        /// The full expression.
        expr: AstNode,
    },
}

impl Statement {
    /// The statement's name.
    pub fn id(&self) -> &str {
        match self {
            Statement::Value { id, .. }
            | Statement::State { id, .. }
            | Statement::Query { id, .. }
            | Statement::Mutation { id, .. } => id,
        }
    }

    /// The expression or init of the statement.
    pub fn expr(&self) -> &AstNode {
        match self {
            Statement::Value { expr, .. }
            | Statement::Query { expr, .. }
            | Statement::Mutation { expr, .. } => expr,
            Statement::State { init, .. } => init,
        }
    }
}

/// An insertion-ordered statement map: a duplicate name keeps its first
/// position and its last definition, like a JavaScript `Map`.
#[derive(Clone, Debug, Default)]
pub struct StmtMap {
    entries: Vec<(String, Statement)>,
}

impl StmtMap {
    /// Insert or replace a statement.
    pub fn set(&mut self, id: &str, statement: Statement) {
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| k == id) {
            slot.1 = statement;
        } else {
            self.entries.push((id.to_string(), statement));
        }
    }

    /// Get a statement by name.
    pub fn get(&self, id: &str) -> Option<&Statement> {
        self.entries.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }

    /// Whether a name exists.
    pub fn contains(&self, id: &str) -> bool {
        self.entries.iter().any(|(k, _)| k == id)
    }

    /// Number of distinct names.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the map is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Statements in insertion order.
    pub fn values(&self) -> impl Iterator<Item = &Statement> {
        self.entries.iter().map(|(_, v)| v)
    }

    /// Name/statement pairs in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Statement)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v))
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Preprocessing
// ─────────────────────────────────────────────────────────────────────────────

/// True when a line starts a statement (`name =` or `$name =`, not `==`).
pub fn statement_start(line: &str) -> bool {
    let line = line.trim_start();
    let rest = line.strip_prefix('$').unwrap_or(line);
    let mut chars = rest.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    while let Some(c) = chars.clone().next() {
        if c.is_ascii_alphanumeric() || c == '_' {
            chars.next();
        } else {
            break;
        }
    }
    let rest = chars.as_str().trim_start();
    let mut eq = rest.chars();
    eq.next() == Some('=') && eq.next() != Some('=')
}

/// A fence line: backticks, an optional tag and the rest of the line.
fn fence_line(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let after = trimmed.strip_prefix("```")?;
    let tag_len = after
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '+' | '-'))
        .map(char::len_utf8)
        .sum::<usize>();
    let tag = after[..tag_len].to_string();
    let rest = after[tag_len..].trim_matches([' ', '\t']);
    let rest = rest.strip_suffix('\r').unwrap_or(rest);
    Some((tag, rest.to_string()))
}

fn opener_code(tag: &str, rest: &str) -> Option<String> {
    if statement_start(rest) {
        return Some(rest.to_string());
    }
    if !tag.is_empty() && rest.starts_with('=') && !rest.starts_with("==") {
        return Some(format!("{tag} {rest}"));
    }
    None
}

/// Track open strings and bracket depth across code lines.
fn scan_code(line: &str, open: &mut bool, depth: &mut i32) {
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if *open {
            match c {
                '\\' => {
                    chars.next();
                }
                '"' => *open = false,
                _ => {}
            }
        } else {
            match c {
                '"' => *open = true,
                '(' | '[' | '{' => *depth += 1,
                ')' | ']' | '}' if *depth > 0 => *depth -= 1,
                _ => {}
            }
        }
    }
}

fn starts_program(block: &str) -> bool {
    let mut rest = block;
    loop {
        let trimmed = rest.trim_start();
        if let Some(after) = trimmed
            .strip_prefix("//")
            .or_else(|| trimmed.strip_prefix('#'))
        {
            match after.find('\n') {
                Some(nl) => rest = &after[nl + 1..],
                None => return false,
            }
        } else {
            return statement_start(rest);
        }
    }
}

/// Extract the program from markdown code fences, or return the input when no
/// fence holds one.
pub fn strip_fences(input: &str) -> String {
    if !input.contains("```") {
        return input.to_string();
    }
    let mut blocks: Vec<String> = Vec::new();
    let mut outside: Vec<String> = Vec::new();
    let mut body: Option<Vec<String>> = None;
    let mut script = false;
    let mut open = false;
    let mut depth: i32 = 0;
    for line in input.split('\n') {
        let fence = if open { None } else { fence_line(line) };
        let Some((tag, rest)) = fence else {
            if script {
                continue;
            }
            match &mut body {
                Some(body) => body.push(line.to_string()),
                None => outside.push(line.to_string()),
            }
            if open || depth > 0 || body.is_some() || statement_start(line) {
                scan_code(line, &mut open, &mut depth);
            }
            continue;
        };
        depth = 0;
        if let Some(body) = body.take() {
            if !script {
                blocks.push(body.join("\n"));
            }
            script = false;
            continue;
        }
        if rest.contains("```") {
            continue;
        }
        let code = opener_code(&tag, &rest);
        script = tag.to_lowercase() == "openui-js";
        body = Some(code.map(|c| vec![c]).unwrap_or_default());
    }
    if let Some(body) = body
        && !script
    {
        blocks.push(body.join("\n"));
    }
    if blocks.iter().any(|b| starts_program(b)) {
        return blocks.join("\n");
    }
    let unfenced = outside.iter().any(|l| statement_start(l));
    if unfenced || blocks.iter().all(|b| b.trim().is_empty()) {
        outside.join("\n")
    } else {
        blocks.join("\n")
    }
}

/// Remove `//` and `#` line comments outside strings (both quote styles,
/// strings may span lines).
pub fn strip_comments(input: &str) -> String {
    let mut in_str: Option<char> = None;
    let mut lines: Vec<String> = Vec::new();
    for line in input.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        let mut cut: Option<usize> = None;
        let mut i = 0usize;
        while i < chars.len() {
            let c = chars[i];
            if let Some(quote) = in_str {
                if c == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if c == quote {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if c == '"' || c == '\'' {
                in_str = Some(c);
                i += 1;
                continue;
            }
            if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
                cut = Some(i);
                break;
            }
            if c == '#' {
                cut = Some(i);
                break;
            }
            i += 1;
        }
        match cut {
            Some(at) => lines.push(
                chars[..at]
                    .iter()
                    .collect::<String>()
                    .trim_end()
                    .to_string(),
            ),
            None => lines.push(line.to_string()),
        }
    }
    lines.join("\n")
}

/// Strip fences, comments and surrounding whitespace.
pub fn preprocess(input: &str) -> String {
    strip_comments(&strip_fences(input.trim()))
        .trim()
        .to_string()
}

// ─────────────────────────────────────────────────────────────────────────────
// Batch parse
// ─────────────────────────────────────────────────────────────────────────────

fn empty_result(incomplete: bool) -> ParseResult {
    ParseResult {
        meta: ParseMeta {
            incomplete,
            ..ParseMeta::default()
        },
        ..ParseResult::default()
    }
}

fn classify_statement(raw: &RawStmt, expr: AstNode) -> Statement {
    if let AstNode::Comp { name, args, .. } = &expr {
        if name == RESERVED_CALLS[0] {
            return Statement::Query {
                id: raw.id.clone(),
                call: CallNode {
                    callee: RESERVED_CALLS[0].to_string(),
                    args: args.clone(),
                },
                expr,
            };
        }
        if name == RESERVED_CALLS[1] {
            return Statement::Mutation {
                id: raw.id.clone(),
                call: CallNode {
                    callee: RESERVED_CALLS[1].to_string(),
                    args: args.clone(),
                },
                expr,
            };
        }
    }
    if raw.id_token_kind == TokenKind::StateVar {
        return Statement::State {
            id: raw.id.clone(),
            init: expr,
        };
    }
    Statement::Value {
        id: raw.id.clone(),
        expr,
    }
}

/// Collect `$variable` names referenced anywhere in an AST.
pub fn collect_state_deps(node: &AstNode) -> Vec<String> {
    let mut refs = BTreeSet::new();
    node.walk(&mut |current| {
        if let AstNode::StateRef(name) = current {
            refs.insert(name.clone());
        }
    });
    refs.into_iter().collect()
}

fn collect_query_reads(nodes: &[Option<&AstNode>]) -> Vec<String> {
    let mut reads = BTreeSet::new();
    for node in nodes.iter().flatten() {
        node.walk(&mut |current| {
            if let AstNode::RuntimeRef { name, ref_type } = current
                && *ref_type == RefType::Query
            {
                reads.insert(name.clone());
            }
        });
    }
    reads.into_iter().collect()
}

fn find_query_cycles(queries: &[QueryStatement]) -> Vec<Vec<String>> {
    let order: BTreeMap<&str, usize> = queries
        .iter()
        .enumerate()
        .map(|(i, q)| (q.statement_id.as_str(), i))
        .collect();
    let reads: BTreeMap<&str, &[String]> = queries
        .iter()
        .map(|q| (q.statement_id.as_str(), q.wait_for.as_slice()))
        .collect();
    let mut done: BTreeSet<String> = BTreeSet::new();
    let mut path: Vec<String> = Vec::new();
    let mut cycles: Vec<Vec<String>> = Vec::new();

    fn visit(
        id: &str,
        reads: &BTreeMap<&str, &[String]>,
        done: &mut BTreeSet<String>,
        path: &mut Vec<String>,
        cycles: &mut Vec<Vec<String>>,
        order: &BTreeMap<&str, usize>,
    ) {
        path.push(id.to_string());
        if let Some(deps) = reads.get(id) {
            for dep in *deps {
                if let Some(at) = path.iter().position(|p| p == dep) {
                    let mut cycle: Vec<String> = path[at..].to_vec();
                    cycle.sort_by_key(|c| order.get(c.as_str()).copied().unwrap_or(usize::MAX));
                    cycles.push(cycle);
                } else if reads.contains_key(dep.as_str()) && !done.contains(dep) {
                    visit(dep, reads, done, path, cycles, order);
                }
            }
        }
        path.pop();
        done.insert(id.to_string());
    }

    for q in queries {
        if !done.contains(&q.statement_id) {
            visit(
                &q.statement_id,
                &reads,
                &mut done,
                &mut path,
                &mut cycles,
                &order,
            );
        }
    }
    cycles
}

/// A `$name` at the very end of streamed text that may still be growing.
struct PartialRef {
    name: String,
    stmt_ids: BTreeSet<String>,
}

fn extract_statements(
    stmts: &[Statement],
    ctx: &mut MaterializeCtx,
    partial_ref: Option<&PartialRef>,
) -> (
    BTreeMap<String, Value>,
    Vec<QueryStatement>,
    Vec<MutationStatement>,
) {
    let mut state_declarations: BTreeMap<String, Value> = BTreeMap::new();
    let mut query_statements: Vec<QueryStatement> = Vec::new();
    let mut mutation_statements: Vec<MutationStatement> = Vec::new();

    for stmt in stmts {
        match stmt {
            Statement::State { id, init } => {
                let materialized = materialize_value(init, ctx);
                let value = {
                    let mut holder = DeclaredState {
                        declared: &state_declarations,
                    };
                    state_default(&materialized, &mut holder)
                };
                state_declarations.insert(id.clone(), value);
            }
            Statement::Query { id, call, .. } => {
                let prev = ctx.current_statement_id.replace(id.clone());
                let args: Vec<AstNode> =
                    call.args.iter().map(|a| materialize_expr(a, ctx)).collect();
                ctx.current_statement_id = prev;
                let deps = collect_state_deps(args.get(1).unwrap_or(&AstNode::Null));
                let wait_for = collect_query_reads(&[args.first(), args.get(1)]);
                query_statements.push(QueryStatement {
                    statement_id: id.clone(),
                    tool_ast: args.first().cloned(),
                    args_ast: args.get(1).cloned(),
                    defaults_ast: args.get(2).cloned(),
                    refresh_ast: args.get(3).cloned(),
                    deps,
                    wait_for,
                });
            }
            Statement::Mutation { id, call, .. } => {
                let prev = ctx.current_statement_id.replace(id.clone());
                let args: Vec<AstNode> =
                    call.args.iter().map(|a| materialize_expr(a, ctx)).collect();
                ctx.current_statement_id = prev;
                mutation_statements.push(MutationStatement {
                    statement_id: id.clone(),
                    tool_ast: args.first().cloned(),
                    args_ast: args.get(1).cloned(),
                });
            }
            Statement::Value { .. } => {}
        }
    }

    // A query waits for the queries it reads; a group that reads each other
    // can never start.
    for cycle in find_query_cycles(&query_statements) {
        if let Some(first) = cycle.first() {
            let prev = ctx.current_statement_id.replace(first.clone());
            push_validation_issue(
                ctx,
                "Query",
                "",
                ValidationIssue::QueryCycle {
                    cycle: cycle.clone(),
                },
            );
            ctx.current_statement_id = prev;
        }
    }

    // Auto-declare: any $var referenced but not declared gets a null default.
    for stmt in stmts {
        let nodes: Vec<&AstNode> = match stmt {
            Statement::State { init, .. } => vec![init],
            Statement::Value { expr, .. } => vec![expr],
            Statement::Query { call, .. } | Statement::Mutation { call, .. } => {
                call.args.iter().collect()
            }
        };
        for node in nodes {
            for dep in collect_state_deps(node) {
                if let Some(partial) = partial_ref
                    && dep == partial.name
                    && partial.stmt_ids.contains(stmt.id())
                {
                    continue;
                }
                state_declarations.entry(dep).or_insert(Value::Null);
            }
        }
    }

    (state_declarations, query_statements, mutation_statements)
}

/// State defaults are evaluated once with the defaults declared above them.
struct DeclaredState<'a> {
    declared: &'a BTreeMap<String, Value>,
}

impl EvaluationContext for DeclaredState<'_> {
    fn get_state(&self, name: &str) -> Value {
        self.declared.get(name).cloned().unwrap_or(Value::Null)
    }
    fn resolve_ref(&mut self, _name: &str) -> Value {
        Value::Null
    }
}

fn state_default(value: &Value, ctx: &mut dyn EvaluationContext) -> Value {
    match value {
        Value::Ast(node) => {
            if only_builtin_functions(node) {
                evaluate(node, ctx, EvalOptions::default())
            } else {
                Value::Null
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(|i| state_default(i, ctx)).collect()),
        Value::Object(entries) => Value::Object(
            entries
                .iter()
                .map(|(k, v)| (k.clone(), state_default(v, ctx)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn only_builtin_functions(node: &AstNode) -> bool {
    let mut ok = true;
    node.walk(&mut |current| {
        if let AstNode::Comp { name, .. } = current {
            let is_function = crate::builtins::builtin_call_defs()
                .get(name)
                .map(|d| d.kind == crate::library::CallKind::Function)
                .unwrap_or(false);
            if !is_function {
                ok = false;
            }
        }
    });
    ok
}

/// A component call: not an `@` function, built-in, `Query` or `Mutation`.
fn is_component_call(node: &AstNode) -> bool {
    match node {
        AstNode::Comp { name, fn_call, .. } => {
            !*fn_call && !is_builtin(name) && !is_reserved_call(name)
        }
        _ => false,
    }
}

fn pick_entry(stmt_map: &StmtMap, root_name: Option<&str>) -> Option<(String, bool)> {
    if stmt_map.contains("root") {
        return Some(("root".to_string(), false));
    }
    for stmt in stmt_map.values() {
        if let Statement::Value { id, expr } = stmt
            && is_component_call(expr)
            && let AstNode::Comp { name, .. } = expr
            && Some(name.as_str()) == root_name
        {
            return Some((id.clone(), true));
        }
    }
    None
}

fn resolves_to_component_call(node: &AstNode, syms: &BTreeMap<String, AstNode>) -> bool {
    let mut current = node;
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    while let AstNode::Ref(n) = current {
        if seen.contains(n.as_str()) {
            break;
        }
        seen.insert(n);
        match syms.get(n) {
            Some(next) => current = next,
            None => return false,
        }
    }
    is_component_call(current)
}

fn contains_component(node: &AstNode) -> bool {
    let mut found = false;
    node.walk(&mut |current| {
        if is_component_call(current) {
            found = true;
        }
    });
    found
}

/// Stamp component ids on a statement expression: the statement's own call gets
/// its name, inline calls `name.n`.
fn stamp_component_ids(expr: &mut AstNode, id: &str) {
    let mut n = 0usize;
    let mut root_done = false;
    expr.walk_mut(&mut |node| {
        if is_component_call(node)
            && let AstNode::Comp { component_id, .. } = node
        {
            *component_id = Some(if !root_done {
                root_done = true;
                id.to_string()
            } else {
                let out = format!("{id}.{n}");
                n += 1;
                out
            });
        }
    });
}

fn build_result(
    stmt_map: &StmtMap,
    typed_stmts: &[Statement],
    was_incomplete: bool,
    stmt_count: usize,
    cat: &ParamMap,
    root_name: Option<&str>,
    partial_ref: Option<&PartialRef>,
) -> ParseResult {
    let entry = pick_entry(stmt_map, root_name);

    let mut syms: BTreeMap<String, AstNode> = BTreeMap::new();
    for (id, stmt) in stmt_map.iter() {
        let mut expr = stmt.expr().clone();
        stamp_component_ids(&mut expr, id);
        syms.insert(id.to_string(), expr);
    }

    let mut errors: Vec<GenUiError> = Vec::new();
    let mut unreached: BTreeSet<String> = BTreeSet::new();
    if let Some((entry_id, _)) = &entry {
        for (id, stmt) in stmt_map.iter() {
            if id == entry_id {
                continue;
            }
            if matches!(
                stmt,
                Statement::State { .. } | Statement::Query { .. } | Statement::Mutation { .. }
            ) {
                continue;
            }
            unreached.insert(id.to_string());
        }
    } else {
        for (id, stmt) in stmt_map.iter() {
            if matches!(
                stmt,
                Statement::State { .. } | Statement::Query { .. } | Statement::Mutation { .. }
            ) {
                continue;
            }
            unreached.insert(id.to_string());
        }
    }

    let mut ctx = MaterializeCtx::new(&syms, Some(cat));
    ctx.partial = was_incomplete;
    ctx.current_statement_id = entry.as_ref().map(|(id, _)| id.clone());
    ctx.unreached = Some(unreached);

    let mut root = None;
    let mut root_expression: Option<AstNode> = None;
    if let Some((entry_id, _)) = &entry
        && let Some(entry_expr) = syms.get(entry_id)
    {
        let materialized = materialize_value(entry_expr, &mut ctx);
        match materialized {
            Value::Element(element) => {
                let mut element = *element;
                element.statement_id = Some(entry_id.clone());
                root = Some(element);
            }
            Value::Ast(ast) if contains_component(&ast) => root_expression = Some(*ast),
            _ => {}
        }
    }
    errors.extend(std::mem::take(&mut ctx.errors));

    let (state_declarations, query_statements, mutation_statements) =
        extract_statements(typed_stmts, &mut ctx, partial_ref);
    errors.extend(std::mem::take(&mut ctx.errors));

    // no-root checks read as stream-end checks: consumers drop errors while streaming.
    ctx.current_statement_id = entry.as_ref().map(|(id, _)| id.clone());
    let component = root_name.unwrap_or("");
    match &entry {
        None => push_validation_issue(
            &mut ctx,
            component,
            "",
            ValidationIssue::NoRoot {
                reason: NoRootReason::Missing,
            },
        ),
        Some((entry_id, _)) => {
            let entry_node = syms
                .get(entry_id)
                .map(|n| resolves_to_component_call(n, &syms))
                .unwrap_or(false);
            if root.is_none() && root_expression.is_none() && !entry_node {
                push_validation_issue(
                    &mut ctx,
                    component,
                    "",
                    ValidationIssue::NoRoot {
                        reason: NoRootReason::NotComponent,
                    },
                );
            } else if entry.as_ref().map(|(_, f)| *f).unwrap_or(false) {
                let reason = if root.is_some() {
                    NoRootReason::Fallback
                } else {
                    NoRootReason::Missing
                };
                push_validation_issue(&mut ctx, component, "", ValidationIssue::NoRoot { reason });
            }
        }
    }
    errors.extend(std::mem::take(&mut ctx.errors));

    let orphaned: Vec<String> = match &entry {
        Some(_) => ctx.unreached.unwrap_or_default().into_iter().collect(),
        None => Vec::new(),
    };
    let unresolved: Vec<String> = std::mem::take(&mut ctx.unres);
    let statements: Vec<(String, AstNode)> = stmt_map
        .iter()
        .map(|(id, stmt)| (id.to_string(), stmt.expr().clone()))
        .collect();

    ParseResult {
        root,
        root_expression,
        meta: ParseMeta {
            incomplete: was_incomplete,
            unresolved,
            orphaned,
            statement_count: stmt_count,
            errors,
        },
        state_declarations,
        query_statements,
        mutation_statements,
        statements,
    }
}

/// Parse a complete program in one pass.
pub fn parse(input: &str, cat: &ParamMap, root_name: Option<&str>) -> ParseResult {
    let trimmed = preprocess(input);
    if trimmed.is_empty() {
        return empty_result(true);
    }
    let (text, was_incomplete) = auto_close(&trimmed);
    let stmts = split(&tokenize(&text));
    if stmts.is_empty() {
        return empty_result(was_incomplete);
    }
    let mut stmt_map = StmtMap::default();
    for s in &stmts {
        let expr = parse_expression(&s.tokens);
        stmt_map.set(&s.id, classify_statement(s, expr));
    }
    let typed: Vec<Statement> = stmt_map.values().cloned().collect();
    build_result(
        &stmt_map,
        &typed,
        was_incomplete,
        stmt_map.len(),
        cat,
        root_name,
        None,
    )
}

// ─────────────────────────────────────────────────────────────────────────────
// Streaming parser
// ─────────────────────────────────────────────────────────────────────────────

/// An incremental parser: feed chunks, get a valid result after each one.
#[derive(Clone)]
pub struct StreamParser {
    cat: ParamMap,
    root_name: Option<String>,
    buf: String,
    cleaned: String,
    completed_end: usize,
    completed_stmt_map: StmtMap,
    completed_count: usize,
}

impl StreamParser {
    /// Create a parser for a library.
    pub fn new(cat: ParamMap, root_name: Option<String>) -> Self {
        StreamParser {
            cat,
            root_name,
            buf: String::new(),
            cleaned: String::new(),
            completed_end: 0,
            completed_stmt_map: StmtMap::default(),
            completed_count: 0,
        }
    }

    /// Feed the next chunk. Pass `complete` once the stream has ended.
    pub fn push(&mut self, chunk: &str, complete: bool) -> ParseResult {
        self.buf.push_str(chunk);
        self.current_result(complete)
    }

    /// Set the full text (diffed against the buffer; resets when replaced).
    pub fn set(&mut self, full_text: &str, complete: bool) -> ParseResult {
        if full_text.len() < self.buf.len() || !full_text.starts_with(&self.buf) {
            self.reset();
        }
        let delta = full_text[self.buf.len()..].to_string();
        if !delta.is_empty() {
            self.buf.push_str(&delta);
        }
        self.current_result(complete)
    }

    /// The latest result without new input.
    pub fn get_result(&mut self, complete: bool) -> ParseResult {
        self.current_result(complete)
    }

    fn reset(&mut self) {
        self.buf.clear();
        self.cleaned.clear();
        self.completed_end = 0;
        self.completed_stmt_map.clear();
        self.completed_count = 0;
    }

    fn refresh_cleaned(&mut self) {
        let next = preprocess(&self.buf);
        let prefix_end = self.completed_end.min(self.cleaned.len());
        if !next.starts_with(&self.cleaned[..prefix_end]) {
            self.completed_end = 0;
            self.completed_stmt_map.clear();
            self.completed_count = 0;
        }
        self.cleaned = next;
    }

    fn add_stmt(&mut self, text: &str) {
        let t = text.trim();
        if t.is_empty() {
            return;
        }
        for s in split(&tokenize(t)) {
            let expr = parse_expression(&s.tokens);
            self.completed_stmt_map
                .set(&s.id, classify_statement(&s, expr));
            self.completed_count += 1;
        }
    }

    /// Scan newly completed statements; returns the start of the pending tail.
    fn scan_new_completed(&mut self) -> usize {
        let bytes = self.cleaned.as_bytes();
        let len = bytes.len();
        let mut depth: i32 = 0;
        let mut ternary_depth: i32 = 0;
        let mut in_str: Option<u8> = None;
        let mut esc = false;
        let mut stmt_start = self.completed_end;
        let mut completed_end = self.completed_end;
        let mut completed_texts: Vec<String> = Vec::new();

        let mut i = self.completed_end;
        while i < len {
            let c = bytes[i];
            if esc {
                esc = false;
                i += 1;
                continue;
            }
            if c == b'\\' && in_str.is_some() {
                esc = true;
                i += 1;
                continue;
            }
            if let Some(quote) = in_str {
                if c == quote {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            if c == b'"' || c == b'\'' {
                in_str = Some(c);
                i += 1;
                continue;
            }
            match c {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = (depth - 1).max(0),
                b'?' if depth == 0 => ternary_depth += 1,
                b':' if depth == 0 && ternary_depth > 0 => ternary_depth -= 1,
                b'\n' if depth <= 0 && ternary_depth <= 0 => {
                    let mut peek = i + 1;
                    while peek < len && matches!(bytes[peek], b' ' | b'\t' | b'\r' | b'\n') {
                        peek += 1;
                    }
                    let continues = peek < len
                        && (bytes[peek] == b'?' || (bytes[peek] == b':' && ternary_depth > 0));
                    if !continues {
                        let text = self.cleaned[stmt_start..i].trim().to_string();
                        if !text.is_empty() {
                            completed_texts.push(text);
                        }
                        stmt_start = i + 1;
                        completed_end = i + 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        self.completed_end = completed_end;
        for text in completed_texts {
            self.add_stmt(&text);
        }
        stmt_start
    }

    fn current_result(&mut self, complete: bool) -> ParseResult {
        self.refresh_cleaned();
        let pending_start = self.scan_new_completed();
        let pending_text = self.cleaned[pending_start..].trim().to_string();

        if pending_text.is_empty() {
            if self.completed_count == 0 {
                return empty_result(true);
            }
            let typed: Vec<Statement> = self.completed_stmt_map.values().cloned().collect();
            return build_result(
                &self.completed_stmt_map,
                &typed,
                false,
                self.completed_count,
                &self.cat,
                self.root_name.as_deref(),
                None,
            );
        }

        let (closed, was_incomplete) = auto_close(&pending_text);
        let stmts = split(&tokenize(&closed));
        if stmts.is_empty() {
            if self.completed_count == 0 {
                return empty_result(was_incomplete);
            }
            let typed: Vec<Statement> = self.completed_stmt_map.values().cloned().collect();
            return build_result(
                &self.completed_stmt_map,
                &typed,
                was_incomplete,
                self.completed_count,
                &self.cat,
                self.root_name.as_deref(),
                None,
            );
        }

        let mut all_stmt_map = self.completed_stmt_map.clone();
        let mut pending_ids: BTreeSet<String> = BTreeSet::new();
        for s in &stmts {
            if self.completed_stmt_map.contains(&s.id) && was_incomplete {
                continue;
            }
            let expr = parse_expression(&s.tokens);
            let stmt = classify_statement(s, expr);
            all_stmt_map.set(&s.id, stmt.clone());
            pending_ids.insert(s.id.clone());
        }
        let tail_name = if complete {
            None
        } else {
            self.partial_state_tail(&pending_text)
        };
        let typed: Vec<Statement> = all_stmt_map.values().cloned().collect();
        let partial_ref = tail_name.map(|name| PartialRef {
            name,
            stmt_ids: pending_ids,
        });
        build_result(
            &all_stmt_map,
            &typed,
            was_incomplete,
            self.completed_count + stmts.len(),
            &self.cat,
            self.root_name.as_deref(),
            partial_ref.as_ref(),
        )
    }

    /// A `$name` ending the raw buffer may still be growing; skip auto-declaring
    /// it unless the same name already appears in full in the pending text.
    fn partial_state_tail(&self, pending_text: &str) -> Option<String> {
        let bytes = self.buf.as_bytes();
        let mut start = bytes.len();
        while start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
            start -= 1;
        }
        if start == 0 || bytes[start - 1] != b'$' {
            return None;
        }
        let tail = &self.buf[start - 1..];
        if !pending_text.ends_with(tail) {
            return None;
        }
        let before = &pending_text[..pending_text.len() - tail.len()];
        // Is there a full occurrence of tail before this one, not followed by a word char?
        let mut from = 0usize;
        while let Some(at) = before[from..].find(tail) {
            let at = from + at;
            let after = before[at + tail.len()..].chars().next();
            if !after
                .map(|c| c.is_alphanumeric() || c == '_')
                .unwrap_or(false)
            {
                return None;
            }
            from = at + tail.len();
        }
        Some(tail.to_string())
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Facades
// ─────────────────────────────────────────────────────────────────────────────

/// A batch parser bound to a library.
#[derive(Clone)]
pub struct Parser {
    cat: ParamMap,
    root_name: Option<String>,
}

impl Parser {
    /// Parse a program.
    pub fn parse(&self, input: &str) -> ParseResult {
        parse(input, &self.cat, self.root_name.as_deref())
    }
}

/// Create a batch parser from a library's parameter map and root name.
pub fn create_parser(cat: ParamMap, root_name: Option<String>) -> Parser {
    Parser { cat, root_name }
}

/// Create a streaming parser from a library's parameter map and root name.
pub fn create_streaming_parser(cat: ParamMap, root_name: Option<String>) -> StreamParser {
    StreamParser::new(cat, root_name)
}
