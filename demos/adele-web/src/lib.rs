#![allow(
    dead_code,
    unused_imports,
    clippy::new_without_default,
    clippy::type_complexity
)]

use cvkg_components::{
    Badge, BadgeVariant, Button, FeatureGrid, FeatureItem, Hero, PricingCard, PricingTable,
    TestimonialCard, TestimonialItem, Text, VStack,
};
use cvkg_core::{KvasirId, Never, Rect, Renderer, View};
use cvkg_vdom::{AriaProps, LayoutRect, VDom, VDomPatch, VNode};
use std::sync::{Arc, Mutex};
use wasm_bindgen::prelude::*;

/// P1-3 spike: offscreen DOM accessibility / text bridge for the canvas demo.
pub mod a11y_bridge;
/// Small geometry-aware accessibility tree shared by input and bridge (P1-5).
pub mod a11y_tree;
/// P1-4: runtime browser capability probe and graceful fallback notice.
pub mod capability_probe;
mod data;
/// Minimal DOM keyboard/pointer input layer (P1-5).
pub mod web_input;
/// WebGPU headless-render-to-canvas path (P1-3/P1-4 continuation).
pub mod web_render;
use data::{DesignSystem, FilterCriteria};

const DATA_JSON: &str = include_str!("data.json");

/// P1-3 spike: keeps the constructed bridge alive for the lifetime of the page.
///
/// A `wasm_bindgen`-visible handle is not used here on purpose; the bridge is
/// driven from Rust via this one low-risk entry point so the existing canvas
/// rendering path is left untouched.
#[cfg(target_arch = "wasm32")]
std::thread_local! {
    static A11Y_SPIKE: std::cell::RefCell<Option<a11y_bridge::A11yBridge>> =
        const { std::cell::RefCell::new(None) };
}

/// A small VDOM tree used to exercise geometry-aware a11y mirroring.
fn a11y_demo_vdom() -> VDom {
    fn node(
        id: u64,
        component: &str,
        role: &str,
        label: Option<&str>,
        children: Vec<KvasirId>,
    ) -> VNode {
        let aria = AriaProps {
            label: label.map(str::to_string),
            ..Default::default()
        };
        VNode {
            id: KvasirId(id),
            key: None,
            component_type: component.to_string(),
            props: std::collections::HashMap::new(),
            state: None,
            layout: LayoutRect {
                x: if id == 1 { 24.0 } else { 8.0 },
                y: if id == 1 {
                    24.0
                } else if id == 2 {
                    0.0
                } else {
                    40.0
                },
                width: 752.0,
                height: if id == 1 { 552.0 } else { 32.0 },
            },
            children,
            aria_role: role.to_string(),
            aria_props: aria,
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: std::collections::HashMap::new(),
        }
    }

    let input = crate::web_input::current_state();
    let text_label = format!("Text: {} (caret {})", input.text, input.caret);
    let focus_label = format!("Focused region {}", input.focused_region);

    let mut vdom = VDom::new();
    vdom.apply_patches(vec![
        VDomPatch::Create(node(
            1,
            "VStack",
            "group",
            None,
            vec![KvasirId(2), KvasirId(3)],
        )),
        VDomPatch::Create(node(2, "Text", "heading", Some(&text_label), vec![])),
        VDomPatch::Create(node(3, "Text", "paragraph", Some(&focus_label), vec![])),
    ]);
    vdom
}

/// Refresh the mirrored VDOM tree from the current input state.
#[cfg(target_arch = "wasm32")]
pub(crate) fn sync_a11y_vdom() {
    A11Y_SPIKE.with(|cell| {
        if let Some(bridge) = cell.borrow_mut().as_mut() {
            let vdom = a11y_demo_vdom();
            let _ = bridge.mirror_vdom(&vdom);
        }
    });
}

/// Native stub: there is no DOM tree to refresh outside the browser.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn sync_a11y_vdom() {}

/// Mirror the full shared accessibility tree into the DOM bridge and keep DOM
/// focus in sync with the tree's focused node.
///
/// Called after every input event so the offscreen tree exposed to assistive
/// technology always matches the canvas-side focus model. DOM failures are
/// logged, never panicked on.
#[cfg(target_arch = "wasm32")]
pub(crate) fn sync_a11y_tree() {
    A11Y_SPIKE.with(|cell| {
        if let Some(bridge) = cell.borrow_mut().as_mut() {
            let tree = crate::web_input::tree_snapshot();
            if let Err(error) = bridge.mirror_tree(&tree) {
                web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&format!(
                    "[a11y] mirror_tree failed: {error:?}"
                )));
            }
        }
    });
}

/// Native stub: there is no DOM accessibility tree outside the browser.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn sync_a11y_tree() {}

/// P1-3 spike: create the DOM accessibility/text bridge for the canvas with
/// the given element `id`, mirror the full shared accessibility tree plus the
/// small example VDom, and forward text-proxy events to the browser console
/// via the existing `log` facade.
///
/// Returns an error (never panics) if the canvas is missing or a DOM operation
/// fails. This function is additive: calling it does not change any existing
/// demo rendering or interaction behavior.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn init_a11y_bridge_spike(canvas_id: &str) -> Result<(), JsValue> {
    let mut bridge = a11y_bridge::A11yBridge::new(canvas_id)?;
    bridge.attach_text_proxy(|event| {
        if let a11y_bridge::AccessEvent::TextChanged(text) = event {
            crate::web_input::apply_proxy_text(&text);
            let caret = crate::web_input::current_state().caret;
            let _ = crate::announce_to_a11y(&format!("Text changed: {text} (caret {caret})"));
            crate::sync_a11y_vdom();
            crate::sync_a11y_tree();
            crate::schedule_render();
        } else {
            log::info!("[a11y-spike] {:?}", event);
        }
    })?;
    // Mirror the full shared accessibility tree, not a fixed region table:
    // every node carries role/label/geometry, focusability and text value, and
    // DOM focus follows the tree's focused node.
    let tree = crate::web_input::tree_snapshot();
    bridge.mirror_tree(&tree)?;
    let vdom = a11y_demo_vdom();
    if let Err(error) = bridge.mirror_vdom(&vdom) {
        web_sys::console::error_1(&wasm_bindgen::JsValue::from_str(&format!(
            "[a11y] mirror_vdom failed: {error:?}"
        )));
    }
    bridge.announce("Accessibility bridge spike initialized")?;
    A11Y_SPIKE.with(|slot| *slot.borrow_mut() = Some(bridge));
    Ok(())
}

/// Announce a short message through the P1-3 bridge, if it is installed.
/// Used by the input layer so keyboard/pointer activity reaches assistive tech.
#[cfg(target_arch = "wasm32")]
pub(crate) fn announce_to_a11y(message: &str) -> Result<(), JsValue> {
    A11Y_SPIKE.with(|slot| match slot.borrow().as_ref() {
        Some(bridge) => bridge.announce(message),
        None => Ok(()),
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn announce_to_a11y(_message: &str) -> Result<(), String> {
    Ok(())
}

/// Serialize repaints: rapid key events would otherwise start several async
/// frames that race each other and can leave the canvas cleared.
#[cfg(target_arch = "wasm32")]
static RENDER_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(target_arch = "wasm32")]
static RENDER_PENDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Canvas backing size follows its CSS box so pointer coordinates match
/// rendered geometry (the demo ships a 1024x768 canvas).
#[cfg(target_arch = "wasm32")]
fn canvas_css_size() -> (u32, u32) {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("cvkg-canvas"))
        .and_then(|element| element.dyn_into::<web_sys::HtmlCanvasElement>().ok());
    canvas
        .map(|canvas| (canvas.client_width() as u32, canvas.client_height() as u32))
        .filter(|(width, height)| *width > 0 && *height > 0)
        .unwrap_or((800, 600))
}

/// Paint one frame, preferring WebGPU and falling back to software.
#[cfg(target_arch = "wasm32")]
async fn render_frame_once() {
    let (width, height) = canvas_css_size();
    match web_render::render_gpu_once("cvkg-canvas", width, height).await {
        Ok(()) => log::info!("[web-render] WebGPU frame blitted to canvas"),
        Err(error) => {
            log::warn!("[web-render] WebGPU path failed, using software fallback: {error:?}");
            match web_render::render_once("cvkg-canvas", width, height).await {
                Ok(()) => log::info!("[web-render] software frame blitted to canvas"),
                Err(error) => log::error!("[web-render] fallback failed: {error}"),
            }
        }
    }
}

/// Request a repaint. Coalesces bursts of input events into at most one queued
/// follow-up frame so the canvas never ends up half-updated.
#[cfg(target_arch = "wasm32")]
pub(crate) fn schedule_render() {
    use std::sync::atomic::Ordering;
    if RENDER_BUSY.swap(true, Ordering::SeqCst) {
        RENDER_PENDING.store(true, Ordering::SeqCst);
        return;
    }
    wasm_bindgen_futures::spawn_local(async {
        loop {
            render_frame_once().await;
            if RENDER_PENDING.swap(false, Ordering::SeqCst) {
                continue;
            }
            RENDER_BUSY.store(false, Ordering::SeqCst);
            break;
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn schedule_render() {}

#[wasm_bindgen(start)]
pub fn main() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    console_log::init_with_level(log::Level::Debug).unwrap();

    // P1-4: probe browser graphics capabilities at startup and surface a
    // perceivable fallback when neither WebGPU nor WebGL2 is available. This
    // is additive: existing rendering and the P1-3 a11y bridge are untouched.
    let capabilities = capability_probe::detect_capabilities();
    log::info!(
        "[capability-probe] webgpu={} webgl2={} is_webkit_like={} tier={:?}",
        capabilities.webgpu,
        capabilities.webgl2,
        capabilities.is_webkit_like,
        capabilities.recommended_tier()
    );
    if let Some(reason) = capabilities.fallback_reason() {
        log::warn!("[capability-probe] {}", reason);
        if let Err(error) = capability_probe::show_unsupported_notice() {
            log::error!(
                "[capability-probe] failed to show unsupported notice: {}",
                error
            );
        }
    }

    // P1-3: wire the offscreen DOM accessibility/text bridge into the shipped
    // startup path. It mirrors a heading and a textbox for assistive tech and
    // provides an IME/composition proxy; failure is logged, never panics.
    #[cfg(target_arch = "wasm32")]
    if let Err(error) = init_a11y_bridge_spike("cvkg-canvas") {
        log::warn!("[a11y-spike] init failed: {error:?}");
    }

    // P1-5: install normalize-on-arrival keyboard/pointer listeners so the
    // canvas is focusable and key names match the native path.
    #[cfg(target_arch = "wasm32")]
    if let Err(error) = web_input::install_input_handlers("cvkg-canvas") {
        log::warn!("[web-input] init failed: {error:?}");
    }

    // P1-3/P1-4 continuation: prove CVKG actually renders in the browser.
    // Prefer the real WebGPU renderer (headless, no winit window needed);
    // fall back to the software renderer if the GPU path fails. Failures are
    // logged, never panics.
    #[cfg(target_arch = "wasm32")]
    if capabilities.is_supported() {
        schedule_render();
    }

    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Catalog,
    Detail(String), // system data as ID
    Comparison,
}

#[derive(Clone)]
struct AdeleState {
    criteria: FilterCriteria,
    view_mode: ViewMode,
    selected_systems: Vec<String>,
}

pub struct AdeleApp {
    systems: Vec<DesignSystem>,
    state: Arc<Mutex<AdeleState>>,
}

/// Flatten leaf arrays in the upstream dataset to comma-separated strings.
/// Several design-system records store multi-valued attributes as JSON arrays
/// while the typed model represents those attributes as strings.
fn normalize_string_arrays(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Array(items) => {
            for item in items.iter_mut() {
                normalize_string_arrays(item);
            }
            if !items.is_empty()
                && items.iter().all(|item| {
                    matches!(
                        item,
                        serde_json::Value::String(_)
                            | serde_json::Value::Number(_)
                            | serde_json::Value::Bool(_)
                    )
                })
            {
                let joined = items
                    .iter()
                    .map(|item| match item {
                        serde_json::Value::String(s) => s.clone(),
                        other => other.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                *value = serde_json::Value::String(joined);
            }
        }
        serde_json::Value::Object(map) => {
            // Do not flatten the top-level list; only arrays nested inside
            // record objects are attribute values.
            for (_, item) in map.iter_mut() {
                normalize_string_arrays(item);
            }
        }
        _ => {}
    }
}

fn parse_systems() -> Result<Vec<DesignSystem>, serde_json::Error> {
    let mut value: serde_json::Value = serde_json::from_str(DATA_JSON)?;
    // Flatten arrays inside record objects; the top-level value itself is a
    // JSON array of records, so walk its elements directly.
    if let serde_json::Value::Array(records) = &mut value {
        for record in records.iter_mut() {
            if let serde_json::Value::Object(map) = record {
                for (_, field) in map.iter_mut() {
                    normalize_string_arrays(field);
                }
            }
        }
    }
    serde_json::from_value(value)
}

impl AdeleApp {
    pub fn new() -> Self {
        let systems: Vec<DesignSystem> = parse_systems().unwrap_or_else(|e| {
            log::error!("Failed to parse data.json: {}", e);
            Vec::new()
        });

        Self {
            systems,
            state: Arc::new(Mutex::new(AdeleState {
                criteria: FilterCriteria::default(),
                view_mode: ViewMode::Catalog,
                selected_systems: Vec::new(),
            })),
        }
    }

    fn snapshot(&self) -> AdeleState {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Current top-level view mode.
    pub fn view_mode(&self) -> ViewMode {
        self.snapshot().view_mode
    }

    /// Systems currently added to the comparison view.
    pub fn selected_systems(&self) -> Vec<String> {
        self.snapshot().selected_systems
    }

    /// Number of design systems loaded from the bundled data file.
    pub fn system_count(&self) -> usize {
        self.systems.len()
    }
}

impl Default for AdeleApp {
    fn default() -> Self {
        Self::new()
    }
}

impl View for AdeleApp {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode_with_companions_untranslated(rect, "AdeleRoot", Vec::new());

        // App background (glassmorphic dark)
        renderer.fill_rect(rect, [0.01, 0.01, 0.03, 1.0]);

        let snapshot = self.snapshot();
        let header_h = 70.0;
        let sidebar_w = 260.0;

        // 1. Header
        let header_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: header_h,
        };
        self.render_header(renderer, header_rect, rect, &snapshot.view_mode);

        match &snapshot.view_mode {
            ViewMode::Catalog => {
                // 2. Sidebar (Filters)
                let sidebar_rect = Rect {
                    x: rect.x,
                    y: rect.y + header_h,
                    width: sidebar_w,
                    height: rect.height - header_h,
                };
                self.render_sidebar(renderer, sidebar_rect, &snapshot.criteria);

                // 3. Main Content (Grid)
                let main_rect = Rect {
                    x: rect.x + sidebar_w,
                    y: rect.y + header_h,
                    width: rect.width - sidebar_w,
                    height: rect.height - header_h,
                };
                self.render_grid(renderer, main_rect, rect, &snapshot.criteria);
            }
            ViewMode::Detail(id) => {
                let detail_rect = Rect {
                    x: rect.x + 40.0,
                    y: rect.y + header_h + 40.0,
                    width: rect.width - 80.0,
                    height: rect.height - header_h - 80.0,
                };
                if let Some(system) = self.systems.iter().find(|s| s.system.data == *id) {
                    self.render_detail_view(renderer, detail_rect, system);
                }
            }
            ViewMode::Comparison => {
                let comp_rect = Rect {
                    x: rect.x + 40.0,
                    y: rect.y + header_h + 40.0,
                    width: rect.width - 80.0,
                    height: rect.height - header_h - 80.0,
                };
                self.render_comparison_view(renderer, comp_rect, &snapshot.selected_systems);
            }
        }

        renderer.pop_vnode();
    }
}

impl AdeleApp {
    /// Render landing page components demo for illustration.
    fn render_landing_demo(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Demo Hero
        let hero_rect = Rect {
            x: rect.x + 40.0,
            y: rect.y + 40.0,
            width: 600.0,
            height: 200.0,
        };
        Hero::new(
            "Build Beautiful UIs",
            "Compose at the speed of thought with CVKG",
        )
        .render(renderer, hero_rect);

        // Demo Pricing Table
        let pricing_rect = Rect {
            x: rect.x + 40.0,
            y: rect.y + 280.0,
            width: rect.width - 80.0,
            height: 200.0,
        };
        PricingTable::new()
            .card(PricingCard::new("Starter", "Free"))
            .card(
                PricingCard::new("Pro", "$9")
                    .feature("3 projects")
                    .feature("Basic support"),
            )
            .card(
                PricingCard::new("Enterprise", "$29")
                    .feature("Unlimited projects")
                    .feature("Priority support")
                    .feature("Custom domains"),
            )
            .render(renderer, pricing_rect);

        // Demo Feature Grid
        let features_rect = Rect {
            x: rect.x + 40.0,
            y: rect.y + 520.0,
            width: rect.width - 80.0,
            height: 200.0,
        };
        FeatureGrid::new()
            .item(FeatureItem::new("⚡", "Fast", "Lightning quick rendering"))
            .item(FeatureItem::new("🎨", "Beautiful", "Glassmorphic design"))
            .item(FeatureItem::new("♿", "Accessible", "WCAG compliant"))
            .render(renderer, features_rect);

        // Demo Testimonial Card
        let testimonial_rect = Rect {
            x: rect.x + rect.width - 400.0,
            y: rect.y + 760.0,
            width: 360.0,
            height: 140.0,
        };
        TestimonialCard::new()
            .item(TestimonialItem::new(
                "CVKG transformed our workflow!",
                "Alex Morgan",
            ))
            .item(TestimonialItem::new(
                "The glass morphism is stunning.",
                "Sam Rivera",
            ))
            .render(renderer, testimonial_rect);
    }

    fn render_header(
        &self,
        renderer: &mut dyn Renderer,
        rect: Rect,
        root: Rect,
        view_mode: &ViewMode,
    ) {
        renderer.bifrost(rect, 20.0, 1.2, 0.8);
        renderer.fill_rect(rect, [0.05, 0.05, 0.12, 0.6]);
        renderer.draw_line(
            rect.x,
            rect.y + rect.height,
            rect.x + rect.width,
            rect.y + rect.height,
            [0.0, 0.8, 1.0, 0.3],
            1.5,
        );

        let title = "ADELE";
        renderer.draw_text_raw(
            title,
            rect.x + 30.0,
            rect.y + 25.0,
            28.0,
            [0.0, 1.0, 1.0, 1.0],
        );
        renderer.draw_text_raw(
            "DESIGN SYSTEMS EXPLORER",
            rect.x + 120.0,
            rect.y + 32.0,
            12.0,
            [0.5, 0.5, 0.6, 1.0],
        );

        // Navigation
        let mut x = rect.x + 350.0;
        let navs = [
            ("Catalog", ViewMode::Catalog),
            ("Comparison", ViewMode::Comparison),
        ];
        for (label, mode) in navs {
            let is_active = view_mode == &mode;
            renderer.draw_text_raw(
                label,
                x,
                rect.y + 30.0,
                14.0,
                if is_active {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    [0.5, 0.5, 0.5, 1.0]
                },
            );
            if is_active {
                renderer.draw_line(
                    x,
                    rect.y + 50.0,
                    x + 50.0,
                    rect.y + 50.0,
                    [0.0, 0.8, 1.0, 1.0],
                    2.0,
                );
            }
            let nav_rect = Rect {
                x,
                y: rect.y + 8.0,
                width: 96.0,
                height: 44.0,
            };
            renderer.push_vnode_with_companions_untranslated(
                nav_rect.offset(-root.x, -root.y),
                "AdeleNav",
                Vec::new(),
            );
            renderer.set_aria_role("button");
            renderer.set_aria_label(label);
            let state = self.state.clone();
            let target = mode;
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |_| {
                    state
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .view_mode = target.clone();
                }),
            );
            renderer.pop_vnode();
            x += 100.0;
        }

        let stats = format!(
            "{} SYSTEMS",
            self.systems
                .iter()
                .filter(|s| self.snapshot().criteria.matches(s))
                .count()
        );
        let (sw, _) = renderer.measure_text(&stats, 12.0);
        renderer.draw_text_raw(
            &stats,
            rect.x + rect.width - sw - 30.0,
            rect.y + 30.0,
            12.0,
            [0.0, 0.8, 1.0, 1.0],
        );
    }

    fn render_sidebar(&self, renderer: &mut dyn Renderer, rect: Rect, criteria: &FilterCriteria) {
        renderer.fill_rect(rect, [0.02, 0.02, 0.05, 0.7]);
        renderer.draw_line(
            rect.x + rect.width,
            rect.y,
            rect.x + rect.width,
            rect.y + rect.height,
            [0.2, 0.2, 0.3, 0.5],
            1.0,
        );

        renderer.draw_text_raw(
            "FILTERS",
            rect.x + 25.0,
            rect.y + 30.0,
            10.0,
            [0.4, 0.4, 0.5, 1.0],
        );

        // Search Input
        let search_rect = Rect {
            x: rect.x + 15.0,
            y: rect.y + 60.0,
            width: rect.width - 30.0,
            height: 40.0,
        };
        renderer.fill_rounded_rect(search_rect, 4.0, [0.1, 0.1, 0.15, 1.0]);
        renderer.stroke_rounded_rect(search_rect, 4.0, [0.2, 0.2, 0.3, 1.0], 1.0);
        renderer.draw_text_raw(
            if criteria.search_query.is_empty() {
                "Search systems..."
            } else {
                &criteria.search_query
            },
            search_rect.x + 12.0,
            search_rect.y + 12.0,
            14.0,
            [0.5, 0.5, 0.6, 1.0],
        );

        // Filter Categories
        let mut y = rect.y + 130.0;
        let categories = [
            (
                "TECHNOLOGY",
                vec!["React", "Vue", "TypeScript", "Web Components"],
            ),
            ("COMPONENTS", vec!["UI Kit", "Design Tokens", "Storybook"]),
            ("DESIGN", vec!["Accessibility", "Animation", "Typography"]),
        ];

        for (cat, options) in categories {
            renderer.draw_text_raw(cat, rect.x + 25.0, y, 10.0, [0.4, 0.4, 0.5, 1.0]);
            y += 25.0;
            for opt in options {
                renderer.draw_text_raw(opt, rect.x + 35.0, y, 13.0, [0.8, 0.8, 0.9, 1.0]);
                y += 24.0;
            }
            y += 20.0;
        }
    }

    fn render_grid(
        &self,
        renderer: &mut dyn Renderer,
        rect: Rect,
        root: Rect,
        criteria: &FilterCriteria,
    ) {
        let filtered: Vec<&DesignSystem> = self
            .systems
            .iter()
            .filter(|s| criteria.matches(s))
            .collect();

        let card_w = 320.0;
        let card_h = 180.0;
        let spacing = 24.0;

        let cols = ((rect.width - spacing) / (card_w + spacing)).floor() as usize;
        let cols = cols.max(1);

        for (i, system) in filtered.iter().enumerate().take(30) {
            let row = i / cols;
            let col = i % cols;

            let card_rect = Rect {
                x: rect.x + spacing + col as f32 * (card_w + spacing),
                y: rect.y + spacing + row as f32 * (card_h + spacing),
                width: card_w,
                height: card_h,
            };

            self.render_system_card(renderer, card_rect, system);
            renderer.push_vnode_with_companions_untranslated(
                card_rect.offset(-root.x, -root.y),
                "SystemCard",
                Vec::new(),
            );
            renderer.set_aria_role("button");
            renderer.set_aria_label(&system.system.data);
            let state = self.state.clone();
            let system_id = system.system.data.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |_| {
                    state
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .view_mode = ViewMode::Detail(system_id.clone());
                }),
            );
            renderer.pop_vnode();
        }
    }

    fn render_system_card(&self, renderer: &mut dyn Renderer, rect: Rect, system: &DesignSystem) {
        renderer.bifrost(rect, 10.0, 1.1, 0.9);
        renderer.fill_rounded_rect(rect, 8.0, [0.08, 0.08, 0.12, 0.5]);
        renderer.stroke_rounded_rect(rect, 8.0, [0.2, 0.3, 0.4, 0.4], 1.0);

        // Header
        renderer.draw_text_raw(
            &system.system.data.to_uppercase(),
            rect.x + 20.0,
            rect.y + 20.0,
            18.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        renderer.draw_text_raw(
            &system.company.data,
            rect.x + 20.0,
            rect.y + 45.0,
            14.0,
            [0.0, 0.8, 1.0, 1.0],
        );

        // Tech Badges
        let mut badge_x = rect.x + 20.0;
        let badge_y = rect.y + rect.height - 40.0;

        if system.ts.data.to_lowercase() == "yes" {
            let ts_badge = Badge::new("TS").variant(BadgeVariant::Secondary);
            ts_badge.render(
                renderer,
                Rect {
                    x: badge_x,
                    y: badge_y,
                    width: 35.0,
                    height: 22.0,
                },
            );
            badge_x += 42.0;
        }

        let js = system.js.data.to_lowercase();
        if js.contains("react") {
            let react_badge = Badge::new("React").variant(BadgeVariant::Outline);
            react_badge.render(
                renderer,
                Rect {
                    x: badge_x,
                    y: badge_y,
                    width: 55.0,
                    height: 22.0,
                },
            );
            badge_x += 62.0;
        } else if js.contains("vue") {
            let vue_badge = Badge::new("Vue").variant(BadgeVariant::Outline);
            vue_badge.render(
                renderer,
                Rect {
                    x: badge_x,
                    y: badge_y,
                    width: 45.0,
                    height: 22.0,
                },
            );
            badge_x += 52.0;
        }

        if system.accessibility_guidelines.data.to_lowercase() == "yes" {
            let a11y_badge = Badge::new("A11Y").variant(BadgeVariant::Default);
            a11y_badge.render(
                renderer,
                Rect {
                    x: badge_x,
                    y: badge_y,
                    width: 45.0,
                    height: 22.0,
                },
            );
        }
    }

    fn render_detail_view(&self, renderer: &mut dyn Renderer, rect: Rect, system: &DesignSystem) {
        renderer.bifrost(rect, 30.0, 1.5, 0.9);
        renderer.fill_rounded_rect(rect, 12.0, [0.05, 0.05, 0.1, 0.95]);
        renderer.stroke_rounded_rect(rect, 12.0, [0.0, 0.8, 1.0, 0.6], 2.0);

        renderer.draw_text_raw(
            &system.system.data.to_uppercase(),
            rect.x + 40.0,
            rect.y + 40.0,
            32.0,
            [1.0, 1.0, 1.0, 1.0],
        );
        renderer.draw_text_raw(
            &system.company.data,
            rect.x + 40.0,
            rect.y + 80.0,
            18.0,
            [0.0, 0.8, 1.0, 1.0],
        );

        let mut y = rect.y + 140.0;
        let attributes = [
            ("Code Depth", &system.code_depth.data),
            ("JS Framework", &system.js.data),
            ("TypeScript", &system.ts.data),
            ("CSS Approach", &system.css.data),
            ("Components", &system.components.data),
            ("Design Tokens", &system.design_tokens.data),
            ("Storybook", &system.storybook.data),
            ("Accessibility", &system.accessibility_guidelines.data),
        ];

        for (label, value) in attributes {
            renderer.draw_text_raw(label, rect.x + 40.0, y, 14.0, [0.5, 0.5, 0.6, 1.0]);
            renderer.draw_text_raw(value, rect.x + 200.0, y, 14.0, [1.0, 1.0, 1.0, 1.0]);
            y += 30.0;
        }

        // Action Buttons
        let mut btn_x = rect.x + 40.0;
        let btn_y = rect.y + rect.height - 80.0;

        let repo_btn = Button::new("View Repository", || {});
        repo_btn.render(
            renderer,
            Rect {
                x: btn_x,
                y: btn_y,
                width: 140.0,
                height: 40.0,
            },
        );
        btn_x += 160.0;

        let state = self.state.clone();
        let system_id = system.system.data.clone();
        let compare_btn = Button::new("Add to Comparison", move || {
            let mut guard = state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(index) = guard
                .selected_systems
                .iter()
                .position(|id| id == &system_id)
            {
                guard.selected_systems.remove(index);
            } else {
                guard.selected_systems.push(system_id.clone());
            }
        });
        compare_btn.render(
            renderer,
            Rect {
                x: btn_x,
                y: btn_y,
                width: 160.0,
                height: 40.0,
            },
        );
    }

    fn render_comparison_view(
        &self,
        renderer: &mut dyn Renderer,
        rect: Rect,
        selected_systems: &[String],
    ) {
        renderer.bifrost(rect, 20.0, 1.2, 0.9);
        renderer.fill_rounded_rect(rect, 8.0, [0.05, 0.05, 0.1, 0.8]);

        let systems_to_compare: Vec<&DesignSystem> = self
            .systems
            .iter()
            .filter(|s| selected_systems.contains(&s.system.data))
            .collect();

        if systems_to_compare.is_empty() {
            renderer.draw_text_raw(
                "No systems selected for comparison.",
                rect.x + 40.0,
                rect.y + 40.0,
                16.0,
                [0.5, 0.5, 0.6, 1.0],
            );
            renderer.draw_text_raw(
                "Go back to catalog and add systems to compare them side-by-side.",
                rect.x + 40.0,
                rect.y + 70.0,
                14.0,
                [0.4, 0.4, 0.5, 1.0],
            );
            return;
        }

        // Matrix header
        let col_w = (rect.width - 200.0) / systems_to_compare.len() as f32;
        let mut x = rect.x + 200.0;
        for system in &systems_to_compare {
            renderer.draw_text_raw(
                &system.system.data.to_uppercase(),
                x + 10.0,
                rect.y + 40.0,
                14.0,
                [0.0, 0.8, 1.0, 1.0],
            );
            x += col_w;
        }

        // Matrix rows
        let rows: Vec<(&str, Box<dyn Fn(&DesignSystem) -> &str>)> = vec![
            ("JS", Box::new(|s: &DesignSystem| &s.js.data)),
            ("TS", Box::new(|s: &DesignSystem| &s.ts.data)),
            ("CSS", Box::new(|s: &DesignSystem| &s.css.data)),
            (
                "A11Y",
                Box::new(|s: &DesignSystem| &s.accessibility_guidelines.data),
            ),
        ];

        let mut y = rect.y + 80.0;
        for (label, getter) in &rows {
            renderer.draw_text_raw(label, rect.x + 40.0, y, 14.0, [0.5, 0.5, 0.6, 1.0]);
            let mut row_x = rect.x + 200.0;
            for system in &systems_to_compare {
                renderer.draw_text_raw(getter(system), row_x + 10.0, y, 14.0, [1.0, 1.0, 1.0, 1.0]);
                row_x += col_w;
            }
            y += 40.0;
            renderer.draw_line(
                rect.x + 20.0,
                y - 15.0,
                rect.x + rect.width - 20.0,
                y - 15.0,
                [0.2, 0.2, 0.3, 0.3],
                1.0,
            );
        }
    }
}
