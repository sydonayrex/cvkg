//! Incremental edit merge: a patch program is merged into the live program by
//! statement name, `name = null` deletes, and unreachable statements are
//! garbage-collected unless there is no `root`.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::AstNode;
use crate::expressions::parse_expression;
use crate::parser::strip_fences;
use crate::statements::split;
use crate::tokens::tokenize;

/// A statement with its source text.
#[derive(Clone, Debug)]
struct ParsedStatement {
    id: String,
    ast: AstNode,
    raw: String,
}

/// Split with the parser's own splitter and keep each statement's source text.
fn parse_statements(input: &str) -> Vec<ParsedStatement> {
    split(&tokenize(input))
        .into_iter()
        .map(|stmt| {
            let ast = parse_expression(&stmt.tokens);
            let start = stmt.start.unwrap_or(0);
            let end = stmt.end.unwrap_or(input.len());
            let raw = input
                .get(start..end)
                .unwrap_or_default()
                .trim_end()
                .to_string();
            ParsedStatement {
                id: stmt.id,
                ast,
                raw,
            }
        })
        .collect()
}

fn collect_refs(node: &AstNode, out: &mut BTreeSet<String>) {
    node.walk(&mut |current| match current {
        AstNode::Ref(n) | AstNode::RuntimeRef { name: n, .. } => {
            out.insert(n.clone());
        }
        _ => {}
    });
}

/// Remove statements unreachable from `root` or a `$state` declaration.
fn gc_unreachable(
    order: &mut Vec<String>,
    merged: &mut BTreeMap<String, String>,
    asts: &BTreeMap<String, AstNode>,
    root_id: &str,
) {
    if !asts.contains_key(root_id) {
        return; // no root: cannot GC
    }
    let mut queue: Vec<String> = vec![root_id.to_string()];
    queue.extend(order.iter().filter(|id| id.starts_with('$')).cloned());
    let mut reachable: BTreeSet<String> = queue.iter().cloned().collect();

    while let Some(id) = queue.pop() {
        let Some(ast) = asts.get(&id) else {
            continue;
        };
        let mut refs = BTreeSet::new();
        collect_refs(ast, &mut refs);
        for r in refs {
            if !reachable.contains(&r) && asts.contains_key(&r) {
                reachable.insert(r.clone());
                queue.push(r);
            }
        }
    }

    for i in (0..order.len()).rev() {
        if !reachable.contains(&order[i]) {
            merged.remove(&order[i]);
            order.remove(i);
        }
    }
}

/// Merge a patch into an existing program. Returns the merged source text.
pub fn merge_statements(existing: &str, patch: &str, root_id: &str) -> String {
    let existing_stmts = parse_statements(existing);
    let patch_stmts = parse_statements(&strip_fences(patch));

    if existing_stmts.is_empty() {
        return patch_stmts
            .iter()
            .map(|s| s.raw.clone())
            .collect::<Vec<_>>()
            .join("\n");
    }
    if patch_stmts.is_empty() {
        return existing.to_string();
    }

    let mut merged: BTreeMap<String, String> = BTreeMap::new();
    let mut asts: BTreeMap<String, AstNode> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();

    for stmt in existing_stmts {
        if !merged.contains_key(&stmt.id) {
            order.push(stmt.id.clone());
        }
        merged.insert(stmt.id.clone(), stmt.raw);
        asts.insert(stmt.id, stmt.ast);
    }

    for stmt in patch_stmts {
        if matches!(stmt.ast, AstNode::Null) {
            merged.remove(&stmt.id);
            asts.remove(&stmt.id);
            order.retain(|id| id != &stmt.id);
            continue;
        }
        if !merged.contains_key(&stmt.id) {
            order.push(stmt.id.clone());
        }
        merged.insert(stmt.id.clone(), stmt.raw);
        asts.insert(stmt.id, stmt.ast);
    }

    gc_unreachable(&mut order, &mut merged, &asts, root_id);

    order
        .into_iter()
        .filter_map(|id| merged.get(&id).cloned())
        .collect::<Vec<_>>()
        .join("\n")
}
