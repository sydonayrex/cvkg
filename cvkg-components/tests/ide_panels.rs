#[path = "common/ide_visual.rs"]
mod ide_visual;

use cvkg_components::ide_project_panel::{
    CallStackPanel, DebugConsole, IdePanelPalette, ProblemsPanel, VariablesPanel,
};
use cvkg_core::Rect;
use cvkg_core::ide::file_model::{Diagnostic, DiagnosticSeverity, StackFrame};
use ide_visual::{
    assert_legible, assert_region_not_background, ide_background_rgba, render_frame,
    save_review_png,
};
use std::path::PathBuf;

fn diagnostics() -> Vec<Diagnostic> {
    let long_message = "x".repeat(300);
    vec![
        Diagnostic {
            path: PathBuf::from("proj/src/main.rs"),
            line: 12,
            column: 7,
            message: long_message,
            severity: DiagnosticSeverity::Error,
        },
        Diagnostic {
            path: PathBuf::from("proj/src/editor/gutter.rs"),
            line: 48,
            column: 3,
            message: "unused variable: `line_count`".into(),
            severity: DiagnosticSeverity::Warning,
        },
        Diagnostic {
            path: PathBuf::from("proj/src/lib.rs"),
            line: 3,
            column: 1,
            message: "consider documenting this module".into(),
            severity: DiagnosticSeverity::Info,
        },
        Diagnostic {
            path: PathBuf::from("proj/tests/ide_panels.rs"),
            line: 99,
            column: 2,
            message: "hint: prefer assert_eq!".into(),
            severity: DiagnosticSeverity::Hint,
        },
    ]
}

fn frames() -> Vec<StackFrame> {
    vec![
        StackFrame {
            name: "cvkg_components::ide_project_panel::ProblemsPanel::render".into(),
            path: PathBuf::from("proj/src/ide_project_panel.rs"),
            line: 142,
        },
        StackFrame {
            name: "cvkg_core::view::View::render".into(),
            path: PathBuf::from(
                "proj/src/ide_project_panel.rs/very/deep/nested/path/that/keeps/going/and/going/and/going.rs",
            ),
            line: 88,
        },
        StackFrame {
            name: "main".into(),
            path: PathBuf::from("proj/src/main.rs"),
            line: 21,
        },
    ]
}

#[test]
fn problems_panel_renders_legible_rows_with_long_message() {
    let panel = ProblemsPanel {
        diagnostics: diagnostics(),
        selected: 0,
    };
    let png = render_frame(&panel, 460, 160);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 460.0, 24.0),
        ide_background_rgba(),
        60,
    );
    save_review_png("problems", &png);
}

#[test]
fn call_stack_panel_renders_legible_rows() {
    let panel = CallStackPanel {
        frames: frames(),
        selected: 1,
    };
    let png = render_frame(&panel, 460, 120);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 460.0, 24.0),
        ide_background_rgba(),
        60,
    );
    save_review_png("callstack", &png);
}

#[test]
fn variables_panel_renders_legible_name_value_rows() {
    let panel = VariablesPanel {
        variables: vec![
            ("workspace_root".into(), "/D/rex/projects/cvkg".into()),
            ("diagnostics".into(), "Vec<Diagnostic> (4)".into()),
            ("selected".into(), "0".into()),
            (
                "very_long_variable_name_that_must_be_truncated".into(),
                "x".repeat(300),
            ),
        ],
    };
    let png = render_frame(&panel, 460, 120);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 460.0, 24.0),
        ide_background_rgba(),
        60,
    );
    save_review_png("variables", &png);
}

#[test]
fn debug_console_renders_legible_log_lines() {
    let console = DebugConsole {
        lines: vec![
            "> cargo test -p cvkg-components --test ide_panels".into(),
            "running 4 tests".into(),
            "test problems_panel_renders_legible_rows_with_long_message ... ok".into(),
            "test result: ok. 4 passed; 0 failed".into(),
        ],
    };
    let png = render_frame(&console, 460, 120);
    assert_legible(&png, 200, 3.0);
    assert_region_not_background(
        &png,
        Rect::new(0.0, 0.0, 460.0, 24.0),
        ide_background_rgba(),
        60,
    );
    save_review_png("console", &png);
}

#[test]
fn panel_palette_default_uses_theme_and_builder_overrides() {
    let base = IdePanelPalette::default();
    let custom = base
        .clone()
        .with_error([1.0, 0.2, 0.3, 1.0])
        .with_warning([1.0, 0.7, 0.2, 1.0])
        .with_info([0.4, 0.7, 1.0, 1.0])
        .with_hint([0.6, 0.7, 0.8, 1.0])
        .with_selected_bg([0.2, 0.3, 0.4, 1.0]);
    assert_eq!(custom.error, [1.0, 0.2, 0.3, 1.0]);
    assert_eq!(custom.warning, [1.0, 0.7, 0.2, 1.0]);
    assert_eq!(custom.info, [0.4, 0.7, 1.0, 1.0]);
    assert_eq!(custom.hint, [0.6, 0.7, 0.8, 1.0]);
    assert_eq!(custom.selected_bg, [0.2, 0.3, 0.4, 1.0]);
    assert_eq!(base.error, cvkg_components::theme::error_color());
}
