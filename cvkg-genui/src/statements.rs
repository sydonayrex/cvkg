//! Statement splitting and implicit closing for streaming input.
//!
//! The batch parser, the streaming parser and the edit merge all use these
//! functions, so they agree on statement boundaries byte for byte.

use crate::tokens::{Token, TokenKind};

/// One raw `name = expression` statement: its name, the left-hand token kind
/// and the expression tokens, with source offsets.
#[derive(Clone, Debug)]
pub struct RawStmt {
    /// Statement name (`$` included for state declarations).
    pub id: String,
    /// Token kind of the name, used to classify the statement.
    pub id_token_kind: TokenKind,
    /// Expression tokens.
    pub tokens: Vec<Token>,
    /// Offset of the name token.
    pub start: Option<usize>,
    /// Offset of the newline (or end of input) closing the statement.
    pub end: Option<usize>,
}

/// Close unclosed strings and brackets so partial input parses. Returns the
/// closed text and whether anything was incomplete.
pub fn auto_close(input: &str) -> (String, bool) {
    let mut stack: Vec<char> = Vec::new();
    let mut in_str: Option<char> = None;
    let mut esc = false;

    for c in input.chars() {
        if esc {
            esc = false;
            continue;
        }
        if c == '\\' && in_str.is_some() {
            esc = true;
            continue;
        }
        if let Some(quote) = in_str {
            if c == quote {
                in_str = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => in_str = Some(c),
            '(' | '[' | '{' => stack.push(c),
            ')' if stack.last() == Some(&'(') => {
                stack.pop();
            }
            ']' if stack.last() == Some(&'[') => {
                stack.pop();
            }
            '}' if stack.last() == Some(&'{') => {
                stack.pop();
            }
            _ => {}
        }
    }

    let was_incomplete = in_str.is_some() || !stack.is_empty();
    if !was_incomplete {
        return (input.to_string(), false);
    }

    let mut out = input.to_string();
    if let Some(quote) = in_str {
        if esc {
            out.push('\\');
        }
        out.push(quote);
    }
    for open in stack.iter().rev() {
        out.push(match open {
            '(' => ')',
            '[' => ']',
            _ => '}',
        });
    }
    (out, true)
}

/// Split a token stream into statements. Newlines at bracket depth zero end a
/// statement; a newline that continues a multi-line ternary does not.
pub fn split(tokens: &[Token]) -> Vec<RawStmt> {
    let mut stmts = Vec::new();
    let mut pos = 0usize;

    while pos < tokens.len() {
        while pos < tokens.len() && tokens[pos].kind == TokenKind::Newline {
            pos += 1;
        }
        if pos >= tokens.len() || tokens[pos].kind == TokenKind::Eof {
            break;
        }

        let tok = tokens[pos].clone();
        if !matches!(
            tok.kind,
            TokenKind::Ident | TokenKind::Type | TokenKind::StateVar
        ) {
            while pos < tokens.len()
                && !matches!(tokens[pos].kind, TokenKind::Newline | TokenKind::Eof)
            {
                pos += 1;
            }
            continue;
        }
        let id = tok.as_str().unwrap_or_default().to_string();
        let id_token_kind = tok.kind;
        pos += 1;

        if pos >= tokens.len() || tokens[pos].kind != TokenKind::Equals {
            while pos < tokens.len()
                && !matches!(tokens[pos].kind, TokenKind::Newline | TokenKind::Eof)
            {
                pos += 1;
            }
            continue;
        }
        pos += 1;

        let mut expr: Vec<Token> = Vec::new();
        let mut depth: i32 = 0;
        let mut ternary_depth: i32 = 0;
        while pos < tokens.len() && tokens[pos].kind != TokenKind::Eof {
            let kind = tokens[pos].kind;
            if kind == TokenKind::Newline && depth <= 0 && ternary_depth <= 0 {
                let mut peek = pos + 1;
                while peek < tokens.len() && tokens[peek].kind == TokenKind::Newline {
                    peek += 1;
                }
                let next = if peek < tokens.len() {
                    tokens[peek].kind
                } else {
                    TokenKind::Eof
                };
                if next == TokenKind::Question || (next == TokenKind::Colon && ternary_depth > 0) {
                    pos += 1;
                    continue;
                }
                break;
            }
            if kind == TokenKind::Newline {
                pos += 1;
                continue;
            }
            match kind {
                TokenKind::LParen | TokenKind::LBrack | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBrack | TokenKind::RBrace if depth > 0 => {
                    depth -= 1
                }
                TokenKind::Question if depth == 0 => ternary_depth += 1,
                TokenKind::Colon if depth == 0 && ternary_depth > 0 => ternary_depth -= 1,
                _ => {}
            }
            expr.push(tokens[pos].clone());
            pos += 1;
        }

        if !expr.is_empty() {
            stmts.push(RawStmt {
                id,
                id_token_kind,
                tokens: expr,
                start: tok.start,
                end: tokens.get(pos).and_then(|t| t.start),
            });
        }
    }

    stmts
}
