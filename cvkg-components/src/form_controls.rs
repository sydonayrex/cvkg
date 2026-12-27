//! Form control components.
//!
//! Label -- form label with required indicator.
//! DateTimePicker -- combined date and time picker.
//! Link -- tappable link with underline.
//! SearchField -- search input with icon.
//! SearchSuggestions -- search suggestion dropdown.
//! Tag -- small dismissible tag/label.
//!
//! All components use cvkg theme system (theme::*) for full themability.

use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, Size, SizeProposal, View};
use std::hash::{Hash, Hasher};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

fn next_widget_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn widget_hash(id: u64, name: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    name.hash(&mut h);
    h.finish()
}

// ----------------------------------------------------------------------------
// Label -- form label with required indicator
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Label {
    /// Label text.
    pub text: String,
    /// Font size.
    pub font_size: f32,
    /// Text color.
    pub color: [f32; 4],
    /// Whether the label is required (shows asterisk).
    pub required: bool,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Label {
    /// Create a new Label.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            font_size: 14.0,
            color: theme::text(),
            required: false,
            companions: CompanionBundle::focusable()
                .with_role("label")
                .with_label(text.to_string()),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set font size.
    pub fn font_size(mut self, s: f32) -> Self {
        self.font_size = s;
        self
    }

    /// Set text color.
    pub fn color(mut self, c: [f32; 4]) -> Self {
        self.color = c;
        self
    }

    /// Set required.
    pub fn required(mut self, r: bool) -> Self {
        self.required = r;
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl View for Label {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions(rect, "Label", self.companions.to_vec());
        renderer.register_a11y("label", &self.text);
        let world_id = {
            use std::collections::hash_map::DefaultHasher as H;
            use std::hash::{Hash, Hasher};
            let mut s = H::new();
            self.text.hash(&mut s);
            s.finish()
        };
        self.world.begin(renderer, world_id);
        let display = if self.required {
            format!("{} *", self.text)
        } else {
            self.text.clone()
        };
        renderer.draw_text_raw(
            &display,
            rect.x,
            rect.y + self.font_size,
            self.font_size,
            self.color,
        );
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let (tw, th) = renderer.measure_text(&self.text, self.font_size);
        Size {
            width: tw + if self.required { 12.0 } else { 0.0 },
            height: th,
        }
    }
}

// ----------------------------------------------------------------------------
// DateTimePicker -- combined date and time picker
// ----------------------------------------------------------------------------

/// Persistent state for the combined date + time popover.
#[derive(Clone, Copy, Debug)]
struct DateTimeState {
    open: bool,
    day: u8,
    month: u8,
    year: u32,
    hour: u8,
    minute: u8,
}

#[derive(Clone)]
pub struct DateTimePicker {
    /// Stable id for persistent popover + selection state.
    instance_id: u64,
    /// Selected hour (0-23).
    pub hour: u8,
    /// Selected minute (0-59).
    pub minute: u8,
    /// Selected day (1-31).
    pub day: u8,
    /// Selected month (1-12).
    pub month: u8,
    /// Selected year.
    pub year: u32,
    /// Whether the picker is open.
    pub open: bool,
    /// Picker width.
    pub width: f32,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Callback fired with `(day, month, year, hour, minute)` on changes.
    pub on_change: Option<Arc<dyn Fn((u8, u8, u32, u8, u8)) + Send + Sync>>,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl DateTimePicker {
    /// Create a new DateTimePicker.
    pub fn new() -> Self {
        Self {
            instance_id: next_widget_id(),
            hour: 12,
            minute: 0,
            day: 1,
            month: 1,
            year: 2024,
            open: false,
            width: 300.0,
            on_change: None,
            companions: CompanionBundle::focusable()
                .with_role("textbox")
                .with_label("Date and time picker"),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set the time.
    pub fn time(mut self, hour: u8, minute: u8) -> Self {
        self.hour = hour % 24;
        self.minute = minute % 60;
        self
    }

    /// Set the date.
    pub fn date(mut self, day: u8, month: u8, year: u32) -> Self {
        self.day = day;
        self.month = month;
        self.year = year;
        self
    }

    /// Set open state.
    pub fn open(mut self, o: bool) -> Self {
        self.open = o;
        self
    }

    /// Set width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Set the callback fired with `(day, month, year, hour, minute)`.
    pub fn on_change(mut self, cb: impl Fn((u8, u8, u32, u8, u8)) + Send + Sync + 'static) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl Default for DateTimePicker {
    fn default() -> Self {
        Self::new()
    }
}

impl View for DateTimePicker {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "datetime_picker");
        let (state, set_state) = cvkg_vdom::use_state(
            id,
            DateTimeState {
                open: self.open,
                day: self.day,
                month: self.month,
                year: self.year,
                hour: self.hour,
                minute: self.minute,
            },
        );
        let state = if state.open != self.open
            || state.day != self.day
            || state.month != self.month
            || state.year != self.year
            || state.hour != self.hour
            || state.minute != self.minute
        {
            DateTimeState {
                open: self.open,
                day: self.day,
                month: self.month,
                year: self.year,
                hour: self.hour,
                minute: self.minute,
            }
        } else {
            state
        };
        let field_world = crate::to_world(renderer, rect);
        renderer.push_vnode_with_companions(rect, "DateTimePicker", self.companions.to_vec());
        renderer.register_a11y("textbox", "Date and time picker");
        let set_toggle = set_state.clone();
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                if matches!(event, Event::PointerClick { x, y, .. } if x >= field_world.x
                    && x <= field_world.x + field_world.width
                    && y >= field_world.y
                    && y <= field_world.y + field_world.height)
                {
                    set_toggle(DateTimeState {
                        open: !state.open,
                        ..state
                    });
                }
            }),
        );
        let set_escape = set_state.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if matches!(event, Event::KeyDown { ref key, .. } if key == "Escape") {
                    set_escape(DateTimeState {
                        open: false,
                        ..state
                    });
                }
            }),
        );
        let world_id = widget_hash(self.instance_id, "datetime_world");
        self.world.begin(renderer, world_id);
        renderer.fill_rounded_rect(rect, 8.0, theme::input_bg());
        renderer.stroke_rounded_rect(
            rect,
            8.0,
            if state.open {
                theme::accent()
            } else {
                theme::border()
            },
            1.0,
        );
        let dt_str = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            state.year, state.month, state.day, state.hour, state.minute
        );
        renderer.draw_text_raw(&dt_str, rect.x + 12.0, rect.y + 10.0, 14.0, theme::text());
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();

        if state.open {
            // Popover composes the themed calendar date picker from
            // `calendar.rs` and the analog time picker from `m3_components.rs`.
            let pop_node_rect = Rect {
                x: rect.x,
                y: rect.y + 36.0 + 6.0,
                width: 420.0,
                height: 270.0,
            };
            renderer.push_vnode(pop_node_rect, "DateTimePickerPopup");
            let pop_rect = Rect::new(0.0, 0.0, pop_node_rect.width, pop_node_rect.height);
            let popup_world = crate::to_world(renderer, pop_rect);
            renderer.register_a11y("dialog", "Date & Time");
            renderer.fill_rounded_rect(pop_rect, 8.0, theme::surface_elevated());
            renderer.stroke_rounded_rect(pop_rect, 8.0, theme::accent(), 1.0);
            renderer.draw_text_raw(
                "Date & Time",
                pop_rect.x + 12.0,
                pop_rect.y + 8.0,
                12.0,
                theme::text_muted(),
            );

            // Date half: a 7-column calendar grid with the current month's
            // real day count, reusing `calendar::Date` for the selected date.
            let col_w = 34.0;
            let row_h = 28.0;
            let grid_x = pop_rect.x + 14.0;
            let grid_y = pop_rect.y + 54.0;
            let month_days = match state.month {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                2 => {
                    if state.year % 4 == 0 && (state.year % 100 != 0 || state.year % 400 == 0) {
                        29
                    } else {
                        28
                    }
                }
                _ => 30,
            };
            let month_label = format!("{:04}-{:02}", state.year, state.month);
            renderer.draw_text_raw(&month_label, grid_x, pop_rect.y + 28.0, 13.0, theme::text());
            for (i, dow) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
                renderer.draw_text_raw(
                    dow,
                    grid_x + i as f32 * col_w + 12.0,
                    pop_rect.y + 42.0,
                    11.0,
                    theme::text_muted(),
                );
            }
            for day in 1..=month_days {
                let idx = day - 1;
                let cx = grid_x + (idx % 7) as f32 * col_w;
                let cy = grid_y + (idx / 7) as f32 * row_h;
                let cell = Rect {
                    x: cx,
                    y: cy,
                    width: col_w - 2.0,
                    height: row_h - 2.0,
                };
                let selected_day = day == state.day as u32;
                renderer.fill_rounded_rect(
                    cell,
                    4.0,
                    if selected_day {
                        theme::accent()
                    } else {
                        theme::surface()
                    },
                );
                let label = day.to_string();
                let (tw, th) = renderer.measure_text(&label, 12.0);
                renderer.draw_text_raw(
                    &label,
                    cx + (cell.width - tw) * 0.5,
                    cy + (cell.height - th) * 0.5,
                    12.0,
                    if selected_day {
                        theme::bg()
                    } else {
                        theme::text()
                    },
                );
            }

            // Time half: analog clock reusing `m3_components::time_at_point`.
            let clock_rect = Rect {
                x: pop_rect.x + 268.0,
                y: pop_rect.y + 40.0,
                width: 136.0,
                height: 136.0,
            };
            let clock_cx = clock_rect.x + clock_rect.width * 0.5;
            let clock_cy = clock_rect.y + clock_rect.height * 0.5;
            let clock_r = 58.0;
            renderer.fill_ellipse(
                Rect {
                    x: clock_cx - clock_r,
                    y: clock_cy - clock_r,
                    width: clock_r * 2.0,
                    height: clock_r * 2.0,
                },
                theme::surface(),
            );
            renderer.stroke_ellipse(
                Rect {
                    x: clock_cx - clock_r,
                    y: clock_cy - clock_r,
                    width: clock_r * 2.0,
                    height: clock_r * 2.0,
                },
                theme::border_strong(),
                1.0,
            );
            for i in 0..12 {
                let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 12.0) * std::f32::consts::TAU;
                let nx = clock_cx + a.cos() * clock_r * 0.76;
                let ny = clock_cy + a.sin() * clock_r * 0.76;
                let label = if i == 0 {
                    "12".to_string()
                } else {
                    i.to_string()
                };
                let (tw, th) = renderer.measure_text(&label, 11.0);
                renderer.draw_text_raw(&label, nx - tw * 0.5, ny - th * 0.5, 11.0, theme::text());
            }
            let time_label = format!("{:02}:{:02}", state.hour, state.minute);
            let (tw, _) = renderer.measure_text(&time_label, 13.0);
            renderer.draw_text_raw(
                &time_label,
                clock_cx - tw * 0.5,
                clock_rect.y + clock_rect.height + 6.0,
                13.0,
                theme::text(),
            );

            let cb = self.on_change.clone();
            let set_pick = set_state.clone();
            let pick_state = state;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && popup_world.contains(x, y)
                    {
                        let local_x = x - popup_world.x;
                        let local_y = y - popup_world.y;
                        let mut next = pick_state;
                        let col = ((local_x - grid_x) / col_w).floor();
                        let row = ((local_y - grid_y) / row_h).floor();
                        if (0.0..7.0).contains(&col) && row >= 0.0 {
                            let day = (row as u32) * 7 + (col as u32) + 1;
                            if day >= 1 && day <= month_days {
                                next.day = day as u8;
                            }
                        }
                        let dx = local_x - clock_cx;
                        let dy = local_y - clock_cy;
                        if dx * dx + dy * dy <= clock_r * clock_r {
                            let (h, m) = crate::m3_components::time_at_point(
                                clock_rect,
                                clock_rect.width,
                                true,
                                next.hour,
                                local_x,
                                local_y,
                            );
                            next.hour = h;
                            let _ = m;
                        }
                        if next.day != pick_state.day || next.hour != pick_state.hour {
                            set_pick(next);
                            if let Some(cb) = &cb {
                                (cb)((next.day, next.month, next.year, next.hour, next.minute));
                            }
                        }
                    }
                }),
            );
            renderer.pop_vnode();
        }
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: 36.0,
        }
    }
}

// ----------------------------------------------------------------------------
// Link -- tappable link with underline
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Link {
    /// Link text.
    pub text: String,
    /// Font size.
    pub font_size: f32,
    /// Whether visited.
    pub visited: bool,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Link {
    /// Create a new Link.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            font_size: 14.0,
            visited: false,
            companions: CompanionBundle::focusable()
                .with_role("link")
                .with_label(text.to_string()),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set font size.
    pub fn font_size(mut self, s: f32) -> Self {
        self.font_size = s;
        self
    }

    /// Set visited state.
    pub fn visited(mut self, v: bool) -> Self {
        self.visited = v;
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl View for Link {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions(rect, "Link", self.companions.to_vec());
        renderer.register_a11y("link", &self.text);
        let world_id = {
            use std::collections::hash_map::DefaultHasher as H;
            use std::hash::{Hash, Hasher};
            let mut s = H::new();
            self.text.hash(&mut s);
            s.finish()
        };
        self.world.begin(renderer, world_id);
        let color = if self.visited {
            [0.5, 0.3, 0.8, 1.0]
        } else {
            theme::accent()
        };
        renderer.draw_text_raw(
            &self.text,
            rect.x,
            rect.y + self.font_size,
            self.font_size,
            color,
        );
        let (tw, _) = renderer.measure_text(&self.text, self.font_size);
        renderer.draw_line(
            rect.x,
            rect.y + self.font_size + 2.0,
            rect.x + tw,
            rect.y + self.font_size + 2.0,
            color,
            1.0,
        );
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let (tw, th) = renderer.measure_text(&self.text, self.font_size);
        Size {
            width: tw,
            height: th + 4.0,
        }
    }
}

// ----------------------------------------------------------------------------
// SearchField -- search input with icon
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct SearchField {
    /// Stable id for persistent editing/focus state.
    instance_id: u64,
    /// Current search text.
    pub text: String,
    /// Placeholder.
    pub placeholder: String,
    /// Whether focused.
    pub focused: bool,
    /// Field width.
    pub width: f32,
    /// Callback fired when the query changes.
    pub on_change: Option<Arc<dyn Fn(String) + Send + Sync>>,
    /// Callback fired on Enter.
    pub on_submit: Option<Arc<dyn Fn() + Send + Sync>>,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl SearchField {
    /// Create a new SearchField.
    pub fn new() -> Self {
        Self {
            instance_id: next_widget_id(),
            text: String::new(),
            placeholder: "Search...".to_string(),
            focused: false,
            width: 240.0,
            on_change: None,
            on_submit: None,
            companions: CompanionBundle::focusable()
                .with_role("searchbox")
                .with_label("Search field"),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set the text.
    pub fn text(mut self, t: &str) -> Self {
        self.text = t.to_string();
        self
    }

    /// Set the placeholder.
    pub fn placeholder(mut self, p: &str) -> Self {
        self.placeholder = p.to_string();
        self
    }

    /// Set focused.
    pub fn focused(mut self, f: bool) -> Self {
        self.focused = f;
        self
    }

    /// Set width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Set the query change callback.
    pub fn on_change(mut self, cb: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }

    /// Set the submit callback (Enter).
    pub fn on_submit(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_submit = Some(Arc::new(cb));
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl Default for SearchField {
    fn default() -> Self {
        Self::new()
    }
}

impl View for SearchField {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "search_field");
        let (text, set_text) = cvkg_vdom::use_state(id, self.text.clone());
        let (focused, set_focused) = cvkg_vdom::use_state(id ^ 0x1357, self.focused);
        let text = if text.is_empty() && !self.text.is_empty() && !focused {
            self.text.clone()
        } else {
            text
        };

        renderer.push_vnode_with_companions(rect, "SearchField", self.companions.to_vec());
        renderer.register_a11y("searchbox", &self.placeholder);
        let set_down = set_focused.clone();
        renderer.register_handler("pointerdown", Arc::new(move |_| set_down(true)));
        let set_in = set_focused.clone();
        renderer.register_handler("focus", Arc::new(move |_| set_in(true)));
        renderer.register_handler("blur", Arc::new(move |_| set_focused(false)));

        let set_key = set_text.clone();
        let key_text = text.clone();
        let cb_change = self.on_change.clone();
        let cb_submit = self.on_submit.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if let Event::KeyDown { key, .. } = event {
                    let next = match key.as_str() {
                        "Backspace" => {
                            let mut t = key_text.clone();
                            t.pop();
                            t
                        }
                        "Enter" => {
                            if let Some(cb) = &cb_submit {
                                (cb)();
                            }
                            return;
                        }
                        k if k.chars().count() == 1 && !k.chars().any(|c| c.is_control()) => {
                            format!("{key_text}{k}")
                        }
                        _ => return,
                    };
                    set_key(next.clone());
                    if let Some(cb) = &cb_change {
                        (cb)(next);
                    }
                }
            }),
        );

        let world_id = widget_hash(self.instance_id, "search_field_world");
        self.world.begin(renderer, world_id);
        renderer.fill_rounded_rect(rect, 8.0, theme::input_bg());
        let border = if focused {
            theme::accent()
        } else {
            theme::border()
        };
        renderer.stroke_rounded_rect(rect, 8.0, border, if focused { 2.0 } else { 1.0 });
        let ix = rect.x + 10.0;
        let iy = rect.y + 10.0;
        renderer.stroke_ellipse(
            Rect {
                x: ix,
                y: iy,
                width: 12.0,
                height: 12.0,
            },
            theme::text_muted(),
            1.5,
        );
        renderer.draw_line(
            ix + 9.0,
            iy + 9.0,
            ix + 14.0,
            iy + 14.0,
            theme::text_muted(),
            1.5,
        );
        let display = if text.is_empty() {
            &self.placeholder
        } else {
            &text
        };
        let color = if text.is_empty() {
            theme::text_muted()
        } else {
            theme::text()
        };
        renderer.draw_text_raw(display, rect.x + 32.0, rect.y + 8.0, 14.0, color);
        if focused {
            let (tw, _) = renderer.measure_text(display, 14.0);
            renderer.draw_line(
                rect.x + 32.0 + tw + 2.0,
                rect.y + 8.0,
                rect.x + 32.0 + tw + 2.0,
                rect.y + 24.0,
                theme::accent(),
                1.5,
            );
        }
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: 32.0,
        }
    }
}

// ----------------------------------------------------------------------------
// SearchSuggestions -- search suggestion dropdown
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct SearchSuggestions {
    /// Stable id for persistent selection state.
    instance_id: u64,
    /// Suggestion items.
    pub items: Vec<String>,
    /// Selected index.
    pub selected: Option<usize>,
    /// Whether visible.
    pub visible: bool,
    /// Width.
    pub width: f32,
    /// Callback fired with the selected suggestion text.
    pub on_select: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl SearchSuggestions {
    /// Create a new SearchSuggestions.
    pub fn new() -> Self {
        Self {
            instance_id: next_widget_id(),
            items: Vec::new(),
            selected: None,
            visible: true,
            width: 240.0,
            on_select: None,
            companions: CompanionBundle::focusable()
                .with_role("listbox")
                .with_label("Search suggestions"),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Add a suggestion.
    pub fn suggestion(mut self, text: &str) -> Self {
        self.items.push(text.to_string());
        self
    }

    /// Set selected index.
    pub fn selected(mut self, idx: Option<usize>) -> Self {
        self.selected = idx;
        self
    }

    /// Set visibility.
    pub fn visible(mut self, v: bool) -> Self {
        self.visible = v;
        self
    }

    /// Set width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }

    /// Set the selection callback.
    pub fn on_select(mut self, cb: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(cb));
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl Default for SearchSuggestions {
    fn default() -> Self {
        Self::new()
    }
}

impl View for SearchSuggestions {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.visible || self.items.is_empty() {
            return;
        }
        let id = widget_hash(self.instance_id, "search_suggestions");
        let (selected, set_selected) = cvkg_vdom::use_state(id, self.selected);
        let items = self.items.clone();
        let cb = self.on_select.clone();
        let activate = {
            let set_selected = set_selected.clone();
            let items = items.clone();
            let cb = cb.clone();
            Arc::new(move |idx: usize| {
                if let Some(item) = items.get(idx) {
                    set_selected(Some(idx));
                    if let Some(cb) = &cb {
                        (cb)(item);
                    }
                }
            })
        };
        let width = self.width;
        let world_rect = crate::to_world(renderer, rect);
        renderer.push_vnode_with_companions(rect, "SearchSuggestions", self.companions.to_vec());
        renderer.register_a11y("listbox", "Search suggestions");
        let click_activate = activate.clone();
        let click_items = items.clone();
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                if let Event::PointerClick { x, y, .. } = event {
                    let idx = ((y - world_rect.y) / 32.0).floor();
                    if idx >= 0.0
                        && x >= world_rect.x
                        && x <= world_rect.x + width
                        && y >= world_rect.y
                        && y <= world_rect.y + click_items.len() as f32 * 32.0
                    {
                        click_activate(idx as usize);
                    }
                }
            }),
        );
        let key_activate = activate;
        let key_items = items;
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if let Event::KeyDown { key, .. } = event {
                    let next = match key.as_str() {
                        "ArrowDown" => {
                            Some((selected.unwrap_or(0) + 1).min(key_items.len().saturating_sub(1)))
                        }
                        "ArrowUp" => Some(selected.unwrap_or(0).saturating_sub(1)),
                        "Enter" => selected,
                        _ => None,
                    };
                    if let Some(idx) = next {
                        if key == "Enter" {
                            key_activate(idx);
                        } else {
                            set_selected(Some(idx));
                        }
                    }
                }
            }),
        );

        let world_id = {
            use std::collections::hash_map::DefaultHasher as H;
            use std::hash::{Hash, Hasher};
            let mut s = H::new();
            self.items.len().hash(&mut s);
            s.finish()
        };
        self.world.begin(renderer, world_id);
        let item_h = 32.0;
        let total_h = self.items.len() as f32 * item_h;
        let bg_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: self.width,
            height: total_h,
        };
        renderer.fill_rounded_rect(bg_rect, 8.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(bg_rect, 8.0, theme::border(), 1.0);
        for (i, item) in self.items.iter().enumerate() {
            let iy = rect.y + i as f32 * item_h;
            if selected == Some(i) {
                renderer.fill_rounded_rect(
                    Rect {
                        x: rect.x + 4.0,
                        y: iy + 2.0,
                        width: self.width - 8.0,
                        height: item_h - 4.0,
                    },
                    4.0,
                    theme::hover(),
                );
            }
            renderer.draw_text_raw(item, rect.x + 12.0, iy + item_h * 0.6, 13.0, theme::text());
        }
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.items.len() as f32 * 32.0,
        }
    }
}

// ----------------------------------------------------------------------------
// Tag -- small dismissible tag/label
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct Tag {
    /// Stable id for dismiss interaction.
    instance_id: u64,
    /// Tag text.
    pub text: String,
    /// Tag color.
    pub color: [f32; 4],
    /// Whether dismissible.
    pub dismissible: bool,
    /// Font size.
    pub font_size: f32,
    /// Callback fired when the dismiss affordance is activated.
    pub on_dismiss: Option<Arc<dyn Fn() + Send + Sync>>,
    /// VDOM companion bundle — focus management + ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl Tag {
    /// Create a new Tag.
    pub fn new(text: &str) -> Self {
        Self {
            instance_id: next_widget_id(),
            text: text.to_string(),
            color: theme::accent(),
            dismissible: false,
            font_size: 12.0,
            on_dismiss: None,
            companions: CompanionBundle::focusable()
                .with_role("label")
                .with_label(text.to_string()),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Set the color.
    pub fn color(mut self, c: [f32; 4]) -> Self {
        self.color = c;
        self
    }

    /// Set dismissible.
    pub fn dismissible(mut self, d: bool) -> Self {
        self.dismissible = d;
        self
    }

    /// Set font size.
    pub fn font_size(mut self, s: f32) -> Self {
        self.font_size = s;
        self
    }

    /// Set the dismiss callback.
    pub fn on_dismiss(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_dismiss = Some(Arc::new(cb));
        self
    }

    /// Opt into 3D world-space rendering with the given panel config.
    pub fn world(mut self, world: WorldSpaceConfig) -> Self {
        self.world = world;
        self
    }
}

impl View for Tag {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        self.companions.to_vec()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let (tw, th) = renderer.measure_text(&self.text, self.font_size);
        let pad_x = 10.0;
        let pad_y = 4.0;
        let tag_w = tw + pad_x * 2.0 + if self.dismissible { 16.0 } else { 0.0 };
        let tag_h = th + pad_y * 2.0;
        let world_rect = crate::to_world(renderer, rect);
        renderer.push_vnode_with_companions(rect, "Tag", self.companions.to_vec());
        renderer.register_a11y("button", &format!("{} tag", self.text));
        if self.dismissible
            && let Some(cb) = &self.on_dismiss
        {
            let pointer_cb = cb.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && x >= world_rect.x + tag_w - 20.0
                        && x <= world_rect.x + tag_w
                        && y >= world_rect.y
                        && y <= world_rect.y + tag_h
                    {
                        (pointer_cb)();
                    }
                }),
            );
            let key_cb = cb.clone();
            renderer.register_handler(
                    "keydown",
                    Arc::new(move |event: Event| {
                        if matches!(event, Event::KeyDown { ref key, .. } if key == "Enter" || key == "Delete" || key == "Backspace") {
                            (key_cb)();
                        }
                    }),
                );
        }
        let world_id = widget_hash(self.instance_id, "tag_world");
        self.world.begin(renderer, world_id);
        let tag_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: tag_w,
            height: tag_h,
        };
        renderer.fill_rounded_rect(
            tag_rect,
            tag_h / 2.0,
            [self.color[0], self.color[1], self.color[2], 0.15],
        );
        renderer.stroke_rounded_rect(tag_rect, tag_h / 2.0, self.color, 1.0);
        renderer.draw_text_raw(
            &self.text,
            rect.x + pad_x,
            rect.y + pad_y + th * 0.2,
            self.font_size,
            theme::text(),
        );
        if self.dismissible {
            let cx = rect.x + tag_w - 12.0;
            let cy = rect.y + tag_h / 2.0;
            renderer.draw_line(
                cx - 3.0,
                cy - 3.0,
                cx + 3.0,
                cy + 3.0,
                theme::text_muted(),
                1.5,
            );
            renderer.draw_line(
                cx + 3.0,
                cy - 3.0,
                cx - 3.0,
                cy + 3.0,
                theme::text_muted(),
                1.5,
            );
        }
        renderer.end_world_space_panel(world_id);
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let (tw, th) = renderer.measure_text(&self.text, self.font_size);
        Size {
            width: tw + 20.0 + if self.dismissible { 16.0 } else { 0.0 },
            height: th + 8.0,
        }
    }
}
