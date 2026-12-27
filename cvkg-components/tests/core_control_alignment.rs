//! Headless alignment checks for core interactive controls and the menu bar.
//!
//! Every label is verified against the `hud_layout` contract
//! (`cvkg_components::game::palette::hud_layout`) applied to the exact visual
//! anchor rect of its control (button face, tab/segment, checkbox box, select
//! row, menu bar item). Uses `MockRenderer` for exact coordinate assertions and
//! `SoftwareRenderer` PNGs for legibility/contrast with `ide_visual`.

use cvkg_components::chrome::nornir_bar::NornirBar;
use cvkg_components::game::palette::hud_layout;
use cvkg_components::interactive::hrungnirsegmented::SegmentedStyle;
use cvkg_components::interactive::select::Dropdown;
use cvkg_components::{
    Button, ButtonSize, ButtonVariant, Checkbox, HrungnirSegmented, Picker, SecureField, Select,
    Stepper, Toggle,
};
use cvkg_core::testing::{DrawCall, MockRenderer};
use cvkg_core::{MenuBar, MenuItem, Rect, Renderer, View};
use std::sync::Arc;

fn action(label: &str) -> MenuItem {
    MenuItem::Action {
        label: label.to_string(),
        shortcut: None,
        action: Arc::new(|| {}),
        enabled: true,
    }
}

#[path = "common/ide_visual.rs"]
mod ide_visual;

fn text_call<'a>(calls: &'a [DrawCall], text: &str) -> &'a DrawCall {
    calls
        .iter()
        .find(|c| matches!(c, DrawCall::DrawText { text: t, .. } if t == text))
        .unwrap_or_else(|| panic!("no DrawText call for {text:?}"))
}

fn assert_text_at(calls: &[DrawCall], text: &str, expected_x: f32, expected_y: f32) {
    match text_call(calls, text) {
        DrawCall::DrawText { x, y, size, .. } => {
            assert!(
                (x - expected_x).abs() < 0.01 && (y - expected_y).abs() < 0.01,
                "{text:?}: expected ({expected_x:.2}, {expected_y:.2}), got ({x:.2}, {y:.2}) (size {size})"
            );
            assert!(*size >= 11.0, "{text:?}: control label size {size} < 11px");
        }
        other => panic!("expected DrawText for {text:?}, got {other:?}"),
    }
}

fn centered_x(renderer: &mut dyn Renderer, anchor: Rect, text: &str, size: f32) -> f32 {
    hud_layout::center_x(renderer, anchor, text, size)
}

#[test]
fn button_label_is_centered_on_exact_face() {
    let mut r = MockRenderer::new();
    let face = Rect::new(40.0, 100.0, 180.0, 44.0);
    Button::new("Submit", || {})
        .variant(ButtonVariant::Default)
        .size(ButtonSize::Default)
        .render(&mut r, face);
    let expected_x = centered_x(&mut r, face, "Submit", 14.0);
    let expected_y = hud_layout::center_y(face, 14.0);
    assert_text_at(&r.calls, "Submit", expected_x, expected_y);
}

#[test]
fn toggle_label_shares_track_center_and_gap_rail() {
    let mut r = MockRenderer::new();
    let rect = Rect::new(20.0, 60.0, 220.0, 36.0);
    Toggle::new("Enable", true, |_| {}).render(&mut r, rect);
    let track = Rect::new(rect.x, rect.y + (rect.height - 20.0) / 2.0, 40.0, 20.0);
    let label_rect = Rect {
        x: track.x + track.width + hud_layout::GAP,
        y: track.y,
        width: rect.x + rect.width - track.x - track.width - hud_layout::GAP,
        height: track.height,
    };
    assert_text_at(
        &r.calls,
        "Enable",
        label_rect.x,
        hud_layout::center_y(label_rect, 14.0),
    );
}

#[test]
fn stepper_and_secure_field_align_to_their_face_rails() {
    let mut r = MockRenderer::new();
    let rect = Rect::new(10.0, 10.0, 220.0, 36.0);
    Stepper::new("Count", 7, |_| {}).render(&mut r, rect);
    let label_w = rect.width * 0.4;
    let label_rect = Rect::new(
        rect.x + hud_layout::PAD,
        rect.y,
        label_w - hud_layout::PAD,
        rect.height,
    );
    assert_text_at(
        &r.calls,
        "Count",
        label_rect.x,
        hud_layout::center_y(label_rect, 14.0),
    );
    let minus = Rect::new(rect.x + label_w, rect.y + 4.0, 30.0, rect.height - 8.0);
    let plus = Rect::new(
        rect.x + rect.width - 30.0 - 4.0,
        rect.y + 4.0,
        30.0,
        rect.height - 8.0,
    );
    let minus_x = centered_x(&mut r, minus, "-", 14.0);
    let minus_y = hud_layout::center_y(minus, 14.0);
    let plus_x = centered_x(&mut r, plus, "+", 14.0);
    let plus_y = hud_layout::center_y(plus, 14.0);
    assert_text_at(&r.calls, "-", minus_x, minus_y);
    assert_text_at(&r.calls, "+", plus_x, plus_y);
    let value_rect = Rect::new(
        minus.x + minus.width + hud_layout::GAP,
        rect.y,
        plus.x - minus.x - minus.width - hud_layout::GAP * 2.0,
        rect.height,
    );
    let val_x = centered_x(&mut r, value_rect, "7", 14.0);
    let val_y = hud_layout::center_y(value_rect, 14.0);
    assert_text_at(&r.calls, "7", val_x, val_y);

    let mut r = MockRenderer::new();
    let field = Rect::new(10.0, 60.0, 220.0, 36.0);
    SecureField::new("Password", "", |_| {}).render(&mut r, field);
    let text_rect = Rect::new(
        field.x + hud_layout::PAD,
        field.y,
        field.width - hud_layout::PAD * 2.0,
        field.height,
    );
    assert_text_at(
        &r.calls,
        "Password",
        text_rect.x,
        hud_layout::center_y(text_rect, 14.0),
    );
}

#[test]
fn segmented_labels_center_on_local_segment_cells() {
    let mut r = MockRenderer::new();
    let rect = Rect::new(0.0, 0.0, 240.0, 36.0);
    HrungnirSegmented::new(vec!["One".into(), "Two".into(), "Three".into()], 1)
        .style(SegmentedStyle::Glass)
        .render(&mut r, rect);
    let cell_w = rect.width / 3.0;
    for (i, label) in ["One", "Two", "Three"].iter().enumerate() {
        let cell = Rect::new(i as f32 * cell_w, 0.0, cell_w, rect.height);
        let text_x = centered_x(&mut r, cell, label, 12.0);
        let text_y = hud_layout::center_y(cell, 12.0);
        assert_text_at(&r.calls, label, text_x, text_y);
    }
}

#[test]
fn checkbox_label_and_tabs_align_to_box_and_tab_backings() {
    let mut r = MockRenderer::new();
    let rect = Rect::new(30.0, 50.0, 220.0, 30.0);
    Checkbox::new(true, |_| {})
        .label("Enable feature")
        .render(&mut r, rect);
    let box_size = 18.0;
    let box_rect = Rect::new(
        rect.x,
        rect.y + (rect.height - box_size) / 2.0,
        box_size,
        box_size,
    );
    let label_rect = Rect::new(
        box_rect.x + box_rect.width + hud_layout::GAP,
        rect.y,
        rect.x + rect.width - box_rect.x - box_rect.width - hud_layout::GAP,
        rect.height,
    );
    assert_text_at(
        &r.calls,
        "Enable feature",
        label_rect.x,
        hud_layout::center_y(label_rect, 14.0),
    );

    let mut r = MockRenderer::new();
    let tabs_rect = Rect::new(0.0, 0.0, 240.0, 80.0);
    let tabs = cvkg_components::interactive::Tabs::new()
        .tab("Alpha", cvkg_components::Text::new("A"))
        .tab("Beta", cvkg_components::Text::new("B"));
    tabs.render(&mut r, tabs_rect);
    let tab_w = tabs_rect.width / 2.0;
    for (i, label) in ["Alpha", "Beta"].iter().enumerate() {
        let tab = Rect::new(tabs_rect.x + i as f32 * tab_w, tabs_rect.y, tab_w, 36.0);
        let text_x = centered_x(&mut r, tab, label, 14.0);
        let text_y = hud_layout::center_y(tab, 14.0);
        assert_text_at(&r.calls, label, text_x, text_y);
    }
}

#[test]
fn select_dropdown_and_picker_share_label_and_chevron_rails() {
    let chevron_size = 14.0;
    {
        let rect = Rect::new(20.0, 20.0, 220.0, 36.0);
        let mut r = MockRenderer::new();
        Select::new("Choose")
            .option("First", 1u32)
            .option("Second", 2u32)
            .selected(1)
            .render(&mut r, rect);
        let chevron = Rect::new(
            rect.x + rect.width - hud_layout::PAD - chevron_size,
            rect.y,
            chevron_size,
            rect.height,
        );
        let label = Rect::new(
            rect.x + hud_layout::PAD,
            rect.y,
            chevron.x - hud_layout::GAP - rect.x - hud_layout::PAD,
            rect.height,
        );
        assert_text_at(
            &r.calls,
            "Second",
            label.x,
            hud_layout::center_y(label, 14.0),
        );
        let chevron_x = centered_x(&mut r, chevron, "▼", 12.0);
        let chevron_y = hud_layout::center_y(chevron, 12.0);
        assert_text_at(&r.calls, "▼", chevron_x, chevron_y);

        let mut r = MockRenderer::new();
        Dropdown::new(0, vec!["Alpha".into(), "Beta".into()], |_| {}).render(&mut r, rect);
        assert_text_at(
            &r.calls,
            "Alpha",
            label.x,
            hud_layout::center_y(label, 14.0),
        );
        let chevron_x = centered_x(&mut r, chevron, "▼", 12.0);
        let chevron_y = hud_layout::center_y(chevron, 12.0);
        assert_text_at(&r.calls, "▼", chevron_x, chevron_y);

        let mut r = MockRenderer::new();
        Picker::new(1, vec!["One".into(), "Two".into()], |_| {}).render(&mut r, rect);
        assert_text_at(&r.calls, "Two", label.x, hud_layout::center_y(label, 14.0));
        let chevron_x = centered_x(&mut r, chevron, "▼", 12.0);
        let chevron_y = hud_layout::center_y(chevron, 12.0);
        assert_text_at(&r.calls, "▼", chevron_x, chevron_y);
    }
}

#[test]
fn nornir_bar_items_center_on_measured_item_rects() {
    let mut r = MockRenderer::new();
    let mut menu = MenuBar::new();
    menu.add_item(action("File"));
    menu.add_item(MenuItem::Submenu {
        label: "Edit".into(),
        items: vec![action("Undo")],
    });
    let bar = NornirBar::new(menu);
    let rect = Rect::new(0.0, 0.0, 400.0, 28.0);
    bar.render(&mut r, rect);

    let mut x = rect.x + hud_layout::PAD;
    for label in ["File", "Edit"] {
        let measured = r.measure_text(label, 13.0).0;
        let item = Rect::new(x, rect.y, measured + hud_layout::PAD * 2.0, 28.0);
        let text_x = centered_x(&mut r, item, label, 13.0);
        let text_y = hud_layout::center_y(item, 13.0);
        assert_text_at(&r.calls, label, text_x, text_y);
        x += item.width;
    }
}

/// Composite fixture for headless PNG verification of core controls.
struct CoreControlsFixture;

impl View for CoreControlsFixture {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
        Button::new("Submit", || {})
            .variant(ButtonVariant::Default)
            .render(renderer, Rect::new(20.0, 20.0, 180.0, 44.0));
        HrungnirSegmented::new(vec!["One".into(), "Two".into(), "Three".into()], 1)
            .render(renderer, Rect::new(220.0, 20.0, 240.0, 44.0));
        Checkbox::new(true, |_| {})
            .label("Enable feature")
            .render(renderer, Rect::new(20.0, 90.0, 220.0, 30.0));
        Select::new("Choose")
            .option("Alpha", 1u32)
            .option("Beta", 2u32)
            .selected(1)
            .render(renderer, Rect::new(260.0, 86.0, 200.0, 36.0));
        let mut menu = MenuBar::new();
        menu.add_item(action("File"));
        menu.add_item(action("Edit"));
        NornirBar::new(menu).render(renderer, Rect::new(0.0, 150.0, 480.0, 28.0));
    }
}

#[test]
fn core_controls_render_legibly_with_contrasting_text_on_backings() {
    let png = ide_visual::render_frame(&CoreControlsFixture, 480, 200);
    ide_visual::assert_legible(&png, 150, 3.0);
    ide_visual::assert_region_contrast(&png, Rect::new(20.0, 20.0, 180.0, 44.0), 4.5, 0.015);
    ide_visual::assert_region_contrast(&png, Rect::new(220.0, 20.0, 240.0, 44.0), 4.5, 0.015);
    ide_visual::assert_region_contrast(&png, Rect::new(260.0, 86.0, 200.0, 36.0), 4.5, 0.015);
    ide_visual::assert_region_contrast(&png, Rect::new(0.0, 150.0, 480.0, 28.0), 4.5, 0.01);
    ide_visual::save_review_png("core_control_alignment", &png);
}
