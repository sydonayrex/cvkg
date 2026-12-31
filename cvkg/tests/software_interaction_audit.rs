//! Software-session interaction audit for focusable/form/select components
//! rendered through a positioned layout slot.

use cvkg::headless::SoftwareSession;
use cvkg::prelude::*;
use cvkg_components::native_select::NativeSelect;
use cvkg_components::{
    AlertDialog, BifrostTabs, Combobox, ConfirmationDialog, MentionInput, Popconfirm, Popover,
    Slider,
};
use cvkg_core::{EventResponse, Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex, MutexGuard};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

struct Slot<V> {
    rect: Rect,
    child: V,
}

impl<V: View> View for Slot<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
        renderer.push_vnode(self.rect, "AuditSlot");
        self.child.render(
            renderer,
            Rect::new(0.0, 0.0, self.rect.width, self.rect.height),
        );
        renderer.pop_vnode();
    }
}

#[test]
fn slider_click_maps_world_x_to_value_under_offset() {
    let values = Arc::new(Mutex::new(Vec::<f32>::new()));
    let log = values.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(100.0, 80.0, 280.0, 38.0),
            child: Slider::new(0.5, 0.0..=1.0, move |v| lock(&log).push(v)),
        },
        600,
        300,
    );
    session.render();
    let slider = session
        .find_interactive("Slider")
        .unwrap_or_else(|| panic!("slider node"));
    // Track is inset 8px from each side.
    let track_x = slider.rect.x + 8.0;
    let track_w = slider.rect.width - 16.0;
    assert_eq!(
        session.click(
            track_x + track_w * 0.25,
            slider.rect.y + slider.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(
        session.click(track_x + track_w * 0.8, slider.rect.y + 10.0),
        EventResponse::Handled
    );
    let got = lock(&values).clone();
    assert_eq!(got.len(), 2);
    assert!((got[0] - 0.25).abs() < 0.02, "first value was {}", got[0]);
    assert!((got[1] - 0.8).abs() < 0.02, "second value was {}", got[1]);
}

#[test]
fn combobox_opens_selects_and_does_not_reopen_on_bubble() {
    let selected = Arc::new(Mutex::new(Vec::<Option<usize>>::new()));
    let log = selected.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(100.0, 100.0, 240.0, 38.0),
            child: Combobox::new(vec![
                "Alpha".to_string(),
                "Beta".to_string(),
                "Gamma".to_string(),
            ])
            .placeholder("combobox-audit")
            .on_change(move |idx| lock(&log).push(idx)),
        },
        600,
        400,
    );
    session.render();
    let trigger = session
        .find_interactive("Combobox")
        .unwrap_or_else(|| panic!("combobox trigger"));
    assert_eq!(
        session.click(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    let items: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "ComboboxItem")
        .collect();
    assert_eq!(items.len(), 3);
    // Dropdown starts below the field and each item is a 32px row.
    assert!(items[0].rect.y >= trigger.rect.y + trigger.rect.height + 2.0);
    let second = &items[1];
    assert_eq!(
        session.click(
            second.rect.x + second.rect.width * 0.5,
            second.rect.y + second.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&selected).clone(), vec![Some(1)]);
    session.render();
    assert!(
        !session
            .interactive_nodes()
            .iter()
            .any(|n| n.component_type == "ComboboxItem"),
        "selecting an item must close the dropdown and root bubble must not reopen it"
    );
}

#[test]
fn mention_input_suggestion_hit_boxes_match_visible_rows() {
    let changed = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = changed.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(120.0, 80.0, 360.0, 48.0),
            child: MentionInput::new()
                .value("@")
                .users(vec!["alice".to_string(), "bob".to_string()])
                .on_change(move |value| lock(&log).push(value)),
        },
        700,
        400,
    );
    session.render();
    let options: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "MentionOption")
        .collect();
    assert_eq!(options.len(), 2);
    assert!(options[0].rect.y >= 80.0 + 48.0 + 4.0);
    for option in &options {
        let hit = session.hit_test(
            option.rect.x + option.rect.width * 0.5,
            option.rect.y + option.rect.height * 0.5,
        );
        assert_eq!(hit, Some(option.id));
    }
    let first = &options[0];
    assert_eq!(
        session.click(
            first.rect.x + first.rect.width * 0.5,
            first.rect.y + first.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&changed).clone(), vec!["alice ".to_string()]);
}

#[test]
fn native_select_opens_clicks_option_and_closes_at_offset() {
    let picked = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = picked.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(100.0, 90.0, 220.0, 36.0),
            child: NativeSelect::new(
                vec![
                    ("en".to_string(), "English".to_string()),
                    ("fr".to_string(), "French".to_string()),
                    ("de".to_string(), "German".to_string()),
                ],
                "en",
                move |value| lock(&log).push(value),
            )
            .value("native-select-audit"),
        },
        600,
        400,
    );
    session.render();
    let trigger = session
        .find_interactive("NativeSelect")
        .unwrap_or_else(|| panic!("native select trigger"));
    assert_eq!(
        session.click(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    let options: Vec<_> = session
        .interactive_nodes()
        .into_iter()
        .filter(|n| n.component_type == "NativeSelectOption")
        .collect();
    assert_eq!(options.len(), 3);
    let first_opt_y = trigger.rect.y + trigger.rect.height + 4.0 + 18.0;
    assert!((options[0].rect.y + options[0].rect.height * 0.5 - first_opt_y).abs() < 0.01);
    let second = &options[1];
    assert_eq!(
        session.click(
            second.rect.x + second.rect.width * 0.5,
            second.rect.y + second.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&picked).clone(), vec!["fr".to_string()]);
    session.render();
    assert!(
        !session
            .interactive_nodes()
            .iter()
            .any(|n| n.component_type == "NativeSelectOption"),
        "selecting an option should close NativeSelect"
    );
}

#[test]
fn popover_toggles_from_trigger_and_closes_from_backdrop_under_offset() {
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(90.0, 70.0, 480.0, 300.0),
            child: Popover::new(Button::new("Open", || {}), Text::new("Popover body")),
        },
        700,
        450,
    );
    session.render();
    let trigger = session
        .find_interactive("Open")
        .unwrap_or_else(|| panic!("popover trigger"));
    assert!(trigger.rect.width > 0.0 && trigger.rect.height > 0.0);
    assert_eq!(
        session.click(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    assert!(
        session
            .interactive_nodes()
            .iter()
            .any(|n| n.component_type == "PopoverBackdrop"),
        "popover should open on trigger click"
    );
    // Click far outside the popover card/trigger to dismiss via backdrop.
    assert_eq!(session.click(5.0, 5.0), EventResponse::Handled);
    session.render();
    assert!(
        !session
            .interactive_nodes()
            .iter()
            .any(|n| n.component_type == "PopoverBackdrop"),
        "popover should close on outside click"
    );
}

#[test]
fn tabs_close_button_does_not_also_select_the_tab() {
    let selected = Arc::new(Mutex::new(Vec::<usize>::new()));
    let closed = Arc::new(Mutex::new(Vec::<usize>::new()));
    let sel = selected.clone();
    let cls = closed.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(50.0, 60.0, 400.0, 44.0),
            child: BifrostTabs::new(
                vec!["One".to_string(), "Two".to_string(), "Three".to_string()],
                0,
                move |idx| lock(&sel).push(idx),
            )
            .closable(true)
            .on_close(move |idx| lock(&cls).push(idx)),
        },
        600,
        250,
    );
    session.render();
    let tab_w = 400.0 / 3.0;
    let close_x = 50.0 + tab_w + tab_w - 24.0 - 4.0 + 12.0;
    let close_y = 60.0 + (44.0 - 24.0) / 2.0 + 12.0;
    assert_eq!(session.click(close_x, close_y), EventResponse::Handled);
    assert_eq!(lock(&closed).clone(), vec![1]);
    assert!(
        lock(&selected).is_empty(),
        "close click must not select tab 1"
    );

    let tab_x = 50.0 + tab_w + tab_w * 0.5;
    assert_eq!(session.click(tab_x, close_y), EventResponse::Handled);
    assert_eq!(lock(&selected).clone(), vec![1]);
}

#[test]
fn alert_and_confirmation_dialog_buttons_are_clickable() {
    let closes = Arc::new(Mutex::new(0usize));
    let c_log = closes.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(0.0, 0.0, 600.0, 400.0),
            child: AlertDialog::new("Delete?")
                .description("This cannot be undone")
                .open(true)
                .on_close_cb(move || *lock(&c_log) += 1),
        },
        600,
        400,
    );
    session.render();
    let nodes = session.interactive_nodes();
    let cancel = nodes
        .iter()
        .find(|n| n.component_type == "AlertDialog:Cancel")
        .cloned()
        .unwrap_or_else(|| panic!("alert cancel node"));
    let confirm = nodes
        .iter()
        .find(|n| n.component_type == "AlertDialog:Confirm")
        .cloned()
        .unwrap_or_else(|| panic!("alert confirm node"));
    assert_eq!(
        session.click(
            cancel.rect.x + cancel.rect.width * 0.5,
            cancel.rect.y + cancel.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&closes).clone(), 1);
    assert_eq!(
        session.click(
            confirm.rect.x + confirm.rect.width * 0.5,
            confirm.rect.y + confirm.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&closes).clone(), 2);

    let confirmed = Arc::new(Mutex::new(0usize));
    let cancelled = Arc::new(Mutex::new(0usize));
    let cc = confirmed.clone();
    let ca = cancelled.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(0.0, 0.0, 600.0, 400.0),
            child: ConfirmationDialog::new("Delete item?")
                .message("This cannot be undone")
                .open(true)
                .on_confirm_cb(move || *lock(&cc) += 1)
                .on_cancel_cb(move || *lock(&ca) += 1),
        },
        600,
        400,
    );
    session.render();
    let nodes = session.interactive_nodes();
    let cancel = nodes
        .iter()
        .find(|n| n.component_type == "ConfirmationDialog:Cancel")
        .cloned()
        .unwrap_or_else(|| panic!("confirmation cancel node"));
    let confirm = nodes
        .iter()
        .find(|n| n.component_type == "ConfirmationDialog:Confirm")
        .cloned()
        .unwrap_or_else(|| panic!("confirmation confirm node"));
    assert_eq!(
        session.click(
            cancel.rect.x + cancel.rect.width * 0.5,
            cancel.rect.y + cancel.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&cancelled).clone(), 1);
    assert_eq!(
        session.click(
            confirm.rect.x + confirm.rect.width * 0.5,
            confirm.rect.y + confirm.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&confirmed).clone(), 1);
}

#[test]
fn popconfirm_yes_button_confirms_and_closes_overlay() {
    let confirmed = Arc::new(Mutex::new(0usize));
    let log = confirmed.clone();
    let mut session = SoftwareSession::new(
        Slot {
            rect: Rect::new(100.0, 80.0, 160.0, 36.0),
            child: Popconfirm::new(Button::new("Delete", || {}), "Are you sure?")
                .on_confirm(move || *lock(&log) += 1),
        },
        500,
        350,
    );
    session.render();
    let trigger = session
        .find_interactive("Delete")
        .unwrap_or_else(|| panic!("popconfirm trigger"));
    assert_eq!(
        session.click(
            trigger.rect.x + trigger.rect.width * 0.5,
            trigger.rect.y + trigger.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    session.render();
    let yes = session
        .find_interactive("Yes")
        .unwrap_or_else(|| panic!("popconfirm yes button"));
    assert_eq!(
        session.click(
            yes.rect.x + yes.rect.width * 0.5,
            yes.rect.y + yes.rect.height * 0.5
        ),
        EventResponse::Handled
    );
    assert_eq!(lock(&confirmed).clone(), 1);
    session.render();
    assert!(
        session.find_interactive("Yes").is_none(),
        "confirming should dismiss the Popconfirm overlay"
    );
}

#[test]
fn composition_composites_render_in_software_session() {
    use cvkg_components::{KeystoneDock, MetricTile, SetupShell, StatusChip, StatusVariant};
    use cvkg_layout::AtomRegistry;

    let mut reg = AtomRegistry::new();
    let shell = SetupShell::new(&mut reg, "Setup", "Appearance", vec!["General", "Theme"])
        .topbar_height(56.0)
        .content(MetricTile::new(&mut reg, "Tasks", "12", "gold-2"));
    let chip = StatusChip::new(&mut reg, "Ready", StatusVariant::Success);
    let dock = KeystoneDock::new(&mut reg, vec!["Home", "Setup"]).active(1);
    assert_eq!(reg.unique_atom_count(), 17);
    assert!(!chip.compiled().atoms.is_empty());
    assert_eq!(
        dock.hit_target(0, Rect::new(0.0, 0.0, 300.0, 56.0))
            .map(|r| r.width),
        Some(44.0)
    );

    let mut session = SoftwareSession::new(shell, 640, 360);
    session.render();
    assert!(session.rgba().iter().any(|&b| b != 0));
    assert!(!session.vdom().nodes.is_empty());

    // Focus signature capture survives a VDOM rebuild.
    let first = session.vdom().focused_signature();
    assert_eq!(first, None);
    let root = session.vdom().root.expect("vdom root");
    session.vdom().focus_node(root);
    let sig = session.vdom().focused_signature().expect("focus signature");
    session.render();
    assert!(session.vdom().focused_signature().is_some());
    assert!(!sig.component_type.is_empty());
}

#[test]
fn software_session_draws_registered_png_across_rebuilds() {
    use cvkg_core::Renderer;
    use image::{ImageFormat, Rgba, RgbaImage};

    struct PngLogo;
    impl View for PngLogo {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.draw_image("logo", rect);
        }
    }

    let src = RgbaImage::from_fn(2, 2, |x, _| {
        if x == 0 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 0, 255, 255])
        }
    });
    let mut png = std::io::Cursor::new(Vec::new());
    src.write_to(&mut png, ImageFormat::Png)
        .expect("encode png");

    let mut session = SoftwareSession::new(PngLogo, 4, 1);
    session.load_image("logo", png.into_inner());
    for _ in 0..2 {
        session.render();
        let px = session.rgba();
        assert!(px[0] > px[4], "left should be redder: {:?}", &px[0..8]);
        assert!(px[10] < px[14], "right should be bluer");
        assert!(
            px[4] > 0 && px[4] < 255,
            "bilinear midpoint expected, got {}",
            px[4]
        );
    }
}

#[test]
fn software_session_draws_registered_svg_across_rebuilds() {
    struct SvgIcon;
    impl View for SvgIcon {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.draw_svg("icon", rect);
        }
    }

    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#00ff00"/></svg>"##;
    let mut session = SoftwareSession::new(SvgIcon, 16, 16);
    session.load_svg("icon", svg.to_vec());
    for _ in 0..2 {
        session.render();
        let px = session.rgba();
        // RGBA byte 1 = green channel at center pixel.
        assert!(px[4 * (8 * 16 + 8) + 1] > 200, "expected green SVG fill");
    }
}

#[test]
fn software_session_persists_textures_and_heatmaps() {
    struct MediaView;
    impl View for MediaView {
        type Body = Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.draw_texture(0, Rect::new(0.0, 0.0, rect.width, 4.0));
            renderer.draw_heatmap("heat", Rect::new(0.0, 4.0, rect.width, 4.0), "default");
        }
    }

    let mut session = SoftwareSession::new(MediaView, 4, 8);
    let id = session
        .register_texture(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255])
        .expect("register");
    assert_eq!(id, 0);
    session.upload_data_texture("heat", vec![0.0, 1.0], 2, 1);
    for _ in 0..2 {
        session.render();
        let px = session.rgba();
        let c0 = &px[0..4];
        let c3 = &px[12..16];
        assert!(
            c0[0] > c3[0] && c0[2] < c3[2],
            "texture bilinear ramp: {c0:?} {c3:?}"
        );
        let low = &px[4 * (4 * 4)..4 * (4 * 4) + 4];
        let high = &px[4 * (4 * 4 + 3)..4 * (4 * 4 + 3) + 4];
        assert!(
            low[2] > low[0] && high[0] > low[0],
            "heatmap ramp: {low:?} {high:?}"
        );
    }
}
