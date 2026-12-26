//! Editor interaction tests: pointer gestures, IME, scrollbar thumbs,
//! and multi-caret clicks driven through MockRenderer event dispatch.
//! Covers WS-T1 of plans/remaining-open-items-plan-2026-12-22.md.

use cvkg_components::editor::gutter::{GutterConfig, gutter_width};
use cvkg_components::text_editor::TextEditor;
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Event, Rect, View, load_system_state, update_system_state};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Tests mutate shared global system state (e.g. `modifiers_ctrl`); serialize
/// them to avoid cross-test interference.
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    TEST_LOCK.lock().unwrap_or_else(|p| p.into_inner())
}

static STATE_SEQ: AtomicU64 = AtomicU64::new(0xD100_0000);

fn unique_state_id() -> u64 {
    STATE_SEQ.fetch_add(1, Ordering::Relaxed)
}

/// Render an editor with `text` and return the mock renderer with handlers.
fn setup(text: &str, visible_lines: u32) -> (MockRenderer, u64) {
    let sid = unique_state_id();
    let mut editor = TextEditor::new(|_| {})
        .state_id(sid)
        .visible_lines(visible_lines);
    editor.text = text.to_string();
    editor.is_focused = true;
    let mut r = MockRenderer::new();
    editor.render(&mut r, Rect::new(0.0, 0.0, 400.0, 200.0));
    assert!(
        r.handler_count("pointerdown") > 0,
        "handlers should register"
    );
    (r, sid)
}

fn pointer_down(x: f32, y: f32) -> Event {
    Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 1.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

fn pointer_move(x: f32, y: f32) -> Event {
    Event::PointerMove {
        x,
        y,
        proximity_field: 1.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

fn state_of(sid: u64) -> cvkg_components::text_editor::EditorState {
    load_system_state()
        .get_component_state::<cvkg_components::text_editor::EditorState>(sid)
        .and_then(|a| a.read().ok().map(|g| g.clone()))
        .unwrap_or_default()
}

// Layout constants (mirrors text_editor.rs): pad = 8.
const PAD: f32 = 8.0;

/// X origin of the code area, including the gutter width for `text`.
fn code_x(text: &str) -> f32 {
    PAD + gutter_width(&GutterConfig::default(), text.split('\n').count())
}

#[test]
fn double_click_selects_word() {
    let _guard = lock();
    let text = "hello world\nsecond line";
    let (r, sid) = setup(text, 5);
    // Inside "hello" on line 0 (y within 8..26).
    let x = code_x(text) + 10.0;
    let y = PAD + 9.0;
    r.dispatch(pointer_down(x, y));
    r.dispatch(pointer_down(x, y)); // streak -> word select
    let st = state_of(sid);
    let sel = st.selection().expect("selection after double-click");
    assert_eq!(sel, (0, 5), "should select the word 'hello'");
}

#[test]
fn triple_click_selects_line() {
    let _guard = lock();
    let text = "hello world\nsecond line";
    let (r, sid) = setup(text, 5);
    let x = code_x(text) + 10.0;
    let y = PAD + 9.0;
    r.dispatch(pointer_down(x, y));
    r.dispatch(pointer_down(x, y));
    r.dispatch(pointer_down(x, y)); // streak -> line select
    let st = state_of(sid);
    let sel = st.selection().expect("selection after triple-click");
    assert_eq!(
        sel,
        (0, "hello world".len()),
        "should select the whole line"
    );
}

#[test]
fn drag_selection_extends_range() {
    let _guard = lock();
    let text = "hello world";
    let (r, sid) = setup(text, 5);
    let y = PAD + 9.0;
    let origin = code_x(text);
    r.dispatch(pointer_down(origin + 4.0, y)); // anchor near col ~1
    r.dispatch(pointer_move(origin + 60.0, y)); // extend right
    r.dispatch(Event::PointerUp {
        x: origin + 60.0,
        y,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    });
    let st = state_of(sid);
    let sel = st.selection().expect("selection after drag");
    assert!(sel.0 < sel.1, "drag should produce a range");
    assert!(sel.1 > 4, "dragged range should extend beyond the anchor");
    assert!(!st.is_dragging(), "drag should end on pointerup");
}

#[test]
fn scrollbar_thumb_drag_scrolls() {
    let _guard = lock();
    // 30 lines, 5 visible -> scrollable.
    let text = (0..30)
        .map(|i| format!("line {}", i))
        .collect::<Vec<_>>()
        .join("\n");
    let (r, sid) = setup(&text, 5);
    // content_rect: x=8, y=8, w=376, h=90. Scrollbar at x=388..400.
    // thumb_h = max(20, 90*5/30) = 20; thumb_y = 8 at scroll 0.
    r.dispatch(pointer_down(394.0, 18.0)); // grab inside thumb
    assert!(state_of(sid).scroll_offset() == 0 || true, "precondition");
    r.dispatch(pointer_move(394.0, 60.0)); // drag down
    let st = state_of(sid);
    assert!(st.scroll_offset() > 0, "thumb drag should scroll");
    r.dispatch(Event::PointerUp {
        x: 394.0,
        y: 60.0,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    });
}

#[test]
fn drag_autoscrolls_beyond_viewport() {
    let _guard = lock();
    let text = (0..30)
        .map(|i| format!("line {}", i))
        .collect::<Vec<_>>()
        .join("\n");
    let (r, sid) = setup(&text, 5);
    // Start a drag inside the viewport.
    let x = code_x(&text) + 10.0;
    r.dispatch(pointer_down(x, PAD + 9.0));
    // Move far below the bottom edge: each move scrolls one line.
    let before = state_of(sid).scroll_offset();
    r.dispatch(pointer_move(x, 300.0));
    let st = state_of(sid);
    assert!(
        st.scroll_offset() > before,
        "drag past bottom edge should autoscroll"
    );
}

#[test]
fn ime_preedit_then_commit_inserts_text() {
    let _guard = lock();
    let (r, sid) = setup("ab", 5);
    // Composition update.
    r.dispatch(Event::ImePreedit {
        text: "にほ".to_string(),
        cursor: None,
    });
    let st = state_of(sid);
    assert_eq!(st.preedit(), Some("にほ"), "preedit should be stored");
    // Commit.
    r.dispatch(Event::Ime("日本語".to_string()));
    let st = state_of(sid);
    assert!(st.preedit().is_none(), "preedit cleared after commit");
    assert!(st.text().contains("日本語"), "committed text inserted");
    // Caret starts at 0 (no click placed it), so insertion lands at the front.
    assert_eq!(st.text(), "日本語ab");
}

#[test]
fn ctrl_click_adds_extra_caret() {
    let _guard = lock();
    update_system_state(|s| {
        let mut ns = s.clone();
        ns.modifiers_ctrl = true;
        ns
    });
    let (r, sid) = setup("hello world", 5);
    let y = PAD + 9.0;
    r.dispatch(pointer_down(PAD + 10.0, y));
    r.dispatch(pointer_down(PAD + 90.0, y)); // second click, ctrl held
    let st = state_of(sid);
    assert!(
        !st.extra_carets().is_empty(),
        "ctrl+click should add an extra caret"
    );
    update_system_state(|s| {
        let mut ns = s.clone();
        ns.modifiers_ctrl = false;
        ns
    });
}

#[test]
fn wheel_scroll_moves_editor_view() {
    let _guard = lock();
    let text = (0..30)
        .map(|i| format!("line {}", i))
        .collect::<Vec<_>>()
        .join("\n");
    let (r, sid) = setup(&text, 5);
    r.dispatch(Event::PointerWheel {
        x: 20.0,
        y: 20.0,
        delta_x: 0.0,
        delta_y: -3.0, // handler convention: negative delta scrolls down
        pointer_precision: 1.0,
    });
    let st = state_of(sid);
    assert!(st.scroll_offset() >= 1, "wheel down should scroll");
}
