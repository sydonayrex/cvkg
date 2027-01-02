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
//! let _ = session.save_png("/tmp/initial.png");
//! if let Some(button) = session.find_interactive("Save") {
//!     session.click(button.rect.x + button.rect.width / 2.0, button.rect.y + button.rect.height / 2.0);
//!     session.render();
//!     let _ = session.save_png("/tmp/after-click.png");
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
use serde_json::{Value, json};
use std::collections::HashMap;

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
    /// Named PNG/image bytes registered for `Renderer::draw_image`.
    image_assets: HashMap<String, Vec<u8>>,
    /// Named SVG assets registered for `Renderer::draw_svg`.
    svg_assets: HashMap<String, Vec<u8>>,
    /// Numeric RGBA textures registered for `Renderer::draw_texture`.
    texture_assets: Vec<(u32, u32, Vec<u8>)>,
    /// Scalar textures registered for `Renderer::draw_heatmap`.
    data_texture_assets: HashMap<String, (Vec<f32>, u32, u32)>,
    /// Deterministic animation seek time (seconds) for SVG/animated views.
    animation_time: f32,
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
            image_assets: HashMap::new(),
            svg_assets: HashMap::new(),
            texture_assets: Vec::new(),
            data_texture_assets: HashMap::new(),
            animation_time: 0.0,
        }
    }

    /// Advance the deterministic SVG animation clock using a fixed-step accumulator.
    pub fn advance_fixed_step(&mut self, dt: f32, step: f32) -> f32 {
        let mut clock = cvkg_core::timing::FixedStepClock::new(step);
        let mut elapsed = self.animation_time;
        let alpha = clock.advance(dt, |s| elapsed += s);
        self.animation_time = elapsed;
        alpha
    }

    pub fn set_animation_time(&mut self, secs: f32) {
        self.animation_time = secs;
    }

    /// Current deterministic animation time (seconds).
    pub fn animation_time(&self) -> f32 {
        self.animation_time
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

    /// Register PNG/image bytes for `Renderer::draw_image(name, rect)`.
    ///
    /// Registered assets are reloaded into the fresh `SoftwareRenderer`
    /// constructed on every [`Self::render`], so images persist across
    /// session rebuilds.
    pub fn load_image(&mut self, name: impl Into<String>, bytes: Vec<u8>) {
        self.image_assets.insert(name.into(), bytes);
    }

    /// Register SVG bytes for `Renderer::draw_svg(name, rect)`.
    ///
    /// Registered assets are reloaded into the fresh `SoftwareRenderer`
    /// constructed on every [`Self::render`].
    pub fn load_svg(&mut self, name: impl Into<String>, bytes: Vec<u8>) {
        self.svg_assets.insert(name.into(), bytes);
    }

    /// Register raw RGBA8 pixels for `Renderer::draw_texture(texture_id, rect)`.
    ///
    /// Returns the numeric texture id, valid across [`Self::render`] rebuilds.
    /// Returns `None` if `rgba.len() != width * height * 4`.
    pub fn register_texture(&mut self, width: u32, height: u32, rgba: Vec<u8>) -> Option<u32> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if rgba.len() != expected {
            return None;
        }
        let id = self.texture_assets.len() as u32;
        self.texture_assets.push((width, height, rgba));
        Some(id)
    }

    /// Advance deterministic simulation with a fixed-step callback and keep the
    /// SVG animation clock in lockstep; returns the interpolation alpha.
    pub fn step_with<F: FnMut(f32)>(&mut self, dt: f32, step: f32, mut simulate: F) -> f32 {
        let mut clock = cvkg_core::timing::FixedStepClock::new(step);
        let mut elapsed = self.animation_time;
        let alpha = clock.advance(dt, |fixed_dt| {
            simulate(fixed_dt);
            elapsed += fixed_dt;
        });
        self.animation_time = elapsed;
        alpha
    }

    /// Return SVG `<title>`/`<desc>` metadata for a registered SVG asset.
    pub fn svg_metadata(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        let bytes = self.svg_assets.get(name)?;
        Some(cvkg_core::svg_animation::parse_svg_metadata(bytes))
    }

    /// Return the VDOM accessible name/role recorded for a drawn SVG asset, if any.
    pub fn svg_vdom_a11y(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        let meta = self.svg_metadata(name)?;
        if meta.0.is_some() || meta.1.is_some() {
            Some(meta)
        } else {
            None
        }
    }

    /// Upload scalar R32F samples for `Renderer::draw_heatmap(id, rect, ...)`.
    pub fn upload_data_texture(
        &mut self,
        id: impl Into<String>,
        data: Vec<f32>,
        width: u32,
        height: u32,
    ) {
        self.data_texture_assets
            .insert(id.into(), (data, width, height));
    }

    /// Rebuild the VDOM and repaint the software framebuffer.
    ///
    /// Call this once before dispatching input to populate hit boxes, and once
    /// after dispatching input to apply visual/state changes.
    ///
    /// Focus is preserved across rebuilds when a node with the same
    /// (component_type, aria_role, aria_label) signature still exists.
    pub fn render(&mut self) {
        let rect = self.viewport;
        cvkg_core::theme::set_density_from_viewport(rect.width);
        let focused_sig = self.vdom.focused_signature();

        let mut vdom_renderer = VNodeRenderer::with_viewport(rect);
        for (name, data) in &self.svg_assets {
            let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(data);
            vdom_renderer.register_svg_a11y(name, title, desc);
        }
        self.view.render(&mut vdom_renderer, rect);
        self.vdom = vdom_renderer.into_vdom();
        if let Some(sig) = focused_sig {
            let _ = self.vdom.restore_focus_signature(&sig);
        }

        let mut renderer = SoftwareRenderer::with_color(self.width, self.height, self.background);
        renderer.set_animation_time(self.animation_time);
        for (name, data) in &self.image_assets {
            renderer.load_image(name, data);
        }
        for (name, data) in &self.svg_assets {
            renderer.load_svg(name, data);
        }
        for (w, h, rgba) in &self.texture_assets {
            let _ = renderer.register_rgba(*w, *h, rgba);
        }
        for (id, (data, w, h)) in &self.data_texture_assets {
            renderer.upload_data_texture(id, data, *w, *h);
        }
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

    /// Returns true for OS/system shortcuts that must never be synthesized by a
    /// headless test session (logout/reboot/shutdown/VT-switch/session-kill).
    fn is_blocked_system_shortcut(key: &str, modifiers: KeyModifiers) -> bool {
        let k = key.trim().to_ascii_lowercase();
        let ctrl = modifiers.ctrl;
        let alt = modifiers.alt;
        let meta = modifiers.meta;
        // Ctrl+Alt+Delete/Backspace (session kill / reboot / VT kill on some systems)
        if ctrl && alt && matches!(k.as_str(), "delete" | "del" | "backspace") {
            return true;
        }
        // Ctrl+Alt+Fn VT switching (Linux)
        if ctrl && alt && k.starts_with('f') && k[1..].parse::<u8>().is_ok() {
            return true;
        }
        // Alt+SysRq is not representable as a normal key string, but block common names.
        if alt && matches!(k.as_str(), "sysrq" | "printscreen" | "print") && (ctrl || meta) {
            return true;
        }
        false
    }

    /// Dispatch a key-down event (and matching key-up) with modifiers.
    ///
    /// Dangerous system shortcuts (e.g. Ctrl+Alt+Delete/Backspace, Ctrl+Alt+Fn VT
    /// switching) are blocked and return `EventResponse::Ignored`.
    pub fn key(&mut self, key: &str, modifiers: KeyModifiers) -> EventResponse {
        if Self::is_blocked_system_shortcut(key, modifiers) {
            return EventResponse::Ignored;
        }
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

    /// Execute one JSON command object (or an array of command objects) and
    /// return the JSON response string. See [`Self::handle_json_value`] for the
    /// command schema used by the external-agent CLI harness.
    pub fn handle_json(&mut self, input: &str) -> String {
        let value: Value = match serde_json::from_str(input) {
            Ok(value) => value,
            Err(error) => {
                return json!({"ok": false, "error": format!("invalid JSON: {error}")}).to_string();
            }
        };
        self.handle_json_value(&value).to_string()
    }

    /// Execute a parsed JSON command value. Arrays execute each item in order
    /// and return an array of responses.
    pub fn handle_json_value(&mut self, value: &Value) -> Value {
        match value {
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .map(|item| self.handle_json_value(item))
                    .collect(),
            ),
            Value::Object(_) => self.handle_json_command(value),
            _ => json!({"ok": false, "error": "command must be a JSON object or array"}),
        }
    }

    fn handle_json_command(&mut self, value: &Value) -> Value {
        let command = value
            .get("cmd")
            .or_else(|| value.get("command"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let number = |key: &str| -> Result<f32, String> {
            value
                .get(key)
                .and_then(Value::as_f64)
                .map(|v| v as f32)
                .ok_or_else(|| format!("missing numeric field `{key}`"))
        };
        let bool_mod = |key: &str| -> bool {
            value
                .get("modifiers")
                .unwrap_or(value)
                .get(key)
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        match command.as_str() {
            "ping" => json!({"ok": true, "pong": true}),
            "render" => {
                self.render();
                json!({
                    "ok": true,
                    "width": self.width,
                    "height": self.height,
                    "nodes": self.interactive_nodes().len()
                })
            }
            "nodes" => {
                let nodes = self.interactive_nodes();
                json!({
                    "ok": true,
                    "count": nodes.len(),
                    "nodes": nodes.iter().map(node_json).collect::<Vec<_>>()
                })
            }
            "find" => {
                let query = value
                    .get("query")
                    .or_else(|| value.get("label"))
                    .and_then(Value::as_str);
                let Some(query) = query else {
                    return json!({"ok": false, "error": "missing string field `query`"});
                };
                let node = self.find_interactive(query);
                json!({"ok": true, "node": node.as_ref().map(node_json)})
            }
            "click" => match (number("x"), number("y")) {
                (Ok(x), Ok(y)) => json!({"ok": true, "response": response_json(self.click(x, y))}),
                (Err(error), _) | (_, Err(error)) => json!({"ok": false, "error": error}),
            },
            "click_label" => {
                let Some(label) = value.get("label").and_then(Value::as_str) else {
                    return json!({"ok": false, "error": "missing string field `label`"});
                };
                let Some(node) = self.find_interactive(label) else {
                    return json!({"ok": true, "clicked": false, "response": null});
                };
                let response = self.click(
                    node.rect.x + node.rect.width * 0.5,
                    node.rect.y + node.rect.height * 0.5,
                );
                json!({"ok": true, "clicked": true, "response": response_json(response)})
            }
            "pointer_move" | "move" => match (number("x"), number("y")) {
                (Ok(x), Ok(y)) => {
                    json!({"ok": true, "response": response_json(self.pointer_move(x, y))})
                }
                (Err(error), _) | (_, Err(error)) => json!({"ok": false, "error": error}),
            },
            "double_click" => match (number("x"), number("y")) {
                (Ok(x), Ok(y)) => {
                    json!({"ok": true, "response": response_json(self.double_click(x, y))})
                }
                (Err(error), _) | (_, Err(error)) => json!({"ok": false, "error": error}),
            },
            "wheel" => match (number("x"), number("y"), number("delta_y")) {
                (Ok(x), Ok(y), Ok(delta_y)) => {
                    let delta_x = value
                        .get("delta_x")
                        .and_then(Value::as_f64)
                        .map(|v| v as f32)
                        .unwrap_or(0.0);
                    json!({"ok": true, "response": response_json(self.dispatch(
                        Event::PointerWheel { x, y, delta_x, delta_y, pointer_precision: 1.0 }
                    ))})
                }
                (Err(error), _, _) | (_, Err(error), _) | (_, _, Err(error)) => {
                    json!({"ok": false, "error": error})
                }
            },
            "key" => {
                let Some(key) = value.get("key").and_then(Value::as_str) else {
                    return json!({"ok": false, "error": "missing string field `key`"});
                };
                let modifiers = KeyModifiers {
                    shift: bool_mod("shift"),
                    ctrl: bool_mod("ctrl"),
                    alt: bool_mod("alt"),
                    meta: bool_mod("meta"),
                };
                json!({"ok": true, "response": response_json(self.key(key, modifiers))})
            }
            "press_key" => {
                let Some(key) = value.get("key").and_then(Value::as_str) else {
                    return json!({"ok": false, "error": "missing string field `key`"});
                };
                json!({"ok": true, "response": response_json(self.press_key(key))})
            }
            "paste" => {
                let Some(text) = value.get("text").and_then(Value::as_str) else {
                    return json!({"ok": false, "error": "missing string field `text`"});
                };
                json!({"ok": true, "response": response_json(self.paste(text))})
            }
            "hit_test" => match (number("x"), number("y")) {
                (Ok(x), Ok(y)) => {
                    let hit = self.hit_test(x, y);
                    let node = hit.and_then(|id| {
                        self.interactive_nodes()
                            .into_iter()
                            .find(|node| node.id == id)
                    });
                    json!({
                        "ok": true,
                        "id": hit.map(|id| id.0),
                        "node": node.as_ref().map(node_json)
                    })
                }
                (Err(error), _) | (_, Err(error)) => json!({"ok": false, "error": error}),
            },
            "viewport" => json!({
                "ok": true,
                "size": [self.width, self.height],
                "viewport": rect_json(self.viewport)
            }),
            "save_png" => {
                let Some(path) = value.get("path").and_then(Value::as_str) else {
                    return json!({"ok": false, "error": "missing string field `path`"});
                };
                match self.save_png(path) {
                    Ok(()) => json!({"ok": true, "path": path, "bytes": self.png.len()}),
                    Err(error) => json!({"ok": false, "error": error}),
                }
            }
            "png_base64" => json!({
                "ok": true,
                "mime": "image/png",
                "base64": base64_encode(&self.png)
            }),
            "quit" | "exit" => json!({"ok": true, "closed": true}),
            "" => json!({"ok": false, "error": "missing `cmd` field"}),
            other => json!({"ok": false, "error": format!("unknown command `{other}`")}),
        }
    }
}

fn rect_json(rect: Rect) -> Value {
    json!({
        "x": rect.x,
        "y": rect.y,
        "width": rect.width,
        "height": rect.height
    })
}

fn node_json(node: &InteractiveNode) -> Value {
    json!({
        "id": node.id.0,
        "component_type": node.component_type,
        "role": node.role,
        "label": node.label,
        "text": node.text,
        "rect": rect_json(node.rect),
        "events": node.events
    })
}

fn response_json(response: EventResponse) -> &'static str {
    match response {
        EventResponse::Handled => "Handled",
        EventResponse::Ignored => "Ignored",
    }
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Drive a [`SoftwareSession`] from newline-delimited JSON commands.
///
/// Reads one JSON command (or JSON array of commands) per input line and
/// writes one JSON response per line, flushing after every response. Blank
/// lines are ignored; `{"cmd":"quit"}` / `{"cmd":"exit"}` ends the loop.
pub fn run_json_lines<V: View, R: std::io::BufRead, W: std::io::Write>(
    session: &mut SoftwareSession<V>,
    reader: R,
    mut writer: W,
) -> std::io::Result<()> {
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let value: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(error) => {
                let response = json!({"ok": false, "error": format!("invalid JSON: {error}")});
                writeln!(writer, "{response}")?;
                writer.flush()?;
                continue;
            }
        };
        let quit = value
            .get("cmd")
            .or_else(|| value.get("command"))
            .and_then(Value::as_str)
            .is_some_and(|cmd| matches!(cmd.to_ascii_lowercase().as_str(), "quit" | "exit"));
        let response = session.handle_json_value(&value);
        writeln!(writer, "{response}")?;
        writer.flush()?;
        if quit {
            break;
        }
    }
    Ok(())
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
        let Some(button) = session.find_interactive("Save") else {
            panic!("Save button should be discoverable by label");
        };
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

    #[test]
    fn blocked_system_shortcuts_are_ignored() {
        assert!(
            SoftwareSession::<OffsetButtonView>::is_blocked_system_shortcut(
                "Delete",
                KeyModifiers {
                    ctrl: true,
                    alt: true,
                    shift: false,
                    meta: false
                }
            )
        );
        assert!(
            SoftwareSession::<OffsetButtonView>::is_blocked_system_shortcut(
                "Backspace",
                KeyModifiers {
                    ctrl: true,
                    alt: true,
                    shift: false,
                    meta: false
                }
            )
        );
        assert!(
            SoftwareSession::<OffsetButtonView>::is_blocked_system_shortcut(
                "F4",
                KeyModifiers {
                    ctrl: true,
                    alt: true,
                    shift: false,
                    meta: false
                }
            )
        );
        assert!(
            !SoftwareSession::<OffsetButtonView>::is_blocked_system_shortcut(
                "a",
                KeyModifiers {
                    ctrl: true,
                    alt: false,
                    shift: false,
                    meta: false
                }
            )
        );
    }

    #[test]
    fn software_session_json_protocol_drives_actions() {
        let clicks = Arc::new(AtomicUsize::new(0));
        let mut session = SoftwareSession::new(
            OffsetButtonView {
                clicks: clicks.clone(),
            },
            320,
            200,
        );
        let response = session.handle_json(
            r#"[
                {"cmd":"render"},
                {"cmd":"find","query":"Save"},
                {"cmd":"hit_test","x":50,"y":120},
                {"cmd":"click_label","label":"Save"},
                {"cmd":"click","x":5,"y":5},
                {"cmd":"viewport"},
                {"cmd":"save_png","path":"/tmp/opencode/software_session_json.png"},
                {"cmd":"png_base64"}
            ]"#,
        );
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&response) else {
            panic!("batch response should be valid JSON: {response}");
        };
        let Some(results) = value.as_array() else {
            panic!("batch response should be an array: {response}");
        };
        assert_eq!(results.len(), 8);
        assert_eq!(results[0]["ok"], true);
        assert_eq!(results[1]["node"]["label"], "Save");
        assert_eq!(results[2]["node"]["component_type"], "Button");
        assert_eq!(results[3]["response"], "Handled");
        assert_eq!(results[4]["response"], "Ignored");
        assert_eq!(results[5]["size"][0], 320);
        assert_eq!(results[6]["ok"], true);
        assert!(
            results[7]["base64"]
                .as_str()
                .is_some_and(|encoded| encoded.starts_with("iVBOR"))
        );
        assert_eq!(clicks.load(Ordering::SeqCst), 1);

        let invalid: serde_json::Value =
            serde_json::from_str(&session.handle_json("not json")).unwrap_or_default();
        assert_eq!(invalid["ok"], false);
        let unknown: serde_json::Value =
            serde_json::from_str(&session.handle_json(r#"{"cmd":"nope"}"#)).unwrap_or_default();
        assert_eq!(unknown["ok"], false);

        let input = std::io::Cursor::new(b"{\"cmd\":\"render\"}\n\n{\"cmd\":\"quit\"}\n".to_vec());
        let mut output = Vec::new();
        assert!(run_json_lines(&mut session, input, &mut output).is_ok());
        let Ok(lines) = String::from_utf8(output) else {
            panic!("harness output should be UTF-8");
        };
        assert_eq!(lines.lines().count(), 2);
        assert!(matches!(lines.lines().next(), Some(line) if line.contains("\"ok\":true")));
    }

    struct SvgA11yView;

    impl View for SvgA11yView {
        type Body = cvkg_core::Never;
        fn body(self) -> Self::Body {
            unreachable!()
        }
        fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
            renderer.push_vnode(rect, "Icon");
            cvkg_core::Renderer::draw_svg(renderer, "speed", rect);
            renderer.pop_vnode();
        }
    }

    #[test]
    fn software_session_svg_title_desc_flows_to_vdom_a11y() {
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><title>Speed</title><desc>Current velocity</desc><rect id=\"r\" width=\"10\" height=\"10\"/></svg>";
        let mut session = SoftwareSession::new(SvgA11yView, 64, 64);
        session.load_svg("speed", svg.as_bytes().to_vec());
        session.render();
        let meta = session.svg_metadata("speed").expect("svg metadata");
        assert_eq!(meta.0.as_deref(), Some("Speed"));
        assert_eq!(meta.1.as_deref(), Some("Current velocity"));
        let a11y = session.svg_vdom_a11y("speed").expect("vdom a11y");
        assert_eq!(a11y.0.as_deref(), Some("Speed"));
        let has_label = session.vdom.nodes.values().any(|n| {
            n.aria_role == "img" && n.aria_props.label.as_deref() == Some("Speed: Current velocity")
        });
        assert!(
            has_label,
            "expected VDOM node with img role and SVG title/desc label"
        );
    }
}
