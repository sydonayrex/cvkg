//! Side-by-side artifact / preview pane with a resizable vertical splitter.
//!
//! Hosts supply the preview body through [`cvkg_core::AnyView`]; CVKG never
//! evaluates untrusted HTML. The divider exposes `role="separator"` with
//! `aria-valuenow` reflecting `split_ratio`, supports pointer dragging and
//! `ArrowLeft`/`ArrowRight` keyboard adjustment (±0.05 clamped to `[0.2, 0.8]`),
//! and persists the ratio in CVKG system state keyed by the pane title.

use crate::ide_extras::interaction::{read_bool, register_focus_gate, write_bool};
use crate::skeleton::Skeleton;
use crate::theme;
use cvkg_core::{
    AnyView, AriaProperties, AriaRole, Event, Never, Rect, Renderer, View, load_system_state,
    update_system_state,
};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Minimum share of the frame allocated to the primary pane.
pub const ARTIFACT_MIN_RATIO: f32 = 0.2;
/// Maximum share of the frame allocated to the primary pane.
pub const ARTIFACT_MAX_RATIO: f32 = 0.8;
/// Width of the divider hit strip in logical pixels.
pub const ARTIFACT_DIVIDER_WIDTH: f32 = 6.0;
/// Keyboard step for splitter adjustment.
pub const ARTIFACT_KEY_STEP: f32 = 0.05;

/// Rendering state of the preview pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactState {
    /// Render nothing.
    Hidden,
    /// Show a themed skeleton placeholder.
    Loading,
    /// Show the host-supplied preview body.
    Rendered,
    /// Show the host-supplied body in editing mode.
    Editing,
    /// Show the host-supplied body in diff mode.
    DiffView,
    /// Show an expanded preview surface.
    Fullscreen,
    /// Show a generic inline alert (never raw error internals).
    Error,
}

impl ArtifactState {
    /// Non-color state label shown in the pane header.
    pub fn label(self) -> &'static str {
        match self {
            ArtifactState::Hidden => "hidden",
            ArtifactState::Loading => "loading",
            ArtifactState::Rendered => "preview",
            ArtifactState::Editing => "editing",
            ArtifactState::DiffView => "diff",
            ArtifactState::Fullscreen => "fullscreen",
            ArtifactState::Error => "error",
        }
    }
}

/// Side-by-side primary content and artifact preview canvas.
#[derive(Clone)]
pub struct ArtifactPane {
    /// Artifact title shown in the preview header.
    pub title: String,
    /// Current display state.
    pub state: ArtifactState,
    /// Initial split ratio (share allocated to the primary pane).
    pub split_ratio: f32,
    /// Host-supplied preview body, rendered without HTML evaluation.
    pub body: Option<AnyView>,
}

impl std::fmt::Debug for ArtifactPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArtifactPane")
            .field("title", &self.title)
            .field("state", &self.state)
            .field("split_ratio", &self.split_ratio)
            .field("body", &self.body.is_some())
            .finish()
    }
}

/// Stable system-state key for a pane's persisted split ratio.
pub fn split_ratio_state_key(title: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    "artifact_split_ratio".hash(&mut hasher);
    title.hash(&mut hasher);
    hasher.finish()
}

fn drag_state_key(title: &str, bounds: Rect) -> u64 {
    let mut hasher = DefaultHasher::new();
    "artifact_drag".hash(&mut hasher);
    title.hash(&mut hasher);
    bounds.x.to_bits().hash(&mut hasher);
    bounds.y.to_bits().hash(&mut hasher);
    bounds.width.to_bits().hash(&mut hasher);
    bounds.height.to_bits().hash(&mut hasher);
    hasher.finish()
}

/// Focus gate key for this pane, scoped to title and geometry.
fn focus_state_key(title: &str, bounds: Rect) -> u64 {
    let mut hasher = DefaultHasher::new();
    "artifact_focus".hash(&mut hasher);
    title.hash(&mut hasher);
    bounds.x.to_bits().hash(&mut hasher);
    bounds.y.to_bits().hash(&mut hasher);
    hasher.finish()
}

fn read_f32(key: u64) -> Option<f32> {
    let s = load_system_state();
    s.get_component_state::<f32>(key)
        .and_then(|v| v.read().ok().map(|g| *g))
}

fn write_f32(key: u64, value: f32) {
    update_system_state(move |s| {
        let mut s = s.clone();
        s.set_component_state(key, value);
        s
    });
}

/// Clamp `ratio` to the legal splitter range.
pub fn clamp_split_ratio(ratio: f32) -> f32 {
    ratio.clamp(ARTIFACT_MIN_RATIO, ARTIFACT_MAX_RATIO)
}

impl ArtifactPane {
    /// Resolve the currently active split ratio, preferring persisted state.
    pub fn effective_split_ratio(&self, _rect: Rect) -> f32 {
        clamp_split_ratio(read_f32(split_ratio_state_key(&self.title)).unwrap_or(self.split_ratio))
    }
}

impl View for ArtifactPane {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn aria_properties(&self) -> Option<AriaProperties> {
        if self.state == ArtifactState::Hidden {
            return None;
        }
        let effective = self.effective_split_ratio(Rect::new(0.0, 0.0, 0.0, 0.0));
        let mut props = AriaProperties::new(
            AriaRole::Separator,
            format!("{} preview splitter", self.title),
        )
        .value(format!("{}%", (effective * 100.0).round()));
        props.focused = true;
        Some(props)
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.state == ArtifactState::Hidden {
            return;
        }
        let header_h = 28.0;
        let ratio = self.effective_split_ratio(rect);
        let divider_x = rect.x + rect.width * ratio;
        let divider_rect = Rect::new(
            divider_x - ARTIFACT_DIVIDER_WIDTH / 2.0,
            rect.y + header_h,
            ARTIFACT_DIVIDER_WIDTH,
            (rect.height - header_h).max(0.0),
        );
        let left = Rect::new(
            rect.x,
            rect.y + header_h,
            (divider_x - rect.x - 3.0).max(0.0),
            (rect.height - header_h).max(0.0),
        );
        let right = Rect::new(
            divider_x + 3.0,
            rect.y + header_h,
            (rect.x + rect.width - divider_x - 3.0).max(0.0),
            (rect.height - header_h).max(0.0),
        );
        let text = theme::text();
        let muted = theme::text_muted();
        let border = theme::border_strong();
        let accent = theme::accent();

        let world_origin = renderer.current_translation();
        renderer.push_clip_rect(rect);
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, header_h),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw("PRIMARY", rect.x + 8.0, rect.y + 18.0, 10.0, muted);
        renderer.draw_text_raw(&self.title, divider_x + 12.0, rect.y + 18.0, 11.0, text);
        renderer.draw_text_raw(
            self.state.label(),
            rect.x + rect.width - 62.0,
            rect.y + 18.0,
            10.0,
            accent,
        );
        renderer.draw_line(
            rect.x,
            rect.y + header_h - 1.0,
            rect.x + rect.width,
            rect.y + header_h - 1.0,
            border,
            1.0,
        );

        // Left primary pane: themed placeholder lines so the split is unmistakable.
        renderer.fill_rect(left, theme::surface());
        renderer.draw_text_raw("Source", left.x + 10.0, left.y + 22.0, 12.0, text);
        renderer.draw_text_raw(
            &format!("ratio {:.0}%", ratio * 100.0),
            left.x + 10.0,
            left.y + 42.0,
            10.0,
            muted,
        );
        renderer.draw_text_raw(
            "Primary content pane",
            left.x + 10.0,
            left.y + 64.0,
            11.0,
            text,
        );
        renderer.draw_text_raw(
            "Drag divider or use arrow keys",
            left.x + 10.0,
            left.y + 86.0,
            10.0,
            muted,
        );

        // Divider with separator semantics.
        renderer.set_aria_role("separator");
        renderer.register_a11y("separator", &format!("{}%", (ratio * 100.0).round()));
        renderer.fill_rect(divider_rect, border);
        renderer.fill_rect(
            Rect::new(
                divider_x - 2.0,
                divider_rect.y + divider_rect.height * 0.5 - 20.0,
                4.0,
                40.0,
            ),
            accent,
        );

        // Right preview pane by state.
        renderer.fill_rect(right, theme::surface_elevated());
        match self.state {
            ArtifactState::Loading => {
                let sk = Skeleton::new()
                    .size((right.width - 24.0).max(10.0), 18.0)
                    .pulse(0.6);
                sk.render(
                    renderer,
                    Rect::new(
                        right.x + 12.0,
                        right.y + 16.0,
                        (right.width - 24.0).max(10.0),
                        18.0,
                    ),
                );
                renderer.draw_text_raw(
                    "Loading preview",
                    right.x + 12.0,
                    right.y + 52.0,
                    11.0,
                    text,
                );
            }
            ArtifactState::Error => {
                let alert_rect = Rect::new(
                    right.x + 8.0,
                    right.y + 10.0,
                    (right.width - 16.0).max(40.0),
                    64.0,
                );
                // One explicit themed error card owns both lines of copy. Using
                // an inline card (rather than manual text + `crate::Alert`) avoids
                // overlapping glyphs and stays visible under SoftwareRenderer,
                // whose `push_vnode` accumulates translation.
                renderer.fill_rect(alert_rect, theme::surface_elevated());
                renderer.stroke_rect(alert_rect, theme::error_color(), 1.0);
                renderer.fill_rect(
                    Rect::new(alert_rect.x, alert_rect.y, 4.0, alert_rect.height),
                    theme::error_color(),
                );
                renderer.draw_text_raw(
                    "!",
                    alert_rect.x + 10.0,
                    alert_rect.y + 22.0,
                    12.0,
                    theme::error_color(),
                );
                renderer.draw_text_raw(
                    "Preview unavailable",
                    alert_rect.x + 28.0,
                    alert_rect.y + 22.0,
                    12.0,
                    text,
                );
                renderer.draw_text_raw(
                    "The artifact could not be rendered.",
                    alert_rect.x + 12.0,
                    alert_rect.y + 46.0,
                    10.0,
                    muted,
                );
            }
            ArtifactState::Rendered
            | ArtifactState::Editing
            | ArtifactState::DiffView
            | ArtifactState::Fullscreen => {
                if let Some(body) = &self.body {
                    body.render(renderer, right);
                } else {
                    renderer.draw_text_raw(
                        "No preview attached",
                        right.x + 10.0,
                        right.y + 22.0,
                        11.0,
                        muted,
                    );
                }
            }
            ArtifactState::Hidden => unreachable!(),
        }

        let title_key = split_ratio_state_key(&self.title);
        let drag_key = drag_state_key(&self.title, rect);
        let focus_key = focus_state_key(&self.title, rect);
        let initial_ratio = ratio;
        let bounds = rect.offset(world_origin.x, world_origin.y);
        let divider_world = divider_rect.offset(world_origin.x, world_origin.y);
        register_focus_gate(renderer, focus_key, rect);
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if read_bool(focus_key)
                    && let Event::KeyDown { key, .. } = event
                    && (key == "ArrowLeft" || key == "ArrowRight")
                {
                    let current = read_f32(title_key).unwrap_or(initial_ratio);
                    let next = clamp_split_ratio(
                        current
                            + if key == "ArrowLeft" {
                                -ARTIFACT_KEY_STEP
                            } else {
                                ARTIFACT_KEY_STEP
                            },
                    );
                    write_f32(title_key, next);
                }
            }),
        );
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event: Event| {
                if let Event::PointerDown { x, y, .. } = event
                    && divider_world.contains(x, y)
                {
                    write_bool(drag_key, true);
                }
            }),
        );
        renderer.register_handler(
            "pointermove",
            Arc::new(move |event: Event| {
                if let Event::PointerMove { x, y, .. } = event
                    && read_bool(drag_key)
                    && bounds.contains(x, y)
                {
                    let next = clamp_split_ratio((x - bounds.x) / bounds.width.max(1.0));
                    write_f32(title_key, next);
                }
            }),
        );
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_event: Event| {
                if read_bool(drag_key) {
                    write_bool(drag_key, false);
                }
            }),
        );
        renderer.pop_clip_rect();
    }
}
