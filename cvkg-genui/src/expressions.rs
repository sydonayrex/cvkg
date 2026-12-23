//! Pratt (top-down operator precedence) expression parser.
//!
//! Precedence, lowest to highest: ternary, `||`, `&&`, equality, comparison,
//! additive, multiplicative, unary `!`/`-`, member access and indexing.

use crate::ast::{AstNode, BinOp, UnaryOp};
use crate::builtins::is_builtin;
use crate::tokens::{Token, TokenKind, TokenValue};

const PREC_TERNARY: u8 = 1;
const PREC_OR: u8 = 2;
const PREC_AND: u8 = 3;
const PREC_EQ: u8 = 4;
const PREC_CMP: u8 = 5;
const PREC_ADD: u8 = 6;
const PREC_MUL: u8 = 7;
const PREC_UNARY: u8 = 8;

/// Parse a token slice into an expression AST.
pub fn parse_expression(tokens: &[Token]) -> AstNode {
    let mut pos = 0usize;

    fn cur(tokens: &[Token], pos: usize) -> Option<&Token> {
        tokens.get(pos)
    }

    fn infix_prec(kind: TokenKind) -> u8 {
        match kind {
            TokenKind::Question => PREC_TERNARY,
            TokenKind::Or => PREC_OR,
            TokenKind::And => PREC_AND,
            TokenKind::EqEq | TokenKind::NotEq => PREC_EQ,
            TokenKind::Greater | TokenKind::Less | TokenKind::GreaterEq | TokenKind::LessEq => {
                PREC_CMP
            }
            TokenKind::Plus | TokenKind::Minus => PREC_ADD,
            TokenKind::Star | TokenKind::Slash | TokenKind::Percent => PREC_MUL,
            TokenKind::Dot | TokenKind::LBrack => 9,
            _ => 0,
        }
    }

    fn parse_expr(tokens: &[Token], pos: &mut usize, min_prec: u8) -> AstNode {
        let mut left = parse_prefix(tokens, pos);
        while let Some(tok) = cur(tokens, *pos) {
            if infix_prec(tok.kind) <= min_prec {
                break;
            }
            left = parse_infix(tokens, pos, left);
        }
        left
    }

    fn parse_prefix(tokens: &[Token], pos: &mut usize) -> AstNode {
        let Some(tok) = cur(tokens, *pos).cloned() else {
            return AstNode::Null;
        };
        match tok.kind {
            TokenKind::Str => {
                *pos += 1;
                match tok.value {
                    Some(TokenValue::Str(s)) => AstNode::Str(s),
                    _ => AstNode::Str(String::new()),
                }
            }
            TokenKind::Num => {
                *pos += 1;
                AstNode::Num(tok.as_num().unwrap_or(0.0))
            }
            TokenKind::True => {
                *pos += 1;
                AstNode::Bool(true)
            }
            TokenKind::False => {
                *pos += 1;
                AstNode::Bool(false)
            }
            TokenKind::Null => {
                *pos += 1;
                AstNode::Null
            }
            TokenKind::LBrack => parse_arr(tokens, pos),
            TokenKind::LBrace => parse_obj(tokens, pos),
            TokenKind::StateVar => {
                let name = tok.as_str().unwrap_or_default().to_string();
                *pos += 1;
                if cur(tokens, *pos).map(|t| t.kind) == Some(TokenKind::Equals) {
                    *pos += 1;
                    let value = parse_expr(tokens, pos, 0);
                    return AstNode::Assign {
                        target: name,
                        value: Box::new(value),
                    };
                }
                AstNode::StateRef(name)
            }
            TokenKind::Type => {
                let name = tok.as_str().unwrap_or_default().to_string();
                if cur(tokens, *pos + 1).map(|t| t.kind) == Some(TokenKind::LParen)
                    && (!is_builtin(&name) || name == "Action")
                {
                    return parse_comp(tokens, pos);
                }
                *pos += 1;
                AstNode::Ref(name)
            }
            TokenKind::BuiltinCall => {
                if cur(tokens, *pos + 1).map(|t| t.kind) == Some(TokenKind::LParen) {
                    let mut call = parse_comp(tokens, pos);
                    if let AstNode::Comp { name, fn_call, .. } = &mut call {
                        *fn_call = !is_builtin(name);
                    }
                    return call;
                }
                *pos += 1;
                AstNode::Ref(tok.as_str().unwrap_or_default().to_string())
            }
            TokenKind::Ident => {
                *pos += 1;
                AstNode::Ref(tok.as_str().unwrap_or_default().to_string())
            }
            TokenKind::Not => {
                *pos += 1;
                AstNode::UnaryOp {
                    op: UnaryOp::Not,
                    operand: Box::new(parse_expr(tokens, pos, PREC_UNARY)),
                }
            }
            TokenKind::Minus => {
                *pos += 1;
                AstNode::UnaryOp {
                    op: UnaryOp::Neg,
                    operand: Box::new(parse_expr(tokens, pos, PREC_UNARY)),
                }
            }
            TokenKind::LParen => {
                *pos += 1;
                let inner = parse_expr(tokens, pos, 0);
                eat(tokens, pos, TokenKind::RParen);
                inner
            }
            _ => {
                *pos += 1;
                AstNode::Null
            }
        }
    }

    fn parse_infix(tokens: &[Token], pos: &mut usize, left: AstNode) -> AstNode {
        let Some(tok) = cur(tokens, *pos).cloned() else {
            return left;
        };
        fn bin(tokens: &[Token], pos: &mut usize, left: AstNode, op: BinOp, prec: u8) -> AstNode {
            *pos += 1;
            let right = parse_expr(tokens, pos, prec);
            AstNode::BinOp {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
        }
        match tok.kind {
            TokenKind::Plus => bin(tokens, pos, left, BinOp::Add, PREC_ADD),
            TokenKind::Minus => bin(tokens, pos, left, BinOp::Sub, PREC_ADD),
            TokenKind::Star => bin(tokens, pos, left, BinOp::Mul, PREC_MUL),
            TokenKind::Slash => bin(tokens, pos, left, BinOp::Div, PREC_MUL),
            TokenKind::Percent => bin(tokens, pos, left, BinOp::Mod, PREC_MUL),
            TokenKind::EqEq => bin(tokens, pos, left, BinOp::Eq, PREC_EQ),
            TokenKind::NotEq => bin(tokens, pos, left, BinOp::Ne, PREC_EQ),
            TokenKind::Greater => bin(tokens, pos, left, BinOp::Gt, PREC_CMP),
            TokenKind::Less => bin(tokens, pos, left, BinOp::Lt, PREC_CMP),
            TokenKind::GreaterEq => bin(tokens, pos, left, BinOp::Ge, PREC_CMP),
            TokenKind::LessEq => bin(tokens, pos, left, BinOp::Le, PREC_CMP),
            TokenKind::And => bin(tokens, pos, left, BinOp::And, PREC_AND),
            TokenKind::Or => bin(tokens, pos, left, BinOp::Or, PREC_OR),
            TokenKind::Question => {
                *pos += 1;
                let then = parse_expr(tokens, pos, 0);
                eat(tokens, pos, TokenKind::Colon);
                let else_ = parse_expr(tokens, pos, 0);
                AstNode::Ternary {
                    cond: Box::new(left),
                    then: Box::new(then),
                    else_: Box::new(else_),
                }
            }
            TokenKind::Dot => {
                *pos += 1;
                let field_tok = cur(tokens, *pos).cloned();
                let field = match field_tok {
                    Some(t) => {
                        *pos += 1;
                        match t.kind {
                            TokenKind::Ident
                            | TokenKind::Type
                            | TokenKind::Str
                            | TokenKind::Num => t.value_text().unwrap_or_default(),
                            TokenKind::StateVar => t
                                .as_str()
                                .unwrap_or_default()
                                .trim_start_matches('$')
                                .to_string(),
                            _ => "?".to_string(),
                        }
                    }
                    None => "?".to_string(),
                };
                AstNode::Member {
                    obj: Box::new(left),
                    field,
                }
            }
            TokenKind::LBrack => {
                *pos += 1;
                let index = parse_expr(tokens, pos, 0);
                eat(tokens, pos, TokenKind::RBrack);
                AstNode::Index {
                    obj: Box::new(left),
                    index: Box::new(index),
                }
            }
            _ => left,
        }
    }

    fn parse_comp(tokens: &[Token], pos: &mut usize) -> AstNode {
        let name = cur(tokens, *pos)
            .and_then(|t| t.as_str())
            .unwrap_or_default()
            .to_string();
        *pos += 1;
        eat(tokens, pos, TokenKind::LParen);
        let mut args = Vec::new();
        while let Some(tok) = cur(tokens, *pos) {
            if tok.kind == TokenKind::RParen || tok.kind == TokenKind::Eof {
                break;
            }
            args.push(parse_expr(tokens, pos, 0));
            if cur(tokens, *pos).map(|t| t.kind) == Some(TokenKind::Comma) {
                *pos += 1;
            }
        }
        eat(tokens, pos, TokenKind::RParen);
        AstNode::comp(name, args)
    }

    fn parse_arr(tokens: &[Token], pos: &mut usize) -> AstNode {
        *pos += 1;
        let mut els = Vec::new();
        while let Some(tok) = cur(tokens, *pos) {
            if tok.kind == TokenKind::RBrack || tok.kind == TokenKind::Eof {
                break;
            }
            els.push(parse_expr(tokens, pos, 0));
            if cur(tokens, *pos).map(|t| t.kind) == Some(TokenKind::Comma) {
                *pos += 1;
            }
        }
        eat(tokens, pos, TokenKind::RBrack);
        AstNode::Arr(els)
    }

    fn parse_obj(tokens: &[Token], pos: &mut usize) -> AstNode {
        *pos += 1;
        let mut entries = Vec::new();
        while let Some(tok) = cur(tokens, *pos) {
            if tok.kind == TokenKind::RBrace || tok.kind == TokenKind::Eof {
                break;
            }
            let key = match tok.kind {
                TokenKind::Ident | TokenKind::Str | TokenKind::Type | TokenKind::Num => {
                    *pos += 1;
                    tok.value_text().unwrap_or_default()
                }
                TokenKind::StateVar => {
                    *pos += 1;
                    tok.as_str()
                        .unwrap_or_default()
                        .trim_start_matches('$')
                        .to_string()
                }
                _ => {
                    *pos += 1;
                    "?".to_string()
                }
            };
            eat(tokens, pos, TokenKind::Colon);
            entries.push((key, parse_expr(tokens, pos, 0)));
            if cur(tokens, *pos).map(|t| t.kind) == Some(TokenKind::Comma) {
                *pos += 1;
            }
        }
        eat(tokens, pos, TokenKind::RBrace);
        AstNode::Obj(entries)
    }

    fn eat(tokens: &[Token], pos: &mut usize, kind: TokenKind) {
        if cur(tokens, *pos).map(|t| t.kind) == Some(kind) {
            *pos += 1;
        }
    }

    parse_expr(tokens, &mut pos, 0)
}
