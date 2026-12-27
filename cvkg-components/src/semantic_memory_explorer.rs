//! SemanticMemoryExplorer -- interactive force-directed semantic cluster map.
//!
//! Shares [`crate::ai_workflow_builder::force_direct_layout`] with
//! `MemoryGraphViewer` and `MimirsWell` so all three memory surfaces have
//! consistent physics, pan/zoom, and node inspection.

use crate::ai_workflow_builder::{GraphViewport, force_direct_layout};
use crate::theme;
use cvkg_core::{
    Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::collections::HashMap;
use std::sync::Arc;

/// Memory cluster for semantic visualization
pub struct MemoryCluster {
    pub id: String,
    pub topic: String,
    pub strength: f32,
    pub connections: Vec<String>,
}

/// Semantic memory explorer for visualizing concept relationships
pub struct SemanticMemoryExplorer {
    pub(crate) clusters: Vec<MemoryCluster>,
    pub(crate) highlighted: Option<String>,
    /// Stable instance key for pan/zoom/selection state.
    pub state_id: u64,
    /// Invoked with the cluster id when a cluster is selected.
    pub on_select: Option<Arc<dyn Fn(String) + Send + Sync>>,
}

#[derive(Clone, Debug, Default)]
struct ExplorerState {
    viewport: GraphViewport,
    selected: Option<String>,
    panning: bool,
    last_pointer: (f32, f32),
    overrides: HashMap<String, (f32, f32)>,
}

impl Default for SemanticMemoryExplorer {
    fn default() -> Self {
        Self::new()
    }
}

impl SemanticMemoryExplorer {
    pub fn new() -> Self {
        Self {
            clusters: Vec::new(),
            highlighted: None,
            state_id: 0x5345_0000,
            on_select: None,
        }
    }

    pub fn cluster(mut self, id: &str, topic: &str, strength: f32) -> Self {
        self.clusters.push(MemoryCluster {
            id: id.to_string(),
            topic: topic.to_string(),
            strength,
            connections: Vec::new(),
        });
        self
    }

    pub fn connect(mut self, from: &str, to: &str) -> Self {
        if let Some(c) = self.clusters.iter_mut().find(|c| c.id == from) {
            c.connections.push(to.to_string());
        }
        self
    }

    /// Set the explicitly highlighted cluster id.
    pub fn highlighted(mut self, id: &str) -> Self {
        self.highlighted = Some(id.to_string());
        self
    }

    /// Set the explicit state key.
    pub fn state_id(mut self, id: u64) -> Self {
        self.state_id = id;
        self
    }

    /// Register a cluster-selection callback.
    pub fn on_select<F: Fn(String) + Send + Sync + 'static>(mut self, f: F) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    fn state_key(&self) -> u64 {
        self.state_id ^ 0x5345_4D41
    }

    fn load_state(&self) -> ExplorerState {
        cvkg_core::load_system_state()
            .get_component_state::<ExplorerState>(self.state_key())
            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
            .unwrap_or_default()
    }

    fn graph_area(rect: Rect) -> Rect {
        Rect::new(
            rect.x,
            rect.y + 28.0,
            rect.width,
            (rect.height - 56.0).max(40.0),
        )
    }

    fn edge_tuples(&self) -> Vec<(String, String, f32)> {
        let mut edges = Vec::new();
        for c in &self.clusters {
            for target in &c.connections {
                edges.push((c.id.clone(), target.clone(), 0.7));
            }
        }
        edges
    }

    fn graph_layout(&self, area: Rect, st: &ExplorerState) -> HashMap<String, (f32, f32)> {
        let ids = self
            .clusters
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>();
        let mut layout =
            force_direct_layout(&ids, &self.edge_tuples(), area.width, area.height, None);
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

    /// Currently inspected cluster id (selection takes precedence over highlight).
    pub fn selected_node(&self) -> Option<String> {
        self.load_state()
            .selected
            .or_else(|| self.highlighted.clone())
    }

    /// Screen-space `(id, [center_x, center_y], radius)` for every cluster.
    pub fn cluster_screen_positions(&self, rect: Rect) -> Vec<(String, [f32; 2], f32)> {
        let area = Self::graph_area(rect);
        let st = self.load_state();
        let layout = self.graph_layout(area, &st);
        self.clusters
            .iter()
            .filter_map(|c| {
                let (gx, gy) = layout.get(&c.id)?;
                let (sx, sy) = st.viewport.graph_to_screen(*gx, *gy);
                Some((
                    c.id.clone(),
                    [area.x + sx, area.y + sy],
                    (20.0 + c.strength * 15.0) * st.viewport.zoom,
                ))
            })
            .collect()
    }
}

impl View for SemanticMemoryExplorer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let world_origin = renderer.current_translation();
        let st = self.load_state();
        let area = Self::graph_area(rect);
        let layout = self.graph_layout(area, &st);
        let active = st.selected.clone().or_else(|| self.highlighted.clone());

        renderer.fill_rect(rect, theme::surface());
        renderer.stroke_rect(rect, theme::border(), 1.0);
        renderer.fill_rect(
            Rect::new(rect.x, rect.y, rect.width, 28.0),
            theme::surface_elevated(),
        );
        renderer.draw_text_raw(
            "Semantic Memory",
            rect.x + 8.0,
            rect.y + 8.0,
            14.0,
            theme::text(),
        );

        for (from, to, _) in self.edge_tuples() {
            if let (Some(a), Some(b)) = (layout.get(&from), layout.get(&to)) {
                let (x1, y1) = st.viewport.graph_to_screen(a.0, a.1);
                let (x2, y2) = st.viewport.graph_to_screen(b.0, b.1);
                renderer.draw_line(
                    area.x + x1,
                    area.y + y1,
                    area.x + x2,
                    area.y + y2,
                    theme::with_alpha(theme::text_dim(), 0.9),
                    2.0,
                );
            }
        }

        for cluster in &self.clusters {
            let Some((gx, gy)) = layout.get(&cluster.id) else {
                continue;
            };
            let (sx, sy) = st.viewport.graph_to_screen(*gx, *gy);
            let cx = area.x + sx;
            let cy = area.y + sy;
            let radius = (20.0 + cluster.strength * 15.0) * st.viewport.zoom;
            let is_active = active.as_deref() == Some(&cluster.id);
            let cluster_rect = Rect::new(cx - radius, cy - radius, radius * 2.0, radius * 2.0);
            renderer.fill_ellipse(
                cluster_rect,
                if is_active {
                    theme::accent()
                } else {
                    theme::info()
                },
            );
            renderer.stroke_ellipse(
                cluster_rect,
                if is_active {
                    theme::success()
                } else {
                    theme::border()
                },
                if is_active { 3.5 } else { 2.0 },
            );
            renderer.draw_text_raw(
                &cluster.topic,
                cx - (cluster.topic.len() as f32 * 3.0),
                cy + radius + 3.0,
                11.0,
                theme::text(),
            );
        }

        let footer = Rect::new(rect.x, rect.y + rect.height - 26.0, rect.width, 26.0);
        renderer.fill_rect(footer, theme::surface_elevated());
        let detail = active
            .as_ref()
            .and_then(|id| self.clusters.iter().find(|c| &c.id == id))
            .map(|c| {
                format!(
                    "[selected] {} strength {:.2} links {} zoom {:.2}",
                    c.topic,
                    c.strength,
                    c.connections.len(),
                    st.viewport.zoom
                )
            })
            .unwrap_or_else(|| format!("Select a cluster | zoom {:.2}", st.viewport.zoom));
        renderer.draw_text_raw(&detail, footer.x + 8.0, footer.y + 8.0, 10.0, theme::text());

        let key = self.state_key();
        let nodes = self
            .clusters
            .iter()
            .map(|c| (c.id.clone(), 20.0 + c.strength * 15.0))
            .collect::<Vec<_>>();
        let edges = self.edge_tuples();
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
                        .get_component_state::<ExplorerState>(key)
                        .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                        .unwrap_or_default();
                    let ids = nodes.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
                    let mut layout = force_direct_layout(&ids, &edges, ow, oh, None);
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
                            .get_component_state::<ExplorerState>(key)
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
                            .get_component_state::<ExplorerState>(key)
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
                        .get_component_state::<ExplorerState>(key)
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
                            .get_component_state::<ExplorerState>(key)
                            .and_then(|g| g.read().ok().map(|v| (*v).clone()))
                            .unwrap_or_default();
                        st.viewport.zoom_at(factor, x - ox, y - oy);
                        s.set_component_state(key, st);
                        s
                    });
                }
            }),
        );
    }
}

impl LayoutView for SemanticMemoryExplorer {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: 400.0,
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
