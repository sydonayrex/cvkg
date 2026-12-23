//! Tokens of the generative-UI language and token sets used by the
//! statement splitter and expression parser.

/// Token kinds produced by [`crate::tokens::tokenize`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// `\n` at bracket depth zero ends a statement.
    Newline,
    /// `(`
    LParen,
    /// `)`
    RParen,
    /// `[`
    LBrack,
    /// `]`
    RBrack,
    /// `{`
    LBrace,
    /// `}`
    RBrace,
    /// `,`
    Comma,
    /// `:`
    Colon,
    /// `=` (statement and binding assignment; `==` is [`TokenKind::EqEq`]).
    Equals,
    /// `true`
    True,
    /// `false`
    False,
    /// `null`
    Null,
    /// End of input.
    Eof,
    /// A string literal, already unescaped.
    Str,
    /// A number literal.
    Num,
    /// A lowercase identifier (a reference).
    Ident,
    /// A PascalCase identifier (a component name or reference).
    Type,
    /// `$name`, including the `$`.
    StateVar,
    /// `.`
    Dot,
    /// `+`
    Plus,
    /// `-`
    Minus,
    /// `*`
    Star,
    /// `/`
    Slash,
    /// `%`
    Percent,
    /// `==`
    EqEq,
    /// `!=`
    NotEq,
    /// `>`
    Greater,
    /// `<`
    Less,
    /// `>=`
    GreaterEq,
    /// `<=`
    LessEq,
    /// `&&` (a single `&` lexes the same).
    And,
    /// `||` (a single `|` lexes the same).
    Or,
    /// `!`
    Not,
    /// `?`
    Question,
    /// `@name`
    BuiltinCall,
}

/// One token with its optional literal value and source offset.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// The token kind.
    pub kind: TokenKind,
    /// The literal value for strings, numbers, identifiers and `@` names.
    pub value: Option<TokenValue>,
    /// Source offset for tokens that can open or close a statement.
    pub start: Option<usize>,
}

/// A token's literal payload.
#[derive(Clone, Debug, PartialEq)]
pub enum TokenValue {
    /// A string literal.
    Str(String),
    /// A number literal.
    Num(f64),
    /// An identifier or `@name` (stored without the `@`).
    Name(String),
}

impl Token {
    /// A token without a payload.
    pub fn bare(kind: TokenKind) -> Self {
        Token {
            kind,
            value: None,
            start: None,
        }
    }

    /// The token's string payload, if it has one.
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            Some(TokenValue::Str(s)) | Some(TokenValue::Name(s)) => Some(s),
            _ => None,
        }
    }

    /// The token's number payload, if it has one.
    pub fn as_num(&self) -> Option<f64> {
        match &self.value {
            Some(TokenValue::Num(n)) => Some(*n),
            _ => None,
        }
    }

    /// The token's value rendered as a string, as the parser does for object
    /// keys and field names.
    pub fn value_text(&self) -> Option<String> {
        match &self.value {
            Some(TokenValue::Str(s)) | Some(TokenValue::Name(s)) => Some(s.clone()),
            Some(TokenValue::Num(n)) => Some(crate::value::number_to_string(*n)),
            None => None,
        }
    }
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Tokenize source text. Lexing never fails: characters that match no rule are
/// skipped.
pub fn tokenize(src: &str) -> Vec<Token> {
    let chars: Vec<char> = src.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    let n = chars.len();
    let peek = |i: usize| -> Option<char> { chars.get(i).copied() };
    let byte_at = |i: usize| -> usize { chars[..i.min(n)].iter().map(|c| c.len_utf8()).sum() };

    while i < n {
        while i < n && matches!(chars[i], ' ' | '\t' | '\r') {
            i += 1;
        }
        if i >= n {
            break;
        }
        let c = chars[i];
        let start = i;

        // Single-character and compound punctuation.
        let punct: Option<Token> = match c {
            '(' => Some(Token::bare(TokenKind::LParen)),
            ')' => Some(Token::bare(TokenKind::RParen)),
            '[' => Some(Token::bare(TokenKind::LBrack)),
            ']' => Some(Token::bare(TokenKind::RBrack)),
            '{' => Some(Token::bare(TokenKind::LBrace)),
            '}' => Some(Token::bare(TokenKind::RBrace)),
            ',' => Some(Token::bare(TokenKind::Comma)),
            ':' => Some(Token::bare(TokenKind::Colon)),
            '=' if peek(i + 1) == Some('=') => {
                i += 1;
                Some(Token::bare(TokenKind::EqEq))
            }
            '=' => Some(Token::bare(TokenKind::Equals)),
            '!' if peek(i + 1) == Some('=') => {
                i += 1;
                Some(Token::bare(TokenKind::NotEq))
            }
            '!' => Some(Token::bare(TokenKind::Not)),
            '>' if peek(i + 1) == Some('=') => {
                i += 1;
                Some(Token::bare(TokenKind::GreaterEq))
            }
            '>' => Some(Token::bare(TokenKind::Greater)),
            '<' if peek(i + 1) == Some('=') => {
                i += 1;
                Some(Token::bare(TokenKind::LessEq))
            }
            '<' => Some(Token::bare(TokenKind::Less)),
            '&' => {
                if peek(i + 1) == Some('&') {
                    i += 1;
                }
                Some(Token::bare(TokenKind::And))
            }
            '|' => {
                if peek(i + 1) == Some('|') {
                    i += 1;
                }
                Some(Token::bare(TokenKind::Or))
            }
            '.' => Some(Token::bare(TokenKind::Dot)),
            '?' => Some(Token::bare(TokenKind::Question)),
            '+' => Some(Token::bare(TokenKind::Plus)),
            '*' => Some(Token::bare(TokenKind::Star)),
            '#' => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
                i -= 1; // the common increment below moves past the comment
                None
            }
            '/' if peek(i + 1) == Some('/') => {
                while i < n && chars[i] != '\n' {
                    i += 1;
                }
                i -= 1;
                None
            }
            '/' => Some(Token::bare(TokenKind::Slash)),
            '%' => Some(Token::bare(TokenKind::Percent)),
            '\n' => Some(Token {
                kind: TokenKind::Newline,
                value: None,
                start: Some(byte_at(i)),
            }),
            _ => None,
        };
        if let Some(token) = punct {
            tokens.push(token);
            i += 1;
            continue;
        }

        // Minus: a negative number literal only after a non-value and before a digit.
        if c == '-' {
            let after_value = tokens.last().map(|t| {
                matches!(
                    t.kind,
                    TokenKind::Num
                        | TokenKind::Str
                        | TokenKind::Ident
                        | TokenKind::Type
                        | TokenKind::RParen
                        | TokenKind::RBrack
                        | TokenKind::True
                        | TokenKind::False
                        | TokenKind::Null
                        | TokenKind::StateVar
                        | TokenKind::BuiltinCall
                )
            });
            let next_digit = matches!(peek(i + 1), Some(d) if d.is_ascii_digit());
            if after_value.unwrap_or(false) || !next_digit {
                tokens.push(Token::bare(TokenKind::Minus));
                i += 1;
                continue;
            }
        }

        // Numbers: -?digits(.digits)?([eE][+-]?digits)?
        if c.is_ascii_digit() || (c == '-' && matches!(peek(i + 1), Some(d) if d.is_ascii_digit()))
        {
            if c == '-' {
                i += 1;
            }
            while i < n && chars[i].is_ascii_digit() {
                i += 1;
            }
            if i < n && chars[i] == '.' && matches!(peek(i + 1), Some(d) if d.is_ascii_digit()) {
                i += 1;
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < n && (chars[i] == 'e' || chars[i] == 'E') {
                i += 1;
                if i < n && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                while i < n && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = chars[start..i].iter().collect();
            tokens.push(Token {
                kind: TokenKind::Num,
                value: Some(TokenValue::Num(text.parse::<f64>().unwrap_or(f64::NAN))),
                start: None,
            });
            continue;
        }

        // $name
        if c == '$' && matches!(peek(i + 1), Some(d) if is_ident_start(d)) {
            i += 1;
            while i < n && is_ident_continue(chars[i]) {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::StateVar,
                value: Some(TokenValue::Name(chars[start..i].iter().collect())),
                start: Some(byte_at(start)),
            });
            continue;
        }

        // Identifier or keyword.
        if is_ident_start(c) {
            while i < n && is_ident_continue(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let kind = match word.as_str() {
                "true" => TokenKind::True,
                "false" => TokenKind::False,
                "null" => TokenKind::Null,
                _ if c.is_ascii_uppercase() => TokenKind::Type,
                _ => TokenKind::Ident,
            };
            tokens.push(Token {
                kind,
                value: if matches!(kind, TokenKind::True | TokenKind::False | TokenKind::Null) {
                    None
                } else {
                    Some(TokenValue::Name(word))
                },
                start: Some(byte_at(start)),
            });
            continue;
        }

        // @name
        if c == '@' && matches!(peek(i + 1), Some(d) if is_ident_start(d)) {
            i += 1;
            let name_start = i;
            while i < n && is_ident_continue(chars[i]) {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::BuiltinCall,
                value: Some(TokenValue::Name(chars[name_start..i].iter().collect())),
                start: None,
            });
            continue;
        }

        // Double-quoted string (JSON escapes).
        if c == '"' {
            i += 1;
            let mut closed = false;
            while i < n {
                if chars[i] == '\\' {
                    i += 2;
                } else if chars[i] == '"' {
                    i += 1;
                    closed = true;
                    break;
                } else {
                    i += 1;
                }
            }
            let raw: String = chars[start..i.min(n)].iter().collect();
            let candidate = if closed {
                raw.clone()
            } else {
                format!("{raw}\"")
            };
            let value = match serde_json::from_str::<String>(&candidate) {
                Ok(s) => s,
                Err(_) => raw
                    .strip_prefix('"')
                    .unwrap_or(&raw)
                    .strip_suffix('"')
                    .unwrap_or(&raw)
                    .to_string(),
            };
            tokens.push(Token {
                kind: TokenKind::Str,
                value: Some(TokenValue::Str(value)),
                start: None,
            });
            continue;
        }

        // Single-quoted string.
        if c == '\'' {
            i += 1;
            let mut result = String::new();
            while i < n {
                if chars[i] == '\\' {
                    i += 1;
                    if i < n {
                        match chars[i] {
                            '\'' => result.push('\''),
                            '\\' => result.push('\\'),
                            'n' => result.push('\n'),
                            't' => result.push('\t'),
                            other => result.push(other),
                        }
                        i += 1;
                    }
                } else if chars[i] == '\'' {
                    i += 1;
                    break;
                } else {
                    result.push(chars[i]);
                    i += 1;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Str,
                value: Some(TokenValue::Str(result)),
                start: None,
            });
            continue;
        }

        i += 1;
    }

    tokens.push(Token {
        kind: TokenKind::Eof,
        value: None,
        start: Some(src.len()),
    });
    tokens
}
