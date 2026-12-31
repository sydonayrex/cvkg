//! Themeable media views: `Audio`, `Video`, and `Map`.
//!
//! CVKG renders waveforms, transport chrome, and projected geospatial points;
//! decoding, playback, and GeoJSON parsing stay in the host application behind
//! [`crate::ide_seams::MediaBackend`]. Every view registers real pointer
//! handlers and exposes pure geometry helpers so hosts can hit-test without
//! reaching into private layout details.

use crate::ide_seams::{GeoFeature, MediaBackend, MediaTransport};
use crate::theme;
use cvkg_core::{
    Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::sync::Arc;

fn hit(x: f32, y: f32, r: Rect) -> bool {
    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
}

/// Injectable color palette for media views, derived from [`theme::*`](crate::theme).
///
/// Hosts can override individual roles with `.with_*` builders while keeping
/// theme coherence for all other roles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MediaPalette {
    /// Panel background.
    pub background: [f32; 4],
    /// Panel outline.
    pub border: [f32; 4],
    /// Active/played accent.
    pub accent: [f32; 4],
    /// Primary labels and glyphs.
    pub text: [f32; 4],
    /// Secondary labels and unplayed bars.
    pub text_muted: [f32; 4],
    /// Marker / success accent.
    pub success: [f32; 4],
}

impl Default for MediaPalette {
    fn default() -> Self {
        Self {
            background: theme::surface(),
            border: theme::border_strong(),
            accent: theme::accent(),
            text: theme::text(),
            text_muted: theme::text_dim(),
            success: theme::success(),
        }
    }
}

impl MediaPalette {
    /// Override the panel background color.
    pub fn with_background(mut self, c: [f32; 4]) -> Self {
        self.background = c;
        self
    }
    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the active accent color.
    pub fn with_accent(mut self, c: [f32; 4]) -> Self {
        self.accent = c;
        self
    }
    /// Override the primary text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the muted text color.
    pub fn with_text_muted(mut self, c: [f32; 4]) -> Self {
        self.text_muted = c;
        self
    }
    /// Override the marker color.
    pub fn with_success(mut self, c: [f32; 4]) -> Self {
        self.success = c;
        self
    }
}

/// Derive a deterministic waveform envelope for display when no PCM backend is
/// attached, so the view never degrades to the old flat dummy line.
fn fallback_waveform(buckets: usize) -> Vec<f32> {
    (0..buckets)
        .map(|i| {
            let t = i as f32;
            (0.18 + 0.52 * (t * 0.41).sin().abs() + 0.28 * (t * 1.13).cos().abs()).clamp(0.1, 1.0)
        })
        .collect()
}

fn format_time(seconds: f32) -> String {
    let secs = seconds.max(0.0) as u32;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// Audio waveform visualizer with playback transport and PCM-derived peaks.
///
/// # Contract
/// - When a [`MediaBackend`] and `source` are attached, `waveform()` returns
///   backend PCM envelope buckets and `play_button_rect` / `scrub_rect` clicks
///   forward `(playing, progress)` to `on_transport`.
/// - Without a backend, a deterministic fallback waveform keeps the view legible
///   and the transport callbacks still fire for host-controlled playback.
pub struct Audio {
    /// State key for isolated render state.
    pub state_id: u64,
    pub(crate) source: Option<String>,
    pub(crate) backend: Option<Arc<dyn MediaBackend>>,
    pub(crate) on_transport: Option<Arc<dyn Fn(bool, f32) + Send + Sync>>,
    pub(crate) is_playing: bool,
    pub(crate) progress: f32,
    pub(crate) waveform: Vec<f32>,
    pub(crate) palette: MediaPalette,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    /// Create a new Audio component with a theme-derived palette.
    pub fn new() -> Self {
        Self {
            state_id: 0x0000_A0D1,
            source: None,
            backend: None,
            on_transport: None,
            is_playing: false,
            progress: 0.0,
            waveform: Vec::new(),
            palette: MediaPalette::default(),
        }
    }

    /// Set the render state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Bind a source URI understood by the host [`MediaBackend`].
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Attach the app-layer media backend for PCM peaks and transport state.
    pub fn backend(mut self, backend: Arc<dyn MediaBackend>) -> Self {
        self.backend = Some(backend);
        self
    }

    /// Receive `(is_playing, normalized_position)` when transport controls are used.
    pub fn on_transport<F>(mut self, cb: F) -> Self
    where
        F: Fn(bool, f32) + Send + Sync + 'static,
    {
        self.on_transport = Some(Arc::new(cb));
        self
    }

    /// Set current playback progress (0.0 to 1.0).
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress.clamp(0.0, 1.0);
        self
    }

    /// Set explicit waveform amplitude data (0.0 to 1.0).
    pub fn waveform(mut self, values: Vec<f32>) -> Self {
        self.waveform = values;
        self
    }

    /// Set playback state.
    pub fn playing(mut self, playing: bool) -> Self {
        self.is_playing = playing;
        self
    }

    /// Override the media color palette.
    pub fn palette(mut self, palette: MediaPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Effective waveform peaks: backend PCM envelope when bound, otherwise
    /// explicit values or a deterministic display envelope.
    pub fn waveform_buckets(&self) -> Vec<f32> {
        if let (Some(backend), Some(source)) = (&self.backend, &self.source) {
            let peaks = backend.waveform(source, 48);
            if !peaks.is_empty() {
                return peaks.into_iter().map(|v| v.clamp(0.0, 1.0)).collect();
            }
        }
        if self.waveform.is_empty() {
            fallback_waveform(48)
        } else {
            self.waveform.clone()
        }
    }

    /// Effective transport state, preferring the bound backend over local state.
    pub fn effective_transport(&self) -> MediaTransport {
        if let (Some(backend), Some(source)) = (&self.backend, &self.source) {
            let t = backend.transport(source);
            if t.duration > 0.0 || t.playing {
                return t;
            }
        }
        MediaTransport {
            playing: self.is_playing,
            position: self.progress,
            duration: 0.0,
        }
    }

    /// Geometry of the play/pause hit target.
    pub fn play_button_rect(&self, rect: Rect) -> Rect {
        Rect::new(rect.x + 6.0, rect.y + 6.0, 32.0, rect.height - 12.0)
    }

    /// Geometry of the waveform/scrub hit target.
    pub fn scrub_rect(&self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + 44.0,
            rect.y + 8.0,
            (rect.width - 124.0).max(24.0),
            rect.height - 16.0,
        )
    }
}

impl View for Audio {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let p = self.palette;
        let transport = self.effective_transport();
        let peaks = self.waveform_buckets();

        renderer.fill_rounded_rect(rect, 4.0, p.background);
        renderer.stroke_rounded_rect(rect, 4.0, p.border, 1.0);

        let play = self.play_button_rect(rect);
        let icon = if transport.playing { "⏸" } else { "▶" };
        renderer.draw_text_raw(
            icon,
            play.x + 8.0,
            play.y + play.height / 2.0 - 7.0,
            14.0,
            p.accent,
        );

        let scrub = self.scrub_rect(rect);
        let bar_w = scrub.width / peaks.len() as f32;
        for (i, amp) in peaks.iter().enumerate() {
            let bar_h = scrub.height * amp.clamp(0.04, 1.0);
            let bar_x = scrub.x + i as f32 * bar_w;
            let bar_y = scrub.y + (scrub.height - bar_h) / 2.0;
            let played = i as f32 / peaks.len() as f32 <= transport.position;
            let color = if played {
                // Modulate played bars by amplitude so the waveform reads as
                // PCM energy instead of a uniform solid block.
                let shade = 0.72 + 0.28 * amp.clamp(0.0, 1.0);
                [
                    (p.accent[0] * shade).min(1.0),
                    (p.accent[1] * shade).min(1.0),
                    (p.accent[2] * shade).min(1.0),
                    p.accent[3],
                ]
            } else {
                [
                    (p.text_muted[0] * (0.8 + 0.2 * amp)).min(1.0),
                    (p.text_muted[1] * (0.8 + 0.2 * amp)).min(1.0),
                    (p.text_muted[2] * (0.8 + 0.2 * amp)).min(1.0),
                    p.text_muted[3],
                ]
            };
            renderer.fill_rect(
                Rect {
                    x: bar_x + 0.5,
                    y: bar_y,
                    width: (bar_w - 1.0).max(1.0),
                    height: bar_h.max(2.0),
                },
                color,
            );
        }

        let time = format!(
            "{} / {}",
            format_time(transport.position * transport.duration),
            format_time(transport.duration)
        );
        renderer.draw_text_raw(
            &time,
            rect.x + rect.width - 74.0,
            rect.y + rect.height / 2.0 - 6.0,
            10.0,
            p.text,
        );

        if self.on_transport.is_some() {
            let cb = self.on_transport.clone();
            let play_rect = play.offset(world_origin.x, world_origin.y);
            let scrub_rect = scrub.offset(world_origin.x, world_origin.y);
            let playing = transport.playing;
            let pos = transport.position;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev
                        && let Some(cb) = &cb
                    {
                        if hit(x, y, play_rect) {
                            cb(!playing, pos);
                        } else if hit(x, y, scrub_rect) {
                            let ratio = ((x - scrub_rect.x) / scrub_rect.width).clamp(0.0, 1.0);
                            cb(playing, ratio);
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for Audio {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 60.0,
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

/// Video player with transport buttons, scrub bar, and status glyphs.
///
/// # Contract
/// - `on_toggle` fires on the play/pause button; `on_seek(ratio)` fires on the
///   scrub track. Both hit rects are exposed via `play_button_rect` and
///   `scrub_rect`.
/// - Status is always paired with a glyph (`▶`/`⏸`), never color alone.
pub struct Video {
    /// State key for isolated render state.
    pub state_id: u64,
    pub(crate) title: String,
    pub(crate) is_playing: bool,
    pub(crate) playback_progress: f32,
    pub(crate) on_toggle: Option<Arc<dyn Fn(bool) + Send + Sync>>,
    pub(crate) on_seek: Option<Arc<dyn Fn(f32) + Send + Sync>>,
    pub(crate) palette: MediaPalette,
}

impl Default for Video {
    fn default() -> Self {
        Self::new()
    }
}

impl Video {
    /// Create a new Video component.
    pub fn new() -> Self {
        Self {
            state_id: 0x0000_71D0,
            title: "Feed-01".to_string(),
            is_playing: false,
            playback_progress: 0.0,
            on_toggle: None,
            on_seek: None,
            palette: MediaPalette::default(),
        }
    }

    /// Set the render state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Set video title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    /// Set playback progress (0.0 to 1.0).
    pub fn progress(mut self, progress: f32) -> Self {
        self.playback_progress = progress.clamp(0.0, 1.0);
        self
    }

    /// Set video playback state.
    pub fn playing(mut self, playing: bool) -> Self {
        self.is_playing = playing;
        self
    }

    /// Receive the next playing state when the transport button is clicked.
    pub fn on_toggle<F>(mut self, cb: F) -> Self
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        self.on_toggle = Some(Arc::new(cb));
        self
    }

    /// Receive normalized position when the scrub track is clicked.
    pub fn on_seek<F>(mut self, cb: F) -> Self
    where
        F: Fn(f32) + Send + Sync + 'static,
    {
        self.on_seek = Some(Arc::new(cb));
        self
    }

    /// Override the media color palette.
    pub fn palette(mut self, palette: MediaPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Geometry of the bottom-bar play/pause button.
    pub fn play_button_rect(&self, rect: Rect) -> Rect {
        Rect::new(rect.x + 10.0, rect.y + rect.height - 38.0, 32.0, 28.0)
    }

    /// Geometry of the bottom-bar scrub track.
    pub fn scrub_rect(&self, rect: Rect) -> Rect {
        Rect::new(
            rect.x + 50.0,
            rect.y + rect.height - 32.0,
            (rect.width - 130.0).max(24.0),
            16.0,
        )
    }
}

impl View for Video {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let p = self.palette;
        let bar_y = rect.y + rect.height - 44.0;
        let stage = Rect::new(rect.x, rect.y, rect.width, (bar_y - rect.y).max(1.0));

        renderer.fill_rect(rect, p.background);
        renderer.stroke_rect(rect, p.border, 1.0);

        // Corner brackets frame the active feed
        let cs = 12.0;
        renderer.draw_line(rect.x, rect.y, rect.x + cs, rect.y, p.accent, 2.0);
        renderer.draw_line(rect.x, rect.y, rect.x, rect.y + cs, p.accent, 2.0);
        renderer.draw_line(
            rect.x + rect.width - cs,
            rect.y,
            rect.x + rect.width,
            rect.y,
            p.accent,
            2.0,
        );
        renderer.draw_line(
            rect.x + rect.width,
            rect.y,
            rect.x + rect.width,
            rect.y + cs,
            p.accent,
            2.0,
        );

        // Subtle scanlines
        let mut scan_y = rect.y + 6.0;
        while scan_y < bar_y {
            renderer.draw_line(
                rect.x,
                scan_y,
                rect.x + rect.width,
                scan_y,
                [p.accent[0], p.accent[1], p.accent[2], 0.05],
                0.5,
            );
            scan_y += 6.0;
        }

        renderer.draw_text_raw(&self.title, rect.x + 10.0, rect.y + 14.0, 11.0, p.text);
        let status = if self.is_playing {
            "▶ PLAYING // FEED_ACTIVE"
        } else {
            "⏸ PAUSED // STANDBY"
        };
        renderer.draw_text_raw(status, rect.x + 10.0, bar_y - 22.0, 10.0, p.accent);

        let center_glyph = if self.is_playing { "⏸" } else { "▶" };
        renderer.draw_text_raw(
            center_glyph,
            stage.x + stage.width / 2.0 - 8.0,
            stage.y + stage.height / 2.0 - 12.0,
            22.0,
            p.text,
        );

        // Transport bar
        renderer.fill_rect(
            Rect::new(rect.x, bar_y, rect.width, rect.height - (bar_y - rect.y)),
            p.background,
        );
        renderer.draw_line(rect.x, bar_y, rect.x + rect.width, bar_y, p.border, 1.0);
        let play = self.play_button_rect(rect);
        renderer.draw_text_raw(
            if self.is_playing { "⏸" } else { "▶" },
            play.x + 9.0,
            play.y + 5.0,
            14.0,
            p.accent,
        );

        let scrub = self.scrub_rect(rect);
        let track = Rect::new(scrub.x, scrub.y + 6.0, scrub.width, 4.0);
        renderer.fill_rect(track, p.text_muted);
        renderer.fill_rect(
            Rect::new(
                track.x,
                track.y,
                track.width * self.playback_progress,
                track.height,
            ),
            p.accent,
        );
        let knob_x = track.x + track.width * self.playback_progress;
        renderer.fill_ellipse(Rect::new(knob_x - 5.0, track.y - 3.0, 10.0, 10.0), p.accent);
        renderer.draw_text_raw(
            &format!("{:02.0}%", self.playback_progress * 100.0),
            rect.x + rect.width - 66.0,
            scrub.y + 2.0,
            10.0,
            p.text,
        );

        if self.on_toggle.is_some() || self.on_seek.is_some() {
            let toggle = self.on_toggle.clone();
            let seek = self.on_seek.clone();
            let play_rect = play.offset(world_origin.x, world_origin.y);
            let scrub_rect = scrub.offset(world_origin.x, world_origin.y);
            let playing = self.is_playing;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        if hit(x, y, play_rect) {
                            if let Some(cb) = &toggle {
                                cb(!playing);
                            }
                        } else if hit(x, y, scrub_rect)
                            && let Some(cb) = &seek
                        {
                            cb(((x - scrub_rect.x) / scrub_rect.width).clamp(0.0, 1.0));
                        }
                    }
                }),
            );
        }
    }
}

impl LayoutView for Video {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
            height: 250.0,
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

/// Bounding box (min_lon, min_lat, max_lon, max_lat) used to project GeoJSON
/// features when the backend supplies no explicit viewport.
const DEFAULT_GEO_BOUNDS: [f32; 4] = [4.0, 57.0, 32.0, 72.0];

/// Coordinate grid Map with time-driven sonar sweep and GeoJSON point binding.
///
/// # Contract
/// - `feature_screen_positions(rect)` returns `(id, [x, y])` for each bound
///   feature, projected from WGS84 lon/lat into `rect`.
/// - `sonar_angle_at(elapsed)` returns the explicit `sweep_angle` when set,
///   otherwise advances with time; reduced motion snaps the sweep to zero.
/// - `on_select` receives the feature `id` on a pointer click near its marker.
pub struct Map {
    /// State key for isolated render state.
    pub state_id: u64,
    pub(crate) sonar_sweep_angle: Option<f32>,
    pub(crate) markers: Vec<(f32, f32, String)>,
    pub(crate) source: Option<String>,
    pub(crate) backend: Option<Arc<dyn MediaBackend>>,
    pub(crate) on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
    pub(crate) palette: MediaPalette,
}

impl Default for Map {
    fn default() -> Self {
        Self::new()
    }
}

impl Map {
    /// Create a new tactical Map component.
    pub fn new() -> Self {
        Self {
            state_id: 0x0000_4A50,
            sonar_sweep_angle: None,
            markers: Vec::new(),
            source: None,
            backend: None,
            on_select: None,
            palette: MediaPalette::default(),
        }
    }

    /// Set the render state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Set a fixed radar sweep line angle (radians). When unset, the sweep
    /// advances with `renderer.elapsed_time()` up to 6.28 rad and loops.
    pub fn sweep_angle(mut self, angle: f32) -> Self {
        self.sonar_sweep_angle = Some(angle);
        self
    }

    /// Add a tactical marker point (normalized 0.0..=1.0 position coordinates).
    pub fn marker(mut self, x: f32, y: f32, label: &str) -> Self {
        self.markers
            .push((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0), label.to_string()));
        self
    }

    /// Bind a GeoJSON source understood by the host [`MediaBackend`].
    pub fn source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Attach the backend that resolves GeoJSON features.
    pub fn backend(mut self, backend: Arc<dyn MediaBackend>) -> Self {
        self.backend = Some(backend);
        self
    }

    /// Receive the selected feature id on marker click.
    pub fn on_select<F>(mut self, cb: F) -> Self
    where
        F: Fn(String) + Send + Sync + 'static,
    {
        self.on_select = Some(Arc::new(cb));
        self
    }

    /// Override the media color palette.
    pub fn palette(mut self, palette: MediaPalette) -> Self {
        self.palette = palette;
        self
    }

    /// Resolve bound GeoJSON features from the backend (empty when detached).
    pub fn geo_features(&self) -> Vec<GeoFeature> {
        match (&self.backend, &self.source) {
            (Some(backend), Some(source)) => backend.features(source),
            _ => Vec::new(),
        }
    }

    /// Project `(lon, lat)` degrees into pixel coordinates within `rect`.
    ///
    /// Longitude increases eastward with x; latitude increases northward so y
    /// is inverted relative to `DEFAULT_GEO_BOUNDS`.
    pub fn project(&self, lon: f32, lat: f32, rect: Rect) -> [f32; 2] {
        let [min_lon, min_lat, max_lon, max_lat] = DEFAULT_GEO_BOUNDS;
        let nx = ((lon - min_lon) / (max_lon - min_lon).max(0.001)).clamp(0.0, 1.0);
        let ny = ((max_lat - lat) / (max_lat - min_lat).max(0.001)).clamp(0.0, 1.0);
        [
            rect.x + 12.0 + nx * (rect.width - 24.0),
            rect.y + 12.0 + ny * (rect.height - 24.0),
        ]
    }

    /// Screen positions `(id, [x, y])` of all bound GeoJSON features.
    pub fn feature_screen_positions(&self, rect: Rect) -> Vec<(String, [f32; 2])> {
        self.geo_features()
            .into_iter()
            .map(|f| {
                let pos = self.project(f.lon, f.lat, rect);
                (f.id, pos)
            })
            .collect()
    }

    /// Sonar sweep angle in radians at `elapsed` seconds.
    pub fn sonar_angle_at(&self, elapsed: f32) -> f32 {
        if crate::spring_hook::motion_gate(cvkg_anim::MotionIntent::CommunicateState)
            .suppresses_motion()
        {
            return self.sonar_sweep_angle.unwrap_or(0.0);
        }
        self.sonar_sweep_angle
            .unwrap_or(elapsed * 0.9 % std::f32::consts::TAU)
    }
}

impl View for Map {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let p = self.palette;
        renderer.fill_rect(rect, p.background);
        renderer.stroke_rect(rect, p.border, 1.0);

        // Coordinate grid
        let steps = 4;
        for i in 1..steps {
            let x = rect.x + (i as f32 / steps as f32) * rect.width;
            renderer.draw_line(
                x,
                rect.y,
                x,
                rect.y + rect.height,
                [p.accent[0], p.accent[1], p.accent[2], 0.18],
                0.75,
            );
            let y = rect.y + (i as f32 / steps as f32) * rect.height;
            renderer.draw_line(
                rect.x,
                y,
                rect.x + rect.width,
                y,
                [p.accent[0], p.accent[1], p.accent[2], 0.18],
                0.75,
            );
        }

        let center_x = rect.x + rect.width / 2.0;
        let center_y = rect.y + rect.height / 2.0;
        let max_r = (rect.width.min(rect.height) / 2.0 - 14.0).max(10.0);
        let sweep = self.sonar_angle_at(renderer.elapsed_time());

        for i in 1..=3 {
            let r = max_r * (i as f32 / 3.0);
            renderer.stroke_ellipse(
                Rect {
                    x: center_x - r,
                    y: center_y - r,
                    width: r * 2.0,
                    height: r * 2.0,
                },
                [p.accent[0], p.accent[1], p.accent[2], 0.28],
                1.0,
            );
        }

        // Filled sonar wedge trailing the sweep vector (radial fan approximation).
        let wedge_steps = 6;
        let wedge_span = 0.55f32;
        for i in 0..wedge_steps {
            let a = sweep - wedge_span * (i as f32 / wedge_steps as f32);
            let alpha = 0.22 * (1.0 - i as f32 / wedge_steps as f32);
            renderer.draw_line(
                center_x,
                center_y,
                center_x + max_r * a.cos(),
                center_y + max_r * a.sin(),
                [p.accent[0], p.accent[1], p.accent[2], alpha],
                (max_r / wedge_steps as f32).max(2.0),
            );
        }
        renderer.draw_line(
            center_x,
            center_y,
            center_x + max_r * sweep.cos(),
            center_y + max_r * sweep.sin(),
            p.accent,
            2.0,
        );

        let geo_features = self.geo_features();
        let geo_positions: Vec<(String, [f32; 2])> = geo_features
            .iter()
            .map(|f| {
                let pos = self.project(f.lon, f.lat, rect);
                (f.id.clone(), pos)
            })
            .collect();
        let mut markers: Vec<(String, [f32; 2])> = geo_features
            .iter()
            .zip(geo_positions.iter())
            .map(|(f, (_, pos))| (f.label.clone(), *pos))
            .collect();
        for (mx, my, label) in &self.markers {
            markers.push((
                label.clone(),
                [rect.x + mx * rect.width, rect.y + my * rect.height],
            ));
        }
        for (label, [px, py]) in &markers {
            renderer.stroke_ellipse(
                Rect {
                    x: px - 6.0,
                    y: py - 6.0,
                    width: 12.0,
                    height: 12.0,
                },
                p.success,
                1.0,
            );
            renderer.fill_ellipse(
                Rect {
                    x: px - 2.0,
                    y: py - 2.0,
                    width: 4.0,
                    height: 4.0,
                },
                p.success,
            );
            renderer.draw_text_raw(label, px + 8.0, py - 6.0, 9.0, p.text);
        }

        renderer.draw_text_raw("N", rect.x + 8.0, rect.y + 6.0, 10.0, p.text);
        if self.source.is_some() {
            let bound = geo_positions.len();
            renderer.draw_text_raw(
                &format!("GEO / {bound} PTS"),
                rect.x + 8.0,
                rect.y + rect.height - 16.0,
                9.0,
                p.text_muted,
            );
        }

        if self.on_select.is_some() && !geo_positions.is_empty() {
            let cb = self.on_select.clone();
            let geo_world: Vec<(String, [f32; 2])> = geo_positions
                .iter()
                .map(|(id, [px, py])| (id.clone(), [px + world_origin.x, py + world_origin.y]))
                .collect();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |ev| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = ev {
                        for (id, [px, py]) in &geo_world {
                            if (x - px).abs() <= 12.0 && (y - py).abs() <= 12.0 {
                                if let Some(cb) = &cb {
                                    cb(id.clone());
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

impl LayoutView for Map {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 300.0,
            height: 300.0,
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
