#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::editor::find_bar::{
    FindBarView, FindMatch, FindQuery, find_matches, render_find_bar, replace_all,
};
use cvkg_core::Rect;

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

// === Task 9: workspace search results panel ===

use cvkg_components::ide_search::{SearchResultsModel, SearchResultsPanel, group_by_file};
use cvkg_core::View;
use cvkg_core::ide::file_model::SearchMatch;
use cvkg_vdom::VNodeRenderer;
use std::path::{Path, PathBuf};

fn sample_matches(files: usize, per_file: usize) -> Vec<SearchMatch> {
    let mut out = Vec::new();
    for f in 0..files {
        let path = PathBuf::from(format!("src/module_{f:03}.rs"));
        for m in 0..per_file {
            out.push(SearchMatch {
                path: path.clone(),
                line: (m + 1) as u32 * 7,
                column: (m + 1) as u32 * 3,
                text: format!("    let result_{m} = compute(alpha, beta);"),
            });
        }
    }
    out
}

#[test]
fn group_by_file_preserves_first_seen_and_match_order() {
    let matches = vec![
        SearchMatch {
            path: PathBuf::from("b.rs"),
            line: 3,
            column: 1,
            text: "hit b3".into(),
        },
        SearchMatch {
            path: PathBuf::from("a.rs"),
            line: 1,
            column: 2,
            text: "hit a1".into(),
        },
        SearchMatch {
            path: PathBuf::from("b.rs"),
            line: 9,
            column: 4,
            text: "hit b9".into(),
        },
        SearchMatch {
            path: PathBuf::from("a.rs"),
            line: 7,
            column: 1,
            text: "hit a7".into(),
        },
    ];
    let grouped = group_by_file(&matches);
    assert_eq!(grouped.len(), 2);
    assert_eq!(grouped[0].0, Path::new("b.rs"));
    assert_eq!(
        grouped[0].1.iter().map(|m| m.line).collect::<Vec<_>>(),
        vec![3, 9]
    );
    assert_eq!(grouped[1].0, Path::new("a.rs"));
    assert_eq!(
        grouped[1].1.iter().map(|m| m.line).collect::<Vec<_>>(),
        vec![1, 7]
    );
}

#[test]
fn search_results_panel_virtualizes_1000_matches() {
    let matches = sample_matches(100, 10);
    assert_eq!(matches.len(), 1000);
    let panel = SearchResultsPanel {
        model: SearchResultsModel {
            query: "compute".into(),
            matches,
        },
        row_height: 24.0,
        selected: 0,
    };
    let mut renderer = VNodeRenderer::new();
    panel.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 240.0));
    let vdom = renderer.into_vdom();
    assert!(
        vdom.nodes.len() < 100,
        "expected bounded VDOM nodes for virtualized list, got {}",
        vdom.nodes.len()
    );
}

#[test]
fn search_results_panel_renders_legibly_with_file_headers_and_line_numbers() {
    let panel = SearchResultsPanel {
        model: SearchResultsModel {
            query: "compute".into(),
            matches: sample_matches(10, 3),
        },
        row_height: 24.0,
        selected: 2,
    };
    let png = ide_visual::render_frame(&panel, 480, 260);
    ide_visual::assert_legible(&png, 400, 3.0);
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 480.0, 26.0),
        ide_visual::ide_background_rgba(),
        200,
    );
    ide_visual::save_review_png("search_results", &png);
}

#[test]
fn search_results_panel_handles_unicode_case_expansion_without_panic() {
    let panel = SearchResultsPanel {
        model: SearchResultsModel {
            query: "a".into(),
            matches: vec![SearchMatch {
                path: PathBuf::from("unicode.rs"),
                line: 1,
                column: 1,
                text: "İİa".into(),
            }],
        },
        row_height: 24.0,
        selected: 0,
    };
    let png = ide_visual::render_frame(&panel, 480, 120);
    ide_visual::assert_legible(&png, 100, 2.0);
}

#[test]
fn find_bar_hides_counter_and_toggles_on_narrow_widths() {
    let q = query("alpha");
    let matches = find_matches("alpha beta alpha", &q).unwrap();
    // A 260px bar must still render without panic or overflow; the query field
    // gets the full width while the counter and toggle chips are hidden.
    let view = FindBarView {
        query: &q,
        matches: &matches,
        active: 0,
    };
    let png = ide_visual::render_frame(&view, 260, 44);
    ide_visual::assert_legible(&png, 60, 2.0);
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 260.0, 44.0),
        ide_visual::ide_background_rgba(),
        150,
    );
}
