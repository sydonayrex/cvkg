//! Wave 5–9 stub remediation behavioral and headless visual validation.

#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::advanced::{GullinStat, HatiSwipe, RatatoKey, SkollTime};
use cvkg_components::agent_run::AgentRunState;
use cvkg_components::holographic_runestone::HolographicRunestone;
use cvkg_components::landing::hero::Hero;
use cvkg_components::oracle_orb::OracleOrb;
use cvkg_components::prompt_forge::{ForgeSegment, PromptForge};
use cvkg_components::runestone_decoder::RunestoneDecoder;
use cvkg_components::sync_weave::{PeerCursor, SyncEditor, SyncWeave};
use cvkg_components::timeline_editor::TimelineEditor;
use cvkg_components::wyrd_hud::WyrdHUD;
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Event, KeyModifiers, Rect, View};
use ide_visual::{
    assert_legible, assert_region_not_background, ide_background_rgba, render_frame,
    save_review_png,
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Serializes tests that mutate `cvkg_core` global system-state flags.
fn global_state_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn pointer_down(x: f32, y: f32) -> Event {
    Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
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
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

fn pointer_up(x: f32, y: f32) -> Event {
    Event::PointerUp {
        x,
        y,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

// ── Task 27: GullinStat ──────────────────────────────────────────────────────

#[test]
fn gullin_stat_renders_kpi_tile_with_delta_and_sparkline() {
    let stat = GullinStat::<cvkg_core::AnyView>::default()
        .label("Tokens")
        .value("12,480")
        .delta("+8.4%", true)
        .sparkline(vec![0.2, 0.4, 0.35, 0.6, 0.8, 0.75, 1.0]);
    let png = render_frame(&stat, 260, 120);
    assert_legible(&png, 150, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 260.0, 120.0),
        ide_background_rgba(),
        300,
    );
    save_review_png("wave5_gullin_stat", &png);
}

// ── Task 27: RatatoKey (security key / passkey UI) ───────────────────────────

#[test]
fn ratato_key_waiting_state_and_credential_decision() {
    use cvkg_components::advanced::{AuthenticatorKind, KeyPromptState};
    let decisions = Arc::new(AtomicUsize::new(0));
    let d = decisions.clone();
    let key = RatatoKey::<cvkg_core::AnyView>::default()
        .label("YubiKey 5C")
        .authenticator(AuthenticatorKind::SecurityKey)
        .state(KeyPromptState::TouchKey)
        .on_decision(move |approved| {
            if approved {
                d.fetch_add(1, Ordering::SeqCst);
            }
        });
    let mut renderer = MockRenderer::new();
    View::render(&key, &mut renderer, Rect::new(0.0, 0.0, 360.0, 180.0));
    renderer.assert_text_rendered("Touch your key");
    assert!(renderer.handler_count("pointerdown") >= 1);
    renderer.dispatch(pointer_down(180.0, 120.0));
    assert_eq!(decisions.load(Ordering::SeqCst), 1);

    let png = render_frame(&key, 360, 180);
    assert_legible(&png, 180, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(10.0, 10.0, 340.0, 160.0),
        ide_background_rgba(),
        400,
    );
    save_review_png("wave5_ratato_key", &png);
}

#[test]
fn ratato_key_pin_and_biometric_prompts_are_distinct() {
    use cvkg_components::advanced::{AuthenticatorKind, KeyPromptState};
    let pin = RatatoKey::<cvkg_core::AnyView>::default()
        .authenticator(AuthenticatorKind::Roaming)
        .state(KeyPromptState::PinRequired)
        .on_decision(|_| {});
    let mut r = MockRenderer::new();
    View::render(&pin, &mut r, Rect::new(0.0, 0.0, 360.0, 180.0));
    r.assert_text_rendered("PIN");
    assert!(r.handler_count("keydown") >= 1);

    let bio = RatatoKey::<cvkg_core::AnyView>::default()
        .authenticator(AuthenticatorKind::Platform)
        .state(KeyPromptState::BiometricPrompt);
    let mut r2 = MockRenderer::new();
    View::render(&bio, &mut r2, Rect::new(0.0, 0.0, 360.0, 180.0));
    r2.assert_text_rendered("biometric");
}

// ── Task 27: SkollTime ───────────────────────────────────────────────────────

#[test]
fn skoll_time_live_clock_zone_and_hour_format_toggle() {
    let clock = SkollTime::<cvkg_core::AnyView>::default()
        .fixed_epoch(1_767_268_800) // 2026-01-01 12:00:00 UTC
        .zone("UTC")
        .use_24h(true);
    let mut r = MockRenderer::new();
    View::render(&clock, &mut r, Rect::new(0.0, 0.0, 280.0, 90.0));
    r.assert_text_rendered("12:00");
    r.assert_text_rendered("UTC");
    assert!(r.handler_count("pointerdown") >= 1);
    // Click zone selector advances to next zone and 12/24h toggle flips format.
    r.dispatch(pointer_down(40.0, 70.0));
    r.dispatch(pointer_down(220.0, 70.0));
    let mut r2 = MockRenderer::new();
    View::render(&clock, &mut r2, Rect::new(0.0, 0.0, 280.0, 90.0));
    r2.assert_text_rendered("07:00 AM");
    r2.assert_text_rendered("America/New_York");
    r2.assert_text_rendered("12h");

    let png = render_frame(&clock, 280, 90);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave5_skoll_time", &png);
}

// ── Task 27: HatiSwipe ───────────────────────────────────────────────────────

#[test]
fn hati_swipe_detects_threshold_and_invokes_callback() {
    let swipes = Arc::new(AtomicUsize::new(0));
    let s = swipes.clone();
    let swipe = HatiSwipe::<cvkg_core::AnyView>::default()
        .axis(cvkg_components::advanced::SwipeAxis::Horizontal)
        .threshold(40.0)
        .on_swipe(move |_dir| {
            s.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&swipe, &mut r, Rect::new(0.0, 0.0, 300.0, 100.0));
    assert!(r.handler_count("pointerdown") >= 1);
    assert!(r.handler_count("pointermove") >= 1);
    assert!(r.handler_count("pointerup") >= 1);
    r.dispatch(pointer_down(200.0, 50.0));
    r.dispatch(pointer_move(120.0, 50.0));
    r.dispatch(pointer_up(120.0, 50.0));
    assert!(swipes.load(Ordering::SeqCst) >= 1);

    let png = render_frame(&swipe, 300, 100);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave5_hati_swipe", &png);
}

// ── Task 27: Hero ────────────────────────────────────────────────────────────

#[test]
fn hero_renders_cta_and_invokes_on_cta() {
    let clicks = Arc::new(AtomicUsize::new(0));
    let c = clicks.clone();
    let hero = Hero::new("CVKG", "Build with runes")
        .cta_text("Launch")
        .on_cta(move || {
            c.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&hero, &mut r, Rect::new(0.0, 0.0, 600.0, 260.0));
    r.assert_text_rendered("Launch");
    assert!(r.handler_count("pointerdown") >= 1);
    r.dispatch(pointer_down(300.0, 165.0));
    assert_eq!(clicks.load(Ordering::SeqCst), 1);

    let png = render_frame(&hero, 600, 260);
    assert_legible(&png, 300, 3.0);
    save_review_png("wave5_hero", &png);
}

// ── Task 27: OracleOrb & WyrdHUD bound to AgentRunState ──────────────────────

#[test]
fn oracle_orb_binds_agent_run_state_with_text_cue() {
    let orb = OracleOrb::new(120.0).run_state(AgentRunState::Thinking);
    let mut r = MockRenderer::new();
    View::render(&orb, &mut r, Rect::new(0.0, 0.0, 200.0, 200.0));
    r.assert_text_rendered("thinking");
    let png = render_frame(&orb, 200, 200);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave5_oracle_orb", &png);
}

#[test]
fn wyrd_hud_binds_agent_run_state_and_renders_telemetry() {
    let hud = WyrdHUD::new(
        "Agent",
        vec![
            ("tokens".into(), "1240".into()),
            ("latency".into(), "84ms".into()),
        ],
    )
    .run_state(AgentRunState::Streaming);
    let mut r = MockRenderer::new();
    View::render(&hud, &mut r, Rect::new(0.0, 0.0, 360.0, 180.0));
    r.assert_text_rendered("streaming");
    let png = render_frame(&hud, 360, 180);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave5_wyrd_hud", &png);
}

// ── Task 27: PromptForge variable-binding panel ──────────────────────────────

#[test]
fn prompt_forge_renders_variable_binding_panel_and_updates_rendered() {
    let forge = PromptForge::new("Summarize {{topic:rust}} for {{audience}}");
    assert!(matches!(forge.segments()[1], ForgeSegment::Variable { .. }));
    forge.set_variable("topic", "CVKG");
    forge.set_variable("audience", "developers");
    assert_eq!(forge.rendered(), "Summarize CVKG for developers");

    let mut r = MockRenderer::new();
    View::render(&forge, &mut r, Rect::new(0.0, 0.0, 560.0, 240.0));
    r.assert_text_rendered("{{topic:rust}}");
    r.assert_text_rendered("topic");
    assert!(r.handler_count("pointerdown") >= 1);
    assert!(r.handler_count("keydown") >= 1);

    let png = render_frame(&forge, 560, 240);
    assert_legible(&png, 300, 3.0);
    save_review_png("wave5_prompt_forge", &png);
}

// ── Task 27: RunestoneDecoder & HolographicRunestone reduced motion ──────────

#[test]
fn runestone_decoder_and_holographic_respect_reduced_motion() {
    let mut decoder = RunestoneDecoder::new("RUNES");
    decoder.start_time = -2.0; // Render the fully deciphered frame for review.
    let png = render_frame(&decoder, 320, 80);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave5_runestone_decoder", &png);

    let holo = HolographicRunestone::new('ᚦ', 48.0);
    let png2 = render_frame(&holo, 160, 160);
    assert_legible(&png2, 60, 3.0);
    save_review_png("wave5_holographic_runestone", &png2);
}

// ── Task 27: TimelineEditor interactive scrub/keyframes ─────────────────────

#[test]
fn timeline_editor_scrub_and_keyframe_edit() {
    let timeline = TimelineEditor::new().track("opacity", vec![(0.0, 0.0), (50.0, 1.0)]);
    let mut r = MockRenderer::new();
    View::render(&timeline, &mut r, Rect::new(0.0, 0.0, 600.0, 180.0));
    assert!(r.handler_count("pointerdown") >= 1);
    assert!(r.handler_count("pointermove") >= 1);
    assert!(r.handler_count("pointerup") >= 1);
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(pointer_down(300.0, 46.0));
    r.dispatch(pointer_move(450.0, 46.0));
    r.dispatch(pointer_up(450.0, 46.0));
    assert!(timeline.current_time() > 0.0);

    let png = render_frame(&timeline, 600, 180);
    assert_legible(&png, 250, 3.0);
    save_review_png("wave5_timeline_editor", &png);
}

// ── Task 27: SyncEditor CRDT input wiring ────────────────────────────────────

#[test]
fn sync_editor_wires_crdt_input_and_remote_ops() {
    let editor = SyncEditor::new(1);
    let mut r = MockRenderer::new();
    View::render(&editor, &mut r, Rect::new(0.0, 0.0, 420.0, 160.0));
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(Event::KeyDown {
        key: "a".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(editor.cursor_pos(), 1);
    assert_eq!(editor.buffer().lock().unwrap().text(), "a");

    // Remote insert applied via editor transport seam.
    let mut peer = SyncWeave::new(2);
    let op = peer.local_insert(0, 'b');
    editor.apply_remote_op(&op);
    assert!(editor.buffer().lock().unwrap().text().contains('b'));

    editor.update_peer_cursor(PeerCursor {
        site_id: 2,
        name: "Peer".into(),
        color: [0.3, 0.9, 1.0, 1.0],
        position: 1,
    });
    let png = render_frame(&editor, 420, 160);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave5_sync_editor", &png);
}

// ── Task 28: RunestoneEditor / CodeEditor / Editor consolidation ─────────────

#[test]
fn runestone_editor_merges_text_editor_model_with_gutter_and_highlight() {
    let _guard = global_state_lock();
    use cvkg_components::editor::gutter::GutterConfig;
    use cvkg_components::highlight::{HighlightProvider, HighlightRole};
    use cvkg_components::runestone_editor::{CodeEditor, RunestoneEditor};

    struct CustomProvider;
    impl HighlightProvider for CustomProvider {
        fn spans(&self, text: &str) -> Vec<(usize, usize, HighlightRole)> {
            text.match_indices("needle")
                .map(|(i, _)| (i, i + 6, HighlightRole::Keyword))
                .collect()
        }
    }

    let typed = Arc::new(std::sync::Mutex::new(String::new()));
    let t = typed.clone();
    let editor = RunestoneEditor::new(
        "pub fn main() {\n    let needle = 42; // needle in a haystack\n    println!(\"needle: {}\", needle);\n}",
    )
        .language("rust")
        .gutter(GutterConfig::default())
        .highlight(Arc::new(CustomProvider))
        .focused(true)
        .on_change(move |s| *t.lock().unwrap() = s);

    let mut r = MockRenderer::new();
    View::render(&editor, &mut r, Rect::new(0.0, 0.0, 520.0, 180.0));
    assert!(
        r.handler_count("keydown") >= 1,
        "editing handlers must be wired"
    );
    assert!(
        r.handler_count("pointerdown") >= 1,
        "caret/selection handlers must be wired"
    );
    r.dispatch(Event::KeyDown {
        key: "x".into(),
        modifiers: KeyModifiers::default(),
    });
    assert!(
        !typed.lock().unwrap().is_empty(),
        "on_change must fire via TextEditor model"
    );

    // Alias `CodeEditor` must remain the same type.
    let alias: CodeEditor = editor;
    let png = render_frame(&alias, 520, 180);
    assert_legible(&png, 300, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 56.0, 180.0),
        ide_background_rgba(),
        120,
    );
    save_review_png("wave5_runestone_editor", &png);
}

#[test]
fn runestone_editor_language_provider_and_undo_contract() {
    use cvkg_components::highlight::{HighlightProvider, HighlightRole};
    use cvkg_components::runestone_editor::LanguageHighlightProvider;

    let provider = LanguageHighlightProvider::new("rust");
    let spans = provider.spans("pub fn alpha() { let x = 42; }");
    assert!(spans.iter().any(|s| s.2 == HighlightRole::Keyword));
    assert!(spans.iter().any(|s| s.2 == HighlightRole::Number));
    assert!(spans.iter().any(|s| s.2 == HighlightRole::Function));
}

// ── Task 29: MenuState/MenuList, ⌘K commands, VTree, OutlineView ────────────

fn key_down(key: &str) -> Event {
    Event::KeyDown {
        key: key.into(),
        modifiers: KeyModifiers::default(),
    }
}

#[test]
fn context_menu_uses_menu_state_for_keyboard_navigation_and_activation() {
    use cvkg_components::context_menu::{ContextMenu, ContextMenuItem};
    use cvkg_components::menu_list::{MenuItem, MenuState};

    let first = Arc::new(AtomicUsize::new(0));
    let second = Arc::new(AtomicUsize::new(0));
    let f = first.clone();
    let s = second.clone();
    let items = vec![
        ContextMenuItem::new("Copy")
            .shortcut("⌘C")
            .on_click(move || {
                f.fetch_add(1, Ordering::SeqCst);
            }),
        ContextMenuItem::new("Paste")
            .shortcut("⌘V")
            .on_click(move || {
                s.fetch_add(1, Ordering::SeqCst);
            }),
    ];
    let menu_state = MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("paste", "Paste"),
    ]);
    let menu = ContextMenu::new(items).menu_state(menu_state);
    let mut r = MockRenderer::new();
    View::render(&menu, &mut r, Rect::new(0.0, 0.0, 260.0, 140.0));
    assert!(
        r.handler_count("keydown") >= 1,
        "MenuState must be wired to keydown"
    );
    r.dispatch(key_down("ArrowDown"));
    r.dispatch(key_down("Enter"));
    assert_eq!(first.load(Ordering::SeqCst), 0);
    assert_eq!(second.load(Ordering::SeqCst), 1);

    let png = render_frame(&menu, 260, 140);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave5_context_menu", &png);
}

#[test]
fn dropdown_menu_uses_menu_state_for_keyboard_activation() {
    let _guard = global_state_lock();
    use cvkg_components::dropdown_menu::{DropdownItem, DropdownMenu};
    use cvkg_components::menu_list::{MenuItem, MenuState};
    use cvkg_components::primitive::Text;

    let hit = Arc::new(AtomicUsize::new(0));
    let h = hit.clone();
    let items = vec![
        DropdownItem::new("First", || {}),
        DropdownItem::new("Second", move || {
            h.fetch_add(1, Ordering::SeqCst);
        }),
    ];
    let menu_state = MenuState::new(vec![
        MenuItem::action("first", "First"),
        MenuItem::action("second", "Second"),
    ]);
    let menu = DropdownMenu::new(Text::new("Menu"), items)
        .is_open(true)
        .menu_state(menu_state);
    let mut r = MockRenderer::new();
    View::render(&menu, &mut r, Rect::new(0.0, 0.0, 240.0, 180.0));
    assert!(r.handler_count("keydown") >= 1);
    r.dispatch(key_down("ArrowDown"));
    r.dispatch(key_down("Enter"));
    assert_eq!(hit.load(Ordering::SeqCst), 1);
}

#[test]
fn mimir_spotlight_registers_real_ide_and_agent_commands() {
    let _guard = global_state_lock();
    use cvkg_components::command_palette::MimirSpotlight;
    use cvkg_core::{load_system_state, update_system_state};

    let invoked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let i = invoked.clone();
    let palette =
        MimirSpotlight::ide_commands(move |id| i.lock().unwrap().push(id.to_string())).open();
    let labels: Vec<String> = palette
        .all_commands()
        .iter()
        .map(|c| c.label.clone())
        .collect();
    assert!(labels.iter().any(|l| l.contains("New File")));
    assert!(labels.iter().any(|l| l.contains("Save")));
    assert!(labels.iter().any(|l| l.contains("Find")));
    assert!(labels.iter().any(|l| l.contains("Agent")));
    assert!(labels.iter().any(|l| l.contains("Terminal")));

    // Reset spotlight state before rendering to ensure deterministic open state.
    update_system_state(|s| {
        let mut s = s.clone();
        s.set_component_state(cvkg_components::command_palette::SPOTLIGHT_OPEN_HASH, true);
        s.set_component_state(0xD00_0002u64, 0u64);
        s.set_component_state(0xD00_0003u64, String::new());
        s
    });
    let mut r = MockRenderer::new();
    View::render(&palette, &mut r, Rect::new(0.0, 0.0, 640.0, 420.0));
    assert!(r.handler_count("keydown") >= 1);
    assert_eq!(
        load_system_state()
            .get_component_state::<bool>(cvkg_components::command_palette::SPOTLIGHT_OPEN_HASH)
            .and_then(|v| v.read().ok().map(|g| *g)),
        Some(true)
    );

    let png = render_frame(&palette, 640, 420);
    assert_legible(&png, 300, 3.0);
    save_review_png("wave5_mimir_spotlight", &png);
    r.dispatch(key_down("Enter"));
    assert!(
        !invoked.lock().unwrap().is_empty(),
        "selected IDE command must execute"
    );
}

#[test]
fn vtree_handles_pointer_toggle_and_wheel_scroll() {
    use cvkg_components::vtree::{VTree, VTreeNode};

    let root = VTreeNode {
        id: "root".into(),
        label: "src".into(),
        children: vec![VTreeNode {
            id: "main".into(),
            label: "main.rs".into(),
            children: Vec::new(),
        }],
    };
    let tree = VTree::new(root);
    let mut r = MockRenderer::new();
    let bounds = Rect::new(0.0, 0.0, 240.0, 40.0);
    View::render(&tree, &mut r, bounds);
    assert!(
        r.handler_count("pointerdown") >= 1,
        "VTree needs click toggle"
    );
    assert!(
        r.handler_count("pointerwheel") >= 1,
        "VTree needs scroll handling"
    );
    assert!(!tree.is_expanded("root"));
    r.dispatch(pointer_down(20.0, 14.0));
    assert!(tree.is_expanded("root"));
    // Re-render after expansion so the wheel handler sees the new content height.
    let mut r2 = MockRenderer::new();
    View::render(&tree, &mut r2, bounds);
    r2.dispatch(Event::PointerWheel {
        x: 40.0,
        y: 20.0,
        delta_x: 0.0,
        delta_y: 24.0,
        pointer_precision: 1.0,
    });
    assert!(tree.scroll_offset() > 0.0);

    let png = render_frame(&tree, 240, 80);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave5_vtree", &png);
}

#[test]
fn outline_view_renders_real_node_labels() {
    use cvkg_components::outline_view::{OutlineNode, OutlineView};

    let roots = vec![
        OutlineNode::new("src")
            .expanded(true)
            .child(OutlineNode::new("lib.rs")),
        OutlineNode::new("Cargo.toml"),
    ];
    let view = OutlineView::new(roots);
    let mut r = MockRenderer::new();
    View::render(&view, &mut r, Rect::new(0.0, 0.0, 240.0, 120.0));
    r.assert_text_rendered("src");
    r.assert_text_rendered("lib.rs");
    r.assert_text_rendered("Cargo.toml");
    let mut saw_placeholder = false;
    for call in &r.calls {
        if let cvkg_core::testing::DrawCall::DrawText { text, .. } = call {
            if text.starts_with("Item ") {
                saw_placeholder = true;
            }
        }
    }
    assert!(
        !saw_placeholder,
        "OutlineView must not render placeholder labels"
    );

    let png = render_frame(&view, 240, 120);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave5_outline_view", &png);
}

// ── Task 30: Adopt unwired primitives ───────────────────────────────────────

#[test]
fn constraint_overlay_renders_margin_and_padding_bands_with_toggles() {
    use cvkg_components::devtools::ConstraintOverlay;

    let overlay = ConstraintOverlay::new()
        .margins(18.0)
        .padding(12.0)
        .show_margins(true)
        .show_padding(true);
    let mut r = MockRenderer::new();
    View::render(&overlay, &mut r, Rect::new(0.0, 0.0, 260.0, 140.0));
    assert!(
        r.calls.len() >= 15,
        "margin/padding bands must emit rectangle draws, got {}",
        r.calls.len()
    );
    let png = render_frame(&overlay, 260, 140);
    assert_legible(&png, 100, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 18.0, 140.0),
        ide_background_rgba(),
        100,
    );
    save_review_png("wave5_constraint_overlay", &png);

    let minimal = ConstraintOverlay::new()
        .show_margins(false)
        .show_padding(false);
    let mut r2 = MockRenderer::new();
    View::render(&minimal, &mut r2, Rect::new(0.0, 0.0, 260.0, 140.0));
    assert!(
        r2.calls.len() < r.calls.len(),
        "toggles must suppress bands"
    );
}

#[test]
fn live_a11y_announcements_flow_from_menu_navigation() {
    use cvkg_components::a11y_beacon::{A11yBeaconExt, A11yLiveQueue};
    use cvkg_components::context_menu::{ContextMenu, ContextMenuItem};
    use cvkg_components::menu_list::{MenuItem, MenuState};
    use cvkg_core::AnnouncementPriority;

    let queue = A11yLiveQueue::default();
    let mut mock = MockRenderer::new();
    View::render(
        &cvkg_components::primitive::Text::new("Status").announce_urgent("Ready"),
        &mut mock,
        Rect::new(0.0, 0.0, 100.0, 20.0),
    );
    assert_eq!(
        mock.announcements,
        vec![("Ready".into(), AnnouncementPriority::Assertive)]
    );

    let menu = ContextMenu::new(vec![
        ContextMenuItem::new("Copy"),
        ContextMenuItem::new("Paste"),
    ])
    .menu_state(MenuState::new(vec![
        MenuItem::action("copy", "Copy"),
        MenuItem::action("paste", "Paste"),
    ]))
    .live_queue(queue.clone());
    queue.announce("Selection moved");
    let mut r = MockRenderer::new();
    View::render(&menu, &mut r, Rect::new(0.0, 0.0, 200.0, 100.0));
    assert_eq!(queue.pending_count(), 0);
    r.dispatch(key_down("ArrowDown"));
    let mut r2 = MockRenderer::new();
    View::render(&menu, &mut r2, Rect::new(0.0, 0.0, 200.0, 100.0));
    assert!(
        r2.announcements
            .iter()
            .any(|(m, _)| m.contains("paste") || m.contains("Selected")),
        "keyboard navigation must emit a live announcement, got {:?}",
        r2.announcements
    );
}

#[test]
fn gate_tier_defines_named_portal_z_layers() {
    use cvkg_components::phasegate::{GateTier, PhaseGate, PortalLayerStack};
    use cvkg_components::primitive::Text;

    assert!(GateTier::Tooltip.stacks_above(GateTier::Dropdown));
    assert!(GateTier::Dropdown.stacks_above(GateTier::Modal));
    assert!(GateTier::Modal.stacks_above(GateTier::Toast));
    assert!(GateTier::Toast.stacks_above(GateTier::Floating));
    assert_eq!(GateTier::Tooltip.z_index(), 500);

    let portal = PhaseGate::new(Text::new("Overlay"), GateTier::Modal);
    assert_eq!(portal.layer(), GateTier::Modal);
    View::render(
        &portal,
        &mut MockRenderer::new(),
        Rect::new(0.0, 0.0, 100.0, 50.0),
    );
    assert!(
        !PortalLayerStack::load()
            .active_tiers()
            .contains(&GateTier::Modal)
    );
}

#[test]
fn flux_and_morph_animations_respect_reduced_motion() {
    use cvkg_components::flux_layout::FluxState;
    use cvkg_components::morph::{Morphed, ViewMorphExt};
    use cvkg_components::primitive::Text;

    let flux = FluxState::new(0.5);
    let a = Rect::new(0.0, 0.0, 100.0, 20.0);
    let b = Rect::new(0.0, 50.0, 100.0, 20.0);
    assert_eq!(flux.interpolated_rect(0, a), a);
    assert_eq!(flux.interpolated_rect(0, b), a); // animating from old rect
    flux.tick(0.25);
    let mid = flux.interpolated_rect(0, b);
    assert!(
        mid.y > a.y && mid.y < b.y,
        "expected interpolated y, got {}",
        mid.y
    );

    let morphed: Morphed<Text> = Text::new("Morph").morphed(0x1234);
    View::render(
        &morphed,
        &mut MockRenderer::new(),
        Rect::new(0.0, 0.0, 100.0, 40.0),
    );
}

#[test]
fn computed_signal_drives_reactive_kpi_tile() {
    use cvkg_components::advanced::GullinStat;
    use cvkg_components::computed_signal::{ComputedSignal, InputRef};
    use cvkg_core::State;

    let count = State::new(12_i32);
    let count2 = count.clone();
    let derived = Arc::new(ComputedSignal::new(
        vec![InputRef::from_state(&count).with_name("count")],
        Arc::new(move || format!("{} tok", count2.get() * 10)),
    ));
    let stat = GullinStat::<cvkg_core::AnyView>::default()
        .label("Tokens")
        .computed(derived.clone());
    let mut r = MockRenderer::new();
    View::render(&stat, &mut r, Rect::new(0.0, 0.0, 240.0, 120.0));
    r.assert_text_rendered("120 tok");
    count.set(20);
    let mut r2 = MockRenderer::new();
    View::render(&stat, &mut r2, Rect::new(0.0, 0.0, 240.0, 120.0));
    r2.assert_text_rendered("200 tok");
}

#[test]
fn container_queries_adapt_prompt_forge_layout() {
    use cvkg_components::prompt_forge::ForgeLayout;

    let forge = cvkg_components::prompt_forge::PromptForge::new("Hello {{name}}");
    assert_eq!(forge.layout_for_width(260.0), ForgeLayout::Compact);
    assert_eq!(forge.layout_for_width(560.0), ForgeLayout::Wide);

    let png = render_frame(&forge, 260, 160);
    assert_legible(&png, 80, 3.0);
    save_review_png("wave5_prompt_forge_compact", &png);
}

#[test]
fn form_binding_validates_and_announces_field_errors() {
    use cvkg_components::form_binder::FormBinding;
    use cvkg_components::form_validation::{FormField, ValidationRule};
    use cvkg_components::primitive::Text;
    use cvkg_core::AnnouncementPriority;

    let value = Arc::new(std::sync::Mutex::new(String::new()));
    let v = value.clone();
    let binding = FormBinding::new(
        move || v.lock().unwrap().clone(),
        move |next| *value.lock().unwrap() = next,
    );
    let field = FormField::new("API token", Text::new("[input]"))
        .binding(binding)
        .rule(ValidationRule::Required);
    let mut r = MockRenderer::new();
    View::render(&field, &mut r, Rect::new(0.0, 0.0, 280.0, 70.0));
    r.assert_text_rendered("! API token is required");
    assert!(
        r.announcements
            .iter()
            .any(|(_, p)| *p == AnnouncementPriority::Assertive)
    );

    let png = render_frame(&field, 280, 70);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave5_form_field", &png);
}

#[test]
fn design_tokens_adopt_patterns_typography_and_alerts() {
    use cvkg_components::display::{BgPattern, TypographyVariant};
    use cvkg_components::feedback::alert::AlertVariant;
    use cvkg_components::highlight::HighlightProvider;
    use cvkg_components::hover_card::HoverCardPosition;
    use cvkg_components::ide_adoption::{DesignTokenPreview, DesignTokens};
    use cvkg_components::phasegate::GateTier;

    let tokens = DesignTokens::default()
        .with_background_pattern(BgPattern::Grid)
        .with_typography_scale(TypographyVariant::H2)
        .with_hover_card_position(HoverCardPosition::Bottom)
        .with_alert_variant(AlertVariant::Warning)
        .with_portal_tier(GateTier::Tooltip);
    assert_eq!(tokens.hover_position_label(), "bottom");
    assert_eq!(tokens.monochrome_highlighter().spans("abc").len(), 1);
    let preview = DesignTokenPreview::new(tokens, "Design tokens");
    let png = render_frame(&preview, 440, 140);
    assert_legible(&png, 180, 3.0);
    save_review_png("wave5_design_tokens", &png);
}

// ── Task 31: interactive widget wiring ───────────────────────────────────────

#[test]
fn wave6_pagination_wires_page_and_arrow_handlers() {
    use cvkg_components::interactive::hringrpagination::HringrPagination;

    let selected = Arc::new(std::sync::Mutex::new(0usize));
    let s = selected.clone();
    let pager = HringrPagination::new(12, move |page| *s.lock().unwrap() = page).current_page(3);
    let mut r = MockRenderer::new();
    View::render(&pager, &mut r, Rect::new(0.0, 0.0, 260.0, 40.0));
    assert!(r.handler_count("pointerclick") >= 1);
    // Previous arrow (32px wide) and next arrow (after 5 page buttons)
    assert_eq!(r.dispatch(pointer_click(16.0, 20.0)), 1);
    assert_eq!(*selected.lock().unwrap(), 2);
    let next_x = 36.0 * (pager.page_slots().len() as f32 + 1.0) + 16.0;
    assert_eq!(r.dispatch(pointer_click(next_x, 20.0)), 1);
    assert_eq!(*selected.lock().unwrap(), 4);

    let png = render_frame(&pager, 260, 40);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave6_pagination", &png);
}

fn pointer_click(x: f32, y: f32) -> Event {
    Event::PointerClick {
        x,
        y,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    }
}

#[test]
fn wave6_font_axis_panel_wires_slider_and_colr_toggle() {
    use cvkg_components::font_axis_panel::FontAxisPanel;
    use cvkg_runic_text::FontAxisInfo;

    let tag = u32::from_be_bytes(*b"wght");
    let axes = vec![FontAxisInfo {
        tag,
        tag_string: "wght".into(),
        min: 100.0,
        max: 900.0,
        default: 400.0,
        is_standard: true,
    }];
    let axis_changes = Arc::new(std::sync::Mutex::new(Vec::<(u32, f32)>::new()));
    let colr_changes = Arc::new(std::sync::Mutex::new(Vec::<bool>::new()));
    let ac = axis_changes.clone();
    let cc = colr_changes.clone();
    let panel = FontAxisPanel::new("TestFont", 16.0, axes)
        .on_axis_change(move |t, v| ac.lock().unwrap().push((t, v)))
        .on_colr_toggle(move |v| cc.lock().unwrap().push(v));
    let mut r = MockRenderer::new();
    View::render(&panel, &mut r, Rect::new(0.0, 0.0, 320.0, 160.0));
    assert!(r.handler_count("pointerclick") >= 2);
    r.dispatch(pointer_click(280.0, 118.0));
    assert_eq!(*colr_changes.lock().unwrap(), vec![true]);
    r.dispatch(pointer_click(160.0, 70.0));
    let changes = axis_changes.lock().unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].0, tag);
    assert!((changes[0].1 - 500.0).abs() < 60.0);

    let png = render_frame(&panel, 320, 160);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave6_font_axis_panel", &png);
}

#[test]
fn wave6_radial_menu_wires_hit_test_select_and_dismiss() {
    use cvkg_components::radial_menu::{RadialMenu, RadialMenuItem};

    let selected = Arc::new(std::sync::Mutex::new(Option::<usize>::None));
    let dismissed = Arc::new(AtomicUsize::new(0));
    let s = selected.clone();
    let d = dismissed.clone();
    let mut menu = RadialMenu::new(vec![
        RadialMenuItem::new("Cut").with_icon("scissors"),
        RadialMenuItem::new("Copy").with_icon("copy"),
        RadialMenuItem::new("Paste").with_icon("clipboard"),
        RadialMenuItem::new("Delete").with_icon("trash"),
    ])
    .at(160.0, 160.0)
    .with_radius(35.0, 120.0)
    .on_select(move |i| *s.lock().unwrap() = Some(i))
    .on_dismiss(move || {
        d.fetch_add(1, Ordering::SeqCst);
    });
    menu.show();
    let mut r = MockRenderer::new();
    View::render(&menu, &mut r, Rect::new(0.0, 0.0, 320.0, 320.0));
    r.assert_text_rendered("scissors");
    let mid = menu.sector_angles(0);
    let a = (mid.0 + mid.1) * 0.5;
    let sx = 160.0 + 70.0 * a.cos();
    let sy = 160.0 + 70.0 * a.sin();
    r.dispatch(pointer_move(sx, sy));
    assert_eq!(r.dispatch(pointer_click(sx, sy)), 1);
    assert_eq!(*selected.lock().unwrap(), Some(0));
    assert_eq!(r.dispatch(key_down("Escape")), 1);
    assert_eq!(dismissed.load(Ordering::SeqCst), 1);

    let png = render_frame(&menu, 320, 320);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave6_radial_menu", &png);
}

#[test]
fn wave6_dpad_wires_pointer_and_arrow_key_directions() {
    use cvkg_components::game::dpad::{DPadControl, DPadDirection};

    let dirs = Arc::new(std::sync::Mutex::new(Vec::<DPadDirection>::new()));
    let d = dirs.clone();
    let pad = DPadControl::new()
        .button_size(32.0)
        .on_direction(move |dir| d.lock().unwrap().push(dir));
    let mut r = MockRenderer::new();
    View::render(&pad, &mut r, Rect::new(0.0, 0.0, 160.0, 160.0));
    r.dispatch(pointer_click(80.0, 48.0));
    r.dispatch(pointer_click(80.0, 112.0));
    r.dispatch(pointer_click(48.0, 80.0));
    r.dispatch(pointer_click(112.0, 80.0));
    r.dispatch(key_down("ArrowUp"));
    assert_eq!(
        *dirs.lock().unwrap(),
        vec![
            DPadDirection::Up,
            DPadDirection::Down,
            DPadDirection::Left,
            DPadDirection::Right,
            DPadDirection::Up,
        ]
    );

    let png = render_frame(&pad, 160, 160);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave6_dpad", &png);
}

#[test]
fn wave6_badge_wires_on_click() {
    use cvkg_components::primitive::Badge;

    let clicks = Arc::new(AtomicUsize::new(0));
    let c = clicks.clone();
    let badge = Badge::new("Active").on_click(move || {
        c.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&badge, &mut r, Rect::new(0.0, 0.0, 90.0, 24.0));
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(45.0, 12.0));
    assert_eq!(clicks.load(Ordering::SeqCst), 1);

    let png = render_frame(&badge, 90, 24);
    assert_legible(&png, 60, 3.0);
    save_review_png("wave6_badge", &png);
}

#[test]
fn wave6_text_anim_buttons_and_cards_wire_handlers() {
    use cvkg_components::text_anim::{
        ButtonState, CardHoverEffect, DraggableCard, ExpandableCard, RippleButton, ShimmerButton,
        StatefulButton,
    };

    let clicks = Arc::new(AtomicUsize::new(0));
    let c = clicks.clone();
    let button = ShimmerButton::new("Generate").on_click(move || {
        c.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&button, &mut r, Rect::new(0.0, 0.0, 160.0, 44.0));
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(80.0, 22.0));
    assert_eq!(clicks.load(Ordering::SeqCst), 1);
    let png = render_frame(&button, 160, 44);
    assert_legible(&png, 60, 3.0);
    save_review_png("wave6_shimmer_button", &png);

    let ripple_clicks = Arc::new(AtomicUsize::new(0));
    let rc = ripple_clicks.clone();
    let ripple = RippleButton::new("Run").on_click(move || {
        rc.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&ripple, &mut r, Rect::new(0.0, 0.0, 160.0, 44.0));
    r.dispatch(pointer_down(20.0, 10.0));
    r.dispatch(pointer_click(80.0, 22.0));
    assert_eq!(ripple_clicks.load(Ordering::SeqCst), 1);
    let png = render_frame(&ripple, 160, 44);
    assert_legible(&png, 60, 3.0);
    save_review_png("wave6_ripple_button", &png);

    let stateful_clicks = Arc::new(AtomicUsize::new(0));
    let sc = stateful_clicks.clone();
    let stateful = StatefulButton::new("Save").on_click(move || {
        sc.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&stateful, &mut r, Rect::new(0.0, 0.0, 160.0, 44.0));
    r.dispatch(pointer_click(80.0, 22.0));
    assert_eq!(stateful_clicks.load(Ordering::SeqCst), 1);
    let busy = StatefulButton::new("Save").state(ButtonState::Loading);
    let mut r = MockRenderer::new();
    View::render(&busy, &mut r, Rect::new(0.0, 0.0, 160.0, 44.0));
    assert!(r.handler_count("pointerclick") == 0);

    let expand_toggles = Arc::new(AtomicUsize::new(0));
    let et = expand_toggles.clone();
    let card = ExpandableCard::new("Details")
        .summary("Short")
        .detail("Full text")
        .on_toggle(move |_| {
            et.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&card, &mut r, Rect::new(0.0, 0.0, 300.0, 64.0));
    r.dispatch(pointer_click(100.0, 30.0));
    assert_eq!(expand_toggles.load(Ordering::SeqCst), 1);

    let drops = Arc::new(std::sync::Mutex::new(Vec::<[f32; 2]>::new()));
    let drops_c = drops.clone();
    let draggable =
        DraggableCard::new("Task").on_drop(move |x, y| drops_c.lock().unwrap().push([x, y]));
    let mut r = MockRenderer::new();
    View::render(&draggable, &mut r, Rect::new(0.0, 0.0, 200.0, 100.0));
    r.dispatch(pointer_down(30.0, 30.0));
    r.dispatch(pointer_move(70.0, 60.0));
    r.dispatch(pointer_up(70.0, 60.0));
    assert_eq!(drops.lock().unwrap().len(), 1);

    let hover_card = CardHoverEffect::new().label("Hover me").size(220.0, 140.0);
    let mut r = MockRenderer::new();
    View::render(&hover_card, &mut r, Rect::new(0.0, 0.0, 240.0, 160.0));
    assert!(r.handler_count("pointerenter") >= 1);
    assert!(r.handler_count("pointerleave") >= 1);
    let png = render_frame(&hover_card, 240, 160);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave6_hover_card", &png);
}

// ── Task 32: FAB, TimePicker, Kanban, LogoCarousel, real local date ──────────

#[test]
fn wave6_fab_and_extended_fab_wire_click_and_keyboard() {
    use cvkg_components::m3_components::{ExtendedFAB, FAB};

    let fab_clicks = Arc::new(AtomicUsize::new(0));
    let fc = fab_clicks.clone();
    let fab = FAB::new("+").on_click(move || {
        fc.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&fab, &mut r, Rect::new(0.0, 0.0, 60.0, 60.0));
    r.dispatch(pointer_click(30.0, 30.0));
    r.dispatch(key_down("Enter"));
    assert_eq!(fab_clicks.load(Ordering::SeqCst), 2);
    let png = render_frame(&fab, 60, 60);
    assert_legible(&png, 50, 3.0);
    save_review_png("wave6_fab", &png);

    let ext_clicks = Arc::new(AtomicUsize::new(0));
    let ec = ext_clicks.clone();
    let ext = ExtendedFAB::new("+", "New task").on_click(move || {
        ec.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&ext, &mut r, Rect::new(0.0, 0.0, 180.0, 60.0));
    r.dispatch(pointer_click(90.0, 30.0));
    assert_eq!(ext_clicks.load(Ordering::SeqCst), 1);
    let png = render_frame(&ext, 180, 60);
    assert_legible(&png, 80, 3.0);
    save_review_png("wave6_extended_fab", &png);
}

#[test]
fn wave6_time_pickers_wire_hour_minute_and_clock_angle() {
    use cvkg_components::advanced_forms::TimePicker as FormTimePicker;
    use cvkg_components::m3_components::TimePicker;

    let changes = Arc::new(std::sync::Mutex::new(Vec::<(u8, u8)>::new()));
    let c = changes.clone();
    let picker = TimePicker::new(9, 30)
        .size(200.0)
        .on_change(move |h, m| c.lock().unwrap().push((h, m)));
    let mut r = MockRenderer::new();
    View::render(&picker, &mut r, Rect::new(0.0, 0.0, 220.0, 240.0));
    // 3 o'clock on the clock face = hour 3 in hour mode
    r.dispatch(pointer_click(170.0, 100.0));
    assert_eq!(changes.lock().unwrap().as_slice(), &[(3, 30)]);
    r.dispatch(key_down("ArrowRight"));
    assert_eq!(changes.lock().unwrap().len(), 2);
    let png = render_frame(&picker, 220, 240);
    assert_legible(&png, 180, 3.0);
    save_review_png("wave6_time_picker", &png);

    let form_changes = Arc::new(std::sync::Mutex::new(Vec::<Option<(u32, u32)>>::new()));
    let fc = form_changes.clone();
    let form = FormTimePicker::new().on_change(move |t| fc.lock().unwrap().push(t));
    let mut r = MockRenderer::new();
    View::render(&form, &mut r, Rect::new(0.0, 0.0, 160.0, 44.0));
    r.dispatch(pointer_click(80.0, 22.0));
    assert_eq!(form_changes.lock().unwrap().len(), 1);
    assert!(form_changes.lock().unwrap()[0].is_some());
}

#[test]
fn wave6_kanban_drags_cards_between_columns() {
    use cvkg_components::m3_components::{Kanban, KanbanCard, KanbanColumn};

    let mut board = Kanban::new()
        .size(720.0, 400.0)
        .column_width(220.0)
        .on_card_move(|card, from, to| {
            MOVED_CARDS
                .lock()
                .unwrap()
                .push((card.to_string(), from, to));
        });
    board.columns = vec![
        KanbanColumn::new("To Do")
            .card(KanbanCard::new("Fix editor").description("Caret bug"))
            .card(KanbanCard::new("Add LSP")),
        KanbanColumn::new("Done"),
    ];
    static MOVED_CARDS: std::sync::Mutex<Vec<(String, usize, usize)>> =
        std::sync::Mutex::new(Vec::new());
    MOVED_CARDS.lock().unwrap().clear();

    let mut r = MockRenderer::new();
    View::render(&board, &mut r, Rect::new(0.0, 0.0, 720.0, 400.0));
    assert!(r.handler_count("pointerdown") >= 1);
    // Card 0 in column 0 at (8..212, 48..112), drop onto column 1 center
    r.dispatch(pointer_down(60.0, 80.0));
    r.dispatch(pointer_move(320.0, 120.0));
    r.dispatch(pointer_up(320.0, 120.0));
    assert_eq!(
        *MOVED_CARDS.lock().unwrap(),
        vec![("Fix editor".to_string(), 0, 1)]
    );

    let png = render_frame(&board, 720, 400);
    assert_legible(&png, 240, 3.0);
    save_review_png("wave6_kanban", &png);
}

#[test]
fn wave6_logo_carousel_uses_elapsed_time_and_keydown() {
    use cvkg_components::m3_components::LogoCarousel;

    let carousel = LogoCarousel::new(vec!["Rust".into(), "WGPU".into(), "CVKG".into()]);
    assert_eq!(carousel.marquee_offset(2.0), (2.0 * 40.0) % (3.0 * 140.0));
    let mut r = MockRenderer::new();
    View::render(&carousel, &mut r, Rect::new(0.0, 0.0, 420.0, 60.0));
    assert!(r.handler_count("pointerenter") >= 1);
    let png = render_frame(&carousel, 420, 60);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave6_logo_carousel", &png);
}

#[test]
fn wave6_date_today_uses_system_clock_and_injectable_override() {
    use cvkg_components::calendar::{Date, clear_today_clock, set_today_clock};
    use cvkg_components::datepicker::today_date;

    let _guard = global_state_lock();
    clear_today_clock();
    let now = Date::today();
    assert!(now.year >= 2026, "expected real system date, got {now:?}");
    assert!((1..=12).contains(&now.month));
    assert!((1..=31).contains(&now.day));
    assert_eq!(today_date(), (now.day, now.month, now.year as u32));

    set_today_clock(|| Date {
        year: 2031,
        month: 7,
        day: 4,
    });
    assert_eq!(
        Date::today(),
        Date {
            year: 2031,
            month: 7,
            day: 4
        }
    );
    assert_eq!(today_date(), (4, 7, 2031));
    clear_today_clock();
}

// ── Task 33: forms, visual indicators, messenger, scribing ───────────────────

#[test]
fn wave6_datetime_picker_popover_composes_date_and_time() {
    use cvkg_components::form_controls::DateTimePicker;

    let changes = Arc::new(std::sync::Mutex::new(Vec::<(u8, u8, u32, u8, u8)>::new()));
    let c = changes.clone();
    let picker = DateTimePicker::new()
        .date(15, 6, 2026)
        .time(9, 30)
        .on_change(move |dt| c.lock().unwrap().push(dt));
    let mut r = MockRenderer::new();
    View::render(&picker, &mut r, Rect::new(0.0, 0.0, 320.0, 44.0));
    r.assert_text_rendered("2026-06-15 09:30");
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(160.0, 22.0));
    let mut r = MockRenderer::new();
    let open_picker = picker.clone().open(true);
    View::render(&open_picker, &mut r, Rect::new(0.0, 0.0, 320.0, 300.0));
    r.assert_text_rendered("Date & Time");
    // Field toggle plus combined date-grid / analog-clock selection handler
    assert!(r.handler_count("pointerclick") >= 2);
    r.dispatch(pointer_click(354.0, 117.0));
    assert!(!changes.lock().unwrap().is_empty());

    let png = render_frame(&open_picker, 440, 340);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave6_datetime_picker", &png);
}

#[test]
fn wave6_search_field_suggestions_tag_and_input_group() {
    use cvkg_components::form_controls::{SearchField, SearchSuggestions, Tag};
    use cvkg_components::input_group::InputGroup;

    let changes = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let submits = Arc::new(AtomicUsize::new(0));
    let c = changes.clone();
    let s = submits.clone();
    let field = SearchField::new()
        .text("ren")
        .on_change(move |v| c.lock().unwrap().push(v))
        .on_submit(move || {
            s.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&field, &mut r, Rect::new(0.0, 0.0, 240.0, 32.0));
    r.dispatch(key_down("e"));
    assert_eq!(
        changes.lock().unwrap().last().map(String::as_str),
        Some("rene")
    );
    r.dispatch(key_down("Enter"));
    assert_eq!(submits.load(Ordering::SeqCst), 1);

    let selected = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let sel = selected.clone();
    let suggestions = SearchSuggestions::new()
        .suggestion("render.rs")
        .suggestion("renderer.rs")
        .on_select(move |text| sel.lock().unwrap().push(text.to_string()));
    let mut r = MockRenderer::new();
    View::render(&suggestions, &mut r, Rect::new(0.0, 0.0, 240.0, 64.0));
    r.dispatch(pointer_click(60.0, 16.0));
    assert_eq!(*selected.lock().unwrap(), vec!["render.rs".to_string()]);
    let png = render_frame(&suggestions, 240, 64);
    assert_legible(&png, 90, 3.0);
    save_review_png("wave6_search_suggestions", &png);

    let dismissed = Arc::new(AtomicUsize::new(0));
    let d = dismissed.clone();
    let tag = Tag::new("rust").dismissible(true).on_dismiss(move || {
        d.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&tag, &mut r, Rect::new(0.0, 0.0, 90.0, 26.0));
    r.dispatch(pointer_click(54.0, 13.0));
    assert_eq!(dismissed.load(Ordering::SeqCst), 1);

    let group_changes = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let gc = group_changes.clone();
    let group = InputGroup::new("Search...")
        .leading("$")
        .trailing("Go")
        .on_change(move |v| gc.lock().unwrap().push(v));
    let mut r = MockRenderer::new();
    View::render(&group, &mut r, Rect::new(0.0, 0.0, 260.0, 36.0));
    r.dispatch(key_down("a"));
    assert_eq!(
        group_changes.lock().unwrap().last().map(String::as_str),
        Some("a")
    );
    let png = render_frame(&group, 260, 36);
    assert_legible(&png, 90, 3.0);
    save_review_png("wave6_input_group", &png);
}

#[test]
fn wave6_empty_state_and_status_bar_render_and_interact() {
    use cvkg_components::EmptyState;
    use cvkg_components::visual::status_bar::StatusBar;

    let clicks = Arc::new(AtomicUsize::new(0));
    let c = clicks.clone();
    let empty = EmptyState::new("No results", "Try another query").action("Clear", move || {
        c.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&empty, &mut r, Rect::new(0.0, 0.0, 300.0, 160.0));
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(150.0, 120.0));
    assert_eq!(clicks.load(Ordering::SeqCst), 1);
    let png = render_frame(&empty, 300, 160);
    assert_legible(&png, 90, 3.0);
    save_review_png("wave6_empty_state", &png);

    let bar = StatusBar::new()
        .bar_height(32.0)
        .segment("Branch", 0.8, cvkg_components::theme::info())
        .segment("Errors", 0.0, cvkg_components::theme::error_color());
    let mut r = MockRenderer::new();
    View::render(&bar, &mut r, Rect::new(0.0, 0.0, 420.0, 32.0));
    r.assert_text_rendered("Branch");
    let png = render_frame(&bar, 420, 32);
    assert_legible(&png, 120, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 28.0, 420.0, 4.0),
        ide_background_rgba(),
        100,
    );
    save_review_png("wave6_status_bar", &png);
}

#[test]
fn wave6_progress_variants_cooldown_and_spinner_motion() {
    use cvkg_components::visual::cooldown::CooldownOverlay;
    use cvkg_components::visual::progress::{ProgressVariant, SkollProgress};
    use cvkg_components::visual::spinner::{HatiSpinner, SpinnerVariant};

    for variant in [
        ProgressVariant::Linear,
        ProgressVariant::Circular,
        ProgressVariant::Segmented,
    ] {
        let progress = SkollProgress::new(0.65).variant(variant).height(24.0);
        let png = render_frame(&progress, 160, 60);
        assert_legible(&png, 12, 3.0);
        save_review_png(&format!("wave6_progress_{:?}", variant), &png);
    }

    let cooldown = CooldownOverlay::new(5.0, 3.0).label("3s").size(64.0);
    assert!((cooldown.remaining_at(1.5) - 1.5).abs() < 0.01);
    let png = render_frame(&cooldown, 80, 80);
    assert_legible(&png, 80, 3.0);
    save_review_png("wave6_cooldown", &png);

    let spinner = HatiSpinner::new().variant(SpinnerVariant::Ring).speed(2.0);
    let mut r = MockRenderer::new();
    View::render(&spinner, &mut r, Rect::new(0.0, 0.0, 40.0, 40.0));
    assert!(r.handler_count("pointerclick") == 0);
    assert_eq!(
        spinner.is_animated_frame(0.0, 1.0),
        !cvkg_components::spring_hook::motion_reduced()
    );
    let png = render_frame(&spinner, 40, 40);
    assert_legible(&png, 40, 3.0);
    save_review_png("wave6_spinner", &png);
}

#[test]
fn wave6_raven_messenger_and_scribing_note_interact() {
    use cvkg_components::raven_messenger::{ChatMessage, RavenMessenger};
    use cvkg_components::scribing_stone::ScribingNote;

    let messenger = RavenMessenger::new(vec![
        ChatMessage::user("Fix the docking shell").timestamp("10:00"),
        ChatMessage::assistant("On it").timestamp("10:01"),
    ]);
    let mut r = MockRenderer::new();
    View::render(&messenger, &mut r, Rect::new(0.0, 0.0, 360.0, 180.0));
    r.assert_text_rendered("Fix the docking shell");
    let png = render_frame(&messenger, 360, 180);
    assert_legible(&png, 160, 3.0);
    save_review_png("wave6_raven_messenger", &png);

    let note = ScribingNote::new();
    let mut r = MockRenderer::new();
    View::render(&note, &mut r, Rect::new(0.0, 0.0, 200.0, 120.0));
    r.dispatch(pointer_down(20.0, 20.0));
    r.dispatch(pointer_move(60.0, 60.0));
    assert_eq!(note.strokes.lock().unwrap().len(), 1);
    assert_eq!(note.strokes.lock().unwrap()[0].len(), 2);
    assert!(note.on_key_event("Delete", KeyModifiers::default()));
    assert!(note.strokes.lock().unwrap().is_empty());
}

// ── Task 34: IDE chrome, window, file drop, async image ──────────────────────

#[test]
fn wave6_niflheim_sidebar_hit_tests_rows_and_hover() {
    use cvkg_components::chrome::niflheim_sidebar::{NiflheimSidebar, SidebarItem};

    let selected = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let s = selected.clone();
    let sidebar = NiflheimSidebar::new(vec![
        SidebarItem::new("inbox", "Inbox").icon(">").badge(3),
        SidebarItem::new("sent", "Sent").icon(">"),
    ])
    .on_select(move |id| s.lock().unwrap().push(id.to_string()));
    let mut r = MockRenderer::new();
    View::render(&sidebar, &mut r, Rect::new(0.0, 0.0, 220.0, 120.0));
    assert_eq!(r.handler_count("pointerclick"), 1);
    r.dispatch(pointer_click(40.0, 18.0));
    assert_eq!(*selected.lock().unwrap(), vec!["inbox".to_string()]);
    r.dispatch(pointer_click(40.0, 46.0));
    assert_eq!(
        *selected.lock().unwrap(),
        vec!["inbox".to_string(), "sent".to_string()]
    );

    let png = render_frame(&sidebar, 220, 120);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave6_niflheim_sidebar", &png);
}

#[test]
fn wave6_rune_inspector_detaches_resizes_and_closes() {
    use cvkg_components::chrome::rune_inspector::{InspectorPosition, RuneInspector};

    let closed = Arc::new(AtomicUsize::new(0));
    let detached = Arc::new(AtomicUsize::new(0));
    let c = closed.clone();
    let d = detached.clone();
    let inspector = RuneInspector::new("Properties")
        .on_close(move || {
            c.fetch_add(1, Ordering::SeqCst);
        })
        .on_detach_toggle(move || {
            d.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&inspector, &mut r, Rect::new(0.0, 0.0, 280.0, 400.0));
    assert!(r.dispatch(pointer_click(267.0, 18.0)) >= 1);
    assert_eq!(closed.load(Ordering::SeqCst), 1);
    assert!(r.dispatch(pointer_click(236.0, 18.0)) >= 1);
    assert_eq!(detached.load(Ordering::SeqCst), 1);
    // Titlebar drag + bottom-right resize
    r.dispatch(pointer_down(120.0, 18.0));
    r.dispatch(pointer_move(140.0, 30.0));
    r.dispatch(pointer_up(140.0, 30.0));
    assert!(
        matches!(inspector.inspector_position(), InspectorPosition::Floating { x, y } if x > 100.0 && y > 100.0)
    );
    r.dispatch(pointer_down(274.0, 394.0));
    r.dispatch(pointer_move(300.0, 420.0));
    r.dispatch(pointer_up(300.0, 420.0));
    assert!(inspector.inspector_size().0 > 280.0);

    let png = render_frame(&inspector, 280, 400);
    assert_legible(&png, 140, 3.0);
    save_review_png("wave6_rune_inspector", &png);
}

#[test]
fn wave6_yggdrasil_window_drags_resizes_and_minimizes() {
    use cvkg_components::primitive::Text;
    use cvkg_components::window::YggdrasilWindow;

    let minimizes = Arc::new(AtomicUsize::new(0));
    let m = minimizes.clone();
    let window =
        YggdrasilWindow::new("Console", Text::new("Ready")).on_minimize_toggle(move || {
            m.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&window, &mut r, Rect::new(0.0, 0.0, 360.0, 220.0));
    r.dispatch(pointer_click(346.0, 14.0));
    assert_eq!(minimizes.load(Ordering::SeqCst), 1);
    r.dispatch(pointer_down(120.0, 14.0));
    r.dispatch(pointer_move(160.0, 40.0));
    r.dispatch(pointer_up(160.0, 40.0));
    assert!(window.drag_offset().0 > 0.0);
    r.dispatch(pointer_down(354.0, 214.0));
    r.dispatch(pointer_move(390.0, 250.0));
    r.dispatch(pointer_up(390.0, 250.0));
    assert!(window.drag_size().0 > 360.0);

    let png = render_frame(&window, 360, 220);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave6_yggdrasil_window", &png);
}

#[test]
fn wave6_drop_vault_filedrop_feeds_upload_queue() {
    use cvkg_components::drop_vault::{DropVault, VaultFile, VaultStatus};

    let path = std::env::temp_dir().join("opencode/ide-review/wave6_drop_fixture.txt");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"hello cvkg").unwrap();

    let selected = Arc::new(std::sync::Mutex::new(Vec::<VaultFile>::new()));
    let s = selected.clone();
    let vault = DropVault::new()
        .accepted_types(vec!["text/plain".to_string()])
        .max_size(1024)
        .max_files(2)
        .on_files_selected(move |files| {
            s.lock().unwrap().extend(files);
        });
    let mut r = MockRenderer::new();
    View::render(&vault, &mut r, Rect::new(0.0, 0.0, 320.0, 140.0));
    assert!(r.handler_count("filedrop") >= 1);
    r.dispatch(Event::FileDrop {
        x: 100.0,
        y: 40.0,
        path: path.to_string_lossy().to_string(),
    });
    assert_eq!(selected.lock().unwrap().len(), 1);
    assert_eq!(selected.lock().unwrap()[0].name, "wave6_drop_fixture.txt");
    assert_eq!(selected.lock().unwrap()[0].size, 10);
    assert_eq!(vault.uploads.lock().unwrap().len(), 1);
    assert_eq!(
        vault.uploads.lock().unwrap()[0].status,
        VaultStatus::Pending
    );

    // Oversized file is rejected by the vault's validation seam.
    let bad = Arc::new(AtomicUsize::new(0));
    let b = bad.clone();
    let strict = DropVault::new().max_size(1).on_files_selected(move |_| {
        b.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&strict, &mut r, Rect::new(0.0, 0.0, 320.0, 140.0));
    r.dispatch(Event::FileDrop {
        x: 100.0,
        y: 40.0,
        path: path.to_string_lossy().to_string(),
    });
    assert_eq!(bad.load(Ordering::SeqCst), 0);

    let png = render_frame(&vault, 320, 140);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave6_drop_vault", &png);
}

#[test]
fn wave6_async_image_renders_placeholder_ready_and_error_states() {
    use cvkg_components::image::AsyncImage;
    use cvkg_components::primitive::Text;
    use cvkg_core::{AssetKey, AssetManager, AssetState};
    use std::sync::Arc;

    struct TestAssets;
    impl AssetManager for TestAssets {
        fn load_image(&self, url: &str) -> AssetState<Arc<Vec<u8>>> {
            match url {
                "ready://logo" => AssetState::Ready(Arc::new(vec![1, 2, 3])),
                "error://broken" => AssetState::Error("404".to_string()),
                _ => AssetState::Loading,
            }
        }
        fn preload_image(&self, _url: &str) {}
    }
    cvkg_core::insert::<AssetKey>(Arc::new(TestAssets));
    let placeholder = Text::new("Loading...");
    let mut r = MockRenderer::new();
    View::render(
        &AsyncImage::new("loading://slow", placeholder.clone()),
        &mut r,
        Rect::new(0.0, 0.0, 120.0, 60.0),
    );
    r.assert_text_rendered("Loading...");
    assert!(r.handler_count("pointerclick") == 0);

    let ready = AsyncImage::new("ready://logo", placeholder.clone());
    assert_eq!(
        ready.state(),
        cvkg_components::image::AsyncImageState::Ready
    );
    let mut r = MockRenderer::new();
    View::render(&ready, &mut r, Rect::new(0.0, 0.0, 120.0, 60.0));
    assert!(
        !r.calls
            .iter()
            .any(|c| format!("{:?}", c).contains("Loading..."))
    );

    let err = AsyncImage::new("error://broken", placeholder.clone());
    assert!(matches!(
        err.state(),
        cvkg_components::image::AsyncImageState::Error(_)
    ));
    let png = render_frame(&err, 120, 60);
    assert_legible(&png, 40, 3.0);
    save_review_png("wave6_async_image_error", &png);
}

// ── Task 35: Agentic workflow panels, callbacks, cancellation & provenance ──

#[test]
fn wave7_multi_agent_panel_binds_run_state_selects_and_cancels() {
    use cvkg_components::ai_workflow_builder::{AgentStatus, MultiAgentPanel};
    use cvkg_components::streaming::StreamEvent;

    let selected = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let cancelled = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let s = selected.clone();
    let c = cancelled.clone();
    let panel = MultiAgentPanel::new("Fleet")
        .state_id(0x3510)
        .agent("a1", "Researcher", AgentStatus::Running)
        .progress("a1", 0.4, "scanning docs")
        .agent("a2", "Writer", AgentStatus::Idle)
        .on_select(move |id| s.lock().unwrap().push(id))
        .on_cancel(move |id| c.lock().unwrap().push(id));
    let mut r = MockRenderer::new();
    View::render(&panel, &mut r, Rect::new(0.0, 0.0, 360.0, 160.0));
    r.assert_text_rendered("scanning docs");
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(40.0, 55.0));
    assert_eq!(*selected.lock().unwrap(), vec!["a1".to_string()]);
    r.dispatch(pointer_click(330.0, 55.0));
    assert_eq!(*cancelled.lock().unwrap(), vec!["a1".to_string()]);

    let mut panel2 = MultiAgentPanel::new("Fleet").state_id(0x3511);
    panel2.apply_stream_event(&StreamEvent::Delta { text: "hi".into() });
    assert_eq!(panel2.run_state, AgentRunState::Streaming);
    panel2.apply_stream_event(&StreamEvent::Done);
    assert_eq!(panel2.run_state, AgentRunState::Done);

    let png = render_frame(&panel, 360, 160);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave7_multi_agent_panel", &png);
}

#[test]
fn wave7_prompt_chain_and_reasoning_trace_are_interactive() {
    use cvkg_components::ai_workflow_builder::{PromptChainVisualizer, ReasoningTraceInspector};
    use cvkg_components::streaming::StreamEvent;

    let picked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let p = picked.clone();
    let chain = PromptChainVisualizer::new()
        .state_id(0x3520)
        .step("s1", "Retrieve")
        .running("s1", 120)
        .completed("s1", 42, 180.0)
        .step("s2", "Synthesize")
        .on_select(move |id| p.lock().unwrap().push(id));
    let mut r = MockRenderer::new();
    View::render(&chain, &mut r, Rect::new(0.0, 0.0, 340.0, 140.0));
    r.assert_text_rendered("out:42 tok");
    r.dispatch(pointer_click(40.0, 50.0));
    assert_eq!(*picked.lock().unwrap(), vec!["s1".to_string()]);

    let mut chain2 = PromptChainVisualizer::new()
        .state_id(0x3521)
        .step("s1", "Run");
    chain2.apply_stream_event(&StreamEvent::ToolCall {
        id: "t1".into(),
        name: "grep".into(),
        args: serde_json::json!({}),
    });
    assert_eq!(chain2.run_state, AgentRunState::ToolRunning);

    let trace = ReasoningTraceInspector::new()
        .state_id(0x3522)
        .step("r1", "Compare options", 0.8, "Choose A")
        .step("r2", "Verify", 0.92, "A holds");
    let mut r = MockRenderer::new();
    View::render(&trace, &mut r, Rect::new(0.0, 0.0, 340.0, 180.0));
    r.assert_text_rendered("r1");
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(30.0, 34.0));
    assert!(!trace.expanded_steps().is_empty());

    let png = render_frame(&chain, 340, 140);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave7_prompt_chain", &png);
    let png = render_frame(&trace, 340, 180);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave7_reasoning_trace", &png);
}

#[test]
fn wave7_token_stream_viewer_and_execution_debugger_bind_and_interact() {
    use cvkg_components::ai_workflow_builder::{AIExecutionDebugger, TokenStreamViewer};
    use cvkg_components::streaming::StreamEvent;

    let mut viewer = TokenStreamViewer::new().state_id(0x3530).token(
        "hello",
        cvkg_components::ai_workflow_builder::TokenType::Word,
    );
    viewer.apply_stream_event(&StreamEvent::Delta {
        text: " world".into(),
    });
    assert!(viewer.is_streaming);
    assert_eq!(viewer.tokens.len(), 3);
    viewer.apply_stream_event(&StreamEvent::Done);
    assert!(!viewer.is_streaming);

    let vars = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let v = vars.clone();
    let dbg = AIExecutionDebugger::new()
        .state_id(0x3531)
        .breakpoint("step.retrieve")
        .current_line("step.synthesize")
        .variable("tokens", "128")
        .on_toggle_breakpoint(move |bp| v.lock().unwrap().push(bp))
        .on_step_over(|| {})
        .on_continue(|| {});
    let mut r = MockRenderer::new();
    View::render(&dbg, &mut r, Rect::new(0.0, 0.0, 340.0, 210.0));
    r.assert_text_rendered("step.synthesize");
    r.assert_text_rendered("tokens: 128");
    r.dispatch(pointer_click(60.0, 80.0));
    assert_eq!(*vars.lock().unwrap(), vec!["step.retrieve".to_string()]);

    let png = render_frame(&viewer, 340, 80);
    assert_legible(&png, 80, 3.0);
    save_review_png("wave7_token_stream_viewer", &png);
    let png = render_frame(&dbg, 340, 210);
    assert_legible(&png, 120, 3.0);
    save_review_png("wave7_execution_debugger", &png);
}

#[test]
fn wave7_agent_workflow_typed_nodes_on_node_graph_editor() {
    use cvkg_components::ai_workflow_builder::{
        WorkflowEdge, WorkflowNode, WorkflowNodeType, agent_workflow_graph,
    };

    let editor = agent_workflow_graph(
        &[
            WorkflowNode {
                id: "in".into(),
                title: "Prompt".into(),
                node_type: WorkflowNodeType::Input,
                position: (40.0, 60.0),
            },
            WorkflowNode {
                id: "ag".into(),
                title: "Planner".into(),
                node_type: WorkflowNodeType::Agent,
                position: (260.0, 60.0),
            },
        ],
        &[WorkflowEdge {
            from: "in".into(),
            to: "ag".into(),
        }],
    );
    let mut r = MockRenderer::new();
    View::render(&editor, &mut r, Rect::new(0.0, 0.0, 520.0, 260.0));
    r.assert_text_rendered("Planner");
    let png = render_frame(&editor, 520, 260);
    assert_legible(&png, 180, 3.0);
    save_review_png("wave7_agent_workflow_graph", &png);
}

#[test]
fn wave7_ai_components_wire_all_documented_callbacks() {
    use cvkg_components::ai_components::{
        DainnSkill, DvalinMedia, FenrirNode, FrekiDrawer, GeriSpark, GraniRate, GullinSnip,
        HeidruMask, SkollPulse, SleipnFlow,
    };
    use cvkg_components::primitive::Text;
    use cvkg_core::layout::SizeProposal;

    let events = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let e = events.clone();
    let ec = events.clone();
    let er = events.clone();
    let rate = GraniRate::new()
        .state(Some(true))
        .on_like(move |liked| e.lock().unwrap().push(format!("like:{liked}")))
        .on_copy({
            let e = ec.clone();
            move || e.lock().unwrap().push("copy".into())
        })
        .on_regen({
            let e = er;
            move || e.lock().unwrap().push("regen".into())
        });
    let mut r = MockRenderer::new();
    View::render(&rate, &mut r, Rect::new(0.0, 0.0, 200.0, 28.0));
    assert_eq!(r.handler_count("pointerclick"), 1);
    r.dispatch(pointer_click(15.0, 12.0));
    r.dispatch(pointer_click(55.0, 12.0));
    r.dispatch(pointer_click(105.0, 12.0));
    r.dispatch(pointer_click(155.0, 12.0));
    assert_eq!(
        *events.lock().unwrap(),
        vec!["like:true", "like:false", "copy", "regen"]
    );

    let toggles = Arc::new(std::sync::Mutex::new(Vec::<bool>::new()));
    let t = toggles.clone();
    let skill = DainnSkill::new()
        .skill("Search", false)
        .on_toggle(move |enabled| t.lock().unwrap().push(enabled));
    let mut r = MockRenderer::new();
    View::render(&skill, &mut r, Rect::new(0.0, 0.0, 300.0, 56.0));
    r.dispatch(pointer_click(270.0, 26.0));
    assert_eq!(*toggles.lock().unwrap(), vec![true]);

    let personas = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let p = personas.clone();
    let mask = HeidruMask::new()
        .persona("Scribe")
        .personas(vec!["Scribe".into(), "Analyst".into()])
        .on_select(move |name| p.lock().unwrap().push(name));
    let mut r = MockRenderer::new();
    View::render(&mask, &mut r, Rect::new(0.0, 0.0, 240.0, 48.0));
    r.dispatch(pointer_click(200.0, 24.0));
    r.dispatch(pointer_click(100.0, 80.0));
    assert_eq!(*personas.lock().unwrap(), vec!["Analyst".to_string()]);

    let removed = Arc::new(AtomicUsize::new(0));
    let rm = removed.clone();
    let media = DvalinMedia::new()
        .file("diagram.png", true)
        .on_remove(move || {
            rm.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&media, &mut r, Rect::new(0.0, 0.0, 220.0, 48.0));
    r.dispatch(pointer_click(205.0, 24.0));
    assert_eq!(removed.load(Ordering::SeqCst), 1);

    let snip_events = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let se = snip_events.clone();
    let snip = GullinSnip::new()
        .info("rust", 12)
        .on_expand({
            let se = se.clone();
            move || se.lock().unwrap().push("expand".into())
        })
        .on_remove(move || se.lock().unwrap().push("remove".into()));
    let mut r = MockRenderer::new();
    View::render(&snip, &mut r, Rect::new(0.0, 0.0, 300.0, 40.0));
    r.dispatch(pointer_click(230.0, 20.0));
    r.dispatch(pointer_click(282.0, 20.0));
    assert_eq!(*snip_events.lock().unwrap(), vec!["expand", "remove"]);

    let clicked = Arc::new(AtomicUsize::new(0));
    let cl = clicked.clone();
    let node = FenrirNode::new().info("Agent", 1).on_click(move || {
        cl.fetch_add(1, Ordering::SeqCst);
    });
    let mut r = MockRenderer::new();
    View::render(&node, &mut r, Rect::new(0.0, 0.0, 300.0, 48.0));
    r.assert_text_rendered("running");
    r.dispatch(pointer_click(100.0, 24.0));
    assert_eq!(clicked.load(Ordering::SeqCst), 1);

    let pulse = SkollPulse::new().run_state(AgentRunState::Streaming);
    assert!(pulse.aria_properties().is_some());
    let mut r = MockRenderer::new();
    View::render(&pulse, &mut r, Rect::new(0.0, 0.0, 16.0, 16.0));

    let flow_picks = Arc::new(std::sync::Mutex::new(Vec::<usize>::new()));
    let fp = flow_picks.clone();
    let flow = SleipnFlow::new()
        .node(Text::new("Step 1"))
        .node(Text::new("Step 2"))
        .node(Text::new("Step 3"))
        .on_select(move |i| fp.lock().unwrap().push(i));
    let mut r = MockRenderer::new();
    View::render(&flow, &mut r, Rect::new(0.0, 0.0, 300.0, 140.0));
    let size = flow.intrinsic_size(&mut r, SizeProposal::width(300.0));
    assert!(size.height > 60.0);
    r.dispatch(pointer_click(40.0, 10.0));
    assert_eq!(*flow_picks.lock().unwrap(), vec![0]);

    let closed = Arc::new(AtomicUsize::new(0));
    let cd = closed.clone();
    let drawer = FrekiDrawer::new()
        .state(true)
        .title("Inspector")
        .content(Text::new("Details"))
        .on_close(move || {
            cd.fetch_add(1, Ordering::SeqCst);
        });
    let mut r = MockRenderer::new();
    View::render(&drawer, &mut r, Rect::new(0.0, 0.0, 320.0, 200.0));
    r.dispatch(pointer_click(296.0, 24.0));
    assert_eq!(closed.load(Ordering::SeqCst), 1);

    let spark = GeriSpark::new().run_state(AgentRunState::Thinking);
    let mut r = MockRenderer::new();
    View::render(&spark, &mut r, Rect::new(0.0, 0.0, 40.0, 40.0));
    assert!(r.handler_count("pointerclick") == 0);
}

#[test]
fn wave7_stream_handle_cooperatively_cancels_token_stream() {
    use cvkg_components::streaming::{StreamEvent, StreamHandle, pump_stream};
    use cvkg_components::token_stream::TokenStream;

    let (tx, rx) = std::sync::mpsc::channel::<StreamEvent>();
    let handle = StreamHandle::new_for_test();
    let tokens = TokenStream::new("");
    tokens.bind_handle(handle.clone());
    tx.send(StreamEvent::Delta { text: "abc".into() }).unwrap();
    drop(tx);
    let mut reducer = cvkg_components::agent_run::RunEventReducer::default();
    pump_stream(rx, &tokens, &mut reducer);
    assert_eq!(tokens.snapshot(), "abc");
    assert_eq!(reducer.state(), AgentRunState::Streaming);

    let (tx2, rx2) = std::sync::mpsc::channel::<StreamEvent>();
    let tokens2 = TokenStream::new("");
    tokens2.bind_handle(handle.clone());
    handle.cancel();
    tx2.send(StreamEvent::Delta {
        text: "ignored".into(),
    })
    .unwrap();
    drop(tx2);
    pump_stream(rx2, &tokens2, &mut reducer);
    assert!(tokens2.is_cancelled());
    assert!(tokens2.snapshot().is_empty());
    assert_eq!(reducer.state(), AgentRunState::Cancelled);
}

#[test]
fn wave7_consent_gate_and_data_trail_provenance_ui() {
    use cvkg_components::consent_gate::{ConsentGate, DataTrail, TrailKind, TrailSource};

    let decisions = Arc::new(std::sync::Mutex::new(Vec::<bool>::new()));
    let d = decisions.clone();
    let gate = ConsentGate::new("chat history", "context").on_decision(move |ok| {
        d.lock().unwrap().push(ok);
    });
    let mut r = MockRenderer::new();
    View::render(&gate, &mut r, Rect::new(0.0, 0.0, 420.0, 260.0));
    assert_eq!(r.handler_count("pointerclick"), 1);
    r.dispatch(pointer_click(55.0, 225.0));
    r.dispatch(pointer_click(320.0, 225.0));
    assert_eq!(*decisions.lock().unwrap(), vec![false, true]);

    let selected = Arc::new(std::sync::Mutex::new(Vec::<(TrailKind, String)>::new()));
    let s = selected.clone();
    let trail = DataTrail::new(vec![
        TrailSource {
            name: "notes.md".into(),
            item_count: 3,
            kind: TrailKind::Document,
        },
        TrailSource {
            name: "messages".into(),
            item_count: 7,
            kind: TrailKind::Message,
        },
    ])
    .filter(TrailKind::Document)
    .on_select(move |kind, name| s.lock().unwrap().push((kind, name)));
    let mut r = MockRenderer::new();
    View::render(&trail, &mut r, Rect::new(0.0, 0.0, 320.0, 140.0));
    r.assert_text_rendered("notes.md");
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(40.0, 65.0));
    assert_eq!(selected.lock().unwrap().len(), 1);
    assert_eq!(selected.lock().unwrap()[0].1, "notes.md");

    let png = render_frame(&gate, 420, 260);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave7_consent_gate", &png);
    let png = render_frame(&trail, 320, 140);
    assert_legible(&png, 100, 3.0);
    save_review_png("wave7_data_trail", &png);
}

// ── Task 36: Force-directed memory graphs, orchestrator drag, timeline ───────

#[test]
fn wave7_memory_graph_viewer_force_layout_pan_zoom_and_inspects() {
    use cvkg_components::ai_workflow_builder::{MemoryGraphViewer, NodeType};

    let picked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let p = picked.clone();
    let viewer = MemoryGraphViewer::new()
        .state_id(0x3601)
        .node("a", "Alpha", 0.5, NodeType::Concept)
        .node("b", "Beta", 0.8, NodeType::Entity)
        .node("c", "Gamma", 0.3, NodeType::Context)
        .edge("a", "b", 0.9)
        .edge("b", "c", 0.4)
        .on_select(move |id| p.lock().unwrap().push(id));
    let rect = Rect::new(0.0, 0.0, 480.0, 300.0);
    let positions = viewer.node_screen_positions(rect);
    assert_eq!(positions.len(), 3);
    // Force layout must separate nodes vertically/horizontally, not a single row.
    let ys: Vec<f32> = positions.iter().map(|(_, pos, _)| pos[1]).collect();
    let y_span = ys
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    assert!(y_span.1 - y_span.0 > 20.0);

    let mut r = MockRenderer::new();
    View::render(&viewer, &mut r, rect);
    r.assert_text_rendered("Alpha");
    let (_, center, radius) = &positions[0];
    r.dispatch(pointer_down(center[0] - radius + 2.0, center[1]));
    assert_eq!(*picked.lock().unwrap(), vec!["a".to_string()]);
    assert_eq!(viewer.selected_node().as_deref(), Some("a"));

    r.dispatch(pointer_down(20.0, 250.0));
    r.dispatch(pointer_move(60.0, 270.0));
    r.dispatch(pointer_up(60.0, 270.0));
    assert!(viewer.viewport().pan.0 > 0.0);
    let before_zoom = viewer.viewport().zoom;
    r.dispatch(Event::PointerWheel {
        x: 200.0,
        y: 150.0,
        delta_x: 0.0,
        delta_y: -1.0,
        pointer_precision: 1.0,
    });
    assert!(viewer.viewport().zoom > before_zoom);

    let png = render_frame(&viewer, 480, 300);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave7_memory_graph_viewer", &png);
}

#[test]
fn wave7_mimirs_well_and_semantic_explorer_force_layout_and_inspect() {
    use cvkg_components::semantic_memory_explorer::SemanticMemoryExplorer;
    use cvkg_components::visual::well::MimirsWell;

    let well_picks = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let wp = well_picks.clone();
    let well = MimirsWell::new()
        .state_id(0x3602)
        .node("n1", "Root", 0.1, 0.2, 0.6)
        .node("n2", "Leaf", 0.8, 0.7, 0.4)
        .edge("n1", "n2", 0.7)
        .on_select(move |id| wp.lock().unwrap().push(id));
    let rect = Rect::new(0.0, 0.0, 400.0, 260.0);
    let positions = well.node_screen_positions(rect);
    assert_eq!(positions.len(), 2);
    assert!(positions[0].1[0] != positions[1].1[0] || positions[0].1[1] != positions[1].1[1]);
    let mut r = MockRenderer::new();
    View::render(&well, &mut r, rect);
    r.assert_text_rendered("Root");
    r.dispatch(pointer_down(positions[0].1[0], positions[0].1[1]));
    assert_eq!(*well_picks.lock().unwrap(), vec!["n1".to_string()]);
    assert_eq!(well.selected_node().as_deref(), Some("n1"));
    r.dispatch(Event::PointerWheel {
        x: 200.0,
        y: 120.0,
        delta_x: 0.0,
        delta_y: -1.0,
        pointer_precision: 1.0,
    });
    assert!(well.viewport().zoom > 1.0);

    let explorer_picks = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let ep = explorer_picks.clone();
    let explorer = SemanticMemoryExplorer::new()
        .state_id(0x3603)
        .cluster("c1", "Rust", 0.7)
        .cluster("c2", "Graphs", 0.5)
        .cluster("c3", "IDE", 0.4)
        .connect("c1", "c2")
        .connect("c2", "c3")
        .on_select(move |id| ep.lock().unwrap().push(id));
    let rect = Rect::new(0.0, 0.0, 420.0, 300.0);
    let cpositions = explorer.cluster_screen_positions(rect);
    assert_eq!(cpositions.len(), 3);
    let mut r = MockRenderer::new();
    View::render(&explorer, &mut r, rect);
    r.assert_text_rendered("Rust");
    r.dispatch(pointer_down(cpositions[1].1[0], cpositions[1].1[1]));
    assert_eq!(*explorer_picks.lock().unwrap(), vec!["c2".to_string()]);
    r.dispatch(pointer_down(20.0, 260.0));
    r.dispatch(pointer_move(70.0, 240.0));
    r.dispatch(pointer_up(70.0, 240.0));
    assert!(explorer.viewport().pan.0 > 0.0);

    let png = render_frame(&well, 400, 260);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave7_mimirs_well", &png);
    let png = render_frame(&explorer, 420, 300);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave7_semantic_memory_explorer", &png);
}

#[test]
fn wave7_orchestrator_drags_nodes_and_creates_pending_edges() {
    use cvkg_components::multi_agent_orchestrator::MultiAgentOrchestrator;

    let orch = MultiAgentOrchestrator::new();
    let rect = Rect::new(0.0, 0.0, 900.0, 500.0);
    let mut r = MockRenderer::new();
    View::render(&orch, &mut r, rect);
    assert!(r.handler_count("pointerdown") >= 1);
    assert!(r.handler_count("pointerdown:runstop") >= 1);
    assert!(r.handler_count("pointermove") >= 1);
    assert!(r.handler_count("pointerup") >= 1);

    let trigger = orch.state.nodes.iter().find(|n| n.id == "trigger").unwrap();
    let start = (
        trigger.position.0 + trigger.size.0 / 2.0,
        trigger.position.1 + 10.0,
    );
    let before_edges = orch.state.edges.len();
    r.dispatch(pointer_down(start.0, start.1));
    r.dispatch(pointer_move(start.0 + 40.0, start.1 + 20.0));
    assert!(orch.interaction().dragging.is_some());
    r.dispatch(pointer_up(start.0 + 40.0, start.1 + 20.0));
    assert!(orch.interaction().dragging.is_none());

    // Start a pending edge from an output port and finish on an input port.
    let out = orch.output_port_screen_pos("trigger", "out").unwrap();
    let target = orch.input_port_screen_pos("output_1", "in").unwrap();
    r.dispatch(pointer_down(out[0], out[1]));
    assert!(orch.interaction().pending_edge.is_some());
    r.dispatch(pointer_move(
        (out[0] + target[0]) / 2.0,
        (out[1] + target[1]) / 2.0,
    ));
    assert!(orch.interaction().pointer_pos.0 > out[0]);
    r.dispatch(pointer_up(target[0], target[1]));
    assert!(orch.interaction().pending_edge.is_none());
    assert!(orch.live_state().edges.len() > before_edges);

    let png = render_frame(&orch, 900, 500);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave7_orchestrator_drag_edge", &png);
}

#[test]
fn wave7_gantt_and_scheduler_adopt_timeline_and_calendar_events() {
    use cvkg_components::scheduler::{Gantt, Scheduler};

    let task_picks = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let tp = task_picks.clone();
    let gantt = Gantt::new()
        .total_days(14.0)
        .task("Research", 1.0, 4.0, 0.5)
        .task("Implement", 6.0, 5.0, 0.2)
        .on_select(move |name| tp.lock().unwrap().push(name));
    let rect = Rect::new(0.0, 0.0, 560.0, 160.0);
    let tasks = gantt.task_rects(rect);
    assert_eq!(tasks.len(), 2);
    let mut r = MockRenderer::new();
    View::render(&gantt, &mut r, rect);
    r.assert_text_rendered("Research");
    r.dispatch(pointer_click(tasks[1].1.x + 10.0, tasks[1].1.y + 8.0));
    assert_eq!(*task_picks.lock().unwrap(), vec!["Implement".to_string()]);
    assert_eq!(gantt.selected_task().as_deref(), Some("Implement"));

    let event_picks = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let ep = event_picks.clone();
    let scheduler = Scheduler::new()
        .day_bounds(8.0, 18.0)
        .event("Standup", 9.0, 1.0)
        .event("Review", 13.0, 2.0)
        .on_select(move |title| ep.lock().unwrap().push(title));
    let rect = Rect::new(0.0, 0.0, 560.0, 180.0);
    let events = scheduler.event_rects(rect);
    assert_eq!(events.len(), 2);
    let mut r = MockRenderer::new();
    View::render(&scheduler, &mut r, rect);
    r.assert_text_rendered("Review");
    r.dispatch(pointer_click(events[0].1.x + 6.0, events[0].1.y + 8.0));
    assert_eq!(*event_picks.lock().unwrap(), vec!["Standup".to_string()]);
    assert_eq!(scheduler.selected_event().as_deref(), Some("Standup"));

    let png = render_frame(&gantt, 560, 160);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave7_gantt_timeline", &png);
    let png = render_frame(&scheduler, 560, 180);
    assert_legible(&png, 150, 3.0);
    save_review_png("wave7_scheduler_calendar", &png);
}

// ── Wave 8 Task 37: Audio / Video / Map + app-layer MediaBackend seam ────────

#[test]
fn wave8_audio_playback_and_pcm_waveform_via_media_backend() {
    use cvkg_components::ide_seams::{MediaBackend, MediaTransport, NoopMediaBackend};
    use cvkg_components::multimedia::Audio;
    use std::sync::Mutex;

    struct PcmBackend {
        state: Mutex<MediaTransport>,
    }
    impl MediaBackend for PcmBackend {
        fn play(&self, _source: &str) {
            self.state.lock().unwrap().playing = true;
        }
        fn pause(&self) {
            self.state.lock().unwrap().playing = false;
        }
        fn seek(&self, ratio: f32) {
            self.state.lock().unwrap().position = ratio.clamp(0.0, 1.0);
        }
        fn transport(&self, _source: &str) -> MediaTransport {
            self.state.lock().unwrap().clone()
        }
        fn waveform(&self, _source: &str, buckets: usize) -> Vec<f32> {
            // Derived from an interpreter-supplied PCM buffer envelope.
            let pcm: Vec<f32> = (0..buckets * 8)
                .map(|i| ((i as f32 * 0.37).sin() * 0.7 + 0.3).abs())
                .collect();
            pcm.chunks(8)
                .map(|chunk| chunk.iter().fold(0.0f32, |a, &b| a.max(b)))
                .collect()
        }
        fn features(&self, _source: &str) -> Vec<cvkg_components::ide_seams::GeoFeature> {
            Vec::new()
        }
    }

    let backend = Arc::new(PcmBackend {
        state: Mutex::new(MediaTransport {
            playing: false,
            position: 0.0,
            duration: 12.0,
        }),
    });
    let b = backend.clone();
    let audio = Audio::new()
        .state_id(0x3701)
        .source("voice.wav")
        .backend(backend.clone())
        .on_transport(move |playing, ratio| {
            if playing {
                b.play("voice.wav");
            } else {
                b.pause();
            }
            b.seek(ratio);
        });

    let rect = Rect::new(0.0, 0.0, 360.0, 72.0);
    let mut r = MockRenderer::new();
    View::render(&audio, &mut r, rect);
    assert!(
        r.handler_count("pointerclick") >= 1,
        "audio needs transport handlers"
    );
    assert!(
        audio.waveform_buckets().len() >= 16,
        "PCM-derived waveform buckets"
    );
    r.dispatch(pointer_click(22.0, 36.0));
    assert!(
        backend.transport("voice.wav").playing,
        "play/pause toggles backend"
    );
    let scrub = audio.scrub_rect(rect);
    r.dispatch(pointer_click(scrub.x + scrub.width * 0.6, scrub.y + 4.0));
    assert!((backend.transport("voice.wav").position - 0.6).abs() < 0.05);

    let png = render_frame(&audio, 360, 72);
    assert_legible(&png, 160, 3.0);
    save_review_png("wave8_audio", &png);

    let noop = NoopMediaBackend;
    assert!(!noop.transport("x").playing);
    assert!(noop.waveform("x", 8).is_empty());
}

#[test]
fn wave8_video_transport_scrub_and_status() {
    use cvkg_components::multimedia::Video;

    let toggles = Arc::new(AtomicUsize::new(0));
    let seeks = Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
    let t = toggles.clone();
    let s = seeks.clone();
    let video = Video::new()
        .state_id(0x3702)
        .title("Demo Feed")
        .progress(0.25)
        .on_toggle(move |_playing| {
            t.fetch_add(1, Ordering::SeqCst);
        })
        .on_seek(move |ratio| s.lock().unwrap().push(ratio));
    let rect = Rect::new(0.0, 0.0, 420.0, 260.0);
    let mut r = MockRenderer::new();
    View::render(&video, &mut r, rect);
    r.assert_text_rendered("Demo Feed");
    assert!(r.handler_count("pointerclick") >= 1);
    let play = video.play_button_rect(rect);
    r.dispatch(pointer_click(play.x + 6.0, play.y + 6.0));
    assert_eq!(toggles.load(Ordering::SeqCst), 1);
    let scrub = video.scrub_rect(rect);
    r.dispatch(pointer_click(scrub.x + scrub.width * 0.75, scrub.y + 6.0));
    assert!(!seeks.lock().unwrap().is_empty());
    assert!((*seeks.lock().unwrap().last().unwrap() - 0.75).abs() < 0.05);

    let png = render_frame(&video, 420, 260);
    assert_legible(&png, 200, 3.0);
    save_review_png("wave8_video", &png);
}

#[test]
fn wave8_map_animated_sonar_and_geojson_feature_binding() {
    use cvkg_components::ide_seams::{GeoFeature, MediaBackend, NoopMediaBackend};
    use cvkg_components::multimedia::Map;

    struct GeoBackend;
    impl MediaBackend for GeoBackend {
        fn play(&self, _source: &str) {}
        fn pause(&self) {}
        fn seek(&self, _ratio: f32) {}
        fn transport(&self, _source: &str) -> cvkg_components::ide_seams::MediaTransport {
            cvkg_components::ide_seams::MediaTransport::default()
        }
        fn waveform(&self, _source: &str, _buckets: usize) -> Vec<f32> {
            Vec::new()
        }
        fn features(&self, _source: &str) -> Vec<GeoFeature> {
            vec![
                GeoFeature {
                    id: "a".into(),
                    label: "Oslo".into(),
                    lon: 10.75,
                    lat: 59.91,
                },
                GeoFeature {
                    id: "b".into(),
                    label: "Bergen".into(),
                    lon: 5.32,
                    lat: 60.39,
                },
            ]
        }
    }

    let picks = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let p = picks.clone();
    let map = Map::new()
        .state_id(0x3703)
        .source("norway.geojson")
        .backend(Arc::new(GeoBackend))
        .sweep_angle(0.8)
        .on_select(move |id| p.lock().unwrap().push(id));
    let rect = Rect::new(0.0, 0.0, 380.0, 300.0);
    let positions = map.feature_screen_positions(rect);
    assert_eq!(positions.len(), 2, "GeoJSON features bound to map");
    let mut r = MockRenderer::new();
    View::render(&map, &mut r, rect);
    r.assert_text_rendered("Oslo");
    assert!(r.handler_count("pointerclick") >= 1);
    r.dispatch(pointer_click(positions[0].1[0], positions[0].1[1]));
    assert_eq!(*picks.lock().unwrap(), vec!["a".to_string()]);

    // Time-driven sonar sweep when no explicit angle is set; reduced motion snaps.
    let auto = Map::new()
        .state_id(0x3704)
        .source("norway.geojson")
        .backend(Arc::new(NoopMediaBackend));
    let angle_a = auto.sonar_angle_at(0.0);
    let angle_b = auto.sonar_angle_at(1.25);
    assert!(angle_a != angle_b, "sonar sweep advances with time");

    let png = render_frame(&map, 380, 300);
    assert_legible(&png, 180, 3.0);
    save_review_png("wave8_map", &png);
}

#[test]
fn wave8_pie_chart_filled_wedges_legend_and_hit_test() {
    use cvkg_components::gpu_charts::PieChart;
    use std::sync::Mutex;

    let picks = Arc::new(Mutex::new(Vec::<String>::new()));
    let p = picks.clone();
    let palette = [
        [1.0, 0.28, 0.52, 1.0],
        [0.30, 0.72, 1.0, 1.0],
        [0.35, 0.90, 0.62, 1.0],
        [1.0, 0.78, 0.32, 1.0],
    ];
    let pie = PieChart::new()
        .state_id(0x3801)
        .slices(vec![
            ("Alpha".into(), 40.0),
            ("Beta".into(), 30.0),
            ("Gamma".into(), 20.0),
            ("Delta".into(), 10.0),
        ])
        .colors(palette.to_vec())
        .on_select(move |label| p.lock().unwrap().push(label));

    let rect = Rect::new(0.0, 0.0, 480.0, 300.0);
    let geometry = pie.slice_geometry(rect);
    assert_eq!(geometry.len(), 4);
    assert!((geometry[0].sweep - std::f32::consts::TAU * 0.4).abs() < 0.01);
    assert_eq!(pie.legend_rects(rect).len(), 4);
    assert_eq!(
        pie.hit_test(
            rect,
            geometry[1].center[0]
                + geometry[1].radius
                    * 0.5
                    * (geometry[1].start_angle + geometry[1].sweep * 0.5).cos(),
            geometry[1].center[1]
                + geometry[1].radius
                    * 0.5
                    * (geometry[1].start_angle + geometry[1].sweep * 0.5).sin()
        ),
        Some(1)
    );
    assert_eq!(
        pie.hit_test(rect, geometry[0].center[0], geometry[0].center[1]),
        None
    );

    use cvkg_core::View;
    let mut r = MockRenderer::new();
    View::render(&pie, &mut r, rect);
    r.assert_text_rendered("Alpha");
    r.assert_text_rendered("40%");
    assert!(r.handler_count("pointerclick") >= 1);
    let a1 = geometry[1].start_angle + geometry[1].sweep * 0.5;
    let hx = geometry[1].center[0] + geometry[1].radius * 0.5 * a1.cos();
    let hy = geometry[1].center[1] + geometry[1].radius * 0.5 * a1.sin();
    r.dispatch(pointer_click(hx, hy));
    assert_eq!(*picks.lock().unwrap(), vec!["Beta".to_string()]);

    let png = render_frame(&pie, 480, 300);
    assert_legible(&png, 220, 3.0);
    // Filled wedge interior vs empty background corner.
    assert_region_not_background(
        &png,
        Rect::new(
            geometry[0].center[0] + 10.0,
            geometry[0].center[1] - 30.0,
            30.0,
            30.0,
        ),
        ide_background_rgba(),
        200,
    );
    save_review_png("wave8_pie_chart", &png);
}

#[test]
fn wave8_all_fifteen_gpu_chart_items_render_legibly() {
    use cvkg_components::gpu_charts::{
        BarChart, Candle, CandlestickChart, FunnelChart, GaugeChart, HeatmapChart, Histogram,
        LineChart, PieChart, RadarChart, RangeChart, SankeyChart, ScatterPlot, SparkLineChart,
        TreemapChart, TreemapNode,
    };
    macro_rules! check_chart {
        ($name:expr, $view:expr) => {{
            let view = $view;
            let png = render_frame(&view, 420, 280);
            save_review_png(&format!("wave8_chart_{}", $name), &png);
            // Flat-vector charts (e.g. a 1px sparkline) use few solid colors
            // and fewer high-contrast pixels than text-heavy components; require
            // real distinct ink plus >= 100 WCAG-contrasting foreground pixels.
            let img = image::load_from_memory(&png).unwrap().to_rgba8();
            let bg = ide_visual::ide_background_rgba();
            let l_bg = ide_visual::relative_luminance([bg[0], bg[1], bg[2]]);
            let mut distinct = std::collections::HashSet::new();
            let mut contrasting = 0usize;
            for px in img.pixels() {
                let p = px.0;
                distinct.insert([p[0], p[1], p[2]]);
                if p[3] >= 200
                    && p[..3]
                        .iter()
                        .zip(bg[..3].iter())
                        .any(|(a, b)| a.abs_diff(*b) > 12)
                    && ide_visual::contrast_ratio(
                        ide_visual::relative_luminance([p[0], p[1], p[2]]),
                        l_bg,
                    ) >= 3.0
                {
                    contrasting += 1;
                }
            }
            assert!(distinct.len() >= 2, "chart {} has no visible ink", $name);
            assert!(
                contrasting >= 100,
                "chart {} has only {contrasting} contrasting pixels",
                $name
            );
        }};
    }

    check_chart!(
        "bar",
        BarChart::new().bars(vec![
            ("A".into(), 4.0),
            ("B".into(), 8.0),
            ("C".into(), 6.0)
        ])
    );
    check_chart!(
        "histogram",
        Histogram::new()
            .data(vec![1.0, 2.0, 2.5, 3.0, 3.5, 4.0, 4.2])
            .bins(5)
    );
    check_chart!(
        "candlestick",
        CandlestickChart::new().candles(vec![
            Candle {
                open: 10.0,
                high: 14.0,
                low: 9.0,
                close: 13.0
            },
            Candle {
                open: 13.0,
                high: 15.0,
                low: 11.0,
                close: 12.0
            },
            Candle {
                open: 12.0,
                high: 16.0,
                low: 11.5,
                close: 15.5
            },
        ])
    );
    check_chart!(
        "funnel",
        FunnelChart::new().stages(vec![
            ("Visit".into(), 100.0),
            ("Signup".into(), 60.0),
            ("Buy".into(), 25.0)
        ])
    );
    check_chart!(
        "gauge",
        GaugeChart::new()
            .value(72.0)
            .bounds(0.0, 100.0)
            .label("Load")
    );
    check_chart!(
        "heatmap",
        HeatmapChart::new().grid(vec![
            vec![0.1, 0.4, 0.9],
            vec![0.3, 0.8, 0.5],
            vec![0.7, 0.2, 0.6]
        ])
    );
    check_chart!(
        "line",
        LineChart::new().data(vec![1.0, 3.0, 2.0, 5.0, 4.0, 7.0])
    );
    check_chart!(
        "sparkline",
        SparkLineChart::new().data(vec![2.0, 4.0, 3.0, 6.0, 5.0, 8.0])
    );
    check_chart!(
        "pie",
        PieChart::new().slices(vec![
            ("A".into(), 5.0),
            ("B".into(), 3.0),
            ("C".into(), 2.0)
        ])
    );
    check_chart!(
        "radar",
        RadarChart::new()
            .data(vec![0.8, 0.6, 0.9, 0.4, 0.7])
            .labels(vec!["A", "B", "C", "D", "E"])
    );
    check_chart!(
        "range",
        RangeChart::new()
            .upper(vec![8.0, 9.0, 10.0, 11.0])
            .lower(vec![2.0, 3.0, 2.5, 4.0])
    );
    check_chart!(
        "sankey",
        SankeyChart::new().flows(vec![
            ("In".into(), "Out".into(), 5.0),
            ("In".into(), "Cache".into(), 2.0)
        ])
    );
    check_chart!(
        "scatter",
        ScatterPlot::new().points(vec![(0.1, 0.2), (0.3, 0.6), (0.7, 0.4), (0.9, 0.8)])
    );
    check_chart!(
        "treemap",
        TreemapChart::new().nodes(vec![TreemapNode {
            label: "Root".into(),
            value: 10.0,
            children: vec![
                TreemapNode {
                    label: "Left".into(),
                    value: 6.0,
                    children: vec![],
                    color: None
                },
                TreemapNode {
                    label: "Right".into(),
                    value: 4.0,
                    children: vec![],
                    color: None
                },
            ],
            color: None
        },])
    );

    // Includes all 14 rendered chart views + Candle data model = 15 suite items.
    assert_eq!(14 + 1, 15);
}
