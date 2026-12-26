#[path = "common/ide_visual.rs"]
mod ide_visual;

#[test]
fn root_exports_compile() {
    #[allow(unused_imports)]
    use cvkg_components::{
        ArtifactPane, CitationChip, JsonInspector, LinterColorScheme, LinterPalette, LinterRole,
        LogEntry, LogLevel, LogViewer, ReasoningAccordion, RichSpan, RichSpanKind, RichTextEditor,
        SplitButton, StreamingMessageBubble, TaskLedger, TaskStep, ThreadEntry, ThreadSwitcher,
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
            line: 0,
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
