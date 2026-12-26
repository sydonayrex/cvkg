#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::editor::find_bar::{
    FindBarView, FindMatch, FindQuery, find_matches, render_find_bar, replace_all,
};
use cvkg_core::{Rect, View};

fn query(pattern: &str) -> FindQuery {
    FindQuery {
        pattern: pattern.into(),
        regex: false,
        case_sensitive: false,
        whole_word: false,
    }
}

#[test]
fn literal_find_is_case_insensitive_and_non_overlapping() {
    let text = "Foo foo foobar\nFOO";
    let matches = find_matches(
        text,
        &FindQuery {
            pattern: "foo".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
        },
    )
    .expect("literal search");
    let spans: Vec<(usize, usize, u32)> =
        matches.iter().map(|m| (m.start, m.end, m.line)).collect();
    assert_eq!(spans, vec![(0, 3, 0), (4, 7, 0), (8, 11, 0), (15, 18, 1)]);
}

#[test]
fn literal_find_respects_case_sensitivity_and_whole_word() {
    let text = "cat catalog Cat scat\ncat";
    let cs = find_matches(
        text,
        &FindQuery {
            pattern: "cat".into(),
            regex: false,
            case_sensitive: true,
            whole_word: false,
        },
    )
    .unwrap();
    assert_eq!(
        cs.iter().map(|m| m.start).collect::<Vec<_>>(),
        vec![0, 4, 17, 21]
    );

    let word = find_matches(
        text,
        &FindQuery {
            pattern: "cat".into(),
            regex: false,
            case_sensitive: false,
            whole_word: true,
        },
    )
    .unwrap();
    let spans: Vec<(usize, usize, u32)> = word.iter().map(|m| (m.start, m.end, m.line)).collect();
    assert_eq!(spans, vec![(0, 3, 0), (12, 15, 0), (21, 24, 1)]);
}

#[test]
fn empty_pattern_returns_no_matches() {
    assert!(find_matches("anything", &query("")).unwrap().is_empty());
}

#[test]
fn regex_mode_compiles_case_insensitive_and_reports_bad_pattern() {
    let text = "abc123\nA12B";
    let matches = find_matches(
        text,
        &FindQuery {
            pattern: r"[a-z]+\d+".into(),
            regex: true,
            case_sensitive: false,
            whole_word: false,
        },
    )
    .unwrap();
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].line, 0);
    assert_eq!(matches[1].line, 1);

    let err = find_matches(
        text,
        &FindQuery {
            pattern: "[unclosed".into(),
            regex: true,
            case_sensitive: false,
            whole_word: false,
        },
    )
    .unwrap_err();
    assert!(err.starts_with("Invalid regex:"), "got {err}");
}

#[test]
fn line_numbering_handles_crlf() {
    let text = "one\r\ntarget\r\ntarget\r\nfour";
    let matches = find_matches(text, &query("target")).unwrap();
    let lines: Vec<u32> = matches.iter().map(|m| m.line).collect();
    assert_eq!(lines, vec![1, 2]);
    assert_eq!(&text[matches[0].start..matches[0].end], "target");
}

#[test]
fn replace_all_literal_keeps_dollar_and_backslash_literal() {
    let text = "a\na\na";
    let out = replace_all(text, &query("a"), r"$1\n\\").unwrap();
    assert_eq!(out, format!("{s}\n{s}\n{s}", s = r"$1\n\\"));
}

#[test]
fn replace_all_regex_expands_capture_groups() {
    let text = "foo=1\nfoo=22";
    let q = FindQuery {
        pattern: r"foo=(\d+)".into(),
        regex: true,
        case_sensitive: false,
        whole_word: false,
    };
    assert_eq!(replace_all(text, &q, "bar:$1").unwrap(), "bar:1\nbar:22");
}

#[test]
fn find_bar_renders_legibly() {
    let text = "alpha beta alpha gamma alpha";
    let matches = find_matches(text, &query("alpha")).unwrap();
    assert_eq!(matches.len(), 3);
    let view = FindBarView {
        query: &query("alpha"),
        matches: &matches,
        active: 1,
    };
    let png = ide_visual::render_frame(&view, 420, 44);
    ide_visual::assert_legible(&png, 100, 3.0);
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 420.0, 44.0),
        ide_visual::ide_background_rgba(),
        200,
    );
    ide_visual::save_review_png("find_bar", &png);
}

#[test]
fn render_find_bar_handles_invalid_regex_without_panic() {
    let q = FindQuery {
        pattern: "[bad".into(),
        regex: true,
        case_sensitive: false,
        whole_word: false,
    };
    let mut renderer =
        cvkg_render_software::SoftwareRenderer::with_color(420, 44, ide_visual::IDE_BACKGROUND);
    render_find_bar(&mut renderer, Rect::new(0.0, 0.0, 420.0, 44.0), &q, &[], 0);
}

#[test]
fn render_find_bar_zero_matches_and_active_bounds() {
    let q = query("missing");
    let matches: Vec<FindMatch> = vec![];
    let view = FindBarView {
        query: &q,
        matches: &matches,
        active: 99,
    };
    let png = ide_visual::render_frame(&view, 420, 44);
    ide_visual::assert_legible(&png, 100, 3.0);
}
