//! RuneInspector -- Detachable floating inspector panel.
//! Named after the runic tablets used by Norse scholars.

use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

/// Attachment state of the floating inspector.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InspectorPosition {
    TrailingAttached,
    Floating { x: f32, y: f32 },
}

/// Persistent drag / resize state shared with registered event handlers.
#[derive(Clone, Copy, Debug, Default)]
struct InspectorDrag {
    dragging_title: bool,
    resizing: bool,
    last_x: f32,
    last_y: f32,
}

pub struct RuneInspector {
    pub title: String,
    pub position: InspectorPosition,
    pub size: (f32, f32),
    pub is_expanded: bool,
    /// Callback fired when the close button is activated.
    pub on_close: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Callback fired when the detach / attach control is activated.
    pub on_detach_toggle: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Callback fired with the new `(width, height)` after a resize.
    pub on_resize: Option<Arc<dyn Fn(f32, f32) + Send + Sync>>,
    drag: Arc<Mutex<InspectorDrag>>,
    id: u64,
}

impl RuneInspector {
    pub fn new(title: impl Into<String>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            title: title.into(),
            position: InspectorPosition::Floating { x: 100.0, y: 100.0 },
            size: (280.0, 400.0),
            is_expanded: true,
            on_close: None,
            on_detach_toggle: None,
            on_resize: None,
            drag: Arc::new(Mutex::new(InspectorDrag::default())),
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Set the close callback.
    pub fn on_close(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_close = Some(Arc::new(cb));
        self
    }

    /// Set the detach/attach toggle callback.
    pub fn on_detach_toggle(mut self, cb: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_detach_toggle = Some(Arc::new(cb));
        self
    }

    /// Set the resize callback receiving `(width, height)`.
    pub fn on_resize(mut self, cb: impl Fn(f32, f32) + Send + Sync + 'static) -> Self {
        self.on_resize = Some(Arc::new(cb));
        self
    }

    /// Persists a new floating position or attached state.
    pub fn set_position(&mut self, position: InspectorPosition) {
        self.position = position;
    }

    /// Persists a new `(width, height)`.
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = (size.0.max(160.0), size.1.max(120.0));
    }

    /// Returns the current position, including live drag updates.
    pub fn inspector_position(&self) -> InspectorPosition {
        cvkg_core::load_system_state()
            .get_component_state::<InspectorPosition>(self.id)
            .and_then(|a| a.read().ok().map(|g| *g))
            .unwrap_or(self.position)
    }

    /// Returns the current `(width, height)`, including live resize updates.
    pub fn inspector_size(&self) -> (f32, f32) {
        cvkg_core::load_system_state()
            .get_component_state::<(f32, f32)>(self.id ^ 0x5A5A)
            .and_then(|a| a.read().ok().map(|g| *g))
            .unwrap_or(self.size)
    }
}

impl View for RuneInspector {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "RuneInspector");
        let world_origin = renderer.current_translation();
        renderer.register_a11y("panel", &self.title);
        let close_rect = Rect {
            x: rect.x + rect.width - 28.0,
            y: rect.y + 8.0,
            width: 20.0,
            height: 20.0,
        };
        let detach_rect = Rect {
            x: rect.x + rect.width - 54.0,
            y: rect.y + 8.0,
            width: 20.0,
            height: 20.0,
        };
        let resize_rect = Rect {
            x: rect.x + rect.width - 14.0,
            y: rect.y + rect.height - 14.0,
            width: 14.0,
            height: 14.0,
        };
        let close_world = close_rect.offset(world_origin.x, world_origin.y);
        let detach_world = detach_rect.offset(world_origin.x, world_origin.y);
        let resize_world = resize_rect.offset(world_origin.x, world_origin.y);

        if let Some(cb) = &self.on_close {
            let cb = cb.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if matches!(event, Event::PointerClick { x, y, .. }
                        if x >= close_world.x && x <= close_world.x + close_world.width
                            && y >= close_world.y && y <= close_world.y + close_world.height)
                    {
                        (cb)();
                    }
                }),
            );
        }
        if let Some(cb) = &self.on_detach_toggle {
            let cb = cb.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if matches!(event, Event::PointerClick { x, y, .. }
                        if x >= detach_world.x && x <= detach_world.x + detach_world.width
                            && y >= detach_world.y && y <= detach_world.y + detach_world.height)
                    {
                        (cb)();
                    }
                }),
            );
        }

        let drag = self.drag.clone();
        let title_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: 36.0,
        }
        .offset(world_origin.x, world_origin.y);
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event: Event| {
                if let Event::PointerDown { x, y, .. } = event
                    && let Ok(mut d) = drag.lock()
                {
                    d.last_x = x;
                    d.last_y = y;
                    d.dragging_title = x >= title_rect.x
                        && x <= title_rect.x + title_rect.width - 60.0
                        && y >= title_rect.y
                        && y <= title_rect.y + title_rect.height;
                    d.resizing = x >= resize_world.x && y >= resize_world.y;
                }
            }),
        );
        let drag = self.drag.clone();
        let state_id = self.id;
        renderer.register_handler(
            "pointermove",
            Arc::new(move |event: Event| {
                if let Event::PointerMove { x, y, .. } = event {
                    let d = match drag.lock() {
                        Ok(d) => *d,
                        Err(_) => return,
                    };
                    let dx = x - d.last_x;
                    let dy = y - d.last_y;
                    if let Ok(mut guard) = drag.lock() {
                        guard.last_x = x;
                        guard.last_y = y;
                    }
                    if d.dragging_title {
                        cvkg_core::update_system_state(move |s| {
                            let mut next = s.clone();
                            let cur = next
                                .get_component_state::<InspectorPosition>(state_id)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or(InspectorPosition::Floating { x: 100.0, y: 100.0 });
                            let pos = match cur {
                                InspectorPosition::Floating { x: px, y: py } => {
                                    InspectorPosition::Floating {
                                        x: px + dx,
                                        y: py + dy,
                                    }
                                }
                                InspectorPosition::TrailingAttached => {
                                    InspectorPosition::Floating {
                                        x: 100.0 + dx,
                                        y: 100.0 + dy,
                                    }
                                }
                            };
                            next.set_component_state(state_id, pos);
                            next
                        });
                    } else if d.resizing {
                        cvkg_core::update_system_state(move |s| {
                            let mut next = s.clone();
                            let cur = next
                                .get_component_state::<(f32, f32)>(state_id ^ 0x5A5A)
                                .and_then(|a| a.read().ok().map(|g| *g))
                                .unwrap_or((280.0, 400.0));
                            next.set_component_state(
                                state_id ^ 0x5A5A,
                                ((cur.0 + dx).max(160.0), (cur.1 + dy).max(120.0)),
                            );
                            next
                        });
                    }
                }
            }),
        );
        let drag = self.drag.clone();
        let resize_cb = self.on_resize.clone();
        let state_id = self.id;
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_| {
                let was_resizing = drag.lock().map(|d| d.resizing).unwrap_or(false);
                if let Ok(mut d) = drag.lock() {
                    d.dragging_title = false;
                    d.resizing = false;
                }
                if was_resizing && let Some(cb) = &resize_cb {
                    let size = cvkg_core::load_system_state()
                        .get_component_state::<(f32, f32)>(state_id ^ 0x5A5A)
                        .and_then(|a| a.read().ok().map(|g| *g))
                        .unwrap_or((280.0, 400.0));
                    (cb)(size.0, size.1);
                }
            }),
        );

        // Glass background (heavier blur than toolbars)
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(rect, 30.0, 1.3, 0.75);
        }
        renderer.fill_rounded_rect(rect, 12.0, theme::surface_elevated());
        renderer.stroke_rounded_rect(rect, 12.0, theme::border_strong(), 1.0);

        // Title bar
        renderer.fill_rounded_rect(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: 36.0,
            },
            12.0,
            theme::surface_elevated(),
        );
        renderer.fill_rect(
            Rect {
                x: rect.x + 8.0,
                y: rect.y + 34.0,
                width: rect.width - 16.0,
                height: 2.0,
            },
            theme::accent(),
        );
        renderer.draw_text_raw(
            &self.title,
            rect.x + 12.0,
            rect.y + 10.0,
            13.0,
            theme::text(),
        );

        // Detach toggle and close button with non-color glyph cues.
        renderer.fill_rounded_rect(detach_rect, 4.0, theme::hover());
        renderer.draw_text_raw(
            "[]",
            detach_rect.x + 3.0,
            detach_rect.y + 3.0,
            10.0,
            theme::text(),
        );
        renderer.fill_ellipse(close_rect, theme::error_color());
        renderer.draw_text_raw(
            "x",
            close_rect.x + 6.0,
            close_rect.y + 3.0,
            10.0,
            theme::bg(),
        );

        // Resize grip
        renderer.draw_line(
            resize_rect.x + 3.0,
            resize_rect.y + 10.0,
            resize_rect.x + 10.0,
            resize_rect.y + 3.0,
            theme::text_muted(),
            1.5,
        );
        renderer.pop_vnode();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_inspector_new() {
        let inspector = RuneInspector::new("Properties");
        assert_eq!(inspector.title, "Properties");
        assert_eq!(inspector.size, (280.0, 400.0));
        assert!(inspector.is_expanded);
        assert!(matches!(
            inspector.position,
            InspectorPosition::Floating { .. }
        ));
    }
}
