//! The expression AST and its traversal helpers.

use serde_json::json;

use crate::tokens::TokenKind;

/// The kind of a query or mutation reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefType {
    /// A `Query(...)` statement.
    Query,
    /// A `Mutation(...)` statement.
    Mutation,
}

/// A node of the generative-UI expression tree.
#[derive(Clone, Debug, PartialEq)]
pub enum AstNode {
    /// A component or call: `Card("T", [child])`, `@Count(x)`, `Action([...])`.
    Comp {
        /// The call head, without any `@`.
        name: String,
        /// Positional arguments.
        args: Vec<AstNode>,
        /// Props named by the library schema, when the call was materialized.
        mapped_props: Option<Vec<(String, AstNode)>>,
        /// True when written as `@Name(...)` and not a built-in.
        fn_call: bool,
        /// The component id used by provenance/devtools views.
        component_id: Option<String>,
    },
    /// A string literal.
    Str(String),
    /// A number literal.
    Num(f64),
    /// A boolean literal.
    Bool(bool),
    /// The `null` literal.
    Null,
    /// An array literal.
    Arr(Vec<AstNode>),
    /// An object literal (insertion ordered).
    Obj(Vec<(String, AstNode)>),
    /// A reference to a statement.
    Ref(String),
    /// A placeholder for an unresolved reference.
    Ph(String),
    /// A `$name` state reference.
    StateRef(String),
    /// A reference to a query or mutation result.
    RuntimeRef { name: String, ref_type: RefType },
    /// A binary operation.
    BinOp {
        op: BinOp,
        left: Box<AstNode>,
        right: Box<AstNode>,
    },
    /// A unary operation.
    UnaryOp { op: UnaryOp, operand: Box<AstNode> },
    /// `cond ? then : else`.
    Ternary {
        cond: Box<AstNode>,
        then: Box<AstNode>,
        else_: Box<AstNode>,
    },
    /// `obj.field`.
    Member { obj: Box<AstNode>, field: String },
    /// `obj[index]`.
    Index {
        obj: Box<AstNode>,
        index: Box<AstNode>,
    },
    /// `$target = value` inside an expression (two-way binding support).
    Assign { target: String, value: Box<AstNode> },
}

/// Binary operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
    /// `%`
    Mod,
    /// `==`
    Eq,
    /// `!=`
    Ne,
    /// `>`
    Gt,
    /// `<`
    Lt,
    /// `>=`
    Ge,
    /// `<=`
    Le,
    /// `&&`
    And,
    /// `||`
    Or,
}

impl BinOp {
    /// The operator's source spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Gt => ">",
            BinOp::Lt => "<",
            BinOp::Ge => ">=",
            BinOp::Le => "<=",
            BinOp::And => "&&",
            BinOp::Or => "||",
        }
    }
}

/// Unary operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    /// `!`
    Not,
    /// `-`
    Neg,
}

impl AstNode {
    /// A `Comp` node with no extras.
    pub fn comp(name: impl Into<String>, args: Vec<AstNode>) -> Self {
        AstNode::Comp {
            name: name.into(),
            args,
            mapped_props: None,
            fn_call: false,
            component_id: None,
        }
    }

    /// The call head for `Comp` nodes.
    pub fn comp_name(&self) -> Option<&str> {
        match self {
            AstNode::Comp { name, .. } => Some(name),
            _ => None,
        }
    }

    /// The call arguments for `Comp` nodes.
    pub fn comp_args(&self) -> Option<&[AstNode]> {
        match self {
            AstNode::Comp { args, .. } => Some(args),
            _ => None,
        }
    }

    /// True when this is a component call: not an `@` function, built-in,
    /// `Query` or `Mutation`. The caller decides what counts as a library.
    pub fn is_plain_call(&self, reserved: &dyn Fn(&str) -> bool) -> bool {
        match self {
            AstNode::Comp { name, fn_call, .. } => !*fn_call && !reserved(name),
            _ => false,
        }
    }

    /// Visit this node and every descendant, pre-order.
    pub fn walk(&self, visit: &mut dyn FnMut(&AstNode)) {
        visit(self);
        match self {
            AstNode::Comp {
                args, mapped_props, ..
            } => {
                for arg in args {
                    arg.walk(visit);
                }
                for (_, value) in mapped_props.iter().flatten() {
                    value.walk(visit);
                }
            }
            AstNode::Arr(items) => {
                for item in items {
                    item.walk(visit);
                }
            }
            AstNode::Obj(entries) => {
                for (_, value) in entries {
                    value.walk(visit);
                }
            }
            AstNode::BinOp { left, right, .. } => {
                left.walk(visit);
                right.walk(visit);
            }
            AstNode::UnaryOp { operand, .. } => operand.walk(visit),
            AstNode::Ternary { cond, then, else_ } => {
                cond.walk(visit);
                then.walk(visit);
                else_.walk(visit);
            }
            AstNode::Member { obj, .. } => obj.walk(visit),
            AstNode::Index { obj, index } => {
                obj.walk(visit);
                index.walk(visit);
            }
            AstNode::Assign { value, .. } => value.walk(visit),
            _ => {}
        }
    }

    /// Visit this node and every descendant mutably, pre-order.
    pub fn walk_mut(&mut self, visit: &mut dyn FnMut(&mut AstNode)) {
        visit(self);
        match self {
            AstNode::Comp {
                args, mapped_props, ..
            } => {
                for arg in args {
                    arg.walk_mut(visit);
                }
                for (_, value) in mapped_props.iter_mut().flatten() {
                    value.walk_mut(visit);
                }
            }
            AstNode::Arr(items) => {
                for item in items {
                    item.walk_mut(visit);
                }
            }
            AstNode::Obj(entries) => {
                for (_, value) in entries {
                    value.walk_mut(visit);
                }
            }
            AstNode::BinOp { left, right, .. } => {
                left.walk_mut(visit);
                right.walk_mut(visit);
            }
            AstNode::UnaryOp { operand, .. } => operand.walk_mut(visit),
            AstNode::Ternary { cond, then, else_ } => {
                cond.walk_mut(visit);
                then.walk_mut(visit);
                else_.walk_mut(visit);
            }
            AstNode::Member { obj, .. } => obj.walk_mut(visit),
            AstNode::Index { obj, index } => {
                obj.walk_mut(visit);
                index.walk_mut(visit);
            }
            AstNode::Assign { value, .. } => value.walk_mut(visit),
            _ => {}
        }
    }

    /// A JSON view of the node, for diagnostics and devtools.
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            AstNode::Comp { name, args, .. } => json!({
                "call": name,
                "args": args.iter().map(AstNode::to_json).collect::<Vec<_>>(),
            }),
            AstNode::Str(s) => json!(s),
            AstNode::Num(n) => json!(n),
            AstNode::Bool(b) => json!(b),
            AstNode::Null => serde_json::Value::Null,
            AstNode::Arr(items) => {
                serde_json::Value::Array(items.iter().map(AstNode::to_json).collect())
            }
            AstNode::Obj(entries) => serde_json::Value::Object(
                entries
                    .iter()
                    .map(|(k, v)| (k.clone(), v.to_json()))
                    .collect(),
            ),
            AstNode::Ref(n) | AstNode::Ph(n) | AstNode::StateRef(n) => json!({ "ref": n }),
            AstNode::RuntimeRef { name, ref_type } => json!({
                "ref": name,
                "refType": match ref_type { RefType::Query => "query", RefType::Mutation => "mutation" },
            }),
            AstNode::BinOp { op, .. } => json!({ "op": op.as_str() }),
            AstNode::UnaryOp { op, .. } => {
                json!({ "unary": match op { UnaryOp::Not => "!", UnaryOp::Neg => "-" } })
            }
            AstNode::Ternary { .. } => json!({ "ternary": true }),
            AstNode::Member { field, .. } => json!({ "member": field }),
            AstNode::Index { .. } => json!({ "index": true }),
            AstNode::Assign { target, .. } => json!({ "assign": target }),
        }
    }
}

/// A token kind that can start a component name.
pub fn is_type_token(kind: TokenKind) -> bool {
    kind == TokenKind::Type
}
