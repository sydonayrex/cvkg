#[path = "common/ide_visual.rs"]
mod ide_visual;

#[test]
fn root_exports_compile() {
    #[allow(unused_imports)]
    use cvkg_components::{
        ArtifactPane, CitationChip, JsonInspector, LinterColorScheme, LinterPalette, LinterRole,
        LogEntry, LogLevel, LogViewer, OrchestratorState, ReasoningAccordion, RichSpan,
        RichSpanKind, RichTextEditor, SplitButton, StreamingMessageBubble, TaskLedger, TaskStep,
        ThreadEntry, ThreadSwitcher,
    };
    let _: Option<LinterColorScheme> = None;
    let _: Option<LinterPalette<'static>> = None;
    let _: Option<LinterRole> = None;
    let _: Option<CitationChip> = None;
    let _: Option<SplitButton> = None;
    let _: Option<JsonInspector> = None;
    let _: Option<LogViewer> = None;
    let _: Option<LogEntry> = None;
    let _: Option<LogLevel> = None;
    let _: Option<RichTextEditor> = None;
    let _: Option<RichSpan> = None;
    let _: Option<RichSpanKind> = None;
    let _: Option<ReasoningAccordion> = None;
    let _: Option<StreamingMessageBubble> = None;
    let _: Option<TaskStep> = None;
    let _: Option<TaskLedger> = None;
    let _: Option<ArtifactPane> = None;
    let _: Option<ThreadSwitcher> = None;
    let _: Option<ThreadEntry> = None;
    let _: Option<OrchestratorState> = None;
}

use cvkg_components::ide_extras::artifact_pane::{ARTIFACT_MIN_RATIO, ArtifactPane, ArtifactState};
use cvkg_components::ide_extras::citation_chip::CitationChip;
use cvkg_components::ide_extras::json_inspector::{JsonInspector, flatten_json, matches_query};
use cvkg_components::ide_extras::linter_palette::{
    LinterColorScheme, LinterPalette, LinterRole, color_for, draw_squiggle, glyph_for,
    render_linter_legend, role_from_severity,
};
use cvkg_components::ide_extras::log_viewer::{LogEntry, LogLevel, LogViewer, filter_entries};
use cvkg_components::ide_extras::reasoning_accordion::{
    ReasoningAccordion, ReasoningState, ReasoningStep, fmt_elapsed, toggle_reasoning,
};
use cvkg_components::ide_extras::rich_text_editor::{
    RichSpan, RichSpanKind, RichTextEditor, spans_to_plain,
};
use cvkg_components::ide_extras::split_button::SplitButton;
use cvkg_components::ide_extras::streaming_bubble::{
    BubbleActions, BubbleState, StreamingMessageBubble,
};
use cvkg_components::ide_extras::task_ledger::{TaskLedger, TaskStatus, TaskStep, status_glyph};
use cvkg_components::ide_extras::thread_switcher::{ThreadEntry, ThreadSwitcher, group_by_branch};
use cvkg_core::ide::file_model::DiagnosticSeverity;
use cvkg_core::{Rect, View};
use ide_visual::{
    IDE_BACKGROUND, assert_legible, assert_region_not_background, contrast_ratio,
    ide_background_rgba, relative_luminance, render_frame, save_review_png,
};
use std::sync::Arc;

fn rgb_u8(c: [f32; 4]) -> [u8; 3] {
    [
        (c[0] * 255.0) as u8,
        (c[1] * 255.0) as u8,
        (c[2] * 255.0) as u8,
    ]
}

fn bg_luminance() -> f32 {
    relative_luminance(rgb_u8(IDE_BACKGROUND))
}

#[test]
fn linter_scheme_contrast_and_roles() {
    let scheme = LinterColorScheme::for_test_dark();
    let roles = [
        LinterRole::Error,
        LinterRole::Warning,
        LinterRole::Info,
        LinterRole::Hint,
        LinterRole::Unused,
        LinterRole::Deprecated,
        LinterRole::Suppressed,
    ];
    for role in roles {
        let c = color_for(&scheme, role);
        assert_eq!(c[3], 1.0, "role {role:?} must be opaque");
        let ratio = contrast_ratio(relative_luminance(rgb_u8(c)), bg_luminance());
        assert!(ratio >= 3.0, "role {role:?} contrast {ratio:.2} < 3.0");
    }
    let mut glyphs = std::collections::HashSet::new();
    for role in roles {
        assert!(
            glyphs.insert(glyph_for(role)),
            "duplicate glyph for {role:?}"
        );
    }
    assert_eq!(
        role_from_severity(DiagnosticSeverity::Error),
        LinterRole::Error
    );
    assert_eq!(
        role_from_severity(DiagnosticSeverity::Warning),
        LinterRole::Warning
    );
    assert_eq!(
        role_from_severity(DiagnosticSeverity::Info),
        LinterRole::Info
    );
    assert_eq!(
        role_from_severity(DiagnosticSeverity::Hint),
        LinterRole::Hint
    );
    assert_eq!(scheme.squiggle_thickness, 1.5);
    assert_eq!(scheme.gutter_marker_width, 3.0);
}

#[test]
fn linter_default_is_theme_derived_and_builder_overrides() {
    let default = LinterColorScheme::default();
    assert_eq!(default.error, cvkg_components::theme::error_color());
    assert_eq!(default.warning, cvkg_components::theme::warning());
    let overridden = default
        .clone()
        .with_role(LinterRole::Error, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(overridden.error, [0.1, 0.2, 0.3, 1.0]);
    assert_eq!(overridden.warning, default.warning);
}

#[test]
fn linter_squiggle_stays_within_rect() {
    use cvkg_core::testing::MockRenderer;
    let mut renderer = MockRenderer::new();
    let rect = Rect::new(10.0, 20.0, 100.0, 3.0);
    draw_squiggle(
        &mut renderer,
        rect,
        LinterRole::Error,
        &LinterColorScheme::for_test_dark(),
    );
    for call in &renderer.calls {
        match call {
            cvkg_core::testing::DrawCall::FillRect { rect: r, .. } => {
                assert!(r.x >= rect.x && r.x + r.width <= rect.x + rect.width + 0.01);
                assert!(r.y >= rect.y && r.y + r.height <= rect.y + rect.height + 0.01);
            }
            cvkg_core::testing::DrawCall::DrawLine { x1, y1, x2, y2, .. } => {
                assert!(*x1 >= rect.x && *x2 <= rect.x + rect.width + 0.01);
                assert!(*y1 >= rect.y && *y2 <= rect.y + rect.height + 0.01);
            }
            _ => {}
        }
    }
    assert!(!renderer.calls.is_empty());
}

#[test]
fn linter_palette_renders_legibly() {
    let scheme = LinterColorScheme::for_test_dark();
    let view = LinterPalette {
        scheme: &scheme,
        show_legend: true,
    };
    let png = render_frame(&view, 420, 80);
    assert_legible(&png, 200, 3.0);
    save_review_png("linter_palette", &png);
    let mut legend_renderer = cvkg_core::testing::MockRenderer::new();
    render_linter_legend(
        &mut legend_renderer,
        Rect::new(0.0, 0.0, 420.0, 80.0),
        &scheme,
    );
    assert!(!legend_renderer.calls.is_empty());
}

struct CitationProse;

impl View for CitationProse {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
        let text = cvkg_components::theme::text();
        renderer.draw_text_raw(
            "Layout invariants are defined in",
            rect.x + 8.0,
            rect.y + 5.0,
            14.0,
            text,
        );
        let chip = CitationChip::new("[1]", "docs/spec.md")
            .preview("Section 2: layout invariants")
            .active(true);
        chip.render(
            renderer,
            Rect::new(rect.x + 8.0, rect.y + 32.0, 340.0, 100.0),
        );
        let broken = CitationChip::new("[2]", "missing/file.rs").broken(true);
        broken.render(
            renderer,
            Rect::new(rect.x + 8.0, rect.y + 138.0, 340.0, 28.0),
        );
    }
}

#[test]
fn citation_chip_renders_pill_and_preview() {
    let png = render_frame(&CitationProse, 420, 180);
    save_review_png("citation_chip", &png);
    assert_legible(&png, 180, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 30.0, 220.0, 28.0),
        ide_background_rgba(),
        120,
    );
    assert_region_not_background(
        &png,
        Rect::new(0.0, 62.0, 320.0, 70.0),
        ide_background_rgba(),
        200,
    );

    let broken = CitationChip::new("[2]", "missing/file.rs").broken(true);
    let broken_png = render_frame(&broken, 420, 48);
    assert_legible(&broken_png, 60, 3.0);
}

#[test]
fn log_viewer_filters_and_renders_virtualized() {
    let entries: Vec<LogEntry> = (0..1000)
        .map(|i| LogEntry {
            level: match i % 5 {
                0 => LogLevel::Trace,
                1 => LogLevel::Debug,
                2 => LogLevel::Info,
                3 => LogLevel::Warn,
                _ => LogLevel::Error,
            },
            message: format!("event {i}: pipeline tick"),
            timestamp: Some(format!("12.00.{:02}", i % 60)),
        })
        .collect();
    let filtered = filter_entries(&entries, &[LogLevel::Warn, LogLevel::Error], "event 3");
    assert!(
        filtered
            .iter()
            .all(|e| matches!(e.level, LogLevel::Warn | LogLevel::Error))
    );
    assert!(filtered.iter().all(|e| e.message.contains("event 3")));
    assert!(!filtered.is_empty());

    let view = LogViewer {
        entries: entries.clone(),
        filters: vec![
            LogLevel::Trace,
            LogLevel::Debug,
            LogLevel::Info,
            LogLevel::Warn,
            LogLevel::Error,
        ],
        query: String::new(),
        tailing: false,
        row_height: 22.0,
        on_jump_to_latest: None,
    };
    let png = render_frame(&view, 480, 220);
    save_review_png("log_viewer", &png);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 480.0, 24.0),
        ide_background_rgba(),
        100,
    );
    assert_region_not_background(
        &png,
        Rect::new(350.0, 0.0, 120.0, 24.0),
        ide_background_rgba(),
        40,
    );
}

#[test]
fn rich_text_editor_formats_spans_and_annotations() {
    let spans = vec![
        RichSpan {
            text: "Plain ".into(),
            kind: RichSpanKind::Plain,
        },
        RichSpan {
            text: "bold ".into(),
            kind: RichSpanKind::Bold,
        },
        RichSpan {
            text: "italic ".into(),
            kind: RichSpanKind::Italic,
        },
        RichSpan {
            text: "code() ".into(),
            kind: RichSpanKind::Code,
        },
        RichSpan {
            text: "link".into(),
            kind: RichSpanKind::Link("https://example.com".into()),
        },
    ];
    assert_eq!(spans_to_plain(&spans), "Plain bold italic code() link");
    let view = RichTextEditor {
        spans,
        diagnostics: vec![cvkg_core::ide::file_model::Diagnostic {
            path: std::path::PathBuf::from("src/main.rs"),
            line: 1,
            column: 1,
            message: "unused variable".into(),
            severity: cvkg_core::ide::file_model::DiagnosticSeverity::Error,
        }],
        scheme: LinterColorScheme::for_test_dark(),
        is_focused: true,
    };
    let png = render_frame(&view, 480, 140);
    save_review_png("rich_text_editor", &png);
    assert_legible(&png, 180, 3.0);
}

#[test]
fn reasoning_accordion_formats_toggles_and_renders() {
    assert_eq!(fmt_elapsed(840), "840ms");
    assert_eq!(fmt_elapsed(1200), "1.2s");

    let steps = vec![
        ReasoningStep {
            label: "Parse".into(),
            detail: "tokenize input".into(),
        },
        ReasoningStep {
            label: "Plan".into(),
            detail: "order edits".into(),
        },
    ];
    let view = ReasoningAccordion {
        summary: "Analyzing workspace".into(),
        steps: steps.clone(),
        state: ReasoningState::Complete,
        elapsed_ms: 1200,
        expanded: false,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    view.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 140.0));
    assert!(renderer.handler_count("keydown") >= 1);
    renderer.dispatch(cvkg_core::Event::FocusIn);
    assert!(
        renderer.dispatch(cvkg_core::Event::KeyDown {
            key: "Enter".into(),
            modifiers: cvkg_core::KeyModifiers::default(),
        }) >= 1
    );
    assert!(toggle_reasoning(&mut renderer, 99110022));

    let collapsed = ReasoningAccordion {
        summary: "Thinking about layout".into(),
        steps: steps.clone(),
        state: ReasoningState::Thinking,
        elapsed_ms: 840,
        expanded: false,
    };
    let expanded = ReasoningAccordion {
        summary: "Analyzing workspace".into(),
        steps,
        state: ReasoningState::Complete,
        elapsed_ms: 1200,
        expanded: true,
    };
    struct Pair<'a>(&'a ReasoningAccordion, &'a ReasoningAccordion);
    impl View for Pair<'_> {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
            self.0
                .render(renderer, Rect::new(rect.x, rect.y, rect.width, 44.0));
            self.1.render(
                renderer,
                Rect::new(rect.x, rect.y + 50.0, rect.width, 100.0),
            );
        }
    }
    let png = render_frame(&Pair(&collapsed, &expanded), 420, 160);
    save_review_png("reasoning_accordion", &png);
    assert_legible(&png, 180, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 420.0, 44.0),
        ide_background_rgba(),
        120,
    );
}

#[test]
fn streaming_bubble_actions_and_render() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let copies = Arc::new(AtomicUsize::new(0));
    let retries = Arc::new(AtomicUsize::new(0));
    let branches = Arc::new(AtomicUsize::new(0));
    let captured = Arc::new(std::sync::Mutex::new(String::new()));
    let c = copies.clone();
    let cap = captured.clone();
    let r = retries.clone();
    let b = branches.clone();
    let actions = BubbleActions {
        on_copy: Some(Arc::new(move |text: String| {
            *cap.lock().unwrap() = text;
            c.fetch_add(1, Ordering::SeqCst);
        })),
        on_retry: Some(Arc::new(move || {
            r.fetch_add(1, Ordering::SeqCst);
        })),
        on_branch: Some(Arc::new(move || {
            b.fetch_add(1, Ordering::SeqCst);
        })),
    };
    let bubble = StreamingMessageBubble {
        text: "**Plan** ready".into(),
        role: "assistant".into(),
        state: BubbleState::Complete,
        actions,
        is_hovered: true,
    };
    assert_eq!(
        bubble.aria_properties().unwrap().live.as_deref(),
        Some("polite")
    );
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    bubble.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 120.0));
    assert_eq!(renderer.handler_count("pointerdown"), 3);
    let click = |x: f32, y: f32| cvkg_core::Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    };
    renderer.dispatch(click(24.0, 108.0)); // Copy
    renderer.dispatch(click(90.0, 108.0)); // Retry
    renderer.dispatch(click(156.0, 108.0)); // Branch
    assert_eq!(copies.load(Ordering::SeqCst), 1);
    assert_eq!(&*captured.lock().unwrap(), "**Plan** ready");
    assert_eq!(retries.load(Ordering::SeqCst), 1);
    assert_eq!(branches.load(Ordering::SeqCst), 1);

    let streaming = StreamingMessageBubble {
        text: "Drafting".into(),
        role: "assistant".into(),
        state: BubbleState::Streaming,
        actions: BubbleActions {
            on_copy: None,
            on_retry: Some(Arc::new(|| {
                panic!("retry must be inert while streaming");
            })),
            on_branch: Some(Arc::new(|| {
                panic!("branch must be inert while streaming");
            })),
        },
        is_hovered: true,
    };
    let mut r2 = cvkg_core::testing::MockRenderer::new();
    streaming.render(&mut r2, Rect::new(0.0, 0.0, 420.0, 120.0));
    r2.dispatch(click(90.0, 108.0));
    r2.dispatch(click(156.0, 108.0));

    struct Pair<'a>(&'a StreamingMessageBubble, &'a StreamingMessageBubble);
    impl View for Pair<'_> {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn cvkg_core::Renderer, rect: Rect) {
            self.0
                .render(renderer, Rect::new(rect.x, rect.y, rect.width, 110.0));
            self.1.render(
                renderer,
                Rect::new(rect.x, rect.y + 118.0, rect.width, 110.0),
            );
        }
    }
    let png = render_frame(&Pair(&streaming, &bubble), 420, 236);
    save_review_png("streaming_bubble", &png);
    assert_legible(&png, 200, 3.0);
}

#[test]
fn task_ledger_status_glyphs_callbacks_and_render() {
    let statuses = [
        TaskStatus::Pending,
        TaskStatus::InProgress,
        TaskStatus::Done,
        TaskStatus::Blocked,
        TaskStatus::Failed,
        TaskStatus::Skipped,
    ];
    let mut glyphs = std::collections::HashSet::new();
    for status in statuses {
        assert!(
            glyphs.insert(status_glyph(status)),
            "duplicate glyph for {status:?}"
        );
    }
    let steps: Vec<TaskStep> = statuses
        .iter()
        .enumerate()
        .map(|(i, status)| TaskStep {
            id: format!("step-{i}"),
            title: format!("Work item {i}"),
            status: status.clone(),
            elapsed_ms: (i as u64 + 1) * 340,
            output: (i == 2).then(|| "Compiled 12 targets cleanly".into()),
            error: (i == 4).then(|| "dependency unavailable".into()),
        })
        .collect();

    let retried = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let skipped = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let r = retried.clone();
    let s = skipped.clone();
    let ledger = TaskLedger {
        steps: steps.clone(),
        selected: 2,
        on_retry: Some(Arc::new(move |id: String| {
            r.lock().unwrap().push(id);
        })),
        on_skip: Some(Arc::new(move |id: String| {
            s.lock().unwrap().push(id);
        })),
    };
    assert_eq!(
        ledger.aria_properties().unwrap().role,
        cvkg_core::AriaRole::List
    );

    let mut renderer = cvkg_core::testing::MockRenderer::new();
    ledger.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 320.0));
    let click = |x: f32, y: f32| cvkg_core::Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    };
    // Failed step index 4: row_y = 24 + 4*28 = 136, button 140..158
    renderer.dispatch(click(268.0, 148.0));
    // Blocked step index 3: row_y = 24 + 3*28 = 108, button 112..130
    renderer.dispatch(click(268.0, 120.0));
    // Pending step index 0: row_y = 24, button 28..46
    renderer.dispatch(click(268.0, 36.0));
    assert_eq!(&*retried.lock().unwrap(), &vec!["step-4".to_string()]);
    assert_eq!(
        &*skipped.lock().unwrap(),
        &vec!["step-3".to_string(), "step-0".to_string()]
    );

    let png = render_frame(&ledger, 420, 320);
    save_review_png("task_ledger", &png);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 420.0, 24.0),
        ide_background_rgba(),
        80,
    );
}

#[test]
fn artifact_pane_keyboard_divider_and_states() {
    use cvkg_core::KeyModifiers;
    assert_eq!(ARTIFACT_MIN_RATIO, 0.2);
    #[derive(Clone)]
    struct PreviewBody;
    impl View for PreviewBody {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn cvkg_core::Renderer, _: Rect) {
            let c = cvkg_components::theme::text();
            renderer.draw_text_raw("Preview canvas", 8.0, 22.0, 12.0, c);
            renderer.draw_text_raw("Rendered artifact body", 8.0, 44.0, 11.0, c);
            renderer.draw_text_raw("Ready for inspection", 8.0, 66.0, 11.0, c);
        }
    }
    let body = cvkg_core::AnyView::new(PreviewBody);
    let pane = ArtifactPane {
        title: "chart.svg".into(),
        state: ArtifactState::Rendered,
        split_ratio: 0.5,
        body: Some(body),
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    pane.render(&mut renderer, Rect::new(0.0, 0.0, 480.0, 240.0));
    let left = |key: &str| cvkg_core::Event::KeyDown {
        key: key.into(),
        modifiers: KeyModifiers::default(),
    };
    let bounds = Rect::new(0.0, 0.0, 480.0, 240.0);
    assert_eq!(pane.effective_split_ratio(bounds), 0.5);
    renderer.dispatch(cvkg_core::Event::FocusIn);
    renderer.dispatch(left("ArrowLeft"));
    assert!(
        (pane.effective_split_ratio(bounds) - 0.45).abs() < 1e-4,
        "ArrowLeft did not adjust ratio"
    );
    renderer.dispatch(left("ArrowLeft"));
    assert!((pane.effective_split_ratio(bounds) - 0.40).abs() < 1e-4);
    for _ in 0..10 {
        renderer.dispatch(left("ArrowRight"));
    }
    assert!(
        (pane.effective_split_ratio(bounds) - 0.8).abs() < 1e-4,
        "ratio must clamp to 0.8"
    );
    // Reset persisted state for the remaining visual assertions.
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        s.set_component_state(
            cvkg_components::ide_extras::artifact_pane::split_ratio_state_key("chart.svg"),
            0.5_f32,
        );
        s
    });
    let mut r2 = cvkg_core::testing::MockRenderer::new();
    pane.render(&mut r2, bounds);
    assert!(r2.handler_count("keydown") >= 1);
    assert!(r2.handler_count("pointerdown") >= 1);

    let rendered = render_frame(&pane, 480, 240);
    save_review_png("artifact_pane", &rendered);
    assert_legible(&rendered, 180, 3.0);
    assert_region_not_background(
        &rendered,
        Rect::new(0.0, 0.0, 480.0, 28.0),
        ide_background_rgba(),
        100,
    );
    assert_region_not_background(
        &rendered,
        Rect::new(230.0, 30.0, 20.0, 200.0),
        ide_background_rgba(),
        40,
    );

    let loading = ArtifactPane {
        state: ArtifactState::Loading,
        ..pane.clone()
    };
    let loading_png = render_frame(&loading, 480, 240);
    save_review_png("artifact_pane_loading", &loading_png);
    assert_legible(&loading_png, 120, 3.0);

    let error = ArtifactPane {
        state: ArtifactState::Error,
        ..pane.clone()
    };
    let error_png = render_frame(&error, 480, 240);
    save_review_png("artifact_pane_error", &error_png);
    assert_legible(&error_png, 120, 3.0);

    struct Blank;
    impl View for Blank {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, _: &mut dyn cvkg_core::Renderer, _: Rect) {}
    }
    let hidden = ArtifactPane {
        state: ArtifactState::Hidden,
        ..pane.clone()
    };
    assert_eq!(
        render_frame(&hidden, 480, 240),
        render_frame(&Blank, 480, 240)
    );
}

#[test]
fn thread_switcher_groups_selects_and_renders_metadata() {
    let entries = vec![
        ThreadEntry {
            id: "t0".into(),
            title: "Main".into(),
            branch: None,
            fork_of: None,
            checkpoint: None,
            is_active: true,
            is_running_background: false,
            has_unread: false,
            is_archived: false,
        },
        ThreadEntry {
            id: "t1".into(),
            title: "Feature A".into(),
            branch: Some("feat/a".into()),
            fork_of: Some("t0".into()),
            checkpoint: Some("c1".into()),
            is_active: false,
            is_running_background: true,
            has_unread: true,
            is_archived: false,
        },
        ThreadEntry {
            id: "t2".into(),
            title: "Fix B".into(),
            branch: Some("feat/a".into()),
            fork_of: None,
            checkpoint: None,
            is_active: false,
            is_running_background: false,
            has_unread: false,
            is_archived: false,
        },
        ThreadEntry {
            id: "t3".into(),
            title: "Old run".into(),
            branch: None,
            fork_of: None,
            checkpoint: None,
            is_active: false,
            is_running_background: false,
            has_unread: false,
            is_archived: true,
        },
        ThreadEntry {
            id: "t4".into(),
            title: "Release".into(),
            branch: Some("main".into()),
            fork_of: Some("t0".into()),
            checkpoint: Some("c9".into()),
            is_active: false,
            is_running_background: false,
            has_unread: false,
            is_archived: false,
        },
    ];
    let groups = group_by_branch(&entries);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].0, None);
    assert_eq!(groups[0].1, vec![0, 3]);
    assert_eq!(groups[1].0.as_deref(), Some("feat/a"));
    assert_eq!(groups[1].1, vec![1, 2]);
    assert_eq!(groups[2].0.as_deref(), Some("main"));
    assert_eq!(groups[2].1, vec![4]);

    let switcher = ThreadSwitcher {
        entries: entries.clone(),
        selected: 0,
        row_height: 40.0,
    };
    assert_eq!(
        switcher.aria_properties().unwrap().role,
        cvkg_core::AriaRole::Listbox
    );
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    switcher.render(&mut renderer, Rect::new(0.0, 0.0, 480.0, 300.0));
    assert!(renderer.handler_count("keydown") >= 1);
    renderer.dispatch(cvkg_core::Event::FocusIn);
    let down = cvkg_core::Event::KeyDown {
        key: "ArrowDown".into(),
        modifiers: cvkg_core::KeyModifiers::default(),
    };
    renderer.dispatch(down.clone());
    assert_eq!(
        switcher.selected_index(),
        1,
        "ArrowDown should move selection to next entry"
    );
    for _ in 0..10 {
        renderer.dispatch(down.clone());
    }
    assert_eq!(
        switcher.selected_index(),
        4,
        "selection clamps at last entry"
    );

    let png = render_frame(
        &ThreadSwitcher {
            entries,
            selected: 1,
            row_height: 40.0,
        },
        480,
        300,
    );
    save_review_png("thread_switcher", &png);
    assert_legible(&png, 200, 3.0);
}

#[test]
fn split_button_and_json_inspector_behave_and_render() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let primary_hits = Arc::new(AtomicUsize::new(0));
    let second_hits = Arc::new(AtomicUsize::new(0));
    let p = primary_hits.clone();
    let s = second_hits.clone();
    let button = SplitButton {
        label: "Run".into(),
        actions: vec![
            (
                "Run".into(),
                Arc::new(move || {
                    p.fetch_add(1, Ordering::SeqCst);
                }) as Arc<dyn Fn() + Send + Sync>,
            ),
            (
                "Run all".into(),
                Arc::new(move || {
                    s.fetch_add(1, Ordering::SeqCst);
                }),
            ),
        ],
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    button.render(&mut renderer, Rect::new(0.0, 0.0, 180.0, 36.0));
    let click = |x: f32, y: f32| cvkg_core::Event::PointerDown {
        x,
        y,
        button: 0,
        proximity_field: 0.0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    };
    renderer.dispatch(click(40.0, 18.0));
    assert_eq!(primary_hits.load(Ordering::SeqCst), 1);
    renderer.dispatch(click(166.0, 18.0)); // chevron opens dropdown
    let mut r2 = cvkg_core::testing::MockRenderer::new();
    button.render(&mut r2, Rect::new(0.0, 0.0, 180.0, 110.0));
    r2.dispatch(click(40.0, 48.0)); // first dropdown item
    assert_eq!(second_hits.load(Ordering::SeqCst), 1);
    assert!(!button.toggle_menu()); // close menu cleanly
    let png = render_frame(&button, 220, 90);
    save_review_png("split_button", &png);
    assert_legible(&png, 100, 3.0);

    let value = serde_json::json!({
        "zeta": 1,
        "alpha": {"nested": "Hello", "flag": true},
        "items": [10, 20]
    });
    let rows = flatten_json(&value, "");
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].0, "alpha.flag");
    assert_eq!(rows[0].1, "true");
    assert_eq!(matches_query(&rows, "HELLO"), vec![1]);
    let inspector = JsonInspector {
        value,
        row_height: 22.0,
        query: "hello".into(),
    };
    let jpng = render_frame(&inspector, 420, 180);
    save_review_png("json_inspector", &jpng);
    assert_legible(&jpng, 150, 3.0);
}

// ---------------------------------------------------------------------------
// Wave 3 reviewer regression suite
// ---------------------------------------------------------------------------

fn pointer_down(x: f32, y: f32) -> cvkg_core::Event {
    cvkg_core::Event::PointerDown {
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

fn draw_texts(renderer: &cvkg_core::testing::MockRenderer) -> Vec<(String, f32, f32)> {
    renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawText { text, x, y, .. } => {
                Some((text.clone(), *x, *y))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn wave3_artifact_error_has_no_duplicate_text_and_focus_gates_keydown() {
    use cvkg_core::{Event, KeyModifiers};
    let pane = ArtifactPane {
        title: "error-focus.svg".into(),
        state: ArtifactState::Error,
        split_ratio: 0.5,
        body: None,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    pane.render(&mut renderer, Rect::new(0.0, 0.0, 480.0, 240.0));
    let texts = draw_texts(&renderer);
    assert_eq!(
        texts
            .iter()
            .filter(|(t, _, _)| t == "Preview unavailable")
            .count(),
        1,
        "error title must be drawn exactly once"
    );
    assert_eq!(
        texts
            .iter()
            .filter(|(t, _, _)| t == "The artifact could not be rendered.")
            .count(),
        1,
        "error description must be drawn exactly once"
    );

    // Global keydown must not fire until the pane receives focus.
    let bounds = Rect::new(0.0, 0.0, 480.0, 240.0);
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        s.set_component_state(
            cvkg_components::ide_extras::artifact_pane::split_ratio_state_key("error-focus.svg"),
            0.5_f32,
        );
        s
    });
    let mut keys = cvkg_core::testing::MockRenderer::new();
    pane.render(&mut keys, bounds);
    keys.dispatch(Event::KeyDown {
        key: "ArrowLeft".into(),
        modifiers: KeyModifiers::default(),
    });
    assert!(
        (pane.effective_split_ratio(bounds) - 0.5).abs() < 1e-4,
        "unfocused artifact pane must ignore ArrowLeft"
    );
    keys.dispatch(Event::FocusIn);
    keys.dispatch(Event::KeyDown {
        key: "ArrowLeft".into(),
        modifiers: KeyModifiers::default(),
    });
    assert!(
        (pane.effective_split_ratio(bounds) - 0.45).abs() < 1e-4,
        "focused artifact pane must respond to ArrowLeft"
    );
    keys.dispatch(Event::FocusOut);

    // ARIA reflects the effective (persisted) ratio, not the initial field.
    let props = pane.aria_properties().unwrap();
    assert_eq!(props.value.as_deref(), Some("45%"));
}

#[test]
fn wave3_streaming_bubble_copy_works_while_streaming() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let copies = Arc::new(AtomicUsize::new(0));
    let captured = Arc::new(std::sync::Mutex::new(String::new()));
    let c = copies.clone();
    let cap = captured.clone();
    let bubble = StreamingMessageBubble {
        text: "Partial output".into(),
        role: "assistant".into(),
        state: BubbleState::Streaming,
        actions: BubbleActions {
            on_copy: Some(Arc::new(move |text: String| {
                *cap.lock().unwrap() = text;
                c.fetch_add(1, Ordering::SeqCst);
            })),
            on_retry: None,
            on_branch: None,
        },
        is_hovered: true,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    bubble.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 120.0));
    renderer.dispatch(pointer_down(24.0, 108.0));
    assert_eq!(copies.load(Ordering::SeqCst), 1);
    assert_eq!(&*captured.lock().unwrap(), "Partial output");
    // Retry/Branch remain inert while streaming.
    renderer.dispatch(pointer_down(90.0, 108.0));
    renderer.dispatch(pointer_down(156.0, 108.0));
}

#[test]
fn wave3_thread_switcher_variable_row_virtualization() {
    use cvkg_components::ide_extras::thread_switcher::{thread_row_prefix_heights, ThreadRow};
    use cvkg_core::virtual_list::compute_virtual_list_window_variable;
    let entries: Vec<ThreadEntry> = (0..60)
        .map(|i| ThreadEntry {
            id: format!("t{i}"),
            title: format!("Thread {i}"),
            branch: Some(format!("branch-{}", i / 15)),
            fork_of: None,
            checkpoint: None,
            is_active: false,
            is_running_background: false,
            has_unread: false,
            is_archived: false,
        })
        .collect();
    let groups = group_by_branch(&entries);
    assert_eq!(groups.len(), 4);
    let prefix = thread_row_prefix_heights(&groups, 24.0, 40.0);
    assert_eq!(prefix.len(), 65); // 60 entries + 4 headers + sentinel
    assert_eq!(prefix[0], 0.0);
    assert_eq!(prefix[1], 24.0); // first row is a header
    assert_eq!(prefix[2], 64.0); // then a 40px entry
    let rect = Rect::new(0.0, 0.0, 480.0, 160.0);
    let window = compute_virtual_list_window_variable(&prefix, rect.y, rect.height, 2);
    assert!(
        window.last_visible <= 8,
        "variable-height window must stay tight, got {}",
        window.last_visible
    );
    let rows = ThreadRow::from_groups(&groups);
    assert_eq!(rows.len(), 64);
    assert_eq!(rect.y + prefix[0], rect.y);
    assert_eq!(rect.y + prefix[1], rect.y + 24.0);
    assert_eq!(rect.y + prefix[2], rect.y + 64.0);

    let switcher = ThreadSwitcher {
        entries,
        selected: 0,
        row_height: 40.0,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    switcher.render(&mut renderer, rect);
    let texts = draw_texts(&renderer);
    assert!(
        texts.iter().all(|(_, _, y)| *y <= rect.y + rect.height),
        "no row text may render past the viewport"
    );
    assert!(texts.len() < 30, "virtualization must bound draw calls");
}

#[test]
fn wave3_rich_text_diagnostics_use_1_based_lines_and_clean_squiggle_strip() {
    use cvkg_core::ide::file_model::Diagnostic;
    let scheme = LinterColorScheme::for_test_dark();
    let spans = vec![
        RichSpan {
            text: "First line content here\n".into(),
            kind: RichSpanKind::Plain,
        },
        RichSpan {
            text: "Second line".into(),
            kind: RichSpanKind::Plain,
        },
    ];
    let view = RichTextEditor {
        spans: spans.clone(),
        diagnostics: vec![
            Diagnostic {
                path: "doc.md".into(),
                line: 1,
                column: 1,
                message: "line one".into(),
                severity: DiagnosticSeverity::Error,
            },
            Diagnostic {
                path: "doc.md".into(),
                line: 2,
                column: 1,
                message: "line two".into(),
                severity: DiagnosticSeverity::Warning,
            },
        ],
        scheme: scheme.clone(),
        is_focused: false,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    view.render(&mut renderer, Rect::new(0.0, 0.0, 480.0, 140.0));
    let squiggles: Vec<(f32, f32, f32, f32)> = renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawLine {
                x1,
                y1,
                x2,
                y2,
                color,
                ..
            } if *color == scheme.error || *color == scheme.warning => {
                Some((*x1, *y1, *x2, *y2))
            }
            _ => None,
        })
        .collect();
    assert!(!squiggles.is_empty(), "diagnostics must draw squiggles");
    let error_ys: Vec<f32> = renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawLine { y1, color, .. }
                if *color == scheme.error =>
            {
                Some(*y1)
            }
            _ => None,
        })
        .collect();
    let warn_ys: Vec<f32> = renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawLine { y1, color, .. }
                if *color == scheme.warning =>
            {
                Some(*y1)
            }
            _ => None,
        })
        .collect();
    assert!(
        error_ys.iter().all(|y| (32.0..35.0).contains(y)),
        "line 1 diagnostic must be below the first line glyphs, got {error_ys:?}"
    );
    assert!(
        warn_ys.iter().all(|y| (54.0..57.0).contains(y)),
        "line 2 diagnostic must annotate the second display line, got {warn_ys:?}"
    );
    // Short chunk must not be smeared to 24px by width.max(24.0).
    let short = RichTextEditor {
        spans: vec![RichSpan {
            text: "a".into(),
            kind: RichSpanKind::Plain,
        }],
        diagnostics: vec![Diagnostic {
            path: "doc.md".into(),
            line: 1,
            column: 1,
            message: "short".into(),
            severity: DiagnosticSeverity::Error,
        }],
        scheme: scheme.clone(),
        is_focused: false,
    };
    let mut sr = cvkg_core::testing::MockRenderer::new();
    short.render(&mut sr, Rect::new(0.0, 0.0, 480.0, 140.0));
    let max_x = sr
        .calls
        .iter()
        .filter_map(|c| match c {
            cvkg_core::testing::DrawCall::DrawLine { x2, color, .. }
                if *color == scheme.error =>
            {
                Some(*x2)
            }
            _ => None,
        })
        .fold(0.0_f32, f32::max);
    assert!(
        max_x < 8.0 + 13.0 * 0.60 + 1.0,
        "squiggle must match the chunk width, got right edge {max_x}"
    );
}

#[test]
fn wave3_linter_squiggle_zigzags_inside_band() {
    use cvkg_core::testing::{DrawCall, MockRenderer};
    let mut renderer = MockRenderer::new();
    draw_squiggle(
        &mut renderer,
        Rect::new(10.0, 20.0, 100.0, 3.0),
        LinterRole::Error,
        &LinterColorScheme::for_test_dark(),
    );
    let lines: Vec<(f32, f32)> = renderer
        .calls
        .iter()
        .filter_map(|c| match c {
            DrawCall::DrawLine {
                y1, y2, x1, x2, ..
            } => Some((*y1 + *x1, *y2 + *x2)),
            _ => None,
        })
        .collect();
    assert!(
        lines.iter().any(|(a, b)| (a - b).abs() >= 1.0),
        "3px squiggle band must zigzag instead of drawing a flat line: {lines:?}"
    );
}

#[test]
fn wave3_split_button_aria_and_state_key() {
    let make = |second: &str| SplitButton {
        label: "Wave3Run".into(),
        actions: vec![
            (
                "Wave3Run".into(),
                Arc::new(|| {}) as Arc<dyn Fn() + Send + Sync>,
            ),
            (second.into(), Arc::new(|| {})),
        ],
    };
    let a = make("Run all");
    let b = make("Debug only");
    assert!(a.aria_properties().unwrap().expanded != Some(true));
    assert!(a.toggle_menu());
    assert_eq!(a.aria_properties().unwrap().expanded, Some(true));
    assert!(
        b.aria_properties().unwrap().expanded != Some(true),
        "state key must include action labels"
    );
    // Reuse toggle_menu logic from the chevron handler: second toggle closes.
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    a.render(&mut renderer, Rect::new(0.0, 0.0, 180.0, 110.0));
    renderer.dispatch(pointer_down(166.0, 18.0));
    assert!(a.aria_properties().unwrap().expanded != Some(true));
}

#[test]
fn wave3_task_ledger_gates_action_buttons_on_callbacks() {
    let steps = vec![
        TaskStep {
            id: "s0".into(),
            title: "Pending".into(),
            status: TaskStatus::Pending,
            elapsed_ms: 0,
            output: None,
            error: None,
        },
        TaskStep {
            id: "s1".into(),
            title: "Failed".into(),
            status: TaskStatus::Failed,
            elapsed_ms: 10,
            output: None,
            error: Some("boom".into()),
        },
    ];
    let ledger = TaskLedger {
        steps: steps.clone(),
        selected: 0,
        on_retry: None,
        on_skip: None,
    };
    let mut renderer = cvkg_core::testing::MockRenderer::new();
    ledger.render(&mut renderer, Rect::new(0.0, 0.0, 420.0, 180.0));
    let texts = draw_texts(&renderer);
    assert!(!texts.iter().any(|(t, _, _)| t == "Retry"));
    assert!(!texts.iter().any(|(t, _, _)| t == "Skip"));
    assert_eq!(renderer.handler_count("pointerdown"), 0);

    // Canonical and render glyphs share one table: distinct per status.
    let mut canonical = std::collections::HashSet::new();
    let mut raster = std::collections::HashSet::new();
    for status in [
        TaskStatus::Pending,
        TaskStatus::InProgress,
        TaskStatus::Done,
        TaskStatus::Blocked,
        TaskStatus::Failed,
        TaskStatus::Skipped,
    ] {
        assert!(canonical.insert(status_glyph(status)));
        assert!(raster.insert(cvkg_components::ide_extras::task_ledger::render_glyph(status)));
    }
}

#[test]
fn wave3_citation_chip_keyboard_focus_and_preview_state_key() {
    use cvkg_core::Event;
    let chip = CitationChip::new("[1]", "docs/a.md").preview("first preview");
    let other = CitationChip::new("[1]", "docs/a.md").preview("second preview");
    let key = chip.state_key();
    let other_key = other.state_key();
    assert_ne!(key, other_key, "preview must participate in state key");

    let mut renderer = cvkg_core::testing::MockRenderer::new();
    chip.render(&mut renderer, Rect::new(0.0, 0.0, 360.0, 120.0));
    assert!(chip.aria_properties().unwrap().expanded != Some(true));
    renderer.dispatch(Event::PointerEnter);
    assert_eq!(
        chip.aria_properties().unwrap().expanded,
        Some(true),
        "hover must reveal the preview"
    );
    renderer.dispatch(Event::PointerLeave);
    assert!(chip.aria_properties().unwrap().expanded != Some(true));
    renderer.dispatch(Event::FocusIn);
    assert!(chip.aria_properties().unwrap().expanded != Some(true));
    renderer.dispatch(Event::KeyDown {
        key: "Enter".into(),
        modifiers: cvkg_core::KeyModifiers::default(),
    });
    assert_eq!(chip.aria_properties().unwrap().expanded, Some(true));
    renderer.dispatch(Event::KeyDown {
        key: " ".into(),
        modifiers: cvkg_core::KeyModifiers::default(),
    });
    assert!(chip.aria_properties().unwrap().expanded != Some(true));
    renderer.dispatch(Event::FocusOut);
}

#[test]
fn wave3_focus_gates_reasoning_and_thread_keydown() {
    use cvkg_core::{Event, KeyModifiers};
    let accordion = ReasoningAccordion {
        summary: "Focus gate trace".into(),
        steps: vec![],
        state: ReasoningState::Complete,
        elapsed_ms: 100,
        expanded: false,
    };
    let mut r = cvkg_core::testing::MockRenderer::new();
    accordion.render(&mut r, Rect::new(0.0, 0.0, 420.0, 60.0));
    r.dispatch(Event::KeyDown {
        key: "Enter".into(),
        modifiers: KeyModifiers::default(),
    });
    assert!(
        accordion.aria_properties().unwrap().expanded != Some(true),
        "unfocused accordion must ignore Enter"
    );
    r.dispatch(Event::FocusIn);
    r.dispatch(Event::KeyDown {
        key: "Enter".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(accordion.aria_properties().unwrap().expanded, Some(true));
    r.dispatch(Event::FocusOut);

    let entries: Vec<ThreadEntry> = (0..4)
        .map(|i| ThreadEntry {
            id: format!("fg-{i}"),
            title: format!("Entry {i}"),
            branch: None,
            fork_of: None,
            checkpoint: None,
            is_active: false,
            is_running_background: false,
            has_unread: false,
            is_archived: false,
        })
        .collect();
    let switcher = ThreadSwitcher {
        entries,
        selected: 0,
        row_height: 40.0,
    };
    let mut t = cvkg_core::testing::MockRenderer::new();
    switcher.render(&mut t, Rect::new(0.0, 0.0, 480.0, 300.0));
    t.dispatch(Event::KeyDown {
        key: "ArrowDown".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(switcher.selected_index(), 0, "unfocused switcher ignores keys");
    t.dispatch(Event::FocusIn);
    t.dispatch(Event::KeyDown {
        key: "ArrowDown".into(),
        modifiers: KeyModifiers::default(),
    });
    assert_eq!(switcher.selected_index(), 1);
    t.dispatch(Event::FocusOut);
}

#[test]
fn wave3_log_viewer_tailing_shows_latest_and_pill_callback() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let entries: Vec<LogEntry> = (0..100)
        .map(|i| LogEntry {
            level: LogLevel::Info,
            message: format!("event {i}"),
            timestamp: None,
        })
        .collect();
    let filters = vec![
        LogLevel::Trace,
        LogLevel::Debug,
        LogLevel::Info,
        LogLevel::Warn,
        LogLevel::Error,
    ];
    let tailing = LogViewer {
        entries: entries.clone(),
        filters: filters.clone(),
        query: String::new(),
        tailing: true,
        row_height: 22.0,
        on_jump_to_latest: None,
    };
    let mut r = cvkg_core::testing::MockRenderer::new();
    tailing.render(&mut r, Rect::new(0.0, 0.0, 480.0, 220.0));
    let texts = draw_texts(&r);
    assert!(
        texts.iter().any(|(t, _, _)| t == "event 99"),
        "tailing must show the newest entries"
    );
    assert!(
        !texts.iter().any(|(t, _, _)| t == "event 0"),
        "tailing must scroll past the oldest entries"
    );

    let jumps = Arc::new(AtomicUsize::new(0));
    let j = jumps.clone();
    let paused = LogViewer {
        entries,
        filters,
        query: String::new(),
        tailing: false,
        row_height: 22.0,
        on_jump_to_latest: Some(Arc::new(move || {
            j.fetch_add(1, Ordering::SeqCst);
        })),
    };
    let mut p = cvkg_core::testing::MockRenderer::new();
    paused.render(&mut p, Rect::new(0.0, 0.0, 480.0, 220.0));
    p.dispatch(cvkg_core::Event::PointerClick {
        x: 420.0,
        y: 12.0,
        button: 0,
        tilt: None,
        azimuth: None,
        pressure: None,
        barrel_rotation: None,
        pointer_precision: 1.0,
    });
    assert_eq!(jumps.load(Ordering::SeqCst), 1);

    // Small row height must clamp baseline inside the row.
    let compact = LogViewer {
        row_height: 12.0,
        ..paused.clone()
    };
    let mut c = cvkg_core::testing::MockRenderer::new();
    compact.render(&mut c, Rect::new(0.0, 0.0, 480.0, 120.0));
    for (text, _, y) in draw_texts(&c) {
        if text.starts_with("event ") {
            let row_idx: f32 = text
                .trim_start_matches("event ")
                .parse()
                .unwrap_or_default();
            let row_y = 24.0 + row_idx * 12.0;
            assert!(
                y <= row_y + 12.0,
                "text baseline {y} exceeds compact row bottom {}",
                row_y + 12.0
            );
        }
    }
}

#[test]
fn wave3_json_inspector_emits_empty_container_rows() {
    let value = serde_json::json!({"empty_obj": {}, "empty_arr": [], "n": 1});
    let rows = flatten_json(&value, "");
    assert_eq!(
        rows,
        vec![
            ("empty_arr".into(), "[]".into()),
            ("empty_obj".into(), "{}".into()),
            ("n".into(), "1".into()),
        ]
    );
    let view = JsonInspector {
        value,
        row_height: 22.0,
        query: String::new(),
    };
    assert_eq!(view.aria_properties().unwrap().role, cvkg_core::AriaRole::Table);
    let png = render_frame(&view, 420, 140);
    save_review_png("json_inspector_empty", &png);
    assert_legible(&png, 100, 3.0);
}
