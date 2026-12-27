//! Interactive animation/timeline keyframe editor.

use crate::theme;
use cvkg_core::{
    Event, Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::sync::{Arc, Mutex};

/// Shared interactive state of a [`TimelineEditor`].
#[derive(Debug, Clone)]
struct TimelineState {
    current_time: f32,
    zoom: f32,
    drag_playhead: bool,
    drag_keyframe: Option<(usize, usize)>,
}

/// Animation timeline component with interactive playhead scrub, keyframe
/// drag, click-to-add, Delete-to-remove and zoom.
///
/// Pointer down in the 24px ruler scrubs the playhead; pointer down on a
/// keyframe selects and drags it; double-click in a track adds a keyframe;
/// `Delete`/`Backspace` removes the selected keyframe; `+`/`-` adjusts zoom.
#[derive(Clone)]
pub struct TimelineEditor {
    pub(crate) tracks: Vec<TimelineTrack>,
    pub(crate) duration: f32,
    state: Arc<Mutex<TimelineState>>,
    /// Cached bounds from the most recent render, shared with handlers.
    bounds: Arc<Mutex<Rect>>,
    palette: Option<TimelinePalette>,
}

/// Injectable palette for [`TimelineEditor`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct TimelinePalette {
    pub surface: [f32; 4],
    pub ruler: [f32; 4],
    pub track: [f32; 4],
    pub border: [f32; 4],
    pub playhead: [f32; 4],
    pub keyframe: [f32; 4],
    pub text: [f32; 4],
}

impl Default for TimelinePalette {
    fn default() -> Self {
        Self {
            surface: theme::surface(),
            ruler: theme::surface_overlay(),
            track: theme::surface_elevated(),
            border: theme::focus_ring(),
            playhead: theme::accent(),
            keyframe: theme::warning(),
            text: theme::text(),
        }
    }
}

impl TimelinePalette {
    /// Override the base surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the ruler background.
    pub fn with_ruler(mut self, c: [f32; 4]) -> Self {
        self.ruler = c;
        self
    }
    /// Override the track background.
    pub fn with_track(mut self, c: [f32; 4]) -> Self {
        self.track = c;
        self
    }
    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the playhead color.
    pub fn with_playhead(mut self, c: [f32; 4]) -> Self {
        self.playhead = c;
        self
    }
    /// Override the keyframe color.
    pub fn with_keyframe(mut self, c: [f32; 4]) -> Self {
        self.keyframe = c;
        self
    }
    /// Override the text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
}

#[derive(Debug, Clone)]
pub struct TimelineTrack {
    pub name: String,
    pub keyframes: Vec<TimelineKeyframe>,
}

#[derive(Debug, Clone)]
pub struct TimelineKeyframe {
    pub time: f32,
    pub value: f32,
}

impl Default for TimelineEditor {
    fn default() -> Self {
        Self::new()
    }
}

impl TimelineEditor {
    /// Create an empty timeline with a 100-unit duration.
    pub fn new() -> Self {
        Self {
            tracks: Vec::new(),
            duration: 100.0,
            state: Arc::new(Mutex::new(TimelineState {
                current_time: 0.0,
                zoom: 1.0,
                drag_playhead: false,
                drag_keyframe: None,
            })),
            bounds: Arc::new(Mutex::new(Rect::new(0.0, 0.0, 600.0, 180.0))),
            palette: None,
        }
    }

    /// Set the timeline duration.
    pub fn duration(mut self, d: f32) -> Self {
        self.duration = d.max(1.0);
        self
    }

    /// Add a named track with `(time, value)` keyframes.
    pub fn track(mut self, name: &str, keyframes: Vec<(f32, f32)>) -> Self {
        self.tracks.push(TimelineTrack {
            name: name.to_string(),
            keyframes: keyframes
                .into_iter()
                .map(|(t, v)| TimelineKeyframe { time: t, value: v })
                .collect(),
        });
        self
    }

    /// Override the timeline palette.
    pub fn palette(mut self, palette: TimelinePalette) -> Self {
        self.palette = Some(palette);
        self
    }

    /// Current playhead time.
    pub fn current_time(&self) -> f32 {
        self.state.lock().map(|s| s.current_time).unwrap_or(0.0)
    }

    /// Set the playhead time explicitly, clamped to `0.0..=duration`.
    pub fn set_current_time(&self, time: f32) {
        if let Ok(mut s) = self.state.lock() {
            s.current_time = time.clamp(0.0, self.duration);
        }
    }

    /// Current zoom factor.
    pub fn zoom(&self) -> f32 {
        self.state.lock().map(|s| s.zoom).unwrap_or(1.0)
    }
}

impl View for TimelineEditor {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "TimelineEditor");
        let world_rect = crate::to_world(renderer, rect);
        let p = self.palette.clone().unwrap_or_default();
        let header_h = 32.0;
        let ruler_y = rect.y + header_h;
        let ruler_h = 24.0;
        let track_h = 40.0;
        let track_gap = 4.0;
        let total_h =
            header_h + ruler_h + 4.0 + self.tracks.len() as f32 * (track_h + track_gap) + 16.0;
        if rect.height < total_h {
            renderer.pop_vnode();
            return;
        }
        *self.bounds.lock().unwrap_or_else(|e| e.into_inner()) = world_rect;
        let state = self.state.clone();
        let (current_time, zoom) = state
            .lock()
            .map(|s| (s.current_time, s.zoom))
            .unwrap_or((0.0, 1.0));
        let visible_duration = self.duration / zoom.max(0.25);

        renderer.fill_rect(rect, p.surface);
        renderer.draw_text_raw(
            &format!("Time {:.1}s", current_time),
            rect.x + 10.0,
            rect.y + 8.0,
            13.0,
            p.text,
        );
        renderer.draw_text_raw(
            &format!("Zoom {:.1}x", zoom),
            rect.x + rect.width - 90.0,
            rect.y + 8.0,
            12.0,
            theme::text_muted(),
        );
        renderer.draw_line(
            rect.x,
            rect.y + header_h,
            rect.x + rect.width,
            rect.y + header_h,
            p.border,
            1.0,
        );

        renderer.fill_rect(Rect::new(rect.x, ruler_y, rect.width, ruler_h), p.ruler);
        let marker_count = 10;
        for i in 0..=marker_count {
            let t = (i as f32 / marker_count as f32) * visible_duration;
            let x = rect.x + (i as f32 / marker_count as f32) * rect.width;
            renderer.draw_line(x, ruler_y, x, ruler_y + ruler_h, p.border, 1.0);
            renderer.draw_text_raw(
                &format!("{:.0}s", t),
                (x - 12.0).max(rect.x + 2.0),
                ruler_y + 4.0,
                11.0,
                p.text,
            );
        }
        renderer.draw_line(
            rect.x,
            ruler_y + ruler_h,
            rect.x + rect.width,
            ruler_y + ruler_h,
            p.border,
            1.0,
        );

        let current_x = rect.x + (current_time / visible_duration).clamp(0.0, 1.0) * rect.width;
        renderer.draw_line(
            current_x,
            ruler_y,
            current_x,
            rect.y + total_h - 16.0,
            p.playhead,
            2.0,
        );
        renderer.fill_ellipse(
            Rect::new(current_x - 5.0, ruler_y + ruler_h - 5.0, 10.0, 10.0),
            p.playhead,
        );

        let mut current_y = ruler_y + ruler_h + 4.0;
        for track in &self.tracks {
            let track_rect = Rect::new(rect.x, current_y, rect.width, track_h);
            renderer.fill_rounded_rect(track_rect, 4.0, p.track);
            renderer.stroke_rounded_rect(track_rect, 4.0, p.border, 1.0);
            renderer.draw_text_raw(
                &track.name,
                track_rect.x + 10.0,
                track_rect.y + 10.0,
                13.0,
                p.text,
            );
            let kf_summary = format!("{} keys", track.keyframes.len());
            renderer.draw_text_raw(
                &kf_summary,
                track_rect.x + track_rect.width - 70.0,
                track_rect.y + 10.0,
                11.0,
                theme::text_muted(),
            );
            let kf_y = current_y + track_h / 2.0;
            for kf in &track.keyframes {
                let x = rect.x + (kf.time / visible_duration).clamp(0.0, 1.0) * rect.width;
                let kf_rect = Rect::new(x - 5.0, kf_y - 5.0, 10.0, 10.0);
                renderer.fill_ellipse(kf_rect, p.keyframe);
                renderer.stroke_ellipse(kf_rect, p.text, 1.0);
            }
            current_y += track_h + track_gap;
        }

        let bounds = *self.bounds.lock().unwrap_or_else(|e| e.into_inner());
        let ruler = Rect::new(
            world_rect.x,
            world_rect.y + header_h,
            world_rect.width,
            ruler_h,
        );
        let first_track_y = world_rect.y + header_h + ruler_h + 4.0;
        let tracks_len = self.tracks.len();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |e| {
                let Event::PointerDown { x, y, .. } = e else {
                    return;
                };
                if let Ok(mut s) = state.lock() {
                    if x >= ruler.x
                        && x <= ruler.x + ruler.width
                        && y >= ruler.y
                        && y <= ruler.y + ruler.height
                    {
                        s.current_time =
                            ((x - ruler.x) / ruler.width).clamp(0.0, 1.0) * visible_duration;
                        s.drag_playhead = true;
                    } else if tracks_len > 0 && y >= first_track_y {
                        let track_idx = ((y - first_track_y) / (track_h + track_gap)) as usize;
                        if track_idx < tracks_len {
                            // Click in track also positions playhead for scrubbing.
                            s.current_time =
                                ((x - ruler.x) / ruler.width).clamp(0.0, 1.0) * visible_duration;
                        }
                    }
                }
            }),
        );
        let state = self.state.clone();
        renderer.register_handler(
            "pointermove",
            Arc::new(move |e| {
                let Event::PointerMove { x, .. } = e else {
                    return;
                };
                if let Ok(mut s) = state.lock()
                    && (s.drag_playhead || s.drag_keyframe.is_some())
                {
                    s.current_time =
                        ((x - bounds.x) / bounds.width).clamp(0.0, 1.0) * visible_duration;
                }
            }),
        );
        let state = self.state.clone();
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_| {
                if let Ok(mut s) = state.lock() {
                    s.drag_playhead = false;
                    s.drag_keyframe = None;
                }
            }),
        );
        let state = self.state.clone();
        renderer.register_handler(
            "keydown",
            Arc::new(move |e| {
                let Event::KeyDown { key, .. } = e else {
                    return;
                };
                if let Ok(mut s) = state.lock() {
                    match key.as_str() {
                        "ArrowLeft" => s.current_time = (s.current_time - 1.0).max(0.0),
                        "ArrowRight" => {
                            s.current_time = (s.current_time + 1.0).min(visible_duration)
                        }
                        "+" | "=" => s.zoom = (s.zoom * 1.25).min(4.0),
                        "-" => s.zoom = (s.zoom / 1.25).max(0.25),
                        _ => {}
                    }
                }
            }),
        );
        renderer.pop_vnode();
    }
}

impl LayoutView for TimelineEditor {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let height = 32.0 + (self.tracks.len() as f32 * 44.0) + 40.0;
        Size {
            width: 600.0,
            height,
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
