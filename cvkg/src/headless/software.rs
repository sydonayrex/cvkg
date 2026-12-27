//! Interactive headless software session.
//!
//! [`SoftwareSession`] runs any CVKG [`View`] through the CPU
//! [`SoftwareRenderer`] while keeping a live [`VDom`] for hit-testing and
//! input dispatch. It is intended for deterministic visual checks, automated
//! usability testing by AI agents, and regression tests that need real click
//! and keyboard interaction without a window or GPU.
//!
//! # Example
//! ```no_run
//! use cvkg::headless::software::SoftwareSession;
//! # use cvkg::prelude::*;
//! # fn demo(view: impl View + 'static) {
//! let mut session = SoftwareSession::new(view, 800, 600);
//! session.render();
//! session.save_png("/tmp/initial.png").unwrap();
//! if let Some(button) = session.find_interactive("Save") {
//!     session.click(button.rect.x + button.rect.width / 2.0, button.rect.y + button.rect.height / 2.0);
//!     session.render();
//!     session.save_png("/tmp/after-click.png").unwrap();
//! }
//! # }
//! ```
//!
//! Each [`SoftwareSession::render`] rebuilds the VDOM (so layout reflects the
//! current view state after input) and repaints the software framebuffer. The
//! view is rendered once for the VDOM capture and once for pixels; components
//! should keep render side effects idempotent, as they must for any
//! double-pass renderer tooling.

use cvkg_core::{Event, EventResponse, KeyModifiers, Rect, Renderer, View};
use cvkg_render_software::SoftwareRenderer;
use cvkg_vdom::{NodeId, VDom, VNodeRenderer};

/// A snapshot of one interactive/accessible VDOM node in world coordinates.
#[derive(Debug, Clone)]
pub struct InteractiveNode {
    /// Stable VDOM node identifier for this frame.
    pub id: NodeId,
    /// Component type name (for example `"Button"` or `"Input"`).
    pub component_type: String,
    /// ARIA role string.
    pub role: String,
    /// ARIA label when provided.
    pub label: Option<String>,
    /// Node text content when recorded in props.
    pub text: Option<String>,
    /// Absolute (world) bounds of the node.
    pub rect: Rect,
    /// Event names currently registered on this node.
    pub events: Vec<String>,
}

/// Headless software-rendered interactive session over a single [`View`].
pub struct SoftwareSession<V: View> {
    view: V,
    viewport: Rect,
    background: [f32; 4],
    width: u32,
    height: u32,
    vdom: VDom,
    rgba: Vec<u8>,
    png: Vec<u8>,
}

impl<V: View> SoftwareSession<V> {
    /// Create a session with a transparent-black background.
    pub fn new(view: V, width: u32, height: u32) -> Self {
        Self::with_background(view, width, height, [0.0, 0.0, 0.0, 1.0])
    }

    /// Create a session with an explicit opaque background color.
    pub fn with_background(view: V, width: u32, height: u32, background: [f32; 4]) -> Self {
        Self {
            view,
            viewport: Rect::new(0.0, 0.0, width as f32, height as f32),
            background,
            width,
            height,
            vdom: VDom::new(),
            rgba: Vec::new(),
            png: Vec::new(),
        }
    }

    /// Access the underlying view.
    pub fn view(&self) -> &V {
        &self.view
    }

    /// Mutably access the underlying view (call [`Self::render`] afterward).
    pub fn view_mut(&mut self) -> &mut V {
        &mut self.view
    }

    /// Consume the session and return the view.
    pub fn into_view(self) -> V {
        self.view
    }

    /// Session viewport in logical pixels.
    pub fn viewport(&self) -> Rect {
        self.viewport
    }

    /// Current VDOM built by the most recent [`Self::render`].
    pub fn vdom(&self) -> &VDom {
        &self.vdom
    }

    /// Rebuild the VDOM and repaint the software framebuffer.
    ///
    /// Call this once before dispatching input to populate hit boxes, and once
    /// after dispatching input to apply visual/state changes.
    pub fn render(&mut self) {
        let rect = self.viewport;

        let mut vdom_renderer = VNodeRenderer::with_viewport(rect);
        self.view.render(&mut vdom_renderer, rect);
        self.vdom = vdom_renderer.into_vdom();

        let mut renderer = SoftwareRenderer::with_color(self.width, self.height, self.background);
        self.view.render(&mut renderer, rect);

        self.rgba.clear();
        self.rgba
            .reserve((self.width as usize) * (self.height as usize) * 4);
        for &px in renderer.framebuffer().pixels() {
            self.rgba.extend_from_slice(&px.to_le_bytes());
        }
        self.png = renderer.capture_png();
    }

    /// Last rendered RGBA8 pixel buffer (empty before the first render).
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// Last rendered PNG bytes (empty before the first render or on encode error).
    pub fn png(&self) -> &[u8] {
        &self.png
    }

    /// Frame dimensions in pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Save the most recent frame as a PNG file.
    pub fn save_png(&self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        if self.png.is_empty() {
            return Err("no rendered frame available; call render() first".to_string());
        }
        std::fs::write(path.as_ref(), &self.png)
            .map_err(|e| format!("failed to write {}: {e}", path.as_ref().display()))
    }

    /// Dispatch a raw event through the VDOM hit-test/dispatch pipeline.
    pub fn dispatch(&mut self, event: Event) -> EventResponse {
        self.vdom.dispatch_event(event)
    }

    /// Hit-test world coordinates against the current VDOM.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        self.vdom.hit_test(x, y, 1.0).map(|(id, _)| id)
    }

    /// List all nodes that currently have event handlers, in world coordinates.
    pub fn interactive_nodes(&self) -> Vec<InteractiveNode> {
        let mut nodes: Vec<InteractiveNode> = Vec::new();
        for (id, handlers) in &self.vdom.event_handlers {
            let Some(node) = self.vdom.nodes.get(id) else {
                continue;
            };
            let Some(world) = self.vdom.world_rect(*id) else {
                continue;
            };
            let mut events: Vec<String> = handlers.keys().cloned().collect();
            events.sort();
            nodes.push(InteractiveNode {
                id: *id,
                component_type: node.component_type.clone(),
                role: node.aria_role.clone(),
                label: node.aria_props.label.clone(),
                text: node
                    .props
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                rect: Rect::new(world.x, world.y, world.width, world.height),
                events,
            });
        }
        nodes.sort_by(|a, b| {
            a.rect
                .y
                .partial_cmp(&b.rect.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(
                    a.rect
                        .x
                        .partial_cmp(&b.rect.x)
                        .unwrap_or(std::cmp::Ordering::Equal),
                )
                .then(a.id.0.cmp(&b.id.0))
        });
        nodes
    }

    /// Find the first interactive node whose label, text, or component type
    /// contains `needle` (case-insensitive).
    pub fn find_interactive(&self, needle: &str) -> Option<InteractiveNode> {
        let needle = needle.to_lowercase();
        self.interactive_nodes().into_iter().find(|node| {
            node.label
                .as_deref()
                .is_some_and(|s| s.to_lowercase().contains(&needle))
                || node
                    .text
                    .as_deref()
                    .is_some_and(|s| s.to_lowercase().contains(&needle))
                || node.component_type.to_lowercase().contains(&needle)
        })
    }

    /// Move the pointer to world coordinates.
    pub fn pointer_move(&mut self, x: f32, y: f32) -> EventResponse {
        self.dispatch(Event::PointerMove {
            x,
            y,
            proximity_field: 0.0,
            tilt: None,
            azimuth: None,
            pressure: None,
            barrel_rotation: None,
            pointer_precision: 1.0,
        })
    }

    /// Dispatch a full click gesture (pointer down, up, then click) at world coordinates.
    pub fn click(&mut self, x: f32, y: f32) -> EventResponse {
        let down = self.dispatch(Event::PointerDown {
            x,
            y,
            button: 0,
            proximity_field: 0.0,
            tilt: None,
            azimuth: None,
            pressure: None,
            barrel_rotation: None,
            pointer_precision: 1.0,
        });
        let up = self.dispatch(Event::PointerUp {
            x,
            y,
            button: 0,
            tilt: None,
            azimuth: None,
            pressure: None,
            barrel_rotation: None,
            pointer_precision: 1.0,
        });
        let click = self.dispatch(Event::PointerClick {
            x,
            y,
            button: 0,
            tilt: None,
            azimuth: None,
            pressure: None,
            barrel_rotation: None,
            pointer_precision: 1.0,
        });
        if click != EventResponse::Ignored {
            click
        } else if up != EventResponse::Ignored {
            up
        } else {
            down
        }
    }

    /// Click the center of the first interactive node matching `label`.
    /// Returns true when a matching node was found and clicked.
    pub fn click_label(&mut self, label: &str) -> bool {
        let Some(node) = self.find_interactive(label) else {
            return false;
        };
        self.click(
            node.rect.x + node.rect.width * 0.5,
            node.rect.y + node.rect.height * 0.5,
        );
        true
    }

    /// Dispatch a double-click at world coordinates.
    pub fn double_click(&mut self, x: f32, y: f32) -> EventResponse {
        self.dispatch(Event::PointerDoubleClick {
            x,
            y,
            button: 0,
            pointer_precision: 1.0,
        })
    }

    /// Dispatch a mouse wheel event at world coordinates.
    pub fn wheel(&mut self, x: f32, y: f32, delta_y: f32) -> EventResponse {
        self.dispatch(Event::PointerWheel {
            x,
            y,
            delta_x: 0.0,
            delta_y,
            pointer_precision: 1.0,
        })
    }

    /// Dispatch a key-down event (and matching key-up) with modifiers.
    pub fn key(&mut self, key: &str, modifiers: KeyModifiers) -> EventResponse {
        let down = self.dispatch(Event::KeyDown {
            key: key.to_string(),
            modifiers,
        });
        let _ = self.dispatch(Event::KeyUp {
            key: key.to_string(),
            modifiers,
        });
        down
    }

    /// Dispatch a key-down event with default (no) modifiers.
    pub fn press_key(&mut self, key: &str) -> EventResponse {
        self.key(key, KeyModifiers::default())
    }

    /// Dispatch paste text to the currently focused node.
    pub fn paste(&mut self, text: impl Into<String>) -> EventResponse {
        self.dispatch(Event::Paste(text.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvkg_components::Button;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    struct OffsetButtonView {
        clicks: Arc<AtomicUsize>,
    }

    impl View for OffsetButtonView {
        type Body = cvkg_core::Never;

        fn body(self) -> Self::Body {
            unreachable!()
        }

        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.fill_rect(rect, [0.05, 0.06, 0.08, 1.0]);
            renderer.push_vnode(Rect::new(40.0, 100.0, 120.0, 32.0), "Slot");
            let clicks = self.clicks.clone();
            Button::new("Save", move || {
                clicks.fetch_add(1, Ordering::SeqCst);
            })
            .render(renderer, Rect::new(0.0, 0.0, 120.0, 32.0));
            renderer.pop_vnode();
        }
    }

    #[test]
    fn software_session_clicks_offset_button_and_renders_png() {
        let clicks = Arc::new(AtomicUsize::new(0));
        let mut session = SoftwareSession::new(
            OffsetButtonView {
                clicks: clicks.clone(),
            },
            320,
            200,
        );
        session.render();
        assert!(
            !session.png().is_empty(),
            "software renderer should produce a PNG"
        );
        assert_eq!(session.rgba().len(), 320 * 200 * 4);

        let nodes = session.interactive_nodes();
        assert!(
            nodes.iter().any(|n| n.component_type == "Button"),
            "expected a clickable Button node, got {nodes:?}"
        );
        let button = session
            .find_interactive("Save")
            .expect("Save button should be discoverable by label");
        assert!(button.rect.x >= 40.0 && button.rect.x < 160.0);

        let response = session.click(
            button.rect.x + button.rect.width * 0.5,
            button.rect.y + button.rect.height * 0.5,
        );
        assert_eq!(response, EventResponse::Handled);
        assert_eq!(clicks.load(Ordering::SeqCst), 1);

        // A click outside the button must not fire it.
        session.click(5.0, 5.0);
        assert_eq!(clicks.load(Ordering::SeqCst), 1);

        // Re-render after interaction for updated state/pixels.
        session.render();
        assert!(!session.png().is_empty());
    }
}
