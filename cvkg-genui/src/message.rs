//! The response message envelope (spec section 7): `]]>openui:content`,
//! `]]>openui:context` and `]]>openui:end` marker lines around a stored
//! response, with streaming holdback of a partial marker.

use std::collections::BTreeMap;

use serde_json::Value as Json;

const PREFIX: &str = "]]>openui:";

/// A stored message split into its parts.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedMessage {
    /// Body of the last `content` section, or the whole text when there is none.
    pub content: String,
    /// Body of the `context` section: parsed JSON, else raw text; null when absent.
    pub context: Option<Json>,
    /// String attributes of the winning `content` marker.
    pub attributes: BTreeMap<String, String>,
    /// An `end` line follows the winning `content` section.
    pub end: bool,
}

/// Options for [`parse_message`].
#[derive(Clone, Copy, Debug, Default)]
pub struct ParseMessageOptions {
    /// Hold back a last line that may be a marker cut mid-stream.
    pub streaming: bool,
}

/// What [`build_message`] writes.
#[derive(Clone, Debug, Default)]
pub struct BuildMessageInput {
    /// The content body.
    pub content: String,
    /// Written as is when a string, else as JSON; omitted when None.
    pub context: Option<Json>,
    /// Marker attributes.
    pub attributes: BTreeMap<String, String>,
    /// Whether to append the `end` line.
    pub end: bool,
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for byte in s.as_bytes() {
        let c = *byte as char;
        match c {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '*' => out.push(c),
            _ => out.push_str(&format!("%{:02X}", byte)),
        }
    }
    out
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            other => {
                out.push(other);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn read_attributes(query: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = match pair.find('=') {
            Some(eq) => (decode(&pair[..eq]), decode(&pair[eq + 1..])),
            None => (decode(pair), String::new()),
        };
        if !key.is_empty() {
            out.insert(key, value);
        }
    }
    out
}

/// Split a stored message into content, context, attributes and end flag.
pub fn parse_message(raw: &str, options: ParseMessageOptions) -> ParsedMessage {
    let streaming = options.streaming;
    if !raw.contains("]]>") {
        let nl = raw.rfind('\n');
        let last = match nl {
            Some(k) => &raw[k + 1..],
            None => raw,
        };
        let held = streaming && !last.is_empty() && PREFIX.starts_with(last);
        let content = if held {
            let cut = nl.unwrap_or(0);
            raw[..cut].trim_end_matches('\r').to_string()
        } else {
            raw.to_string()
        };
        return ParsedMessage {
            content,
            ..ParsedMessage::default()
        };
    }

    // A regenerated response writes its content line right after the cut-off
    // text: start it on its own line so the last content wins.
    let mut text = retry_fix(raw);
    if streaming
        && let Some((index, captured)) = retry_cut(&text)
        && format!("{PREFIX}content").starts_with(&captured)
    {
        text.truncate(index + 1);
    }
    let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let last = lines.last().cloned().unwrap_or_default();
    let held =
        streaming && !last.is_empty() && (last.starts_with(PREFIX) || PREFIX.starts_with(&last));
    if held {
        lines.pop();
    }

    #[derive(Default)]
    struct Section {
        kind: Option<String>,
        attributes: BTreeMap<String, String>,
        lines: Vec<String>,
    }
    let mut sections: Vec<Section> = vec![Section::default()];
    let close = |sections: &mut Vec<Section>| {
        if let Some(section) = sections.last_mut()
            && let Some(last) = section.lines.last_mut()
        {
            *last = last.trim_end_matches('\r').to_string();
        }
    };
    let mut end_at: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_end_matches('\r');
        match marker(line) {
            None => {
                if let Some(section) = sections.last_mut() {
                    section.lines.push(line.to_string());
                }
            }
            Some((kind, query)) => {
                close(&mut sections);
                if kind == "end" {
                    end_at = Some(sections.len() - 1);
                    if i + 2 == lines.len() && lines[i + 1].is_empty() {
                        break;
                    }
                    continue;
                }
                sections.push(Section {
                    kind: Some(kind.to_string()),
                    attributes: read_attributes(query),
                    lines: Vec::new(),
                });
            }
        }
    }
    if held {
        close(&mut sections);
    }

    let kinds: Vec<Option<&str>> = sections.iter().map(|s| s.kind.as_deref()).collect();
    let win = kinds
        .iter()
        .rposition(|k| *k == Some("content"))
        .unwrap_or(0);
    let ctx = kinds.iter().rposition(|k| *k == Some("context"));
    let context: Option<Json> = match ctx {
        Some(ctx) if ctx > win => {
            let text = sections[ctx].lines.join("\n");
            Some(serde_json::from_str(&text).unwrap_or(Json::String(text)))
        }
        _ => None,
    };
    let winner = &sections[win];
    ParsedMessage {
        content: winner.lines.join("\n"),
        context,
        attributes: winner.attributes.clone(),
        end: end_at.map(|at| at >= win).unwrap_or(false),
    }
}

fn marker(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix(PREFIX)?;
    let (kind, query) = match rest.find('?') {
        Some(q) => (&rest[..q], &rest[q + 1..]),
        None => (rest, ""),
    };
    if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    Some((kind, query))
}

/// Insert a newline before a `content` marker that directly follows text.
fn retry_fix(raw: &str) -> String {
    let needle = "]]>openui:content";
    let mut out = String::with_capacity(raw.len() + 8);
    let mut prev: Option<char> = None;
    let mut i = 0;
    while i < raw.len() {
        let rest = &raw[i..];
        if let Some(after) = rest.strip_prefix(needle) {
            let marker_ok = after.starts_with('?')
                || after.starts_with('\n')
                || after.starts_with("\r\n")
                || after.is_empty();
            if marker_ok {
                if prev.map(|p| p != '\n').unwrap_or(false) {
                    out.push('\n');
                }
                out.push_str(needle);
                i += needle.len();
                prev = Some('t');
                continue;
            }
        }
        let Some(c) = rest.chars().next() else {
            break;
        };
        out.push(c);
        prev = Some(c);
        i += c.len_utf8();
    }
    out
}

/// While streaming, a mid-line `]]>openui:con` may become a content marker.
fn retry_cut(text: &str) -> Option<(usize, String)> {
    let nl = text.rfind('\n').map(|i| i + 1).unwrap_or(0);
    let last = &text[nl..];
    let at = last.rfind("]]>")?;
    if at == 0 {
        return None;
    }
    let captured = &last[at..];
    if !captured[3..]
        .chars()
        .all(|c| c.is_ascii_lowercase() || c == ':')
    {
        return None;
    }
    Some((nl + at - 1, captured.to_string()))
}

/// Write a stored message with its marker lines.
pub fn build_message(input: &BuildMessageInput) -> String {
    let query: Vec<String> = input
        .attributes
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    let suffix = if query.is_empty() {
        String::new()
    } else {
        format!("?{}", query.join("&"))
    };
    let mut out = format!("{PREFIX}content{suffix}\n{}", input.content);
    if let Some(context) = &input.context {
        let body = match context {
            Json::String(s) => s.clone(),
            other => serde_json::to_string(other).unwrap_or_default(),
        };
        out.push_str(&format!("\n{PREFIX}context\n{body}"));
    }
    if input.end {
        out.push_str(&format!("\n{PREFIX}end"));
    }
    out
}
