#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::command_palette::SPOTLIGHT_OPEN_HASH;
use cvkg_components::text_editor::{
    CLOSING_PAIRS, EditorState, TextEditor, auto_close_on_type, auto_indent_on_enter,
    backspace_over_empty_pair,
};
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Event, KeyModifiers, Rect, View, update_system_state};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Serializes tests that mutate global system state (spotlight flag, editor
/// component state), which is process-wide in `cvkg-core`.
static STATE_TEST_LOCK: Mutex<()> = Mutex::new(());

fn editor_rect() -> Rect {
    Rect::new(0.0, 0.0, 480.0, 240.0)
}

fn with_spotlight(open: bool, f: impl FnOnce()) {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    update_system_state(|s| {
        let mut ns = s.clone();
        ns.set_component_state::<bool>(SPOTLIGHT_OPEN_HASH, open);
        ns
    });
    f();
    update_system_state(|s| {
        let mut ns = s.clone();
        ns.set_component_state::<bool>(SPOTLIGHT_OPEN_HASH, false);
        ns
    });
}

fn mutate_editor_state(state_id: u64, edit: impl FnOnce(&mut EditorState)) {
    update_system_state(|s| {
        let ns = s.clone();
        if let Some(guard) = ns.get_component_state::<EditorState>(state_id)
            && let Ok(mut g) = guard.write()
        {
            edit(&mut g);
        }
        ns
    });
}

#[test]
fn spotlight_open_blocks_editor_keydown() {
    with_spotlight(true, || {
        let changes = Arc::new(AtomicUsize::new(0));
        let changes_c = changes.clone();
        let editor = TextEditor::new(move |_| {
            changes_c.fetch_add(1, Ordering::SeqCst);
        })
        .text("hello")
        .focused(true)
        .state_id(0xED_0300_0001);
        let mut renderer = MockRenderer::new();
        editor.render(&mut renderer, editor_rect());
        assert_eq!(
            renderer.dispatch(Event::KeyDown {
                key: "a".into(),
                modifiers: KeyModifiers::default(),
            }),
            1
        );
        assert_eq!(changes.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn on_change_fires_for_backspace_delete_paste_cut_and_ime() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let cases: Vec<(&str, Event, &str)> = vec![
        (
            "backspace",
            Event::KeyDown {
                key: "Backspace".into(),
                modifiers: KeyModifiers::default(),
            },
            "hell",
        ),
        (
            "delete",
            Event::KeyDown {
                key: "Delete".into(),
                modifiers: KeyModifiers::default(),
            },
            "ello",
        ),
        ("paste", Event::Paste("XY".into()), "helloXY"),
        ("ime", Event::Ime("漢".into()), "hello漢"),
        ("cut", Event::Cut, ""),
    ];
    for (i, (label, event, expected)) in cases.into_iter().enumerate() {
        let state_id = 0xED_0300_0100 + i as u64;
        let changes = Arc::new(AtomicUsize::new(0));
        let seen = Arc::new(Mutex::new(String::new()));
        let changes_c = changes.clone();
        let seen_c = seen.clone();
        let editor = TextEditor::new(move |text| {
            changes_c.fetch_add(1, Ordering::SeqCst);
            *seen_c.lock().unwrap() = text;
        })
        .text("hello")
        .focused(true)
        .state_id(state_id);
        let mut renderer = MockRenderer::new();
        editor.render(&mut renderer, editor_rect());
        if label == "backspace" || label == "paste" || label == "ime" {
            mutate_editor_state(state_id, |st| st.cursor_pos = 5);
        } else if label == "delete" {
            mutate_editor_state(state_id, |st| st.cursor_pos = 0);
        } else if label == "cut" {
            mutate_editor_state(state_id, |st| {
                st.selection_anchor = Some(0);
                st.cursor_pos = 5;
            });
        }
        renderer.dispatch(event);
        assert_eq!(
            changes.load(Ordering::SeqCst),
            1,
            "{label}: expected exactly one on_change call"
        );
        assert_eq!(*seen.lock().unwrap(), expected, "{label}: resulting text");
    }
}

#[test]
fn typing_coalesces_into_one_undo_step() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0200;
    let editor = TextEditor::new(|_| {})
        .text("hi")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());
    mutate_editor_state(state_id, |st| st.cursor_pos = 2);
    for ch in ["a", "b", "c", "d", "e"] {
        renderer.dispatch(Event::KeyDown {
            key: ch.into(),
            modifiers: KeyModifiers::default(),
        });
    }
    assert_eq!(
        editor.undo_depth(),
        1,
        "five typed chars coalesce to one undo"
    );
    renderer.dispatch(Event::KeyDown {
        key: "z".into(),
        modifiers: KeyModifiers {
            ctrl: true,
            ..KeyModifiers::default()
        },
    });
    assert_eq!(editor.state_snapshot(editor_rect()).text, "hi");
}

#[test]
fn state_id_zero_registers_handler_and_persists_text() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let seen = Arc::new(Mutex::new(String::new()));
    let seen_c = seen.clone();
    let editor = TextEditor::new(move |t| {
        *seen_c.lock().unwrap() = t;
    })
    .text("abc")
    .focused(true);
    let mut renderer = MockRenderer::new();
    let rect = editor_rect();
    editor.render(&mut renderer, rect);
    assert_eq!(renderer.handler_count("keydown"), 1);
    assert_eq!(editor.state_snapshot(rect).text, "abc");
    renderer.dispatch(Event::KeyDown {
        key: "z".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(*seen.lock().unwrap(), "zabc");
    assert_eq!(editor.state_snapshot(rect).text, "zabc");
}

#[test]
fn utf8_line_col_roundtrip_uses_character_columns() {
    let editor = TextEditor::new(|_| {}).text("let α = 1;\r\nfn 漢() {}\n");
    let pos = editor.line_col_to_pos(1, 3);
    assert_eq!(editor.pos_to_line_col(pos), (1, 3));
    assert_eq!(editor.pos_to_line_col(editor.line_col_to_pos(0, 5)), (0, 5));
}

#[test]
fn auto_indent_copies_indent_and_adds_indent_after_open_delimiter() {
    let (text, caret) = auto_indent_on_enter("    fn a() {", 12, 4);
    assert_eq!(text, "    fn a() {\n        ");
    assert_eq!(caret, text.len());

    let (text, caret) = auto_indent_on_enter("    let x = 1;", 14, 4);
    assert_eq!(text, "    let x = 1;\n    ");
    assert_eq!(caret, text.len());

    let (text, caret) = auto_indent_on_enter("    let x = ;", 11, 4);
    assert_eq!(text, "    let x =\n     ;");
    assert_eq!(caret, 16);

    let (text, caret) = auto_indent_on_enter("    if (ok) { }", 13, 4);
    assert_eq!(text, "    if (ok) {\n         }");
    assert_eq!(caret, 22);
}

#[test]
fn auto_indent_wired_to_enter_in_keydown() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0400;
    let seen = Arc::new(Mutex::new(String::new()));
    let seen_c = seen.clone();
    let editor = TextEditor::new(move |t| *seen_c.lock().unwrap() = t)
        .text("    fn a() {")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());
    mutate_editor_state(state_id, |st| st.cursor_pos = 12);
    renderer.dispatch(Event::KeyDown {
        key: "Enter".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(*seen.lock().unwrap(), "    fn a() {\n        ");
    assert_eq!(editor.state_snapshot(editor_rect()).cursor_pos, 21);
}

#[test]
fn auto_close_inserts_pairs_and_skips_existing_closers() {
    assert_eq!(
        CLOSING_PAIRS,
        &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')]
    );
    let (text, caret) = auto_close_on_type("fn a", 4, '(');
    assert_eq!(text, "fn a()");
    assert_eq!(caret, 5);

    let (text, caret) = auto_close_on_type("fn a()", 5, ')');
    assert_eq!(text, "fn a()");
    assert_eq!(caret, 6);

    let (text, caret) = auto_close_on_type("let s = \"\"", 8, '"');
    assert_eq!(text, "let s = \"\"");
    assert_eq!(caret, 9);

    let (text, caret) = auto_close_on_type("let s = ", 8, '"');
    assert_eq!(text, "let s = \"\"");
    assert_eq!(caret, 9);
}

#[test]
fn auto_close_wired_to_printable_delimiters_in_keydown() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0401;
    let seen = Arc::new(Mutex::new(String::new()));
    let seen_c = seen.clone();
    let editor = TextEditor::new(move |t| *seen_c.lock().unwrap() = t)
        .text("fn a")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());
    mutate_editor_state(state_id, |st| st.cursor_pos = 4);
    renderer.dispatch(Event::KeyDown {
        key: "(".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(*seen.lock().unwrap(), "fn a()");
    assert_eq!(editor.state_snapshot(editor_rect()).cursor_pos, 5);
    renderer.dispatch(Event::KeyDown {
        key: ")".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(editor.state_snapshot(editor_rect()).cursor_pos, 6);
    assert_eq!(*seen.lock().unwrap(), "fn a()");
}

#[test]
fn empty_pair_backspace_removes_both_delimiters() {
    assert_eq!(
        backspace_over_empty_pair("fn a()", 5),
        Some(("fn a".to_string(), 4))
    );
    assert_eq!(backspace_over_empty_pair("fn a(x)", 5), None);
}

#[test]
fn empty_pair_backspace_wired_ahead_of_default_deletion() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0402;
    let seen = Arc::new(Mutex::new(String::new()));
    let seen_c = seen.clone();
    let editor = TextEditor::new(move |t| *seen_c.lock().unwrap() = t)
        .text("fn a()")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());
    mutate_editor_state(state_id, |st| st.cursor_pos = 5);
    renderer.dispatch(Event::KeyDown {
        key: "Backspace".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(*seen.lock().unwrap(), "fn a");
    assert_eq!(editor.state_snapshot(editor_rect()).cursor_pos, 4);
}

#[test]
fn gutter_pure_geometry_and_matching_brackets() {
    use cvkg_components::editor::gutter::{
        DecorationKind, GutterConfig, active_line_rect, decoration_from_breakpoint,
        decoration_from_diagnostic, gutter_width, matching_brackets,
    };
    use cvkg_core::ide::file_model::{Breakpoint, Diagnostic, DiagnosticSeverity};
    let cfg = GutterConfig::default();
    assert!(gutter_width(&cfg, 1000) > gutter_width(&cfg, 9));
    let rect = Rect::new(10.0, 20.0, 400.0, 200.0);
    assert_eq!(
        active_line_rect(rect, 56.0, 18.0, 3, 0).y,
        rect.y + 3.0 * 18.0
    );
    assert_eq!(
        matching_brackets("fn f() { let x = (1); }", 8),
        Some((7, 22))
    );
    assert_eq!(matching_brackets("a(b", 1), None);
    assert_eq!(matching_brackets("let s = \"(\";", 9), None);
    assert_eq!(matching_brackets("let c = '(';", 9), None);
    assert_eq!(matching_brackets("/* ( */ fn f() {}", 15), Some((15, 16)));
    assert_eq!(matching_brackets("/* ( */ fn f() {}", 12), Some((12, 13)));
    for (sev, expected) in [
        (DiagnosticSeverity::Error, DecorationKind::Error),
        (DiagnosticSeverity::Warning, DecorationKind::Warning),
        (DiagnosticSeverity::Info, DecorationKind::Info),
        (DiagnosticSeverity::Hint, DecorationKind::Info),
    ] {
        let d = Diagnostic {
            path: "main.rs".into(),
            line: 4,
            column: 2,
            message: "m".into(),
            severity: sev,
        };
        assert_eq!(decoration_from_diagnostic(&d).kind, expected);
    }
    let bp = Breakpoint {
        path: "main.rs".into(),
        line: 7,
        enabled: true,
    };
    assert_eq!(decoration_from_breakpoint(&bp).line, 6);
    assert_eq!(
        decoration_from_breakpoint(&bp).kind,
        DecorationKind::Breakpoint
    );
}

#[test]
fn diagnostic_on_line_5_renders_in_gutter_row_index_4() {
    use cvkg_components::editor::gutter::{decoration_from_breakpoint, decoration_from_diagnostic};
    use cvkg_core::ide::file_model::{Breakpoint, Diagnostic, DiagnosticSeverity};
    let d = Diagnostic {
        path: "main.rs".into(),
        line: 5,
        column: 1,
        message: "bad".into(),
        severity: DiagnosticSeverity::Error,
    };
    let bp = Breakpoint {
        path: "main.rs".into(),
        line: 5,
        enabled: true,
    };
    assert_eq!(decoration_from_diagnostic(&d).line, 4);
    assert_eq!(decoration_from_breakpoint(&bp).line, 4);
    assert_eq!(
        decoration_from_diagnostic(&d).kind,
        cvkg_components::editor::gutter::DecorationKind::Error
    );
    // Line 1 converts to row 0 without underflow, line 0 also saturates to 0.
    let first = Diagnostic {
        line: 1,
        ..d.clone()
    };
    assert_eq!(decoration_from_diagnostic(&first).line, 0);
    let zero = Diagnostic { line: 0, ..d };
    assert_eq!(decoration_from_diagnostic(&zero).line, 0);
}

#[test]
fn consecutive_enters_and_empty_pair_backspaces_do_not_coalesce_undo() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0500;
    let editor = TextEditor::new(|_| {})
        .text("")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());

    for _ in 0..3 {
        renderer.dispatch(Event::KeyDown {
            key: "Enter".into(),
            modifiers: KeyModifiers::default(),
        });
    }
    assert_eq!(
        editor.undo_depth(),
        3,
        "three Enters must be three separate undo steps"
    );
    for _ in 0..3 {
        renderer.dispatch(Event::KeyDown {
            key: "z".into(),
            modifiers: KeyModifiers {
                ctrl: true,
                ..KeyModifiers::default()
            },
        });
    }
    assert_eq!(editor.state_snapshot(editor_rect()).text, "");

    // Set up "(())" with caret between the inner pair, then backspace over two empty pairs.
    let state_id2 = 0xED_0300_0501;
    let editor2 = TextEditor::new(|_| {})
        .text("(())")
        .focused(true)
        .state_id(state_id2);
    let mut renderer2 = MockRenderer::new();
    editor2.render(&mut renderer2, editor_rect());
    mutate_editor_state(state_id2, |st| st.cursor_pos = 2);
    for _ in 0..2 {
        renderer2.dispatch(Event::KeyDown {
            key: "Backspace".into(),
            modifiers: KeyModifiers::default(),
        });
    }
    assert_eq!(editor2.state_snapshot(editor_rect()).text, "");
    assert_eq!(
        editor2.undo_depth(),
        2,
        "two empty-pair backspaces must be separate undo steps"
    );
}

#[test]
fn multichar_printable_key_payload_is_inserted() {
    let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let state_id = 0xED_0300_0502;
    let editor = TextEditor::new(|_| {})
        .text("")
        .focused(true)
        .state_id(state_id);
    let mut renderer = MockRenderer::new();
    editor.render(&mut renderer, editor_rect());
    renderer.dispatch(Event::KeyDown {
        key: "hello".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(editor.state_snapshot(editor_rect()).text, "hello");
    // Named alphabetic keys remain ignored.
    renderer.dispatch(Event::KeyDown {
        key: "ArrowLeft".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(editor.state_snapshot(editor_rect()).text, "hello");
}

#[test]
fn gutter_renders_line_numbers_markers_and_active_line() {
    use cvkg_components::editor::gutter::{DecorationKind, EditorDecoration, GutterConfig};
    use cvkg_core::ide::file_model::{Diagnostic, DiagnosticSeverity};
    let code = (0..10)
        .map(|i| format!("line {} let x = {};", i, i))
        .collect::<Vec<_>>()
        .join("\n");
    let diagnostic = Diagnostic {
        path: "main.rs".into(),
        line: 2,
        column: 1,
        message: "bad".into(),
        severity: DiagnosticSeverity::Error,
    };
    let editor = TextEditor::new(|_| {})
        .text(code)
        .gutter(GutterConfig::default())
        .active_line(3)
        .decorations(vec![
            EditorDecoration {
                line: 1,
                kind: DecorationKind::Breakpoint,
            },
            cvkg_components::editor::gutter::decoration_from_diagnostic(&diagnostic),
        ])
        .focused(true)
        .state_id(0xED_0400_0001);
    let png = ide_visual::render_frame(&editor, 520, 220);
    ide_visual::assert_legible(&png, 400, 3.0);
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 56.0, 180.0),
        ide_visual::ide_background_rgba(),
        150,
    );
    ide_visual::assert_region_not_background(
        &png,
        Rect::new(56.0, 8.0 + 3.0 * 18.0, 440.0, 18.0),
        ide_visual::ide_background_rgba(),
        20,
    );
    ide_visual::save_review_png("editor_gutter", &png);
}

#[test]
fn gutter_places_multiple_decorations_on_one_line_without_overlap() {
    use cvkg_components::editor::gutter::{DecorationKind, EditorDecoration};
    use cvkg_core::Rect;
    use cvkg_core::testing::MockRenderer;

    let mut renderer = MockRenderer::new();
    let decs = vec![
        EditorDecoration {
            line: 0,
            kind: DecorationKind::Breakpoint,
        },
        EditorDecoration {
            line: 0,
            kind: DecorationKind::Error,
        },
    ];
    cvkg_components::editor::gutter::render_gutter(
        &mut renderer,
        Rect::new(0.0, 0.0, 56.0, 18.0),
        0,
        1,
        0,
        &decs,
        &cvkg_components::editor::gutter::GutterConfig::default(),
    );
    let marker_xs: Vec<f32> = renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawText { x, text, .. } if text == "E" => Some(*x),
            cvkg_core::testing::DrawCall::FillEllipse { rect, .. } => Some(rect.x),
            _ => None,
        })
        .collect();
    assert_eq!(
        marker_xs.len(),
        2,
        "both markers should render: {marker_xs:?}"
    );
    assert!(
        (marker_xs[1] - marker_xs[0]).abs() >= 10.0,
        "markers must not overlap: {marker_xs:?}"
    );
}

#[test]
fn highlight_theme_for_test_dark_meets_contrast_for_all_15_roles() {
    use cvkg_components::highlight::{HighlightRole, HighlightTheme, role_color, role_color_in};
    let all = [
        HighlightRole::Normal,
        HighlightRole::Keyword,
        HighlightRole::StringLit,
        HighlightRole::Comment,
        HighlightRole::Number,
        HighlightRole::Function,
        HighlightRole::Type,
        HighlightRole::Variable,
        HighlightRole::Operator,
        HighlightRole::Punctuation,
        HighlightRole::Attribute,
        HighlightRole::Macro,
        HighlightRole::Lifetime,
        HighlightRole::DiagnosticError,
        HighlightRole::DiagnosticWarning,
    ];
    let theme = HighlightTheme::for_test_dark();
    let bg = ide_visual::relative_luminance([
        ide_visual::ide_background_rgba()[0],
        ide_visual::ide_background_rgba()[1],
        ide_visual::ide_background_rgba()[2],
    ]);
    for role in all {
        let c = role_color_in(role, &theme);
        assert_eq!(c[3], 1.0, "role {role:?} must be opaque");
        let rgb = [
            (c[0] * 255.0) as u8,
            (c[1] * 255.0) as u8,
            (c[2] * 255.0) as u8,
        ];
        let ratio = ide_visual::contrast_ratio(ide_visual::relative_luminance(rgb), bg);
        assert!(ratio >= 3.0, "role {role:?} has contrast {ratio:.2} < 3.0");
    }
    assert_eq!(
        role_color(HighlightRole::Normal),
        role_color_in(HighlightRole::Normal, &HighlightTheme::default())
    );
}

#[test]
fn highlight_theme_default_follows_light_theme_and_with_role_overrides() {
    use cvkg_components::highlight::{HighlightRole, HighlightTheme};
    use cvkg_core::{SemanticColors, clear_current_theme, set_current_theme};
    let light = SemanticColors::light();
    set_current_theme(light.clone());
    let default_theme = HighlightTheme::default();
    assert_eq!(
        default_theme.roles[HighlightRole::Normal as usize],
        [light.text.r, light.text.g, light.text.b, light.text.a]
    );
    let overridden = default_theme.with_role(HighlightRole::Keyword, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(
        overridden.roles[HighlightRole::Keyword as usize],
        [0.1, 0.2, 0.3, 1.0]
    );
    assert_ne!(
        overridden.roles[HighlightRole::Keyword as usize],
        default_theme.roles[HighlightRole::Keyword as usize]
    );
    clear_current_theme();
}

#[test]
fn highlight_theme_renders_all_roles_legibly() {
    use cvkg_components::text_editor::TextEditor;
    let editor = TextEditor::new(|_| {})
        .text("pub fn compute(value: Vec<String>) -> usize {\n    let s = \"text\"; // note\n    if value.len() > 0 { return 42; }\n    0\n}\n")
        .focused(true)
        .visible_lines(5)
        .state_id(0xED_0500_0001);
    let png = ide_visual::render_frame(&editor, 560, 200);
    ide_visual::assert_legible(&png, 400, 3.0);
    ide_visual::save_review_png("editor_highlight", &png);
}

#[test]
fn renders_legibly_without_spotlight() {
    with_spotlight(false, || {
        let editor = TextEditor::new(|_| {})
            .text("fn main() {\n    let alpha = 42;\n    println!(\"hello\");\n    // note\n}\n")
            .focused(true)
            .visible_lines(5)
            .state_id(0xED_0300_0300);
        let png = ide_visual::render_frame(&editor, 480, 180);
        ide_visual::assert_legible(&png, 200, 3.0);
        ide_visual::save_review_png("editor_core", &png);
    });
}

/// IDE-scale editors must shape only the visible window plus overscan, never
/// all 10,000 lines on every render.
#[test]
fn ten_thousand_line_editor_bounds_shaped_line_cache() {
    let text: String = (0..10_000)
        .map(|i| format!("let line_{i} = {i};"))
        .collect::<Vec<_>>()
        .join("\n");
    let editor = TextEditor::new(|_| {})
        .text(text)
        .focused(false)
        .visible_lines(10)
        .state_id(0xED_1300_0001);
    let png = ide_visual::render_frame(&editor, 480, 220);
    ide_visual::assert_legible(&png, 400, 3.0);
    let state = editor.state_snapshot(editor_rect());
    assert!(
        state.shaped_line_cache_len() > 0,
        "expected shaped lines in cache"
    );
    assert!(
        state.shaped_line_cache_len() <= 80,
        "cache grew to {} lines",
        state.shaped_line_cache_len()
    );
    ide_visual::save_review_png("editor_virtual_top", &png);
}

/// Mid-scroll rendering must still shape a bounded window and paint legible text.
#[test]
fn ten_thousand_line_editor_mid_scroll_renders_legibly() {
    let text: String = (0..10_000)
        .map(|i| format!("let line_{i} = {i};"))
        .collect::<Vec<_>>()
        .join("\n");
    let editor = TextEditor::new(|_| {})
        .text(text)
        .focused(false)
        .visible_lines(10)
        .state_id(0xED_1300_0002);
    let rect = Rect::new(0.0, 0.0, 480.0, 220.0);
    {
        let _guard = STATE_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // First render initializes EditorState in system state.
        let _ = ide_visual::render_frame(&editor, 480, 220);
        mutate_editor_state(editor.effective_state_id(rect), |st| {
            st.cursor_pos = st
                .text
                .lines()
                .take(5000)
                .map(|l| l.len() + 1)
                .sum::<usize>();
        });
    }
    let png = ide_visual::render_frame(&editor, 480, 220);
    assert!(
        (4990..=5000).contains(&editor.state_snapshot(rect).scroll_offset()),
        "expected mid-scroll offset near 5000"
    );
    ide_visual::assert_legible(&png, 400, 3.0);
    let state = editor.state_snapshot(rect);
    assert!(
        state.shaped_line_cache_len() <= 80,
        "cache grew to {} lines",
        state.shaped_line_cache_len()
    );
    ide_visual::save_review_png("editor_virtual_mid", &png);
}

/// Find bar must render in a 44px band above the code area with the query and
/// match counter visible, without panicking on invalid regex queries.
#[test]
fn find_bar_renders_query_and_match_counter() {
    use cvkg_components::editor::find_bar::FindQuery;
    let editor = TextEditor::new(|_| {})
        .text("fn alpha() {}\nfn beta() {}\nfn gamma() {}\n")
        .focused(false)
        .visible_lines(3)
        .state_id(0xED_1400_0001)
        .find_bar(true)
        .find_query(FindQuery {
            pattern: "fn".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
        });
    let png = ide_visual::render_frame(&editor, 480, 200);
    let bg = ide_visual::ide_background_rgba();
    ide_visual::assert_region_not_background(&png, Rect::new(0.0, 0.0, 480.0, 44.0), bg, 300);
    ide_visual::assert_legible(&png, 400, 3.0);
    ide_visual::save_review_png("editor_find_bar", &png);

    // Invalid regex surfaces inline instead of panicking.
    let invalid = TextEditor::new(|_| {})
        .text("fn alpha() {}\n")
        .visible_lines(2)
        .state_id(0xED_1400_0002)
        .find_bar(true)
        .find_query(FindQuery {
            pattern: "[".into(),
            regex: true,
            case_sensitive: false,
            whole_word: false,
        });
    let _ = ide_visual::render_frame(&invalid, 480, 160);
}
