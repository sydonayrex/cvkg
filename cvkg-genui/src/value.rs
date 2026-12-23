//! The value model shared by the parser, evaluator, runtime and A2UI
//! projection, plus the JavaScript semantics the OpenUI language inherits
//! (`toNumber`, truthiness, loose equality, `Number::toString`,
//! `localeCompare`-style collation).
//!
//! Unlike plain JSON, a value can also be a surviving runtime expression
//! ([`Value::Ast`]), a parsed component ([`Value::Element`]) or a deferred
//! action plan ([`Value::Action`]). Objects keep insertion order, matching
//! JavaScript.

use std::cmp::Ordering;

use crate::ast::AstNode;
use crate::types::{ActionPlan, ElementNode};

/// A value of the generative-UI language.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// JSON null (also the language's `null` literal).
    Null,
    /// A boolean.
    Bool(bool),
    /// A number (JavaScript's only numeric type).
    Number(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<Value>),
    /// An insertion-ordered object.
    Object(Vec<(String, Value)>),
    /// A runtime expression that survives parsing and resolves on evaluation.
    Ast(Box<AstNode>),
    /// A parsed component element.
    Element(Box<ElementNode>),
    /// A deferred action plan produced by an action expression.
    Action(ActionPlan),
    /// A two-way binding marker: `$target` on a bindable prop. The expression
    /// is evaluated with `$value` in scope when the component writes back.
    Binding { target: String, expr: Box<AstNode> },
}

impl Value {
    /// Build an object from key/value pairs with JavaScript assignment
    /// semantics: a repeated key keeps its first position and its last value.
    pub fn object(entries: impl IntoIterator<Item = (String, Value)>) -> Self {
        let mut out: Vec<(String, Value)> = Vec::new();
        for (key, value) in entries {
            if let Some(slot) = out.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = value;
            } else {
                out.push((key, value));
            }
        }
        Value::Object(out)
    }

    /// The field of an object, or `None`.
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// A mutable field of an object, or `None`.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        match self {
            Value::Object(entries) => entries.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// Insert or replace an object field.
    pub fn set(&mut self, key: impl Into<String>, value: Value) {
        if let Value::Object(entries) = self {
            let key = key.into();
            if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = value;
            } else {
                entries.push((key, value));
            }
        }
    }

    /// Remove an object field, returning its value.
    pub fn remove(&mut self, key: &str) -> Option<Value> {
        if let Value::Object(entries) = self
            && let Some(pos) = entries.iter().position(|(k, _)| k == key)
        {
            return Some(entries.remove(pos).1);
        }
        None
    }

    /// True for `Value::Null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// JavaScript conversions
// ─────────────────────────────────────────────────────────────────────────────

/// JavaScript ToBoolean.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => *n != 0.0 && !n.is_nan(),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// ECMA-262 StringNumericLiteral -> number (`Number(value)`).
pub fn str_to_number(s: &str) -> f64 {
    let t = s.trim_matches(is_js_whitespace);
    if t.is_empty() {
        return 0.0;
    }
    if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(rest, 16)
            .map(|v| v as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(rest) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return u64::from_str_radix(rest, 8)
            .map(|v| v as f64)
            .unwrap_or(f64::NAN);
    }
    if let Some(rest) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return u64::from_str_radix(rest, 2)
            .map(|v| v as f64)
            .unwrap_or(f64::NAN);
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    // Decimal form: [+-] ( digits [ . digits? ] | . digits ) [ (e|E) [+-] digits ]
    let bytes = t.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - int_start;
    let mut frac_digits = 0;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - frac_start;
    }
    if int_digits == 0 && frac_digits == 0 {
        return f64::NAN;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return f64::NAN;
        }
    }
    if i != bytes.len() {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// JavaScript `parseFloat`: the longest numeric prefix, NaN when none.
pub fn parse_float(s: &str) -> f64 {
    let t = s.trim_start_matches(is_js_whitespace);
    let bytes = t.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let sign_end = i;
    let mut int_digits = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        int_digits += 1;
    }
    let mut frac_digits = 0;
    let mut frac_end = i;
    if i < bytes.len() && bytes[i] == b'.' {
        let dot = i;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            frac_digits += 1;
        }
        frac_end = i;
        if int_digits == 0 && frac_digits == 0 {
            return f64::NAN;
        }
        if frac_digits == 0 {
            frac_end = dot;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        // Infinity is not parsed by parseFloat? It is: parseFloat("Infinity") -> Infinity.
        if t[sign_end..].starts_with("Infinity") {
            return if t.starts_with('-') {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        return f64::NAN;
    }
    let mut end = frac_end;
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut j = i + 1;
        if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
            j += 1;
        }
        let exp_start = j;
        while j < bytes.len() && bytes[j].is_ascii_digit() {
            j += 1;
        }
        if j > exp_start {
            end = j;
        }
    }
    t[..end].parse::<f64>().unwrap_or(f64::NAN)
}

fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{00A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// JavaScript ToNumber over language values.
pub fn to_number(value: &Value) -> f64 {
    match value {
        Value::Number(n) => *n,
        Value::String(s) => {
            let n = str_to_number(s);
            if n.is_nan() { 0.0 } else { n }
        }
        Value::Bool(true) => 1.0,
        Value::Bool(false) => 0.0,
        _ => 0.0,
    }
}

/// ECMA-262 Number::toString (radix 10).
pub fn number_to_string(n: f64) -> String {
    if n.is_nan() {
        return "NaN".to_string();
    }
    if n == f64::INFINITY {
        return "Infinity".to_string();
    }
    if n == f64::NEG_INFINITY {
        return "-Infinity".to_string();
    }
    if n == 0.0 {
        return "0".to_string();
    }
    let sign = if n < 0.0 { "-" } else { "" };
    let a = n.abs();
    // Shortest round-trip digits and decimal exponent from Rust's scientific form.
    let sci = format!("{:e}", a); // e.g. "1.234e5" or "5e-7"
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let k = digits.len() as i32;
    let point = exp + 1; // value = digits * 10^(point-k)
    let body = if k <= point && point <= 21 {
        let mut s = digits.clone();
        for _ in 0..(point - k) {
            s.push('0');
        }
        s
    } else if 0 < point && point <= 21 {
        let (int, frac) = digits.split_at(point as usize);
        format!("{int}.{frac}")
    } else if -6 < point && point <= 0 {
        let zeros = "0".repeat((-point) as usize);
        format!("0.{zeros}{digits}")
    } else {
        let e = point - 1;
        let exp_sign = if e >= 0 { "+" } else { "-" };
        let rest = &digits[1..];
        if rest.is_empty() {
            format!("{}e{}{}", &digits[..1], exp_sign, e.abs())
        } else {
            format!("{}.{}e{}{}", &digits[..1], rest, exp_sign, e.abs())
        }
    };
    format!("{sign}{body}")
}

/// JavaScript String(value) over language values.
pub fn js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_to_string(*n),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                other => js_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) | Value::Element(_) | Value::Action(_) | Value::Ast(_) => {
            "[object Object]".to_string()
        }
        Value::Binding { target, .. } => target.clone(),
    }
}

/// A property key from a value: JavaScript ToPropertyKey for the cases the
/// language produces (strings, numbers, booleans, state names).
pub fn property_key(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => number_to_string(*n),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        other => js_string(other),
    }
}

/// The primitive a value converts to for loose equality (ToPrimitive, default hint).
fn to_primitive(value: &Value) -> Value {
    match value {
        Value::Object(_) | Value::Element(_) | Value::Action(_) | Value::Ast(_) => {
            Value::String("[object Object]".to_string())
        }
        Value::Array(_) => Value::String(js_string(value)),
        Value::Binding { target, .. } => Value::String(target.clone()),
        other => other.clone(),
    }
}

/// ECMA-262 IsLooselyEqual (`==`).
pub fn loose_eq(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Null, Null) => true,
        (Null, _) | (_, Null) => false,
        (Bool(_), _) | (_, Bool(_)) => {
            if let Number(_) = a {
                return loose_eq(a, &Number(to_number(b)));
            }
            if let Number(_) = b {
                return loose_eq(&Number(to_number(a)), b);
            }
            loose_eq(&Number(to_number(a)), &Number(to_number(b)))
        }
        (Number(x), Number(y)) => x == y,
        (Number(x), String(s)) | (String(s), Number(x)) => *x == str_to_number(s),
        (String(x), String(y)) => x == y,
        (Number(_), other) | (other, Number(_)) => loose_eq(a, &to_primitive(other)),
        (String(_), _other) | (_other, String(_)) => loose_eq(&to_primitive(a), &to_primitive(b)),
        _ => {
            // Objects/arrays/elements compare by their primitive form.
            loose_eq(&to_primitive(a), &to_primitive(b))
        }
    }
}

/// Property access on one value, without array plucking: `item?.[field]`.
fn js_get(value: &Value, field: &str) -> Value {
    match value {
        Value::Object(entries) => entries
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::Null),
        Value::Array(items) => {
            if field == "length" {
                return Value::Number(items.len() as f64);
            }
            match field.parse::<usize>() {
                Ok(i) => items.get(i).cloned().unwrap_or(Value::Null),
                Err(_) => Value::Null,
            }
        }
        Value::String(s) => {
            if field == "length" {
                Value::Number(s.chars().count() as f64)
            } else {
                Value::Null
            }
        }
        _ => Value::Null,
    }
}

/// Dot member access (`a.b`), including array pluck and `.length`.
pub fn member(obj: &Value, field: &str) -> Value {
    match obj {
        Value::Null => Value::Null,
        Value::Array(items) => {
            if field == "length" {
                return Value::Number(items.len() as f64);
            }
            Value::Array(items.iter().map(|item| js_get(item, field)).collect())
        }
        Value::Object(entries) => entries
            .iter()
            .find(|(k, _)| k == field)
            .map(|(_, v)| v.clone())
            .unwrap_or(Value::Null),
        Value::String(s) => {
            if field == "length" {
                Value::Number(s.chars().count() as f64)
            } else {
                Value::Null
            }
        }
        Value::Binding { target, .. } => {
            if field == "target" {
                Value::String(target.clone())
            } else {
                Value::Null
            }
        }
        _ => Value::Null,
    }
}

/// Bracket index access (`a[i]`).
pub fn index(obj: &Value, idx: &Value) -> Value {
    if matches!(obj, Value::Null) || matches!(idx, Value::Null) {
        return Value::Null;
    }
    match obj {
        Value::Array(items) => {
            let at = match idx {
                Value::Number(n) if *n >= 0.0 && n.fract() == 0.0 => Some(*n as usize),
                Value::String(s) => s.parse::<usize>().ok(),
                _ => None,
            };
            match at.and_then(|i| items.get(i)) {
                Some(item) => item.clone(),
                None => Value::Null,
            }
        }
        Value::Object(entries) => {
            let key = property_key(idx);
            entries
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null)
        }
        Value::String(s) => match idx {
            Value::Number(n) => s
                .chars()
                .nth(*n as usize)
                .map(|c| Value::String(c.to_string()))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Collation (ECMAScript localeCompare with no arguments, approximated)
// ─────────────────────────────────────────────────────────────────────────────

/// Compare two strings the way `a.localeCompare(b)` does for Latin text:
/// base letters first, then accents, then case (lowercase before uppercase).
pub fn locale_compare(a: &str, b: &str) -> Ordering {
    let (ap, asec, at) = collation_keys(a);
    let (bp, bsec, bt) = collation_keys(b);
    ap.cmp(&bp)
        .then_with(|| asec.cmp(&bsec))
        .then_with(|| at.cmp(&bt))
        .then_with(|| a.cmp(b))
}

type CollationKeys = (String, String, String);

fn collation_keys(s: &str) -> CollationKeys {
    let mut primary = String::new();
    let mut secondary = String::new();
    let mut tertiary = String::new();
    for c in s.chars() {
        let (base, accent, case) = collation_char(c);
        primary.push(base);
        secondary.push(accent);
        tertiary.push(case);
    }
    (primary, secondary, tertiary)
}

fn collation_char(c: char) -> (char, char, char) {
    let (base, accent) = strip_accent(c);
    let case = if c.is_uppercase() { '1' } else { '0' };
    (base.to_ascii_lowercase(), accent, case)
}

/// Latin base letter and accent rank (0 plain, 1 accented).
fn strip_accent(c: char) -> (char, char) {
    let base = match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => 'a',
        'ç' | 'ć' | 'č' | 'Ç' | 'Ć' | 'Č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' | 'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę' => {
            'e'
        }
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => 'i',
        'ñ' | 'ń' | 'ň' | 'Ñ' | 'Ń' | 'Ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' => {
            'o'
        }
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' => 'u',
        'ý' | 'ÿ' | 'Ý' | 'Ÿ' => 'y',
        'š' | 'ś' | 'Š' | 'Ś' => 's',
        'ž' | 'ź' | 'ż' | 'Ž' | 'Ź' | 'Ż' => 'z',
        other => return (other, '0'),
    };
    (base, '1')
}

// ─────────────────────────────────────────────────────────────────────────────
// JSON conversion
// ─────────────────────────────────────────────────────────────────────────────

/// Convert a language value to plain JSON. Elements, AST leftovers, actions
/// and bindings have no JSON form and become their summary shapes.
pub fn to_json(value: &Value) -> serde_json::Value {
    use serde_json::Value as J;
    match value {
        Value::Null => J::Null,
        Value::Bool(b) => J::Bool(*b),
        Value::Number(n) => {
            if n.is_finite() && n.fract() == 0.0 && *n >= i64::MIN as f64 && *n <= i64::MAX as f64 {
                J::Number(serde_json::Number::from(*n as i64))
            } else {
                serde_json::Number::from_f64(*n)
                    .map(J::Number)
                    .unwrap_or(J::Null)
            }
        }
        Value::String(s) => J::String(s.clone()),
        Value::Array(items) => J::Array(items.iter().map(to_json).collect()),
        Value::Object(entries) => {
            let mut map = serde_json::Map::new();
            for (key, v) in entries {
                map.insert(key.clone(), to_json(v));
            }
            J::Object(map)
        }
        Value::Element(el) => el.to_summary_json(),
        Value::Action(plan) => plan.to_summary_json(),
        Value::Binding { target, .. } => {
            let mut map = serde_json::Map::new();
            map.insert("$binding".to_string(), J::String(target.clone()));
            J::Object(map)
        }
        Value::Ast(node) => node.to_json(),
    }
}

/// Convert plain JSON to a language value.
pub fn from_json(json: &serde_json::Value) -> Value {
    use serde_json::Value as J;
    match json {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        J::String(s) => Value::String(s.clone()),
        J::Array(items) => Value::Array(items.iter().map(from_json).collect()),
        J::Object(map) => {
            Value::Object(map.iter().map(|(k, v)| (k.clone(), from_json(v))).collect())
        }
    }
}

/// Deep equality between two values using JavaScript-ish structural rules.
pub fn deep_eq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| deep_eq(a, b))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| {
                    y.iter()
                        .find(|(yk, _)| yk == k)
                        .map(|(_, yv)| deep_eq(v, yv))
                        .unwrap_or(false)
                })
        }
        _ => a == b,
    }
}
