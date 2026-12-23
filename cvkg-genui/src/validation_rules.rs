//! Form validation rules (spec section 5.4): structured rule parsing, the
//! built-in validators and mapping onto `cvkg_core::ValidationRule` at a host
//! boundary. Rule attachment and evaluation stay in this crate.

use cvkg_core::form_validation::{ValidationRule, ValidationSchema};
use serde_json::Value as Json;

use crate::value::{Value, parse_float, str_to_number};

/// A rule argument: numeric for length/range rules, text for patterns.
#[derive(Clone, Debug, PartialEq)]
pub enum RuleArg {
    /// A numeric argument.
    Number(f64),
    /// A textual argument.
    Text(String),
}

/// One parsed validation rule.
#[derive(Clone, Debug, PartialEq)]
pub struct ParsedRule {
    /// Rule name (`required`, `email`, `minLength`, ...).
    pub rule_type: String,
    /// Optional argument.
    pub arg: Option<RuleArg>,
}

fn numeric_rules() -> [&'static str; 4] {
    ["min", "max", "minLength", "maxLength"]
}

/// Parse `"min:8"` into a structured rule.
pub fn parse_rule(rule: &str) -> ParsedRule {
    let Some(colon) = rule.find(':') else {
        return ParsedRule {
            rule_type: rule.to_string(),
            arg: None,
        };
    };
    let rule_type = &rule[..colon];
    let raw = &rule[colon + 1..];
    let arg = if numeric_rules().contains(&rule_type) {
        match raw.parse::<f64>() {
            Ok(n) => RuleArg::Number(n),
            Err(_) => RuleArg::Text(raw.to_string()),
        }
    } else {
        RuleArg::Text(raw.to_string())
    };
    ParsedRule {
        rule_type: rule_type.to_string(),
        arg: Some(arg),
    }
}

/// Parse an array of rule strings.
pub fn parse_rules(rules: &Value) -> Vec<ParsedRule> {
    match rules {
        Value::Array(items) => items
            .iter()
            .filter_map(|r| match r {
                Value::String(s) => Some(parse_rule(s)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Parse a structured rules object: `{ required: true, minLength: 5 }`.
/// Keys with false/undefined/null values are skipped; order is preserved.
pub fn parse_structured_rules(rules: &Value) -> Vec<ParsedRule> {
    let Value::Object(entries) = rules else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (key, value) in entries {
        match value {
            Value::Bool(false) | Value::Null => continue,
            Value::Bool(true) => out.push(ParsedRule {
                rule_type: key.clone(),
                arg: None,
            }),
            Value::Number(n) => out.push(ParsedRule {
                rule_type: key.clone(),
                arg: Some(RuleArg::Number(*n)),
            }),
            Value::String(s) => out.push(ParsedRule {
                rule_type: key.clone(),
                arg: Some(RuleArg::Text(s.clone())),
            }),
            other => out.push(ParsedRule {
                rule_type: key.clone(),
                arg: Some(RuleArg::Text(crate::value::js_string(other))),
            }),
        }
    }
    out
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(entries) => {
            if let Some((_, inner)) = entries.iter().find(|(k, _)| k == "value") {
                return is_empty(inner);
            }
            entries.is_empty()
        }
        _ => false,
    }
}

fn arg_number(arg: &Option<RuleArg>) -> f64 {
    match arg {
        Some(RuleArg::Number(n)) => *n,
        Some(RuleArg::Text(s)) => str_to_number(s),
        None => 0.0,
    }
}

fn arg_text(arg: &Option<RuleArg>) -> String {
    match arg {
        Some(RuleArg::Number(n)) => crate::value::number_to_string(*n),
        Some(RuleArg::Text(s)) => s.clone(),
        None => String::new(),
    }
}

fn is_valid_email(s: &str) -> bool {
    if s.chars().any(|c| c.is_whitespace()) {
        return false;
    }
    let mut parts = s.split('@');
    let local = parts.next().unwrap_or("");
    let Some(domain) = parts.next() else {
        return false;
    };
    if parts.next().is_some() || local.is_empty() || domain.is_empty() {
        return false;
    }
    let mut host = domain.split('.');
    let first = host.next().unwrap_or("");
    let Some(tld) = host.next() else {
        return false;
    };
    !first.is_empty()
        && !tld.is_empty()
        && host.clone().next().is_none()
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

fn is_absolute_url(s: &str) -> bool {
    let Some(scheme_end) = s.find("://") else {
        // Other absolute forms like mailto: still need a scheme.
        if let Some(colon) = s.find(':') {
            return colon > 0
                && s[..colon]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        }
        return false;
    };
    let scheme = &s[..scheme_end];
    let rest = &s[scheme_end + 3..];
    !scheme.is_empty()
        && scheme
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic())
            .unwrap_or(false)
        && !rest.is_empty()
        && !rest.starts_with('/')
}

fn run_validator(rule: &ParsedRule, value: &Value) -> Option<String> {
    match rule.rule_type.as_str() {
        "required" => {
            if is_empty(value) {
                return Some("This field is required".to_string());
            }
            if let Value::Object(entries) = value {
                let booleans: Vec<bool> = entries
                    .iter()
                    .filter_map(|(_, v)| match v {
                        Value::Bool(b) => Some(*b),
                        _ => None,
                    })
                    .collect();
                if !entries.is_empty()
                    && booleans.len() == entries.len()
                    && !booleans.iter().any(|b| *b)
                {
                    return Some("At least one option is required".to_string());
                }
            }
            None
        }
        "email" => {
            if is_empty(value) {
                return None;
            }
            match value {
                Value::String(s) if is_valid_email(s) => None,
                _ => Some("Please enter a valid email".to_string()),
            }
        }
        "url" => {
            if is_empty(value) {
                return None;
            }
            match value {
                Value::String(s) if is_absolute_url(s) => None,
                _ => Some("Please enter a valid URL".to_string()),
            }
        }
        "numeric" => {
            if is_empty(value) {
                return None;
            }
            match value {
                Value::Number(n) if !n.is_nan() => None,
                Value::String(s) if !s.trim().is_empty() && !parse_float(s).is_nan() => None,
                _ => Some("Must be a number".to_string()),
            }
        }
        "min" => {
            if is_empty(value) {
                return None;
            }
            let n = match value {
                Value::Number(n) => *n,
                other => parse_float(&crate::value::js_string(other)),
            };
            if n.is_nan() {
                return None;
            }
            let min = arg_number(&rule.arg);
            if n >= min {
                None
            } else {
                Some(format!("Must be at least {min}"))
            }
        }
        "max" => {
            if is_empty(value) {
                return None;
            }
            let n = match value {
                Value::Number(n) => *n,
                other => parse_float(&crate::value::js_string(other)),
            };
            if n.is_nan() {
                return None;
            }
            let max = arg_number(&rule.arg);
            if n <= max {
                None
            } else {
                Some(format!("Must be no more than {max}"))
            }
        }
        "minLength" => {
            if is_empty(value) {
                return None;
            }
            let Value::String(s) = value else {
                return None;
            };
            let min = arg_number(&rule.arg);
            if s.chars().count() as f64 >= min {
                None
            } else {
                Some(format!("Must be at least {min} characters"))
            }
        }
        "maxLength" => {
            if is_empty(value) {
                return None;
            }
            let Value::String(s) = value else {
                return None;
            };
            let max = arg_number(&rule.arg);
            if (s.chars().count() as f64) <= max {
                None
            } else {
                Some(format!("Must be no more than {max} characters"))
            }
        }
        "pattern" => {
            if is_empty(value) {
                return None;
            }
            let Value::String(s) = value else {
                return None;
            };
            let pattern = arg_text(&rule.arg);
            match crate::validation_rules::regex::is_match(&pattern, s) {
                Some(true) | None => None,
                Some(false) => Some("Invalid format".to_string()),
            }
        }
        _ => None,
    }
}

/// Run all rules against a value, stopping at the first error.
pub fn validate(value: &Value, rules: &[ParsedRule]) -> Option<String> {
    for rule in rules {
        if let Some(error) = run_validator(rule, value) {
            return Some(error);
        }
    }
    None
}

/// Map overlapping rules onto CVKG's validation rules at a host boundary.
pub fn to_cvkg_rules(rules: &[ParsedRule]) -> Vec<ValidationRule> {
    let mut out = Vec::new();
    let mut min: Option<f64> = None;
    let mut max: Option<f64> = None;
    for rule in rules {
        match rule.rule_type.as_str() {
            "required" => out.push(ValidationRule::Required),
            "email" => out.push(ValidationRule::Email),
            "minLength" => out.push(ValidationRule::MinLength(
                arg_number(&rule.arg).max(0.0) as usize
            )),
            "maxLength" => out.push(ValidationRule::MaxLength(
                arg_number(&rule.arg).max(0.0) as usize
            )),
            "min" => min = Some(arg_number(&rule.arg)),
            "max" => max = Some(arg_number(&rule.arg)),
            _ => {}
        }
    }
    if min.is_some() || max.is_some() {
        out.push(ValidationRule::Range(
            min.unwrap_or(f64::NEG_INFINITY),
            max.unwrap_or(f64::INFINITY),
        ));
    }
    out
}

/// Build a CVKG validation schema for one field.
pub fn to_cvkg_schema(field: &str, rules: &[ParsedRule]) -> ValidationSchema {
    ValidationSchema::new().field(field, to_cvkg_rules(rules))
}

/// A registered field in a [`FieldValidator`].
struct FieldRegistration {
    rules: Vec<ParsedRule>,
    get_value: Box<dyn Fn() -> Value>,
}

/// Per-form field validation with an errors map.
#[derive(Default)]
pub struct FieldValidator {
    fields: std::collections::BTreeMap<String, FieldRegistration>,
    errors: std::collections::BTreeMap<String, Option<String>>,
}

impl FieldValidator {
    /// A validator with no fields.
    pub fn new() -> Self {
        Self::default()
    }

    /// The current error of a field.
    pub fn get_field_error(&self, name: &str) -> Option<&String> {
        self.errors.get(name).and_then(|e| e.as_ref())
    }

    /// Validate one field and record its error. Returns true when valid.
    pub fn validate_field(&mut self, name: &str, value: &Value, rules: &[ParsedRule]) -> bool {
        let error = validate(value, rules);
        let valid = error.is_none();
        self.errors.insert(name.to_string(), error);
        valid
    }

    /// Register a field with its rules and current-value getter.
    pub fn register_field(
        &mut self,
        name: &str,
        rules: Vec<ParsedRule>,
        get_value: Box<dyn Fn() -> Value>,
    ) {
        self.fields
            .insert(name.to_string(), FieldRegistration { rules, get_value });
    }

    /// Unregister a field.
    pub fn unregister_field(&mut self, name: &str) {
        self.fields.remove(name);
    }

    /// Validate every registered field. Returns true when the form is valid.
    pub fn validate_form(&mut self) -> bool {
        let mut all_valid = true;
        let mut new_errors: std::collections::BTreeMap<String, Option<String>> =
            std::collections::BTreeMap::new();
        for (name, registration) in &self.fields {
            let mut value = (registration.get_value)();
            if let Value::Object(entries) = &value {
                let has_value = entries.iter().any(|(k, _)| k == "value");
                let has_type = entries.iter().any(|(k, _)| k == "componentType");
                if has_value && has_type {
                    value = entries
                        .iter()
                        .find(|(k, _)| k == "value")
                        .map(|(_, v)| v.clone())
                        .unwrap_or(Value::Null);
                }
            }
            let error = validate(&value, &registration.rules);
            if error.is_some() {
                all_valid = false;
            }
            new_errors.insert(name.clone(), error);
        }
        self.errors = new_errors;
        all_valid
    }

    /// Clear one field's error.
    pub fn clear_field_error(&mut self, name: &str) {
        if let Some(slot) = self.errors.get_mut(name) {
            *slot = None;
        }
    }

    /// All current errors.
    pub fn errors(&self) -> &std::collections::BTreeMap<String, Option<String>> {
        &self.errors
    }
}

/// A `validation.json` case: rules object, value, expected validity.
pub fn run_validation_case(rules: &Json, value: &Json, valid: bool) -> bool {
    let parsed = parse_structured_rules(&crate::value::from_json(rules));
    let outcome = validate(&crate::value::from_json(value), &parsed);
    (outcome.is_none()) == valid
}

pub mod regex;
