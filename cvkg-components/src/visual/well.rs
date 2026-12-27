//! MimirsWell -- force-directed temporal/knowledge graph with pan, zoom and selection.
//!
//! Reuses the shared [`crate::ai_workflow_builder::force_direct_layout`] engine
//! so the three memory-graph surfaces stay consistent in layout and interaction.

use crate::ai_workflow_builder::{GraphViewport, force_direct_layout};
use crate::theme;
use cvkg_core::{Never, Rect, Renderer, View};
use std::collections::HashMap;
use std::sync::Arc;

/// MimirsWell - A dynamic, force-directed graph visualization for the Temporal Graph.
#[doc(alias = "Well")]
#[derive(Clone)]
pub struct MimirsWell {
    pub nodes: Vec<WellNode>,
    pub edges: Vec<WellEdge>,
    pub width: f32,
    pub height: f32,
    /// Stable instance key for pan/zoom/selection state.
    pub state_id: u64,
    /// Invoked with the node id when a node is selected.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

#[derive(Clone)]
pub struct WellNode {
    pub id: String,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub weight: f32,
}

#[derive(Clone)]
pub struct WellEdge {
    pub from: String,
    pub to: String,
    pub strength: f32,
}

#[derive(Clone, Debug, Default)]
struct WellState {
    viewport: GraphViewport,
    selected: Option<String>,
    panning: bool,
    last_pointer: (f32, f32),
    overrides: HashMap<String, (f32, f32)>,
}

impl MimirsWell {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            width: 300.0,
            height: 200.0,
            state_id: 0x4D49_0000,
            on_select: None,
        }
    }

    pub fn node(mut self, id: &str, label: &str, x: f32, y: f32, weight: f32) -> Self {
        self.nodes.push(WellNode {
            id: id.to_string(),
            label: label.to_string(),
            x,
            y,
            weight,
        });
        self
    }

    pub fn edge(mut self, from: &str, to: &str, strength: f32) -> Self {
        self.edges.push(WellEdge {
            from: from.to_string(),
            to: to.to_string(),
            strength,
        });
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a node-selection callback.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    fn state_key(&self) -> u64 {
        self.state_id ^ 0x5745_4C4C
    }

    fn load_state(&self) -> WellState {
        cvkg_core::load_system_state()
            .get_component_state::<WellState>(self.state_key())
            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
            .unwrap_or_default()
    }

    fn graph_layout(&self, area: Rect, st: &WellState) -> HashMap<String, (f32, f32)> {
        let ids = self.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let edges = self
            .edges
            .iter()
            .map(|e| (e.from.clone(), e.to.clone(), e.strength))
            .collect::<Vec<_>>();
        let seeds = self.nodes.iter().map(|n| (n.x, n.y)).collect::<Vec<_>>();
        let mut layout = force_direct_layout(&ids, &edges, area.width, area.height, Some(&seeds));
        for (id, pos) in &st.overrides {
            if layout.contains_key(id) {
                layout.insert(id.clone(), *pos);
            }
        }
        layout
    }

    /// Current pan/zoom viewport.
    pub fn viewport(&self) -> GraphViewport {
        self.load_state().viewport
    }

    /// Currently selected node id.
    pub fn selected_node(&self) -> Option<String> {
        self.load_state().selected
    }

    /// Screen-space `(id, [center_x, center_y], radius)` for every node.
    pub fn node_screen_positions(&self, rect: Rect) -> Vec<(String, [f32; 2], f32)> {
        let area = self.graph_area(rect);
        let st = self.load_state();
        let layout = self.graph_layout(area, &st);
        self.nodes
            .iter()
            .filter_map(|n| {
                let (gx, gy) = layout.get(&n.id)?;
                let (sx, sy) = st.viewport.graph_to_screen(*gx, *gy);
                Some((
                    n.id.clone(),
                    [area.x + sx, area.y + sy],
                    (5.0 + n.weight * 8.0) * st.viewport.zoom,
                ))
            })
            .collect()
    }

    /// Clipped graph area honoring the component's `width`/`height` hints.
    fn graph_area(&self, rect: Rect) -> Rect {
        Rect::new(
            rect.x,
            rect.y,
            rect.width.min(self.width.max(80.0)),
            (rect.height - 26.0).min(self.height.max(80.0)).max(40.0),
        )
    }
}

impl Default for MimirsWell {
    fn default() -> Self {
        Self::new()
    }
}

impl View for MimirsWell {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Primitive view has no body")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MimirsWell");
        let world_origin = renderer.current_translation();
        let st = self.load_state();
        let area = self.graph_area(rect);
        let layout = self.graph_layout(area, &st);

        renderer.fill_rounded_rect(rect, 8.0, theme::surface());
        renderer.stroke_rounded_rect(rect, 8.0, theme::border(), 1.0);

        for edge in &self.edges {
            if let (Some(from), Some(to)) = (layout.get(&edge.from), layout.get(&edge.to)) {
                let (x1, y1) = st.viewport.graph_to_screen(from.0, from.1);
                let (x2, y2) = st.viewport.graph_to_screen(to.0, to.1);
                renderer.draw_line(
                    area.x + x1,
                    area.y + y1,
                    area.x + x2,
                    area.y + y2,
                    theme::with_alpha(theme::text_dim(), edge.strength.clamp(0.6, 1.0)),
                    1.5,
                );
            }
        }

        for node in &self.nodes {
            let Some((gx, gy)) = layout.get(&node.id) else {
                continue;
            };
            let (sx, sy) = st.viewport.graph_to_screen(*gx, *gy);
            let cx = area.x + sx;
            let cy = area.y + sy;
            let radius = (5.0 + node.weight * 8.0) * st.viewport.zoom;
            let selected = st.selected.as_deref() == Some(&node.id);
            let node_rect = Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0);
            renderer.fill_ellipse(
                node_rect,
                if selected {
                    theme::accent()
                } else {
                    theme::info()
                },
            );
            renderer.stroke_ellipse(
                node_rect,
                if selected {
                    theme::border_strong()
                } else {
                    theme::border()
                },
                1.5,
            );
            renderer.draw_text_raw(
                &node.label,
                cx - (node.label.len() as f32 * 3.0),
                cy + radius + 2.0,
                10.0,
                theme::text(),
            );
        }

        let footer = Rect::new(rect.x, rect.y + rect.height - 24.0, rect.width, 24.0);
        renderer.fill_rect(footer, theme::surface_elevated());
        let info = st
            .selected
            .as_ref()
            .and_then(|id| self.nodes.iter().find(|n| &n.id == id))
            .map(|n| {
                format!(
                    "{} (w={:.2}) zoom {:.2}",
                    n.label, n.weight, st.viewport.zoom
                )
            })
            .unwrap_or_else(|| format!("Select a node | zoom {:.2}", st.viewport.zoom));
        renderer.draw_text_raw(&info, footer.x + 8.0, footer.y + 7.0, 10.0, theme::text());

        let key = self.state_key();
        let nodes = self
            .nodes
            .iter()
            .map(|n| (n.id.clone(), 5.0 + n.weight * 8.0))
            .collect::<Vec<_>>();
        let edges = self
            .edges
            .iter()
            .map(|e| (e.from.clone(), e.to.clone(), e.strength))
            .collect::<Vec<_>>();
        let seeds = self.nodes.iter().map(|n| (n.x, n.y)).collect::<Vec<_>>();
        let on_select = self.on_select.clone();
        let ox = area.x + world_origin.x;
        let oy = area.y + world_origin.y;
        let ow = area.width;
        let oh = area.height;

        renderer.register_handler(
            "pointerdown",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerDown { x, y, .. } = ev {
                    let lx = x - ox;
                    let ly = y - oy;
                    let current = cvkg_core::load_system_state()
                        .get_component_state::<WellState>(key)
                        .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                        .unwrap_or_default();
                    let ids = nodes.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
                    let mut layout = force_direct_layout(&ids, &edges, ow, oh, Some(&seeds));
                    for (id, pos) in &current.overrides {
                        if layout.contains_key(id) {
                            layout.insert(id.clone(), *pos);
                        }
                    }
                    let hit = nodes.iter().rev().find_map(|(id, radius)| {
                        let (gx, gy) = layout.get(id)?;
                        let (sx, sy) = current.viewport.graph_to_screen(*gx, *gy);
                        let r = radius * current.viewport.zoom + 4.0;
                        ((lx - sx).powi(2) + (ly - sy).powi(2) <= r * r).then(|| id.clone())
                    });
                    cvkg_core::update_system_state(|s| {
                        let mut s = s.clone();
                        let mut st = s
                            .get_component_state::<WellState>(key)
                            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                            .unwrap_or_default();
                        st.last_pointer = (lx, ly);
                        if let Some(id) = hit {
                            st.selected = Some(id.clone());
                            st.panning = false;
                            if let Some(cb) = &on_select {
                                cb(id);
                            }
                        } else {
                            st.panning = true;
                        }
                        s.set_component_state(key, st);
                        s
                    });
                }
            }),
        );
        renderer.register_handler(
            "pointermove",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerMove { x, y, .. } = ev {
                    let lx = x - ox;
                    let ly = y - oy;
                    cvkg_core::update_system_state(|s| {
                        let mut s = s.clone();
                        let mut st = s
                            .get_component_state::<WellState>(key)
                            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                            .unwrap_or_default();
                        if st.panning {
                            st.viewport.pan.0 += lx - st.last_pointer.0;
                            st.viewport.pan.1 += ly - st.last_pointer.1;
                            st.last_pointer = (lx, ly);
                        } else if let Some(id) = st.selected.clone() {
                            let (gx, gy) = st.viewport.screen_to_graph(lx, ly);
                            st.overrides.insert(id, (gx, gy));
                            st.last_pointer = (lx, ly);
                        } else {
                            st.last_pointer = (lx, ly);
                        }
                        s.set_component_state(key, st);
                        s
                    });
                }
            }),
        );
        renderer.register_handler(
            "pointerup",
            Arc::new(move |_| {
                cvkg_core::update_system_state(|s| {
                    let mut s = s.clone();
                    let mut st = s
                        .get_component_state::<WellState>(key)
                        .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                        .unwrap_or_default();
                    st.panning = false;
                    s.set_component_state(key, st);
                    s
                });
            }),
        );
        renderer.register_handler(
            "pointerwheel",
            Arc::new(move |ev| {
                if let cvkg_core::Event::PointerWheel { x, y, delta_y, .. } = ev {
                    let factor = if delta_y < 0.0 { 1.1 } else { 1.0 / 1.1 };
                    cvkg_core::update_system_state(|s| {
                        let mut s = s.clone();
                        let mut st = s
                            .get_component_state::<WellState>(key)
                            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                            .unwrap_or_default();
                        st.viewport.zoom_at(factor, x - ox, y - oy);
                        s.set_component_state(key, st);
                        s
                    });
                }
            }),
        );

        renderer.pop_vnode();
    }
}
