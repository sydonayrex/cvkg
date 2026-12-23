//! A small backtracking regular-expression engine for the `pattern`
//! validation rule. It covers the subset the spec requires: character
//! classes, quantifiers, anchors, groups and alternation.

/// Match `pattern` anywhere in `text` (ECMAScript `RegExp.prototype.test`).
/// Returns `None` when the pattern cannot be compiled.
pub fn is_match(pattern: &str, text: &str) -> Option<bool> {
    let ast = parse_regex(pattern)?;
    let chars: Vec<char> = text.chars().collect();
    Some((0..=chars.len()).any(|start| match_regex(&ast, &chars, start, &mut |_| true)))
}

#[derive(Clone, Debug)]
struct Regex {
    alternatives: Vec<Vec<Term>>,
}

#[derive(Clone, Debug)]
enum Term {
    Atom(Atom),
    Repeat {
        atom: Atom,
        min: usize,
        max: Option<usize>,
        lazy: bool,
    },
}

#[derive(Clone, Debug)]
enum Atom {
    Char(char),
    Any,
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
    Group(Regex),
    Start,
    End,
}

#[derive(Clone, Debug)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

fn parse_regex(pattern: &str) -> Option<Regex> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut pos = 0;
    let regex = parse_alt(&chars, &mut pos)?;
    if pos == chars.len() {
        Some(regex)
    } else {
        None
    }
}

fn parse_alt(chars: &[char], pos: &mut usize) -> Option<Regex> {
    let mut alternatives = vec![parse_seq(chars, pos)?];
    while chars.get(*pos) == Some(&'|') {
        *pos += 1;
        alternatives.push(parse_seq(chars, pos)?);
    }
    Some(Regex { alternatives })
}

fn parse_seq(chars: &[char], pos: &mut usize) -> Option<Vec<Term>> {
    let mut terms: Vec<Term> = Vec::new();
    while let Some(&c) = chars.get(*pos) {
        if c == ')' || c == '|' {
            break;
        }
        let atom = parse_atom(chars, pos)?;
        terms.push(parse_quantifier(chars, pos, atom)?);
    }
    Some(terms)
}

fn parse_quantifier(chars: &[char], pos: &mut usize, atom: Atom) -> Option<Term> {
    let (min, max) = match chars.get(*pos) {
        Some('*') => {
            *pos += 1;
            (0, None)
        }
        Some('+') => {
            *pos += 1;
            (1, None)
        }
        Some('?') => {
            *pos += 1;
            (0, Some(1))
        }
        Some('{') => {
            let start = *pos;
            let mut end = start + 1;
            while let Some(&c) = chars.get(end) {
                if c == '}' {
                    break;
                }
                end += 1;
            }
            if chars.get(end) != Some(&'}') {
                return Some(Term::Atom(atom));
            }
            let body: String = chars[start + 1..end].iter().collect();
            *pos = end + 1;
            let (min_text, max_text) = body.split_once(',').unwrap_or((&body, ""));
            let min: usize = min_text.trim().parse().ok()?;
            let max: Option<usize> = if body.contains(',') {
                if max_text.trim().is_empty() {
                    None
                } else {
                    Some(max_text.trim().parse().ok()?)
                }
            } else {
                Some(min)
            };
            (min, max)
        }
        _ => return Some(Term::Atom(atom)),
    };
    let lazy = if chars.get(*pos) == Some(&'?') {
        *pos += 1;
        true
    } else {
        false
    };
    Some(Term::Repeat {
        atom,
        min,
        max,
        lazy,
    })
}

fn parse_atom(chars: &[char], pos: &mut usize) -> Option<Atom> {
    let c = *chars.get(*pos)?;
    *pos += 1;
    match c {
        '(' => {
            let group = parse_alt(chars, pos)?;
            if chars.get(*pos) != Some(&')') {
                return None;
            }
            *pos += 1;
            Some(Atom::Group(group))
        }
        '[' => parse_class(chars, pos),
        '.' => Some(Atom::Any),
        '^' => Some(Atom::Start),
        '$' => Some(Atom::End),
        '\\' => {
            let esc = *chars.get(*pos)?;
            *pos += 1;
            Some(match esc {
                'd' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Digit(false)],
                },
                'D' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Digit(true)],
                },
                'w' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Word(false)],
                },
                'W' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Word(true)],
                },
                's' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Space(false)],
                },
                'S' => Atom::Class {
                    negated: false,
                    items: vec![ClassItem::Space(true)],
                },
                'n' => Atom::Char('\n'),
                't' => Atom::Char('\t'),
                'r' => Atom::Char('\r'),
                other => Atom::Char(other),
            })
        }
        other => Some(Atom::Char(other)),
    }
}

fn parse_class(chars: &[char], pos: &mut usize) -> Option<Atom> {
    let mut negated = false;
    if chars.get(*pos) == Some(&'^') {
        negated = true;
        *pos += 1;
    }
    let mut items = Vec::new();
    while let Some(&c) = chars.get(*pos) {
        if c == ']' {
            *pos += 1;
            return Some(Atom::Class { negated, items });
        }
        if c == '\\' {
            *pos += 1;
            let esc = *chars.get(*pos)?;
            *pos += 1;
            items.push(match esc {
                'd' => ClassItem::Digit(false),
                'D' => ClassItem::Digit(true),
                'w' => ClassItem::Word(false),
                'W' => ClassItem::Word(true),
                's' => ClassItem::Space(false),
                'S' => ClassItem::Space(true),
                'n' => ClassItem::Char('\n'),
                't' => ClassItem::Char('\t'),
                'r' => ClassItem::Char('\r'),
                other => ClassItem::Char(other),
            });
            continue;
        }
        *pos += 1;
        if chars.get(*pos) == Some(&'-') && chars.get(*pos + 1).map(|c| *c != ']').unwrap_or(false)
        {
            let end = *chars.get(*pos + 1)?;
            *pos += 2;
            items.push(ClassItem::Range(c, end));
        } else {
            items.push(ClassItem::Char(c));
        }
    }
    None
}

fn class_matches(items: &[ClassItem], c: char) -> bool {
    items.iter().any(|item| match item {
        ClassItem::Char(x) => *x == c,
        ClassItem::Range(a, b) => *a <= c && c <= *b,
        ClassItem::Digit(negated) => c.is_ascii_digit() != *negated,
        ClassItem::Word(negated) => (c.is_alphanumeric() || c == '_') != *negated,
        ClassItem::Space(negated) => c.is_whitespace() != *negated,
    })
}

fn match_regex(regex: &Regex, text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    regex
        .alternatives
        .iter()
        .any(|seq| match_seq(seq, text, pos, k))
}

fn match_seq(seq: &[Term], text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match seq.split_first() {
        None => k(pos),
        Some((term, rest)) => match_term(term, text, pos, &mut |p| match_seq(rest, text, p, k)),
    }
}

fn match_term(term: &Term, text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match term {
        Term::Atom(atom) => match_atom(atom, text, pos, k),
        Term::Repeat {
            atom,
            min,
            max,
            lazy,
        } => repeat_match(atom, *min, *max, *lazy, 0, text, pos, k),
    }
}

#[allow(clippy::too_many_arguments)]
fn repeat_match(
    atom: &Atom,
    min: usize,
    max: Option<usize>,
    lazy: bool,
    count: usize,
    text: &[char],
    pos: usize,
    k: &mut dyn FnMut(usize) -> bool,
) -> bool {
    if count < min {
        return match_atom(atom, text, pos, &mut |p| {
            repeat_match(atom, min, max, lazy, count + 1, text, p, k)
        });
    }
    let can_more = max.map(|m| count < m).unwrap_or(true);
    if lazy {
        if k(pos) {
            return true;
        }
        return can_more
            && match_atom(atom, text, pos, &mut |p| {
                p != pos && repeat_match(atom, min, max, lazy, count + 1, text, p, k)
            });
    }
    if can_more
        && match_atom(atom, text, pos, &mut |p| {
            p != pos && repeat_match(atom, min, max, lazy, count + 1, text, p, k)
        })
    {
        return true;
    }
    k(pos)
}

fn match_atom(atom: &Atom, text: &[char], pos: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match atom {
        Atom::Char(c) => text.get(pos) == Some(c) && k(pos + 1),
        Atom::Any => {
            text.get(pos)
                .map(|c| *c != '\n' && *c != '\r')
                .unwrap_or(false)
                && k(pos + 1)
        }
        Atom::Class { negated, items } => match text.get(pos) {
            Some(c) => class_matches(items, *c) != *negated && k(pos + 1),
            None => false,
        },
        Atom::Group(regex) => match_regex(regex, text, pos, k),
        Atom::Start => pos == 0 && k(pos),
        Atom::End => pos == text.len() && k(pos),
    }
}
