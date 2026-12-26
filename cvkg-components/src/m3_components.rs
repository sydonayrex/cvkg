//! Material 3 components: FAB, ExtendedFAB, TimePicker, DateRangePicker.
//! Cult UI components: HeroColorPanels, BgMediaHero, LogoCarousel.
//! Joy UI components: DynamicIsland, SidePanel.
//! Data components: Codeblock, Kanban.
//! All components use cvkg theme system (theme::*) for full themability.

use crate::lingua_tong;
use crate::spring_hook::motion_reduced;
use crate::theme;
use crate::{RADIUS_2XL, RADIUS_LG, RADIUS_XL};
use cvkg_core::{Event, Never, Rect, Renderer, Size, SizeProposal, View};
use std::hash::{Hash, Hasher};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub(crate) fn next_widget_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn widget_hash(id: u64, name: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    id.hash(&mut h);
    name.hash(&mut h);
    h.finish()
}

/// Registers pointerclick and Enter/Space handlers for an accessible button.
fn register_click(
    renderer: &mut dyn Renderer,
    on_click: Option<Arc<dyn Fn() + Send + Sync>>,
) {
    let Some(cb) = on_click else { return };
    let pointer_cb = cb.clone();
    renderer.register_handler("pointerclick", Arc::new(move |_| (pointer_cb)()));
    renderer.register_handler(
        "keydown",
        Arc::new(move |event: Event| {
            if matches!(event, Event::KeyDown { ref key, .. } if key == "Enter" || key == " ") {
                (cb)();
            }
        }),
    );
}

// =============================================================================
// MATERIAL 3 COMPONENTS
// =============================================================================

/// FAB (Floating Action Button) -- circular, fixed-position primary action button.
#[derive(Clone)]
pub struct FAB {
    /// Stable id for persistent pressed state.
    instance_id: u64,
    /// Icon text or label.
    pub icon: String,
    /// Button diameter.
    pub size: f32,
    /// Background color.
    pub bg_color: [f32; 4],
    /// Icon/text color.
    pub icon_color: [f32; 4],
    /// Whether the button is pressed (initial state).
    pub pressed: bool,
    /// Callback fired on activation.
    pub on_click: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl FAB {
    /// Create a new FAB.
    pub fn new(icon: &str) -> Self {
        Self {
            instance_id: next_widget_id(),
            icon: icon.to_string(),
            size: 56.0,
            bg_color: theme::accent(),
            icon_color: theme::bg(),
            pressed: false,
            on_click: None,
        }
    }

    /// Set the button size.
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }

    /// Set the background color.
    pub fn bg_color(mut self, c: [f32; 4]) -> Self {
        self.bg_color = c;
        self
    }

    /// Set the icon color.
    pub fn icon_color(mut self, c: [f32; 4]) -> Self {
        self.icon_color = c;
        self
    }

    /// Set pressed state.
    pub fn pressed(mut self, p: bool) -> Self {
        self.pressed = p;
        self
    }

    /// Set the click callback.
    pub fn on_click(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_click = Some(Arc::new(cb));
        self
    }
}

impl View for FAB {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "fab_pressed");
        let (pressed, set_pressed) = cvkg_vdom::use_state(id, self.pressed);
        renderer.register_a11y("button", &self.icon);
        register_click(renderer, self.on_click.clone());
        let set_down = set_pressed.clone();
        renderer.register_handler("pointerdown", Arc::new(move |_| set_down(true)));
        renderer.register_handler("pointerup", Arc::new(move |_| set_pressed(false)));
        renderer.push_vnode(rect, "FAB");
        let scale = if pressed || self.pressed { 0.9 } else { 1.0 };
        let r = self.size / 2.0 * scale;
        let cx = rect.x + self.size / 2.0;
        let cy = rect.y + self.size / 2.0;
        // Shadow
        renderer.push_shadow(12.0, theme::shadow(), [0.0, 4.0]);
        renderer.fill_ellipse(
            Rect {
                x: cx - r,
                y: cy - r,
                width: r * 2.0,
                height: r * 2.0,
            },
            self.bg_color,
        );
        renderer.pop_shadow();
        // Icon: draw a geometric "+" so the primary action glyph never
        // depends on font coverage for a mathematical symbol.
        if self.icon == "+" {
            renderer.draw_line(cx - 9.0, cy, cx + 9.0, cy, self.icon_color, 3.0);
            renderer.draw_line(cx, cy - 9.0, cx, cy + 9.0, self.icon_color, 3.0);
        } else {
            let (tw, th) = renderer.measure_text(&self.icon, 20.0);
            renderer.draw_text_raw(
                &self.icon,
                cx - tw / 2.0,
                cy - th / 2.0,
                20.0,
                self.icon_color,
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.size,
            height: self.size,
        }
    }
}

// ----------------------------------------------------------------------------
// ExtendedFAB -- FAB with label text for clarity
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct ExtendedFAB {
    /// Stable id for persistent pressed state.
    instance_id: u64,
    /// Icon text.
    pub icon: String,
    /// Label text.
    pub label: String,
    /// Button width.
    pub width: f32,
    /// Button height.
    pub height: f32,
    /// Background color.
    pub bg_color: [f32; 4],
    /// Text color.
    pub text_color: [f32; 4],
    /// Whether pressed.
    pub pressed: bool,
    /// Callback fired on activation.
    pub on_click: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl ExtendedFAB {
    /// Create a new ExtendedFAB.
    pub fn new(icon: &str, label: &str) -> Self {
        Self {
            instance_id: next_widget_id(),
            icon: icon.to_string(),
            label: label.to_string(),
            width: 160.0,
            height: 56.0,
            bg_color: theme::accent(),
            text_color: theme::bg(),
            pressed: false,
            on_click: None,
        }
    }

    /// Set the button size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }

    /// Set the background color.
    pub fn bg_color(mut self, c: [f32; 4]) -> Self {
        self.bg_color = c;
        self
    }

    /// Set the text color.
    pub fn text_color(mut self, c: [f32; 4]) -> Self {
        self.text_color = c;
        self
    }

    /// Set pressed state.
    pub fn pressed(mut self, p: bool) -> Self {
        self.pressed = p;
        self
    }

    /// Set the click callback.
    pub fn on_click(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_click = Some(Arc::new(cb));
        self
    }
}

impl View for ExtendedFAB {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "ext_fab_pressed");
        let (pressed, set_pressed) = cvkg_vdom::use_state(id, self.pressed);
        renderer.register_a11y("button", &self.label);
        register_click(renderer, self.on_click.clone());
        let set_down = set_pressed.clone();
        renderer.register_handler("pointerdown", Arc::new(move |_| set_down(true)));
        renderer.register_handler("pointerup", Arc::new(move |_| set_pressed(false)));
        renderer.push_vnode(rect, "ExtendedFAB");
        let scale = if pressed || self.pressed { 0.95 } else { 1.0 };
        let w = self.width * scale;
        let h = self.height * scale;
        let btn_rect = Rect {
            x: rect.x + (self.width - w) / 2.0,
            y: rect.y + (self.height - h) / 2.0,
            width: w,
            height: h,
        };
        renderer.push_shadow(12.0, theme::shadow(), [0.0, 4.0]);
        renderer.fill_rounded_rect(btn_rect, self.height / 2.0, self.bg_color);
        renderer.pop_shadow();
        // Icon and label centered on the pill's vertical midline.
        let mid_y = btn_rect.y + btn_rect.height * 0.5;
        if self.icon == "+" {
            let ix = btn_rect.x + 24.0;
            renderer.draw_line(ix - 7.0, mid_y, ix + 7.0, mid_y, self.text_color, 2.5);
            renderer.draw_line(ix, mid_y - 7.0, ix, mid_y + 7.0, self.text_color, 2.5);
        } else {
            let (_, ih) = renderer.measure_text(&self.icon, 18.0);
            renderer.draw_text_raw(
                &self.icon,
                btn_rect.x + 16.0,
                mid_y - ih * 0.5,
                18.0,
                self.text_color,
            );
        }
        let (_, lh) = renderer.measure_text(&self.label, 14.0);
        renderer.draw_text_raw(
            &self.label,
            btn_rect.x + 44.0,
            mid_y - lh * 0.5,
            14.0,
            self.text_color,
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

// ----------------------------------------------------------------------------
// TimePicker -- clock face time input
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct TimePicker {
    /// Stable id for persistent time / mode state.
    instance_id: u64,
    /// Selected hour (0-23).
    pub hour: u8,
    /// Selected minute (0-59).
    pub minute: u8,
    /// Clock face diameter.
    pub size: f32,
    /// Whether to show hours (true) or minutes (false).
    pub show_hours: bool,
    /// Callback fired with `(hour, minute)` when the time changes.
    pub on_change: Option<Arc<dyn Fn(u8, u8) + Send + Sync>>,
}

/// Persistent interactive time-picker state.
#[derive(Clone, Copy, Debug)]
struct ClockState {
    hour: u8,
    minute: u8,
    show_hours: bool,
}

/// Maps a point on the analog clock face to `(hour, minute)`.
///
/// Each of the 12 clock positions spans 30° clockwise from 12 o'clock. In hour
/// mode the AM/PM half is preserved from `current_hour`; in minute mode each
/// step selects a 5-minute increment.
pub fn time_at_point(
    rect: Rect,
    size: f32,
    show_hours: bool,
    current_hour: u8,
    x: f32,
    y: f32,
) -> (u8, u8) {
    let cx = rect.x + size * 0.5;
    let cy = rect.y + size * 0.5;
    let mut angle = (y - cy).atan2(x - cx) + std::f32::consts::FRAC_PI_2;
    while angle < 0.0 {
        angle += std::f32::consts::TAU;
    }
    let step = ((angle / (std::f32::consts::TAU / 12.0)).round() as i32).rem_euclid(12) as u8;
    if show_hours {
        let hour12 = if step == 0 { 12 } else { step };
        let hour = if current_hour >= 12 {
            if hour12 == 12 { 12 } else { hour12 + 12 }
        } else {
            hour12 % 12
        };
        (hour, 0) // minute is preserved by the caller
    } else {
        (current_hour, step * 5)
    }
}

impl TimePicker {
    /// Create a new TimePicker.
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            instance_id: next_widget_id(),
            hour: hour % 24,
            minute: minute % 60,
            size: 200.0,
            show_hours: true,
            on_change: None,
        }
    }

    /// Set the clock size.
    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }

    /// Toggle between hours and minutes.
    pub fn mode(mut self, show_hours: bool) -> Self {
        self.show_hours = show_hours;
        self
    }

    /// Set the callback fired with `(hour, minute)` on time changes.
    pub fn on_change(mut self, cb: impl Fn(u8, u8) + Send + Sync + 'static) -> Self {
        self.on_change = Some(Arc::new(cb));
        self
    }
}

impl View for TimePicker {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "time_picker");
        let (state, set_state) = cvkg_vdom::use_state(
            id,
            ClockState {
                hour: self.hour,
                minute: self.minute,
                show_hours: self.show_hours,
            },
        );
        let updated = if state.hour != self.hour
            || state.minute != self.minute
            || state.show_hours != self.show_hours
        {
            ClockState {
                hour: self.hour,
                minute: self.minute,
                show_hours: self.show_hours,
            }
        } else {
            state
        };
        renderer.register_a11y("slider", "Time picker");
        renderer.set_aria_label(&format!("{:02}:{:02}", updated.hour, updated.minute));
        let set_pointer = set_state.clone();
        let on_change_ptr = self.on_change.clone();
        let size = self.size;
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                if let Event::PointerClick { x, y, .. } = event {
                    let (h, m) = time_at_point(rect, size, updated.show_hours, updated.hour, x, y);
                    let next = ClockState {
                        hour: if updated.show_hours { h } else { updated.hour },
                        minute: if updated.show_hours { updated.minute } else { m },
                        show_hours: updated.show_hours,
                    };
                    set_pointer(next);
                    if let Some(cb) = &on_change_ptr {
                        (cb)(next.hour, next.minute);
                    }
                }
            }),
        );
        let on_change_key = self.on_change.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                let next = if let Event::KeyDown { key, .. } = event {
                    match key.as_str() {
                        "ArrowRight" | "ArrowUp" if updated.show_hours => Some(ClockState {
                            hour: (updated.hour.wrapping_add(1)) % 24,
                            ..updated
                        }),
                        "ArrowLeft" | "ArrowDown" if updated.show_hours => Some(ClockState {
                            hour: (updated.hour + 23) % 24,
                            ..updated
                        }),
                        "ArrowRight" | "ArrowUp" => Some(ClockState {
                            minute: (updated.minute.wrapping_add(1)) % 60,
                            ..updated
                        }),
                        "ArrowLeft" | "ArrowDown" => Some(ClockState {
                            minute: (updated.minute + 59) % 60,
                            ..updated
                        }),
                        "Enter" | "Tab" => Some(ClockState {
                            show_hours: !updated.show_hours,
                            ..updated
                        }),
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(next) = next {
                    set_state(next);
                    if let Some(cb) = &on_change_key {
                        (cb)(next.hour, next.minute);
                    }
                }
            }),
        );
        renderer.push_vnode(rect, "TimePicker");
        let hour = updated.hour;
        let minute = updated.minute;
        let show_hours = updated.show_hours;
        let cx = rect.x + self.size / 2.0;
        let cy = rect.y + self.size / 2.0;
        let r = self.size / 2.0 - 16.0;
        // Clock face
        renderer.fill_ellipse(
            Rect {
                x: cx - r,
                y: cy - r,
                width: r * 2.0,
                height: r * 2.0,
            },
            theme::surface_elevated(),
        );
        renderer.stroke_ellipse(
            Rect {
                x: cx - r,
                y: cy - r,
                width: r * 2.0,
                height: r * 2.0,
            },
            theme::border(),
            1.0,
        );
        // Numbers
        let max_val = 12;
        let selected = if show_hours {
            hour % 12
        } else {
            minute / 5
        };
        for i in 0..max_val {
            let angle = (i as f32 / max_val as f32) * std::f32::consts::TAU - 1.57;
            let nx = cx + angle.cos() * r * 0.75;
            let ny = cy + angle.sin() * r * 0.75;
            let label = if show_hours {
                format!("{}", if i == 0 { 12 } else { i })
            } else {
                format!("{}", i * 5)
            };
            let color = if i == selected as usize {
                theme::accent()
            } else {
                theme::text()
            };
            let bg = if i == selected as usize {
                theme::accent()
            } else {
                theme::button_ghost_bg()
            };
            if i == selected as usize {
                renderer.fill_ellipse(
                    Rect {
                        x: nx - 14.0,
                        y: ny - 14.0,
                        width: 28.0,
                        height: 28.0,
                    },
                    bg,
                );
            }
            let (tw, th) = renderer.measure_text(&label, 12.0);
            renderer.draw_text_raw(
                &label,
                nx - tw / 2.0,
                ny - th / 2.0,
                12.0,
                if i == selected as usize {
                    theme::bg()
                } else {
                    color
                },
            );
        }
        // Center time display
        let time_str = format!("{:02}:{:02}", hour, minute);
        let (tw, _th) = renderer.measure_text(&time_str, 16.0);
        renderer.draw_text_raw(&time_str, cx - tw / 2.0, cy + r + 12.0, 16.0, theme::text());
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.size,
            height: self.size + 32.0,
        }
    }
}

// ----------------------------------------------------------------------------
// DateRangePicker -- calendar for selecting date ranges
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct DateRangePicker {
    /// Month (1-12).
    pub month: u8,
    /// Year.
    pub year: u32,
    /// Range start day (0 = not set).
    pub range_start: u8,
    /// Range end day (0 = not set).
    pub range_end: u8,
    /// Currently hovered day.
    pub hovered: u8,
    /// Calendar width.
    pub width: f32,
}

impl DateRangePicker {
    /// Create a new DateRangePicker.
    pub fn new(month: u8, year: u32) -> Self {
        Self {
            month: month.clamp(1, 12),
            year,
            range_start: 0,
            range_end: 0,
            hovered: 0,
            width: 280.0,
        }
    }

    /// Set the range.
    pub fn range(mut self, start: u8, end: u8) -> Self {
        self.range_start = start;
        self.range_end = end;
        self
    }

    /// Set the hovered day.
    pub fn hovered(mut self, d: u8) -> Self {
        self.hovered = d;
        self
    }

    /// Set the calendar width.
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

impl View for DateRangePicker {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DateRangePicker");
        renderer.fill_rounded_rect(rect, RADIUS_XL, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, RADIUS_XL, theme::border(), 1.0);
        // Month/year header
        let header = format!(
            "{} {}",
            lingua_tong::t(&format!(
                "datepicker.month.{}",
                match self.month {
                    1 => "jan",
                    2 => "feb",
                    3 => "mar",
                    4 => "apr",
                    5 => "may_short",
                    6 => "jun",
                    7 => "jul",
                    8 => "aug",
                    9 => "sep",
                    10 => "oct",
                    11 => "nov",
                    12 => "dec",
                    _ => "jan",
                }
            )),
            self.year
        );
        let (tw, _th) = renderer.measure_text(&header, 16.0);
        renderer.draw_text_raw(
            &header,
            rect.x + (self.width - tw) / 2.0,
            rect.y + 24.0,
            16.0,
            theme::text(),
        );
        // Day headers
        let days = [
            lingua_tong::t("datepicker.day.su"),
            lingua_tong::t("datepicker.day.mo"),
            lingua_tong::t("datepicker.day.tu"),
            lingua_tong::t("datepicker.day.we"),
            lingua_tong::t("datepicker.day.th"),
            lingua_tong::t("datepicker.day.fr"),
            lingua_tong::t("datepicker.day.sa"),
        ];
        let cell_w = self.width / 7.0;
        for (i, day) in days.iter().enumerate() {
            renderer.draw_text_raw(
                day,
                rect.x + i as f32 * cell_w + cell_w / 2.0 - 8.0,
                rect.y + 48.0,
                11.0,
                theme::text_muted(),
            );
        }
        // Calendar grid (simplified: 30 days, starting on day 1 = Monday)
        let days_in_month = 30;
        let start_dow = 1; // Monday
        for day in 1..=days_in_month {
            let idx = (day + start_dow - 1) as usize;
            let col = idx % 7;
            let row = idx / 7;
            let cx = rect.x + col as f32 * cell_w;
            let cy = rect.y + 68.0 + row as f32 * 32.0;
            let in_range = if self.range_start > 0 && self.range_end > 0 {
                day >= self.range_start && day <= self.range_end
            } else {
                false
            };
            let is_start = day == self.range_start;
            let is_end = day == self.range_end;
            // Range highlight
            if in_range {
                renderer.fill_rect(
                    Rect {
                        x: cx,
                        y: cy,
                        width: cell_w,
                        height: 28.0,
                    },
                    [
                        theme::accent()[0],
                        theme::accent()[1],
                        theme::accent()[2],
                        0.15,
                    ],
                );
            }
            // Start/end circle
            if is_start || is_end {
                renderer.fill_ellipse(
                    Rect {
                        x: cx + cell_w / 2.0 - 14.0,
                        y: cy,
                        width: 28.0,
                        height: 28.0,
                    },
                    theme::accent(),
                );
            }
            let day_str = format!("{}", day);
            let (dw, dh) = renderer.measure_text(&day_str, 13.0);
            renderer.draw_text_raw(
                &day_str,
                cx + (cell_w - dw) / 2.0,
                cy + (28.0 - dh) / 2.0,
                13.0,
                if is_start || is_end {
                    theme::bg()
                } else {
                    theme::text()
                },
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: 280.0,
        }
    }
}

// =============================================================================
// CULT UI COMPONENTS
// =============================================================================

/// HeroColorPanels -- hero with animated color panel grid.
#[derive(Clone)]
pub struct HeroColorPanels {
    /// Number of columns.
    pub cols: usize,
    /// Number of rows.
    pub rows: usize,
    /// Animation time.
    pub time: f32,
    /// Panel width.
    pub width: f32,
    /// Panel height.
    pub height: f32,
}

impl HeroColorPanels {
    /// Create a new HeroColorPanels.
    pub fn new() -> Self {
        Self {
            cols: 4,
            rows: 3,
            time: 0.0,
            width: 400.0,
            height: 240.0,
        }
    }

    /// Set grid dimensions.
    pub fn grid(mut self, cols: usize, rows: usize) -> Self {
        self.cols = cols;
        self.rows = rows;
        self
    }

    /// Set animation time.
    pub fn time(mut self, t: f32) -> Self {
        self.time = t;
        self
    }

    /// Set panel size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }
}

impl Default for HeroColorPanels {
    fn default() -> Self {
        Self::new()
    }
}

impl View for HeroColorPanels {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HeroColorPanels");
        let cell_w = self.width / self.cols as f32;
        let cell_h = self.height / self.rows as f32;
        let colors: [[f32; 4]; 6] = [
            [0.0, 1.0, 1.0, 0.8],  // Cyan
            [1.0, 0.0, 1.0, 0.8],  // Magenta
            [1.0, 0.84, 0.0, 0.8], // Gold
            [0.0, 0.8, 1.0, 0.8],  // Blue
            [1.0, 0.3, 0.1, 0.8],  // Orange
            [0.2, 1.0, 0.5, 0.8],  // Green
        ];
        for row in 0..self.rows {
            for col in 0..self.cols {
                let idx = (row * self.cols + col) % colors.len();
                let phase = self.time * 0.5 + (row + col) as f32 * 0.3;
                let alpha = 0.5 + phase.sin() * 0.3;
                let color = [colors[idx][0], colors[idx][1], colors[idx][2], alpha];
                let gap = 4.0;
                renderer.fill_rounded_rect(
                    Rect {
                        x: rect.x + col as f32 * cell_w + gap,
                        y: rect.y + row as f32 * cell_h + gap,
                        width: cell_w - gap * 2.0,
                        height: cell_h - gap * 2.0,
                    },
                    8.0,
                    color,
                );
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

// ----------------------------------------------------------------------------
// BgMediaHero -- hero with video/image background
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct BgMediaHero {
    /// Hero title.
    pub title: String,
    /// Hero subtitle.
    pub subtitle: String,
    /// Background color (simulating media).
    pub bg_color: [f32; 4],
    /// Overlay opacity.
    pub overlay: f32,
    /// Hero width.
    pub width: f32,
    /// Hero height.
    pub height: f32,
}

impl BgMediaHero {
    /// Create a new BgMediaHero.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            subtitle: String::new(),
            bg_color: [0.05, 0.05, 0.15, 1.0],
            overlay: 0.5,
            width: 600.0,
            height: 300.0,
        }
    }

    /// Set the subtitle.
    pub fn subtitle(mut self, s: &str) -> Self {
        self.subtitle = s.to_string();
        self
    }

    /// Set the background color.
    pub fn bg_color(mut self, c: [f32; 4]) -> Self {
        self.bg_color = c;
        self
    }

    /// Set overlay opacity.
    pub fn overlay(mut self, o: f32) -> Self {
        self.overlay = o.clamp(0.0, 1.0);
        self
    }

    /// Set hero size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }
}

impl View for BgMediaHero {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "BgMediaHero");
        // Background
        renderer.fill_rect(rect, self.bg_color);
        // Gradient overlay
        renderer.fill_rect(rect, theme::with_alpha(theme::bg(), self.overlay));
        // Title
        let (tw, th) = renderer.measure_text(&self.title, 32.0);
        renderer.draw_text_raw(
            &self.title,
            rect.x + (self.width - tw) / 2.0,
            rect.y + self.height * 0.4,
            32.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        // Subtitle
        if !self.subtitle.is_empty() {
            let (sw, _sh) = renderer.measure_text(&self.subtitle, 16.0);
            renderer.draw_text_raw(
                &self.subtitle,
                rect.x + (self.width - sw) / 2.0,
                rect.y + self.height * 0.4 + th + 12.0,
                16.0,
                [1.0, 1.0, 1.0, 0.8],
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

// ----------------------------------------------------------------------------
// LogoCarousel -- animated logo carousel (marquee)
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct LogoCarousel {
    /// Stable id for persistent hover-pause state.
    instance_id: u64,
    /// Logo labels.
    pub logos: Vec<String>,
    /// Scroll speed.
    pub speed: f32,
    /// Fixed animation time (0 = use `renderer.elapsed_time()`).
    pub time: f32,
    /// Carousel height.
    pub height: f32,
    /// Logo width.
    pub logo_width: f32,
}

/// Persistent hover-pause state for the marquee.
#[derive(Clone, Copy, Debug)]
struct MarqueeState {
    hovered: bool,
    accumulated: f32,
    last_time: f32,
}

impl LogoCarousel {
    /// Returns the horizontal marquee offset for a given elapsed time.
    pub fn marquee_offset(&self, time: f32) -> f32 {
        let total_w = self.logos.len() as f32 * (self.logo_width + 20.0);
        if total_w <= 0.0 { 0.0 } else { (time * self.speed) % total_w }
    }
    /// Create a new LogoCarousel.
    pub fn new(logos: Vec<String>) -> Self {
        Self {
            instance_id: next_widget_id(),
            logos,
            speed: 40.0,
            time: 0.0,
            height: 60.0,
            logo_width: 120.0,
        }
    }

    /// Set scroll speed.
    pub fn speed(mut self, s: f32) -> Self {
        self.speed = s;
        self
    }

    /// Set animation time.
    pub fn time(mut self, t: f32) -> Self {
        self.time = t;
        self
    }

    /// Set carousel height.
    pub fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }

    /// Set logo width.
    pub fn logo_width(mut self, w: f32) -> Self {
        self.logo_width = w;
        self
    }
}

impl View for LogoCarousel {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "logo_carousel");
        let now = renderer.elapsed_time();
        let (mut marquee, set_marquee) = cvkg_vdom::use_state(
            id,
            MarqueeState { hovered: false, accumulated: 0.0, last_time: now },
        );
        if now > marquee.last_time && !marquee.hovered && !motion_reduced() {
            marquee.accumulated += now - marquee.last_time;
        }
        marquee.last_time = now;
        set_marquee(marquee);

        let set_enter = set_marquee.clone();
        renderer.register_handler("pointerenter", Arc::new(move |_| {
            let mut s = marquee;
            s.hovered = true;
            set_enter(s);
        }));
        let set_leave = set_marquee;
        renderer.register_handler("pointerleave", Arc::new(move |_| {
            let mut s = marquee;
            s.hovered = false;
            set_leave(s);
        }));

        renderer.push_vnode(rect, "LogoCarousel");
        renderer.register_a11y("marquee", "Logo carousel");
        renderer.fill_rect(rect, theme::bg());
        let total_w = self.logos.len() as f32 * (self.logo_width + 20.0);
        let offset = if self.time > 0.0 {
            self.marquee_offset(self.time)
        } else {
            self.marquee_offset(marquee.accumulated)
        };
        for (i, logo) in self.logos.iter().enumerate() {
            let lx = rect.x + i as f32 * (self.logo_width + 20.0) - offset;
            let logo_rect = Rect {
                x: lx,
                y: rect.y + 10.0,
                width: self.logo_width,
                height: self.height - 20.0,
            };
            renderer.fill_rounded_rect(logo_rect, RADIUS_LG, theme::surface_elevated());
            renderer.stroke_rounded_rect(logo_rect, RADIUS_LG, theme::border(), 1.0);
            let (tw, th) = renderer.measure_text(logo, 14.0);
            renderer.draw_text_raw(
                logo,
                logo_rect.x + (self.logo_width - tw) / 2.0,
                logo_rect.y + (self.height - 20.0 - th) / 2.0,
                14.0,
                theme::text(),
            );
        }
        // Second copy for seamless loop
        for (i, logo) in self.logos.iter().enumerate() {
            let lx = rect.x + total_w + i as f32 * (self.logo_width + 20.0) - offset;
            let logo_rect = Rect {
                x: lx,
                y: rect.y + 10.0,
                width: self.logo_width,
                height: self.height - 20.0,
            };
            renderer.fill_rounded_rect(logo_rect, RADIUS_LG, theme::surface_elevated());
            renderer.stroke_rounded_rect(logo_rect, RADIUS_LG, theme::border(), 1.0);
            let (tw, th) = renderer.measure_text(logo, 14.0);
            renderer.draw_text_raw(
                logo,
                logo_rect.x + (self.logo_width - tw) / 2.0,
                logo_rect.y + (self.height - 20.0 - th) / 2.0,
                14.0,
                theme::text(),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(600.0),
            height: self.height,
        }
    }
}

// =============================================================================
// JOY UI COMPONENTS
// =============================================================================

/// DynamicIsland -- iOS Dynamic Island-style expandable.
#[derive(Clone)]
pub struct DynamicIsland {
    /// Primary content label.
    pub label: String,
    /// Expanded content label.
    pub expanded_label: String,
    /// Expansion progress 0.0..1.0.
    pub progress: f32,
    /// Minimum width.
    pub min_width: f32,
    /// Maximum width.
    pub max_width: f32,
    /// Height.
    pub height: f32,
}

impl DynamicIsland {
    /// Create a new DynamicIsland.
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            expanded_label: String::new(),
            progress: 0.0,
            min_width: 120.0,
            max_width: 300.0,
            height: 36.0,
        }
    }

    /// Set the expanded label.
    pub fn expanded(mut self, label: &str) -> Self {
        self.expanded_label = label.to_string();
        self
    }

    /// Set expansion progress.
    pub fn progress(mut self, p: f32) -> Self {
        self.progress = p.clamp(0.0, 1.0);
        self
    }

    /// Set size constraints.
    pub fn size(mut self, min_w: f32, max_w: f32, h: f32) -> Self {
        self.min_width = min_w;
        self.max_width = max_w;
        self.height = h;
        self
    }
}

impl View for DynamicIsland {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "DynamicIsland");
        let w = self.min_width + (self.max_width - self.min_width) * self.progress;
        let h = self.height + (self.progress * 20.0);
        let island_rect = Rect {
            x: rect.x + (rect.width - w) / 2.0,
            y: rect.y,
            width: w,
            height: h,
        };
        renderer.fill_rounded_rect(island_rect, h / 2.0, theme::surface());
        // Label
        let display = if self.progress > 0.5 && !self.expanded_label.is_empty() {
            &self.expanded_label
        } else {
            &self.label
        };
        let font_size = 12.0 + self.progress * 2.0;
        let (tw, th) = renderer.measure_text(display, font_size);
        renderer.draw_text_raw(
            display,
            island_rect.x + (w - tw) / 2.0,
            island_rect.y + (h - th) / 2.0,
            font_size,
            [1.0, 1.0, 1.0, 1.0],
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.max_width,
            height: self.height + 20.0,
        }
    }
}

// ----------------------------------------------------------------------------
// SidePanel -- side panel that slides in
// ----------------------------------------------------------------------------

#[derive(Clone)]
pub struct SidePanel {
    /// Panel title.
    pub title: String,
    /// Panel content lines.
    pub content: Vec<String>,
    /// Slide progress 0.0..1.0.
    pub progress: f32,
    /// Panel width.
    pub width: f32,
    /// Panel height.
    pub height: f32,
    /// Position: "left" or "right".
    pub position: String,
}

impl SidePanel {
    /// Create a new SidePanel.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            content: Vec::new(),
            progress: 1.0,
            width: 280.0,
            height: 400.0,
            position: "right".to_string(),
        }
    }

    /// Add content line.
    pub fn line(mut self, text: &str) -> Self {
        self.content.push(text.to_string());
        self
    }

    /// Set slide progress.
    pub fn progress(mut self, p: f32) -> Self {
        self.progress = p.clamp(0.0, 1.0);
        self
    }

    /// Set panel size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }

    /// Set position.
    pub fn position(mut self, p: &str) -> Self {
        self.position = p.to_string();
        self
    }
}

impl View for SidePanel {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SidePanel");
        let offset_x = if self.position == "right" {
            (1.0 - self.progress) * self.width
        } else {
            -(1.0 - self.progress) * self.width
        };
        let panel_rect = Rect {
            x: rect.x + offset_x,
            y: rect.y,
            width: self.width,
            height: self.height,
        };
        renderer.fill_rounded_rect(panel_rect, RADIUS_2XL, theme::surface_overlay());
        renderer.stroke_rounded_rect(panel_rect, RADIUS_2XL, theme::border(), 1.0);
        // Title
        renderer.draw_text_raw(
            &self.title,
            panel_rect.x + 16.0,
            panel_rect.y + 28.0,
            18.0,
            theme::text(),
        );
        // Divider
        renderer.draw_line(
            panel_rect.x + 16.0,
            panel_rect.y + 40.0,
            panel_rect.x + self.width - 16.0,
            panel_rect.y + 40.0,
            theme::border(),
            1.0,
        );
        // Content
        let mut y = panel_rect.y + 56.0;
        for line in &self.content {
            renderer.draw_text_raw(line, panel_rect.x + 16.0, y + 16.0, 14.0, theme::text());
            y += 28.0;
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

// =============================================================================
// DATA COMPONENTS
// =============================================================================

/// Codeblock -- syntax-highlighted code block with copy button.
#[derive(Clone)]
pub struct Codeblock {
    /// Code content.
    pub code: String,
    /// Language label.
    pub language: String,
    /// Block width.
    pub width: f32,
    /// Block height.
    pub height: f32,
}

impl Codeblock {
    /// Create a new Codeblock.
    pub fn new(code: &str) -> Self {
        Self {
            code: code.to_string(),
            language: "rust".to_string(),
            width: 400.0,
            height: 200.0,
        }
    }

    /// Set the language.
    pub fn language(mut self, lang: &str) -> Self {
        self.language = lang.to_string();
        self
    }

    /// Set the block size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }
}

impl View for Codeblock {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Codeblock");
        renderer.fill_rounded_rect(rect, RADIUS_LG, theme::code_bg());
        renderer.stroke_rounded_rect(rect, RADIUS_LG, theme::border(), 1.0);
        // Top bar
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: 32.0,
            },
            8.0,
            theme::surface_elevated(),
        );
        renderer.fill_rect(
            Rect {
                x: rect.x,
                y: rect.y + 16.0,
                width: rect.width,
                height: 16.0,
            },
            theme::surface_elevated(),
        );
        renderer.draw_line(
            rect.x,
            rect.y + 32.0,
            rect.x + rect.width,
            rect.y + 32.0,
            theme::border(),
            1.0,
        );
        // Language label
        renderer.draw_text_raw(
            &self.language,
            rect.x + 12.0,
            rect.y + 20.0,
            12.0,
            theme::text_dim(),
        );
        // Copy button
        renderer.draw_text_raw(
            "Copy",
            rect.x + rect.width - 50.0,
            rect.y + 20.0,
            12.0,
            theme::text_muted(),
        );
        // Code content
        let mut y = rect.y + 44.0;
        for line in self.code.lines() {
            renderer.draw_text_raw(line, rect.x + 12.0, y + 14.0, 13.0, theme::text());
            y += 20.0;
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}

// ----------------------------------------------------------------------------
// Kanban -- kanban board with drag-and-drop columns
// ----------------------------------------------------------------------------

/// A single kanban card.
#[derive(Clone)]
pub struct KanbanCard {
    /// Card title.
    pub title: String,
    /// Card description.
    pub description: String,
}

impl KanbanCard {
    /// Create a new KanbanCard.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            description: String::new(),
        }
    }

    /// Set the description.
    pub fn description(mut self, d: &str) -> Self {
        self.description = d.to_string();
        self
    }
}

/// A kanban column.
#[derive(Clone)]
pub struct KanbanColumn {
    /// Column title.
    pub title: String,
    /// Cards in this column.
    pub cards: Vec<KanbanCard>,
}

impl KanbanColumn {
    /// Create a new KanbanColumn.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_string(),
            cards: Vec::new(),
        }
    }

    /// Add a card.
    pub fn card(mut self, card: KanbanCard) -> Self {
        self.cards.push(card);
        self
    }
}

/// Kanban -- kanban board with drag-and-drop columns.
#[derive(Clone)]
pub struct Kanban {
    /// Stable id for persistent drag state.
    instance_id: u64,
    /// Columns.
    pub columns: Vec<KanbanColumn>,
    /// Board width.
    pub width: f32,
    /// Board height.
    pub height: f32,
    /// Column width.
    pub column_width: f32,
    /// Callback fired when a card is dropped in a different column.
    pub on_card_move: Option<Arc<dyn Fn(&str, usize, usize) + Send + Sync>>,
}

/// Persistent drag state for `Kanban`.
#[derive(Clone, Copy, Debug, Default)]
struct KanbanDrag {
    /// `(column_index, card_index)` of the dragged card.
    dragging: Option<(usize, usize)>,
}

impl Kanban {
    /// Create a new Kanban board.
    pub fn new() -> Self {
        Self {
            instance_id: next_widget_id(),
            columns: vec![
                KanbanColumn::new("To Do"),
                KanbanColumn::new("In Progress"),
                KanbanColumn::new("Done"),
            ],
            width: 720.0,
            height: 400.0,
            column_width: 220.0,
            on_card_move: None,
        }
    }

    /// Add a column.
    pub fn column(mut self, col: KanbanColumn) -> Self {
        self.columns.push(col);
        self
    }

    /// Set board size.
    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.width = w;
        self.height = h;
        self
    }

    /// Set column width.
    pub fn column_width(mut self, w: f32) -> Self {
        self.column_width = w;
        self
    }

    /// Set the callback fired when a card moves between columns.
    pub fn on_card_move(
        mut self,
        cb: impl Fn(&str, usize, usize) + Send + Sync + 'static,
    ) -> Self {
        self.on_card_move = Some(Arc::new(cb));
        self
    }

    /// Returns the column index at `x`, or `None` outside the board.
    pub fn column_at(&self, rect: Rect, x: f32) -> Option<usize> {
        let gap = 12.0;
        let step = self.column_width + gap;
        let idx = ((x - rect.x) / step).floor();
        if idx < 0.0 || idx >= self.columns.len() as f32 {
            None
        } else {
            Some(idx as usize)
        }
    }

    /// Returns `(column, card)` at `(x, y)` or `None` when no card is hit.
    pub fn card_at(&self, rect: Rect, x: f32, y: f32) -> Option<(usize, usize)> {
        let mut card_y = rect.y + 48.0;
        for (ci, col) in self.columns.iter().enumerate() {
            let cx = rect.x + ci as f32 * (self.column_width + 12.0);
            if x >= cx + 8.0 && x <= cx + self.column_width - 8.0 {
                for (ri, _) in col.cards.iter().enumerate() {
                    if y >= card_y && y <= card_y + 64.0 {
                        return Some((ci, ri));
                    }
                    card_y += 72.0;
                }
            }
            card_y = rect.y + 48.0;
        }
        None
    }
}

impl Default for Kanban {
    fn default() -> Self {
        Self::new()
    }
}

impl View for Kanban {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = widget_hash(self.instance_id, "kanban_drag");
        let (drag, set_drag) = cvkg_vdom::use_state(id, KanbanDrag::default());
        renderer.push_vnode(rect, "Kanban");
        renderer.register_a11y("list", "Kanban board");

        let set_down = set_drag.clone();
        let board = self.clone();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event: Event| {
                if let Event::PointerDown { x, y, .. } = event {
                    if let Some(pos) = board.card_at(rect, x, y) {
                        set_down(KanbanDrag { dragging: Some(pos) });
                    }
                }
            }),
        );
        let set_move = set_drag.clone();
        renderer.register_handler(
            "pointermove",
            Arc::new(move |_event: Event| {
                let cur = cvkg_core::load_system_state()
                    .get_component_state::<KanbanDrag>(id)
                    .and_then(|a| a.read().ok().map(|g| *g))
                    .unwrap_or(drag);
                set_move(cur);
            }),
        );
        let set_up = set_drag;
        let board = self.clone();
        renderer.register_handler(
            "pointerup",
            Arc::new(move |event: Event| {
                if let Event::PointerUp { x, .. } = event {
                    let cur = cvkg_core::load_system_state()
                        .get_component_state::<KanbanDrag>(id)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or(drag);
                    set_up(KanbanDrag { dragging: None });
                    if let (Some((from, ci)), Some(to), Some(cb)) = (
                        cur.dragging,
                        board.column_at(rect, x),
                        board.on_card_move.as_ref(),
                    ) {
                        if from != to {
                            if let Some(card) = board.columns.get(from).and_then(|c| c.cards.get(ci)) {
                                (cb)(&card.title, from, to);
                            }
                        }
                    }
                }
            }),
        );

        renderer.fill_rect(rect, theme::bg());
        let gap = 12.0;
        for (ci, col) in self.columns.iter().enumerate() {
            let cx = rect.x + ci as f32 * (self.column_width + gap);
            let col_rect = Rect {
                x: cx,
                y: rect.y,
                width: self.column_width,
                height: self.height,
            };
            // Column background
            renderer.fill_rounded_rect(col_rect, RADIUS_XL, theme::surface());
            renderer.stroke_rounded_rect(col_rect, RADIUS_XL, theme::border_strong(), 1.0);
            // Column header with accent divider
            renderer.draw_text_raw(&col.title, cx + 12.0, rect.y + 24.0, 14.0, theme::text());
            renderer.fill_rect(
                Rect { x: cx + 12.0, y: rect.y + 42.0, width: self.column_width - 24.0, height: 2.0 },
                theme::with_alpha(theme::accent(), 0.65),
            );
            // Card count badge
            let count_str = format!("{}", col.cards.len());
            let (cw, _) = renderer.measure_text(&count_str, 11.0);
            renderer.fill_rounded_rect(
                Rect {
                    x: cx + self.column_width - cw - 20.0,
                    y: rect.y + 12.0,
                    width: cw + 12.0,
                    height: 20.0,
                },
                10.0,
                theme::surface_elevated(),
            );
            renderer.draw_text_raw(
                &count_str,
                cx + self.column_width - cw - 14.0,
                rect.y + 26.0,
                11.0,
                theme::text_muted(),
            );
            // Cards
            let mut card_y = rect.y + 48.0;
            for (ri, card) in col.cards.iter().enumerate() {
                let card_rect = Rect {
                    x: cx + 8.0,
                    y: card_y,
                    width: self.column_width - 16.0,
                    height: 64.0,
                };
                let is_dragged = drag.dragging == Some((ci, ri));
                renderer.fill_rounded_rect(
                    card_rect,
                    RADIUS_LG,
                    theme::with_alpha(theme::surface_elevated(), 0.95),
                );
                renderer.fill_rect(
                    Rect { x: card_rect.x + 6.0, y: card_rect.y + 2.0, width: card_rect.width - 12.0, height: 4.0 },
                    theme::accent(),
                );
                renderer.fill_rect(
                    Rect { x: card_rect.x, y: card_rect.y + 8.0, width: 3.0, height: card_rect.height - 16.0 },
                    theme::accent(),
                );
                renderer.stroke_rounded_rect(
                    card_rect,
                    RADIUS_LG,
                    if is_dragged { theme::accent() } else { theme::border_strong() },
                    if is_dragged { 2.0 } else { 1.0 },
                );
                renderer.draw_text_raw(
                    &card.title,
                    card_rect.x + 12.0,
                    card_rect.y + 20.0,
                    13.0,
                    theme::text(),
                );
                if !card.description.is_empty() {
                    renderer.draw_text_raw(
                        &card.description,
                        card_rect.x + 12.0,
                        card_rect.y + 38.0,
                        11.0,
                        theme::text_muted(),
                    );
                }
                card_y += 72.0;
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
}
