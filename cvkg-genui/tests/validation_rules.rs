//! Form validation rules and the small pattern engine.

use cvkg_genui::validation_rules::{
    FieldValidator, RuleArg, parse_rule, parse_structured_rules, validate,
};
use cvkg_genui::value::{Value, from_json};
use serde_json::json;

fn rules(value: serde_json::Value) -> Vec<cvkg_genui::validation_rules::ParsedRule> {
    parse_structured_rules(&from_json(&value))
}

fn valid(value: serde_json::Value, rule: serde_json::Value) -> bool {
    validate(&from_json(&value), &rules(rule)).is_none()
}

#[test]
fn rule_strings_parse_numeric_arguments() {
    assert_eq!(parse_rule("required").rule_type, "required");
    assert_eq!(parse_rule("min:8").arg, Some(RuleArg::Number(8.0)));
    assert_eq!(
        parse_rule("pattern:^[a-z]").arg,
        Some(RuleArg::Text("^[a-z]".into()))
    );
}

#[test]
fn validators_match_the_spec_table() {
    assert!(!valid(json!(""), json!({"required": true})));
    assert!(!valid(json!([]), json!({"required": true})));
    assert!(valid(json!("x"), json!({"required": true})));
    assert!(valid(json!("a@b.co"), json!({"email": true})));
    assert!(!valid(json!("a b@c.d"), json!({"email": true})));
    assert!(valid(json!(""), json!({"email": true})));
    assert!(valid(json!("https://openui.com/x"), json!({"url": true})));
    assert!(!valid(json!("openui.com"), json!({"url": true})));
    assert!(valid(json!("12abc"), json!({"numeric": true})));
    assert!(!valid(json!("abc"), json!({"numeric": true})));
    assert!(valid(json!(3), json!({"numeric": true})));
    assert!(!valid(json!("ab"), json!({"minLength": 3})));
    assert!(valid(json!([]), json!({"minLength": 3})));
    assert!(!valid(json!("abcd"), json!({"maxLength": 3})));
    assert!(!valid(json!(4), json!({"min": 5})));
    assert!(valid(json!(5), json!({"max": 5})));
    assert!(valid(
        json!("AB123"),
        json!({"pattern": "^[A-Z]{2}\\d{3}$"})
    ));
    assert!(!valid(
        json!("ab123"),
        json!({"pattern": "^[A-Z]{2}\\d{3}$"})
    ));
    assert!(!valid(
        json!("nope"),
        json!({"required": true, "email": true})
    ));
}

#[test]
fn pattern_engine_supports_the_common_subset() {
    use cvkg_genui::validation_rules::regex::is_match;
    assert_eq!(is_match("^[A-Z]{2}\\d{3}$", "AB123"), Some(true));
    assert_eq!(is_match("^[A-Z]{2}\\d{3}$", "ab123"), Some(false));
    assert_eq!(is_match("a(b|c)+d", "xxacbcdyy"), Some(true));
    assert_eq!(is_match("^\\w+@\\w+\\.\\w+$", "a@b.co"), Some(true));
    assert_eq!(is_match("colou?r", "color"), Some(true));
    assert_eq!(is_match("colou?r", "colour"), Some(true));
    assert_eq!(is_match("a{2,3}", "aa"), Some(true));
    assert_eq!(is_match("a{2,3}", "a"), Some(false));
    assert_eq!(is_match("[^0-9]+", "12ab34"), Some(true));
    assert_eq!(is_match("(", "x"), None);
}

#[test]
fn maps_overlapping_rules_to_cvkg() {
    let parsed = rules(json!({"required": true, "email": true, "minLength": 2}));
    let schema = cvkg_genui::validation_rules::to_cvkg_schema("email", &parsed);
    let mut data = std::collections::HashMap::new();
    data.insert("email".to_string(), "a@b.co".to_string());
    assert!(schema.validate(&data).is_empty());
    data.insert("email".to_string(), "nope".to_string());
    assert!(!schema.validate(&data).is_empty());

    let parsed = rules(json!({"min": 1, "max": 9}));
    let schema = cvkg_genui::validation_rules::to_cvkg_schema("count", &parsed);
    let mut data = std::collections::HashMap::new();
    data.insert("count".to_string(), "5".to_string());
    assert!(schema.validate(&data).is_empty());
    data.insert("count".to_string(), "12".to_string());
    assert!(!schema.validate(&data).is_empty());
}

#[test]
fn field_validator_gates_a_form() {
    let mut validator = FieldValidator::new();
    validator.register_field(
        "email",
        rules(json!({"required": true, "email": true})),
        Box::new(|| Value::String("nope".into())),
    );
    assert!(!validator.validate_form());
    assert!(validator.get_field_error("email").is_some());
    validator.register_field(
        "email",
        rules(json!({"required": true, "email": true})),
        Box::new(|| Value::String("a@b.co".into())),
    );
    assert!(validator.validate_form());
    assert!(validator.get_field_error("email").is_none());
}
