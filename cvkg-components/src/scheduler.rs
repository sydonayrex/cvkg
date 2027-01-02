use crate::theme;
use cvkg_core::{
    Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::sync::Arc;

fn hit(x: f32, y: f32, r: Rect) -> bool {
    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
}

fn selection_key(state_id: u64) -> u64 {
    state_id ^ 0x5343_4845
}

/// Adaptive scheduler sidebar width: hidden on very narrow containers,
/// narrowed below 520px, full density-scaled width otherwise.
fn adaptive_sidebar_w(rect_width: f32) -> f32 {
    if rect_width < 360.0 {
        0.0
    } else if rect_width < 520.0 {
        crate::theme::density_scale(40.0)
    } else {
        crate::theme::density_scale(60.0)
    }
}

fn load_selection(state_id: u64) -> Option<String> {
    cvkg_core::load_system_state()
        .get_component_state::<String>(selection_key(state_id))
        .and_then(|g| g.read().ok().map(|v| (*v).clone()))
}

fn save_selection(state_id: u64, value: String) {
    cvkg_core::update_system_state(|s| {
        let mut s = s.clone();
        s.set_component_state(selection_key(state_id), value);
        s
    });
}

/// Scheduler event item representing a scheduled block of time.
#[derive(Debug, Clone)]
pub struct SchedulerEvent {
    /// Title of the event.
    pub title: String,
    /// Starting hour (0.0 to 24.0).
    pub start_hour: f32,
    /// Duration of the event in hours.
    pub duration_hours: f32,
    /// Optional custom background color override.
    pub color: Option<[f32; 4]>,
}

/// Calendar-style Scheduler component for resource scheduling.
///
/// # Contract
/// - Start and duration times should fit within the 24-hour daily boundary.
pub struct Scheduler {
    pub(crate) events: Vec<SchedulerEvent>,
    pub(crate) day_start: f32,
    pub(crate) day_end: f32,
    /// Stable instance key for selection state.
    pub state_id: u64,
    /// Invoked with the event title when an event block is selected.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

impl Default for Scheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl Scheduler {
    /// Create a new empty Scheduler component.
    pub fn new() -> Self {
        Self {
            events: Vec::new(),
            day_start: 8.0,
            day_end: 18.0,
            state_id: 0x5343_0000,
            on_select: None,
        }
    }

    /// Set the explicit state key for this instance.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a callback fired with the event title when an event is clicked.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Currently selected event title, if any.
    pub fn selected_event(&self) -> Option<String> {
        load_selection(self.state_id)
    }

    /// Screen-space `(title, Rect)` for each visible event block (shared by
    /// rendering and hit-testing).
    pub fn event_rects(&self, rect: Rect) -> Vec<(String, Rect)> {
        let sidebar_w = adaptive_sidebar_w(rect.width);
        let timeline_w = (rect.width - sidebar_w - 10.0).max(1.0);
        let day_range = (self.day_end - self.day_start).max(1.0);
        let hour_w = timeline_w / day_range;
        let event_h = 40.0;
        let event_padding = 4.0;
        self.events
            .iter()
            .enumerate()
            .filter(|(_, ev)| {
                ev.start_hour + ev.duration_hours >= self.day_start && ev.start_hour <= self.day_end
            })
            .map(|(i, ev)| {
                let start_clamped = ev.start_hour.max(self.day_start);
                let end_clamped = (ev.start_hour + ev.duration_hours).min(self.day_end);
                let ev_x =
                    rect.x + sidebar_w + (start_clamped - self.day_start) * hour_w + event_padding;
                let ev_w = ((end_clamped - start_clamped) * hour_w - event_padding * 2.0).max(10.0);
                let ev_y = rect.y + 40.0 + i as f32 * (event_h + event_padding);
                (ev.title.clone(), Rect::new(ev_x, ev_y, ev_w, event_h))
            })
            .collect()
    }

    /// Set bounds of the visible schedule day.
    pub fn day_bounds(mut self, start: f32, end: f32) -> Self {
        self.day_start = start;
        self.day_end = end;
        self
    }

    /// Add a scheduled event.
    pub fn event(mut self, title: &str, start: f32, duration: f32) -> Self {
        self.events.push(SchedulerEvent {
            title: title.to_string(),
            start_hour: start,
            duration_hours: duration,
            color: None,
        });
        self
    }

    /// Add a scheduled event with a custom color.
    pub fn event_with_color(
        mut self,
        title: &str,
        start: f32,
        duration: f32,
        color: [f32; 4],
    ) -> Self {
        self.events.push(SchedulerEvent {
            title: title.to_string(),
            start_hour: start,
            duration_hours: duration,
            color: Some(color),
        });
        self
    }
}

impl View for Scheduler {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        // Draw container border
        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let sidebar_w = adaptive_sidebar_w(rect.width);
        let timeline_w = (rect.width - sidebar_w - 10.0).max(1.0);
        let day_range = (self.day_end - self.day_start).max(1.0);
        let hour_w = timeline_w / day_range;

        // Draw hour grid lines and labels
        let hour_count = day_range as usize;
        for i in 0..=hour_count {
            let hour = self.day_start + i as f32;
            let x = rect.x + sidebar_w + i as f32 * hour_w;

            // Hour grid divider line
            renderer.draw_line(
                x,
                rect.y,
                x,
                rect.y + rect.height,
                [
                    theme::border()[0],
                    theme::border()[1],
                    theme::border()[2],
                    0.2,
                ],
                1.0,
            );

            // Time label
            renderer.draw_text_raw(
                &format!("{:02}:00", hour as i32),
                x - 15.0,
                rect.y + 16.0,
                10.0,
                theme::text_muted(),
            );
        }

        // Render events using the shared hit-test geometry.
        let selected = load_selection(self.state_id);
        let event_rects = self.event_rects(rect);
        for (title, ev_rect) in &event_rects {
            let ev = self.events.iter().find(|e| &e.title == title);
            let bg_color = ev.and_then(|e| e.color).unwrap_or(theme::accent());
            let is_selected = selected.as_deref() == Some(title.as_str());
            renderer.fill_rounded_rect(
                *ev_rect,
                4.0,
                if is_selected {
                    theme::hover()
                } else {
                    bg_color
                },
            );
            renderer.stroke_rounded_rect(
                *ev_rect,
                4.0,
                if is_selected {
                    theme::border_strong()
                } else {
                    theme::border()
                },
                if is_selected { 2.0 } else { 1.0 },
            );
            renderer.draw_text_raw(
                title,
                ev_rect.x + 8.0,
                ev_rect.y + ev_rect.height / 2.0 - 4.0,
                11.0,
                theme::text(),
            );
        }

        // Selection footer with explicit textual state.
        let footer = Rect::new(
            rect.x + 1.0,
            rect.y + rect.height - 24.0,
            rect.width - 2.0,
            23.0,
        );
        renderer.fill_rect(footer, theme::surface_elevated());
        let detail = selected
            .as_deref()
            .and_then(|t| self.events.iter().find(|e| e.title == t))
            .map(|e| {
                format!(
                    "{}: {:02.0}:00 +{:.1}h",
                    e.title, e.start_hour, e.duration_hours
                )
            })
            .unwrap_or_else(|| "Select an event".to_string());
        renderer.draw_text_raw(&detail, footer.x + 8.0, footer.y + 6.0, 10.0, theme::text());

        if self.on_select.is_some() {
            let sid = self.state_id;
            let cb = self.on_select.clone();
            let rects: Vec<(String, Rect)> = event_rects
                .iter()
                .map(|(t, r)| (t.clone(), r.offset(world_origin.x, world_origin.y)))
                .collect();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        for (title, r) in &rects {
                            if hit(x, y, *r) {
                                save_selection(sid, title.clone());
                                if let Some(cb) = &cb {
                                    cb(title.clone());
                                }
                                return;
                            }
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for Scheduler {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let count = self.events.len();
        let height = 40.0 + (count as f32 * 44.0) + 20.0;
        Size {
            width: 600.0,
            height: height.max(200.0),
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

/// Gantt project management timeline task.
#[derive(Debug, Clone)]
pub struct GanttTask {
    /// Name of the task.
    pub name: String,
    /// Starting progress duration offset (e.g. days).
    pub start_day: f32,
    /// Total duration of the task in days.
    pub duration_days: f32,
    /// Completion progress from 0.0 to 1.0.
    pub progress: f32,
}

/// Gantt project timeline rendering component.
pub struct Gantt {
    pub(crate) tasks: Vec<GanttTask>,
    pub(crate) total_days: f32,
    /// Stable instance key for selection state.
    pub state_id: u64,
    /// Invoked with the task name when a task row or bar is selected.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

impl Default for Gantt {
    fn default() -> Self {
        Self::new()
    }
}

impl Gantt {
    /// Create a new empty Gantt component.
    pub fn new() -> Self {
        Self {
            tasks: Vec::new(),
            total_days: 30.0,
            state_id: 0x4741_0000,
            on_select: None,
        }
    }

    /// Set the explicit state key for this instance.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a callback fired with the task name when a task is clicked.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Currently selected task name, if any.
    pub fn selected_task(&self) -> Option<String> {
        load_selection(self.state_id)
    }

    /// Screen-space `(name, full-row Rect, bar Rect)` tuples for every task.
    pub fn task_rects(&self, rect: Rect) -> Vec<(String, Rect, Rect)> {
        let label_w = 120.0;
        let timeline_w = rect.width - label_w - 20.0;
        let day_w = timeline_w / self.total_days.max(1.0);
        let row_h = 32.0;
        let bar_h = 16.0;
        self.tasks
            .iter()
            .enumerate()
            .map(|(i, task)| {
                let y = rect.y + 40.0 + i as f32 * row_h;
                let row = Rect::new(rect.x + 4.0, y, rect.width - 8.0, row_h);
                let bar = Rect::new(
                    rect.x + label_w + task.start_day * day_w,
                    y + (row_h - bar_h) / 2.0,
                    task.duration_days * day_w,
                    bar_h,
                );
                (task.name.clone(), row, bar)
            })
            .collect()
    }

    /// Set total timeline range.
    pub fn total_days(mut self, days: f32) -> Self {
        self.total_days = days;
        self
    }

    /// Add a task to the Gantt chart.
    pub fn task(mut self, name: &str, start: f32, duration: f32, progress: f32) -> Self {
        self.tasks.push(GanttTask {
            name: name.to_string(),
            start_day: start,
            duration_days: duration,
            progress: progress.clamp(0.0, 1.0),
        });
        self
    }
}

impl View for Gantt {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        // Container background
        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        let label_w = 120.0;
        let timeline_w = rect.width - label_w - 20.0;
        let day_w = timeline_w / self.total_days.max(1.0);

        // Header timeline markers
        let mut marker_step = if self.total_days > 15.0 { 5.0 } else { 1.0 };
        while day_w * marker_step < 42.0 && marker_step < self.total_days {
            marker_step *= 2.0;
        }
        let mut d = 0.0f32;
        while d <= self.total_days {
            let x = rect.x + label_w + d * day_w;
            renderer.draw_line(
                x,
                rect.y,
                x,
                rect.y + rect.height,
                [
                    theme::border()[0],
                    theme::border()[1],
                    theme::border()[2],
                    0.15,
                ],
                1.0,
            );
            renderer.draw_text_raw(
                &format!("Day {:.0}", d),
                x + 4.0,
                rect.y + 16.0,
                9.0,
                theme::text_muted(),
            );
            d += marker_step;
        }

        // Draw tasks using the shared geometry.
        let selected = load_selection(self.state_id);
        let task_rects = self.task_rects(rect);
        for (name, row, bar_rect) in &task_rects {
            let task = self.tasks.iter().find(|t| t.name == *name);
            let is_selected = selected.as_deref() == Some(name.as_str());
            renderer.fill_rect(
                *row,
                if is_selected {
                    theme::list_item_selected()
                } else {
                    theme::surface()
                },
            );

            renderer.draw_text_raw(
                name,
                row.x + 8.0,
                row.y + row.height / 2.0 - 4.0,
                11.0,
                theme::text(),
            );

            renderer.fill_rounded_rect(*bar_rect, 3.0, theme::surface_elevated());
            renderer.stroke_rounded_rect(*bar_rect, 3.0, theme::border(), 0.5);

            if let Some(task) = task {
                let progress_w = bar_rect.width * task.progress;
                if progress_w > 0.0 {
                    renderer.fill_rounded_rect(
                        Rect::new(bar_rect.x, bar_rect.y, progress_w, bar_rect.height),
                        3.0,
                        theme::success(),
                    );
                }
                renderer.draw_text_raw(
                    &format!("{:.0}%", task.progress * 100.0),
                    bar_rect.x + bar_rect.width + 6.0,
                    bar_rect.y + 3.0,
                    10.0,
                    theme::text_muted(),
                );
            }
        }

        let footer = Rect::new(
            rect.x + 1.0,
            rect.y + rect.height - 24.0,
            rect.width - 2.0,
            23.0,
        );
        renderer.fill_rect(footer, theme::surface_elevated());
        let detail = selected
            .as_deref()
            .and_then(|name| self.tasks.iter().find(|t| t.name == name))
            .map(|t| {
                format!(
                    "{}: day {:.0}..{:.0} ({:.0}%)",
                    t.name,
                    t.start_day,
                    t.start_day + t.duration_days,
                    t.progress * 100.0
                )
            })
            .unwrap_or_else(|| "Select a task".to_string());
        renderer.draw_text_raw(&detail, footer.x + 8.0, footer.y + 6.0, 10.0, theme::text());

        if self.on_select.is_some() {
            let sid = self.state_id;
            let cb = self.on_select.clone();
            let rows = task_rects
                .iter()
                .map(|(name, row, _)| (name.clone(), row.offset(world_origin.x, world_origin.y)))
                .collect::<Vec<_>>();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        for (name, row) in &rows {
                            if hit(x, y, *row) {
                                save_selection(sid, name.clone());
                                if let Some(cb) = &cb {
                                    cb(name.clone());
                                }
                                return;
                            }
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for Gantt {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let count = self.tasks.len();
        let height = 40.0 + (count as f32 * 32.0) + 20.0;
        Size {
            width: 600.0,
            height: height.max(200.0),
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}
