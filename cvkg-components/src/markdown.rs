//! Small, deterministic markdown parser producing a block/inline model.
//!
//! This is intentionally limited to the structures needed by CVKG chat/docs
//! rendering. It favors predictable output over full CommonMark coverage.

/// Parsed markdown document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownDocument {
    /// Top-level blocks in source order.
    pub blocks: Vec<MarkdownBlock>,
}

/// Block-level markdown node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkdownBlock {
    /// Heading with level 1-6.
    Heading { level: u8, inlines: Vec<Inline> },
    /// Paragraph of inline content.
    Paragraph(Vec<Inline>),
    /// Fenced code block.
    CodeFence { lang: String, code: String },
    /// Ordered or unordered list.
    List(ListBlock),
    /// Block quote containing nested blocks.
    Quote(Vec<MarkdownBlock>),
    /// Pipe table.
    Table(TableBlock),
    /// Horizontal rule.
    Rule,
}

/// A list block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListBlock {
    /// Whether the list is ordered (`1.`) or unordered (`-`/`*`/`+`).
    pub ordered: bool,
    /// List items in source order.
    pub items: Vec<ListItem>,
}

/// A single list item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItem {
    /// Task checkbox state: `Some(true)` for `[x]`, `Some(false)` for `[ ]`, `None` otherwise.
    pub checked: Option<bool>,
    /// Inline content of the item.
    pub inlines: Vec<Inline>,
}

/// A pipe table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableBlock {
    /// Header cells.
    pub headers: Vec<Vec<Inline>>,
    /// Body rows.
    pub rows: Vec<Vec<Vec<Inline>>>,
}

/// Inline markdown node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    /// Plain text.
    Text(String),
    /// Inline code span.
    Code(String),
    /// Bold emphasis.
    Bold(Vec<Inline>),
    /// Italic emphasis.
    Italic(Vec<Inline>),
    /// Hyperlink.
    Link { text: Vec<Inline>, url: String },
}

/// Parse markdown source into a block document.
pub fn parse_markdown(src: &str) -> MarkdownDocument {
    let lines: Vec<&str> = src.lines().collect();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        if line.trim().is_empty() {
            i += 1;
            continue;
        }

        if let Some((lang, code, next)) = parse_fence(&lines, i) {
            blocks.push(MarkdownBlock::CodeFence { lang, code });
            i = next;
            continue;
        }

        if is_rule(line) {
            blocks.push(MarkdownBlock::Rule);
            i += 1;
            continue;
        }

        if let Some((level, inlines)) = parse_heading(line) {
            blocks.push(MarkdownBlock::Heading { level, inlines });
            i += 1;
            continue;
        }

        if is_quote_line(line) {
            let (quote_blocks, next) = parse_quote(&lines, i);
            blocks.push(MarkdownBlock::Quote(quote_blocks));
            i = next;
            continue;
        }

        if is_table_start(&lines, i) {
            let (table, next) = parse_table(&lines, i);
            blocks.push(MarkdownBlock::Table(table));
            i = next;
            continue;
        }

        if parse_list_item(line).is_some() {
            let (list, next) = parse_list(&lines, i);
            blocks.push(MarkdownBlock::List(list));
            i = next;
            continue;
        }

        let (para, next) = parse_paragraph(&lines, i);
        if !para.is_empty() {
            blocks.push(MarkdownBlock::Paragraph(para));
        }
        i = next;
    }

    MarkdownDocument { blocks }
}

fn parse_fence(lines: &[&str], i: usize) -> Option<(String, String, usize)> {
    let line = lines.get(i)?.trim_end();
    let (fence, rest) = if let Some(r) = line.strip_prefix("```") {
        ("```", r)
    } else if let Some(r) = line.strip_prefix("~~~") {
        ("~~~", r)
    } else {
        return None;
    };
    let lang = rest.trim().to_string();
    let mut code_lines: Vec<&str> = Vec::new();
    let mut j = i + 1;
    let mut closed = false;
    while j < lines.len() {
        let l = lines[j];
        if l.trim_start().starts_with(fence) {
            closed = true;
            j += 1;
            break;
        }
        code_lines.push(l);
        j += 1;
    }
    // If not closed, consume to end (deterministic fallback).
    if !closed {
        j = lines.len();
    }
    let code = code_lines.join("\n");
    Some((lang, code, j))
}

fn is_rule(line: &str) -> bool {
    let t = line.trim();
    if t.len() < 3 {
        return false;
    }
    let bytes = t.as_bytes();
    let ch = bytes[0];
    if ch != b'-' && ch != b'*' && ch != b'_' {
        return false;
    }
    bytes.iter().all(|&b| b == ch || b == b' ') && bytes.iter().filter(|&&b| b == ch).count() >= 3
}

fn parse_heading(line: &str) -> Option<(u8, Vec<Inline>)> {
    let t = line.trim_end();
    let mut level: u8 = 0;
    for ch in t.chars() {
        if ch == '#' {
            level = level.saturating_add(1);
        } else {
            break;
        }
    }
    if level == 0 || level > 6 {
        return None;
    }
    let rest = t.get(level as usize..)?;
    if !rest.starts_with(' ') {
        return None;
    }
    let content = rest.trim_start();
    Some((level, parse_inlines(content)))
}

fn is_quote_line(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("> ") || t == ">"
}

fn parse_quote(lines: &[&str], i: usize) -> (Vec<MarkdownBlock>, usize) {
    let mut inner = String::new();
    let mut j = i;
    while j < lines.len() {
        let t = lines[j].trim_start();
        if let Some(rest) = t.strip_prefix("> ") {
            if !inner.is_empty() {
                inner.push('\n');
            }
            inner.push_str(rest);
            j += 1;
        } else if t == ">" {
            if !inner.is_empty() {
                inner.push('\n');
            }
            j += 1;
        } else {
            break;
        }
    }
    let doc = parse_markdown(&inner);
    (doc.blocks, j)
}

fn is_table_start(lines: &[&str], i: usize) -> bool {
    let Some(line) = lines.get(i) else {
        return false;
    };
    let Some(next) = lines.get(i + 1) else {
        return false;
    };
    is_table_row(line) && is_table_sep(next)
}

fn is_table_row(line: &str) -> bool {
    let t = line.trim();
    t.contains('|')
}

fn is_table_sep(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('|') {
        return false;
    }
    t.chars()
        .all(|c| c == '|' || c == '-' || c == ':' || c == ' ' || c == '\t')
        && t.contains('-')
}

fn parse_table(lines: &[&str], i: usize) -> (TableBlock, usize) {
    let header_line = lines.get(i).copied().unwrap_or("");
    let headers = split_table_row(header_line)
        .into_iter()
        .map(|c| parse_inlines(c.trim()))
        .collect();
    let mut rows = Vec::new();
    let mut j = i + 2; // skip header + separator
    while j < lines.len() {
        let line = lines[j];
        if !is_table_row(line) || line.trim().is_empty() {
            break;
        }
        // Stop if it looks like a separator or a new block; but normal rows are fine.
        if is_table_sep(line) {
            j += 1;
            continue;
        }
        let row = split_table_row(line)
            .into_iter()
            .map(|c| parse_inlines(c.trim()))
            .collect();
        rows.push(row);
        j += 1;
    }
    (TableBlock { headers, rows }, j)
}

fn split_table_row(line: &str) -> Vec<&str> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').collect()
}

#[derive(Debug, Clone, Copy)]
struct ParsedListMarker {
    ordered: bool,
    checked: Option<bool>,
    content_start: usize,
}

fn parse_list_item(line: &str) -> Option<ParsedListMarker> {
    let t = line.trim_start();
    let indent = line.len().saturating_sub(t.len());

    // Unordered: -, *, +
    if let Some(rest) = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("+ "))
    {
        let (checked, content) = parse_task_prefix(rest);
        let offset = line.len() - rest.len() + (rest.len() - content.len());
        return Some(ParsedListMarker {
            ordered: false,
            checked,
            content_start: offset,
        });
    }

    // Ordered: 1. or 1)
    let mut digit_count = 0;
    for ch in t.chars() {
        if ch.is_ascii_digit() {
            digit_count += 1;
        } else {
            break;
        }
    }
    if digit_count > 0 {
        let rest = t.get(digit_count..)?;
        if let Some(after) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            let (checked, content) = parse_task_prefix(after);
            let offset = indent + digit_count + 2 + (after.len() - content.len());
            return Some(ParsedListMarker {
                ordered: true,
                checked,
                content_start: offset,
            });
        }
    }

    let _ = indent;
    None
}

fn parse_task_prefix(s: &str) -> (Option<bool>, &str) {
    if let Some(rest) = s
        .strip_prefix("[x] ")
        .or_else(|| s.strip_prefix("[X] "))
        .or_else(|| s.strip_prefix("[x]"))
        .or_else(|| s.strip_prefix("[X]"))
    {
        return (Some(true), rest);
    }
    if let Some(rest) = s.strip_prefix("[ ] ").or_else(|| s.strip_prefix("[ ]")) {
        return (Some(false), rest);
    }
    (None, s)
}

fn parse_list(lines: &[&str], i: usize) -> (ListBlock, usize) {
    let mut items = Vec::new();
    let mut ordered = false;
    let mut j = i;
    let mut first = true;
    while j < lines.len() {
        let line = lines[j];
        let Some(marker) = parse_list_item(line) else {
            break;
        };
        if first {
            ordered = marker.ordered;
            first = false;
        } else if marker.ordered != ordered {
            // Different list type starts a new block.
            break;
        }
        let content = line.get(marker.content_start..).unwrap_or("").trim_end();
        items.push(ListItem {
            checked: marker.checked,
            inlines: parse_inlines(content),
        });
        j += 1;
    }
    (ListBlock { ordered, items }, j)
}

fn parse_paragraph(lines: &[&str], i: usize) -> (Vec<Inline>, usize) {
    let mut text = String::new();
    let mut j = i;
    while j < lines.len() {
        let line = lines[j];
        if line.trim().is_empty() {
            break;
        }
        if parse_fence(lines, j).is_some()
            || is_rule(line)
            || parse_heading(line).is_some()
            || is_quote_line(line)
            || is_table_start(lines, j)
            || parse_list_item(line).is_some()
        {
            break;
        }
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(line.trim());
        j += 1;
    }
    (parse_inlines(&text), j)
}

fn parse_inlines(src: &str) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];

        // Inline code
        if ch == '`' {
            if let Some((code, next)) = parse_code_span(&chars, i) {
                flush_text(&mut out, &mut buf);
                out.push(Inline::Code(code));
                i = next;
                continue;
            }
        }

        // Link [text](url)
        if ch == '[' {
            if let Some((text, url, next)) = parse_link(&chars, i) {
                flush_text(&mut out, &mut buf);
                out.push(Inline::Link {
                    text: parse_inlines(&text),
                    url,
                });
                i = next;
                continue;
            }
        }

        // Bold **...** or __...__
        if (ch == '*' && chars.get(i + 1) == Some(&'*'))
            || (ch == '_' && chars.get(i + 1) == Some(&'_'))
        {
            let delim = ch;
            if let Some((inner, next)) = parse_delimited(&chars, i + 2, delim, true) {
                flush_text(&mut out, &mut buf);
                out.push(Inline::Bold(parse_inlines(&inner)));
                i = next;
                continue;
            }
        }

        // Italic *...* or _..._
        if ch == '*' || ch == '_' {
            if let Some((inner, next)) = parse_delimited(&chars, i + 1, ch, false) {
                // Avoid treating empty or space-only as emphasis.
                if !inner.is_empty() {
                    flush_text(&mut out, &mut buf);
                    out.push(Inline::Italic(parse_inlines(&inner)));
                    i = next;
                    continue;
                }
            }
        }

        buf.push(ch);
        i += 1;
    }
    flush_text(&mut out, &mut buf);
    if out.is_empty() {
        out.push(Inline::Text(String::new()));
    }
    out
}

fn flush_text(out: &mut Vec<Inline>, buf: &mut String) {
    if !buf.is_empty() {
        out.push(Inline::Text(std::mem::take(buf)));
    }
}

fn parse_code_span(chars: &[char], i: usize) -> Option<(String, usize)> {
    // Only single-backtick spans for simplicity.
    if chars.get(i) != Some(&'`') {
        return None;
    }
    let mut j = i + 1;
    let mut content = String::new();
    while j < chars.len() {
        if chars[j] == '`' {
            return Some((content, j + 1));
        }
        content.push(chars[j]);
        j += 1;
    }
    None
}

fn parse_link(chars: &[char], i: usize) -> Option<(String, String, usize)> {
    if chars.get(i) != Some(&'[') {
        return None;
    }
    let mut j = i + 1;
    let mut text = String::new();
    while j < chars.len() {
        if chars[j] == ']' {
            break;
        }
        text.push(chars[j]);
        j += 1;
    }
    if j >= chars.len() || chars[j] != ']' {
        return None;
    }
    j += 1;
    if chars.get(j) != Some(&'(') {
        return None;
    }
    j += 1;
    let mut url = String::new();
    while j < chars.len() {
        if chars[j] == ')' {
            return Some((text, url, j + 1));
        }
        url.push(chars[j]);
        j += 1;
    }
    None
}

fn parse_delimited(
    chars: &[char],
    start: usize,
    delim: char,
    double: bool,
) -> Option<(String, usize)> {
    let mut j = start;
    let mut content = String::new();
    while j < chars.len() {
        if double {
            if chars[j] == delim && chars.get(j + 1) == Some(&delim) {
                return Some((content, j + 2));
            }
        } else {
            if chars[j] == delim {
                // Don't close on ** when looking for single *
                if delim == '*' && chars.get(j + 1) == Some(&'*') {
                    // part of bold, not our close
                    content.push(chars[j]);
                    j += 1;
                    continue;
                }
                return Some((content, j + 1));
            }
        }
        content.push(chars[j]);
        j += 1;
    }
    None
}
