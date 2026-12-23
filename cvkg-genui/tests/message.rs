//! The response envelope codec (spec section 7).

use std::collections::BTreeMap;

use cvkg_genui::message::{BuildMessageInput, ParseMessageOptions, build_message, parse_message};
use serde_json::json;

#[test]
fn plain_text_is_all_content() {
    let parsed = parse_message("root = Stack([])", ParseMessageOptions::default());
    assert_eq!(parsed.content, "root = Stack([])");
    assert_eq!(parsed.context, None);
    assert!(!parsed.end);
    assert!(parsed.attributes.is_empty());
}

#[test]
fn last_content_wins_with_context_and_attributes() {
    let raw = "]]>openui:content\nfirst\n]]>openui:content?library=fixtures@1.0&mode=edit\nroot = Stack([])\n]]>openui:context\n{\"k\": 1}\n]]>openui:end";
    let parsed = parse_message(raw, ParseMessageOptions::default());
    assert_eq!(parsed.content, "root = Stack([])");
    assert_eq!(
        parsed.attributes.get("library").map(String::as_str),
        Some("fixtures@1.0")
    );
    assert_eq!(
        parsed.attributes.get("mode").map(String::as_str),
        Some("edit")
    );
    assert_eq!(parsed.context, Some(json!({"k": 1})));
    assert!(parsed.end);
}

#[test]
fn crlf_is_accepted() {
    let raw = "]]>openui:content\r\nroot = Stack([])\r\n]]>openui:end\r\n";
    let parsed = parse_message(raw, ParseMessageOptions::default());
    assert_eq!(parsed.content, "root = Stack([])");
    assert!(parsed.end);
}

#[test]
fn streaming_holds_back_a_partial_marker() {
    let raw = "]]>openui:content\nroot = Stack([])\n]]>openui:con";
    let parsed = parse_message(raw, ParseMessageOptions { streaming: true });
    assert_eq!(parsed.content, "root = Stack([])");

    let mid_line = "abc]]>openui:con";
    let parsed = parse_message(mid_line, ParseMessageOptions { streaming: true });
    assert_eq!(parsed.content, "abc");
}

#[test]
fn retry_marker_on_the_same_line_starts_a_new_content_section() {
    let raw = "]]>openui:content\nroot = Stack([a])]]>openui:content\nroot = Stack([b])";
    let parsed = parse_message(raw, ParseMessageOptions::default());
    assert_eq!(parsed.content, "root = Stack([b])");
}

#[test]
fn build_and_parse_round_trip() {
    let input = BuildMessageInput {
        content: "root = Stack([])".to_string(),
        context: Some(json!({"ticket": "T-42"})),
        attributes: BTreeMap::from([("library".to_string(), "fixtures@1.0".to_string())]),
        end: true,
    };
    let raw = build_message(&input);
    let parsed = parse_message(&raw, ParseMessageOptions::default());
    assert_eq!(parsed.content, input.content);
    assert_eq!(parsed.context, input.context);
    assert_eq!(parsed.attributes, input.attributes);
    assert!(parsed.end);
}
