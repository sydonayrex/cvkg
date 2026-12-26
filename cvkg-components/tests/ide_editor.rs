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
