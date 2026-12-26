use crate::docking::controller::{
    DOCK_GUTTER, DOCK_TAB_HEIGHT, DOCK_TITLEBAR_HEIGHT, DockState, handle_dock_event,
    load_dock_state, save_dock_state,
};
use crate::docking::layout_solver::stable_group_key;
use crate::theme;
use cvkg_core::{
    AnyView, ErasedView, Event, Never, Rect, Renderer, Size, View,
    docking::{Floating, Layout, Node, Panel as ModelPanel, Split, Tabs},
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::path::PathBuf;
use std::sync::Arc;

/// A docking workspace with sidebar navigation, split panes, and floating panels.
pub struct DockingWorkspace {
    pub(crate) sidebar_width: f32,
    pub(crate) header_height: f32,
    pub(crate) panels: Vec<Panel>,
    pub(crate) active_panel: Option<usize>,
    /// Persisted layout tree rendered by `render` when present.
    pub layout: Option<Layout>,
    /// Stable identifier used to load and save interaction state.
    pub workspace_id: u64,
    /// Header text shown in the workspace titlebar.
    pub header_title: String,
    /// Host-owned sink for OS file-drop events.
    pub file_drop_handler: Option<Arc<dyn crate::ide_seams::FileDropHandler>>,
}

pub struct Panel {
    pub id: String,
    pub title: String,
    pub content: AnyView,
    pub is_floating: bool,
    pub is_docked: bool,
    pub position: PanelPosition,
}

pub enum PanelPosition {
    Left,
    Right,
    Bottom,
    Center,
    Floating {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    },
}

impl Default for DockingWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

/// Supplies host-owned bodies for panel ids in a persisted layout.
pub trait DockingPanelHost {
    fn panel_body(&self, id: &str) -> Option<AnyView>;
}

impl DockingWorkspace {
    /// Build a workspace from a persisted layout and a host that owns bodies.
    pub fn from_layout(layout: &Layout, host: &dyn DockingPanelHost) -> Self {
        let mut workspace = Self::new();
        workspace.layout = Some(layout.clone());
        let mut ids = Vec::new();
        collect_panel_ids(&layout.root, &mut ids);

        for id in ids {
            let Some(body) = host.panel_body(&id) else {
                continue;
            };
            let position = position_for(&layout.root, &id).unwrap_or(PanelPosition::Center);
            let floating = matches!(position, PanelPosition::Floating { .. });
            workspace.panels.push(Panel {
                id: id.clone(),
                title: id,
                content: body,
                is_floating: floating,
                is_docked: !floating,
                position,
            });
        }
        if !workspace.panels.is_empty() {
            workspace.active_panel = Some(0);
        }
        workspace
    }

    pub fn panel_count(&self) -> usize {
        self.panels.len()
    }

    pub fn panel_ids(&self) -> Vec<String> {
        self.panels.iter().map(|panel| panel.id.clone()).collect()
    }
}

fn collect_panel_ids(node: &Node, ids: &mut Vec<String>) {
    let found = match node {
        Node::Panel(ModelPanel { id }) => vec![id.clone()],
        Node::Floating(Floating { panel_id, .. }) => vec![panel_id.clone()],
        Node::Tabs(Tabs { tabs, .. }) => tabs.clone(),
        Node::Split(Split { first, second, .. }) => {
            collect_panel_ids(first, ids);
            collect_panel_ids(second, ids);
            return;
        }
    };
    for id in found {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
}

fn position_for(node: &Node, id: &str) -> Option<PanelPosition> {
    match node {
        Node::Panel(ModelPanel { id: panel }) => (panel == id).then_some(PanelPosition::Center),
        Node::Floating(Floating {
            panel_id,
            x,
            y,
            width,
            height,
        }) => (panel_id == id).then_some(PanelPosition::Floating {
            x: *x,
            y: *y,
            width: *width,
            height: *height,
        }),
        Node::Tabs(Tabs { tabs, .. }) => tabs
            .iter()
            .any(|tab| tab == id)
            .then_some(PanelPosition::Center),
        Node::Split(Split { first, second, .. }) => {
            position_for(first, id).or_else(|| position_for(second, id))
        }
    }
}

impl DockingWorkspace {
    pub fn new() -> Self {
        Self {
            sidebar_width: 200.0,
            header_height: 40.0,
            panels: Vec::new(),
            active_panel: None,
            layout: None,
            workspace_id: 0,
            header_title: "Workspace".into(),
            file_drop_handler: None,
        }
    }

    /// Attach the host's file-drop sink so OS drops reach the app layer.
    ///
    /// Registered before any early return in `render` so drops work even in an
    /// empty workspace; each `Event::FileDrop` carries one path and is forwarded
    /// as a single-element slice without host-side aggregation.
    pub fn on_file_drop(mut self, handler: Arc<dyn crate::ide_seams::FileDropHandler>) -> Self {
        self.file_drop_handler = Some(handler);
        self
    }

    pub fn sidebar_width(mut self, width: f32) -> Self {
        self.sidebar_width = width;
        self
    }

    /// Bind this workspace to a persisted interaction state slot.
    pub fn workspace_id(mut self, id: u64) -> Self {
        self.workspace_id = id;
        self
    }

    /// Override the header title text.
    pub fn header_title(mut self, title: impl Into<String>) -> Self {
        self.header_title = title.into();
        self
    }

    pub fn panel(
        mut self,
        id: &str,
        title: &str,
        content: impl View + Clone + 'static,
        position: PanelPosition,
    ) -> Self {
        self.panels.push(Panel {
            id: id.to_string(),
            title: title.to_string(),
            content: content.erase(),
            is_floating: matches!(position, PanelPosition::Floating { .. }),
            is_docked: !matches!(position, PanelPosition::Floating { .. }),
            position,
        });
        self
    }

    pub fn active(mut self, panel_id: &str) -> Self {
        if let Some(idx) = self.panels.iter().position(|p| p.id == panel_id) {
            self.active_panel = Some(idx);
        }
        self
    }
}

impl View for DockingWorkspace {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if let Some(handler) = &self.file_drop_handler {
            let handler = handler.clone();
            renderer.register_handler(
                "filedrop",
                Arc::new(move |event: Event| {
                    if let Event::FileDrop { path, .. } = event {
                        handler.handle_drop(&[PathBuf::from(path)]);
                    }
                }),
            );
        }
        if self.panels.is_empty() && self.layout.is_none() {
            return;
        }

        // Render header using the injectable title so host apps can name their workspace.
        let header_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: self.header_height,
        };
        renderer.fill_rect(header_rect, theme::surface_elevated());
        renderer.stroke_rect(header_rect, theme::border(), 1.0);
        renderer.draw_text_raw(
            &self.header_title,
            header_rect.x + 12.0,
            header_rect.y + 14.0,
            16.0,
            theme::text(),
        );

        let bottom_height = self
            .panels
            .iter()
            .find(|p| matches!(p.position, PanelPosition::Bottom))
            .map(|_| 28.0)
            .unwrap_or(0.0);

        // Render sidebar
        let sidebar_rect = Rect {
            x: rect.x,
            y: rect.y + self.header_height,
            width: self.sidebar_width,
            height: (rect.height - self.header_height - bottom_height).max(0.0),
        };
        renderer.fill_rect(sidebar_rect, theme::input_bg());
        renderer.stroke_rect(sidebar_rect, theme::border(), 1.0);

        let mut current_y = sidebar_rect.y + 8.0;
        for panel in &self.panels {
            if !panel.is_docked || matches!(panel.position, PanelPosition::Left) {
                let is_active = self
                    .active_panel
                    .is_some_and(|idx| self.panels.get(idx).is_some_and(|p| p.id == panel.id));

                let text_color = if is_active {
                    theme::text()
                } else {
                    theme::text_muted()
                };
                renderer.draw_text_raw(
                    &panel.title,
                    sidebar_rect.x + 12.0,
                    current_y,
                    13.0,
                    text_color,
                );

                if is_active {
                    let indicator_rect = Rect {
                        x: sidebar_rect.x + 4.0,
                        y: current_y - 2.0,
                        width: 3.0,
                        height: 14.0,
                    };
                    renderer.fill_rounded_rect(indicator_rect, 1.5, theme::accent());
                }

                current_y += 28.0;
            }
        }
        if let Some(left_panel) = self
            .panels
            .iter()
            .find(|p| matches!(p.position, PanelPosition::Left))
        {
            let body = Rect::new(
                sidebar_rect.x,
                current_y + 8.0,
                sidebar_rect.width,
                (sidebar_rect.y + sidebar_rect.height - current_y - 8.0).max(0.0),
            );
            render_clipped_panel(renderer, left_panel, body);
        }

        // Render center content
        let center_x = rect.x + self.sidebar_width;
        let center_rect = Rect {
            x: center_x,
            y: rect.y + self.header_height,
            width: (rect.width - self.sidebar_width).max(0.0),
            height: (rect.height - self.header_height - bottom_height).max(0.0),
        };

        let state = load_dock_state(self.workspace_id);
        if let Some(layout) = &self.layout {
            self.render_layout(renderer, &layout.root, center_rect, &state);
            self.register_dock_handlers(renderer, layout, center_rect);
        } else if let Some(active_idx) = self.active_panel {
            if let Some(panel) = self.panels.get(active_idx) {
                panel.content.render(renderer, center_rect);
            }
        } else if let Some(panel) = self.panels.first() {
            panel.content.render(renderer, center_rect);
        }

        if bottom_height > 0.0
            && let Some(panel) = self
                .panels
                .iter()
                .find(|p| matches!(p.position, PanelPosition::Bottom))
        {
            let status_rect = Rect {
                x: rect.x,
                y: rect.y + rect.height - bottom_height,
                width: rect.width,
                height: bottom_height,
            };
            renderer.fill_rect(status_rect, theme::surface_elevated());
            renderer.stroke_rect(status_rect, theme::border(), 1.0);
            render_clipped_panel(renderer, panel, status_rect);
        }

        // Floating panels declared through `PanelPosition::Floating` are drawn last
        // so they sit above docked content. Persisted drag rects take precedence so
        // the rendered panel actually follows pointer movement.
        for panel in &self.panels {
            if let PanelPosition::Floating {
                x,
                y,
                width,
                height,
            } = panel.position
            {
                let declared = Rect::new(x, y, width, height);
                let floating = state
                    .floating_rects
                    .get(&panel.id)
                    .copied()
                    .unwrap_or(declared);
                let floating = clamp_floating_rect(floating, rect);
                render_floating_panel(renderer, panel, floating, rect, self.workspace_id);
            }
        }
    }
}

/// Keep a floating panel's rect inside `frame`, clamping size first and then origin.
///
/// Shared by `Node::Floating` and `PanelPosition::Floating` so both rendering
/// paths and the drag handler agree on the exact geometry.
fn clamp_floating_rect(rect: Rect, frame: Rect) -> Rect {
    let w = rect.width.max(0.0).min(frame.width);
    let h = rect.height.max(0.0).min(frame.height);
    Rect::new(
        rect.x.clamp(frame.x, frame.x + (frame.width - w).max(0.0)),
        rect.y.clamp(frame.y, frame.y + (frame.height - h).max(0.0)),
        w,
        h,
    )
}

/// Draw a floating panel with a 24px titlebar, clipped body, and drag handler.
///
/// Geometry is clamped inside `frame` so a host-supplied floating rect can never
/// escape the workspace bounds; dragging updates the persisted `DockState`.
fn render_floating_panel(
    renderer: &mut dyn Renderer,
    panel: &Panel,
    rect: Rect,
    frame: Rect,
    workspace_id: u64,
) {
    renderer.fill_rect(rect, theme::surface_elevated());
    renderer.stroke_rect(rect, theme::border_strong(), 1.0);
    let titlebar = Rect::new(rect.x, rect.y, rect.width, DOCK_TITLEBAR_HEIGHT);
    renderer.fill_rect(titlebar, theme::hover());
    renderer.draw_text_raw(
        &panel.title,
        titlebar.x + 8.0,
        titlebar.y + 6.0,
        12.0,
        theme::text(),
    );
    let body = Rect::new(
        rect.x,
        rect.y + DOCK_TITLEBAR_HEIGHT,
        rect.width,
        (rect.height - DOCK_TITLEBAR_HEIGHT).max(0.0),
    );
    render_clipped_panel(renderer, panel, body);

    let id = panel.id.clone();
    let down_id = id.clone();
    let tb = titlebar;
    renderer.register_handler(
        "pointerdown",
        Arc::new(move |event: Event| {
            if let Event::PointerDown { x, y, .. } = event
                && tb.contains(x, y)
            {
                let mut state = load_dock_state(workspace_id);
                state.drag = Some(crate::docking::controller::DockDrag::PanelDrag {
                    id: down_id.clone(),
                    offset: [x - tb.x, y - tb.y],
                });
                save_dock_state(workspace_id, state);
            }
        }),
    );
    renderer.register_handler(
        "pointermove",
        Arc::new(move |event: Event| {
            let mut state = load_dock_state(workspace_id);
            if let Some(crate::docking::controller::DockDrag::PanelDrag {
                id: drag_id,
                offset,
            }) = state.drag.clone()
                && drag_id == id
                && let Event::PointerMove { x, y, .. } = event
            {
                state.floating_rects.insert(
                    drag_id,
                    clamp_floating_rect(
                        Rect::new(x - offset[0], y - offset[1], rect.width, rect.height),
                        frame,
                    ),
                );
                save_dock_state(workspace_id, state);
            }
        }),
    );
    renderer.register_handler(
        "pointerup",
        Arc::new(move |_event: Event| {
            let mut state = load_dock_state(workspace_id);
            if state.drag.is_some() {
                state.drag = None;
                save_dock_state(workspace_id, state);
            }
        }),
    );
}

impl DockingWorkspace {
    /// Draw solved split dividers, tab headers, and clipped panel bodies.
    fn render_layout(
        &self,
        renderer: &mut dyn Renderer,
        node: &Node,
        bounds: Rect,
        state: &DockState,
    ) {
        match node {
            Node::Panel(ModelPanel { id }) => {
                if let Some(panel) = self.panels.iter().find(|p| p.id == *id) {
                    render_clipped_panel(renderer, panel, bounds);
                }
            }
            Node::Floating(f) => {
                let rect = clamp_floating_rect(
                    state
                        .floating_rects
                        .get(&f.panel_id)
                        .copied()
                        .unwrap_or_else(|| {
                            Rect::new(f.x, f.y, f.width, f.height)
                        }),
                    bounds,
                );
                renderer.fill_rect(rect, theme::surface_elevated());
                renderer.stroke_rect(rect, theme::border_strong(), 1.0);
                let titlebar = Rect::new(rect.x, rect.y, rect.width, DOCK_TITLEBAR_HEIGHT);
                renderer.fill_rect(titlebar, theme::hover());
                renderer.draw_text_raw(
                    &f.panel_id,
                    titlebar.x + 8.0,
                    titlebar.y + 6.0,
                    12.0,
                    theme::text(),
                );
                let body = Rect::new(
                    rect.x,
                    rect.y + DOCK_TITLEBAR_HEIGHT,
                    rect.width,
                    (rect.height - DOCK_TITLEBAR_HEIGHT).max(0.0),
                );
                if let Some(panel) = self.panels.iter().find(|p| p.id == f.panel_id) {
                    render_clipped_panel(renderer, panel, body);
                }
            }
            Node::Tabs(tabs) => {
                render_tab_header(renderer, bounds, tabs, state);
                let key = stable_group_key(&tabs.tabs);
                let active = state.active_tab_or(&key, tabs.active);
                if let Some(id) = tabs.tabs.get(active)
                    && let Some(panel) = self.panels.iter().find(|p| p.id == *id)
                {
                    let body = Rect::new(
                        bounds.x,
                        bounds.y + DOCK_TAB_HEIGHT,
                        bounds.width,
                        (bounds.height - DOCK_TAB_HEIGHT).max(0.0),
                    );
                    render_clipped_panel(renderer, panel, body);
                }
            }
            Node::Split(split) => {
                let key = crate::docking::layout_solver::split_key(&split.first, &split.second);
                let effective = state
                    .ratios
                    .get(&key)
                    .copied()
                    .unwrap_or(split.ratio)
                    .clamp(0.1, 0.9);
                match split.axis {
                    cvkg_core::docking::Axis::Horizontal => {
                        let first_w = (bounds.width - DOCK_GUTTER).max(0.0) * effective;
                        let first = Rect::new(bounds.x, bounds.y, first_w, bounds.height);
                        let divider =
                            Rect::new(bounds.x + first_w, bounds.y, DOCK_GUTTER, bounds.height);
                        let second = Rect::new(
                            bounds.x + first_w + DOCK_GUTTER,
                            bounds.y,
                            (bounds.width - DOCK_GUTTER - first_w).max(0.0),
                            bounds.height,
                        );
                        self.render_layout(renderer, &split.first, first, state);
                        renderer.fill_rect(divider, theme::border());
                        renderer.draw_line(
                            divider.x + DOCK_GUTTER * 0.5,
                            divider.y + bounds.height * 0.45,
                            divider.x + DOCK_GUTTER * 0.5,
                            divider.y + bounds.height * 0.55,
                            theme::accent(),
                            2.0,
                        );
                        self.render_layout(renderer, &split.second, second, state);
                    }
                    cvkg_core::docking::Axis::Vertical => {
                        let first_h = (bounds.height - DOCK_GUTTER).max(0.0) * effective;
                        let first = Rect::new(bounds.x, bounds.y, bounds.width, first_h);
                        let divider =
                            Rect::new(bounds.x, bounds.y + first_h, bounds.width, DOCK_GUTTER);
                        let second = Rect::new(
                            bounds.x,
                            bounds.y + first_h + DOCK_GUTTER,
                            bounds.width,
                            (bounds.height - DOCK_GUTTER - first_h).max(0.0),
                        );
                        self.render_layout(renderer, &split.first, first, state);
                        renderer.fill_rect(divider, theme::border());
                        renderer.draw_line(
                            divider.x + bounds.width * 0.45,
                            divider.y + DOCK_GUTTER * 0.5,
                            divider.x + bounds.width * 0.55,
                            divider.y + DOCK_GUTTER * 0.5,
                            theme::accent(),
                            2.0,
                        );
                        self.render_layout(renderer, &split.second, second, state);
                    }
                }
            }
        }
    }

    /// Register pointer handlers that translate events into persisted dock state.
    ///
    /// Handlers reload shared state for every event and persist any change once,
    /// so a drag started before a re-render continues on the newly registered
    /// handlers instead of being lost with the captured `DockState`.
    fn register_dock_handlers(&self, renderer: &mut dyn Renderer, layout: &Layout, bounds: Rect) {
        let layout = layout.clone();
        let workspace_id = self.workspace_id;
        for event_name in ["pointerdown", "pointermove", "pointerup"] {
            let layout = layout.clone();
            renderer.register_handler(
                event_name,
                Arc::new(move |event: Event| {
                    let mut state = load_dock_state(workspace_id);
                    if handle_dock_event(workspace_id, &layout, bounds, &mut state, &event) {
                        save_dock_state(workspace_id, state);
                    }
                }),
            );
        }
    }
}

/// Render a host panel body at `bounds`, clipped to `bounds`.
///
/// `AnyView::render` pushes a vnode translation equal to the rect's origin, so
/// pushing the vnode ourselves and drawing with local coordinates avoids the
/// double translation that would otherwise shift and clip the body.
fn render_clipped_panel(renderer: &mut dyn Renderer, panel: &Panel, bounds: Rect) {
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return;
    }
    let local = Rect::new(0.0, 0.0, bounds.width, bounds.height);
    renderer.push_vnode(bounds, "dock_panel");
    renderer.push_clip_rect(local);
    panel.content.render_erased(renderer, local);
    renderer.pop_clip_rect();
    renderer.pop_vnode();
}

/// Draw a 32px tab header matching `WorkspaceTabs`, highlighting the active tab.
fn render_tab_header(renderer: &mut dyn Renderer, bounds: Rect, tabs: &Tabs, state: &DockState) {
    if tabs.tabs.is_empty() {
        return;
    }
    let header = Rect::new(bounds.x, bounds.y, bounds.width, DOCK_TAB_HEIGHT);
    renderer.fill_rect(header, theme::input_bg());
    let key = stable_group_key(&tabs.tabs);
    let active = state.active_tab_or(&key, tabs.active);
    let tab_width = header.width / tabs.tabs.len() as f32;
    for (i, label) in tabs.tabs.iter().enumerate() {
        let tab = Rect::new(
            header.x + i as f32 * tab_width,
            header.y,
            tab_width,
            DOCK_TAB_HEIGHT,
        );
        let is_active = i == active;
        if is_active {
            renderer.fill_rect(tab, theme::hover());
            renderer.stroke_rect(tab, theme::accent(), 1.0);
            renderer.fill_rect(
                Rect::new(tab.x, tab.y + DOCK_TAB_HEIGHT - 2.0, tab.width, 2.0),
                theme::accent(),
            );
        } else {
            renderer.draw_line(
                tab.x + tab.width,
                tab.y,
                tab.x + tab.width,
                tab.y + tab.height,
                theme::border(),
                1.0,
            );
        }
        renderer.draw_text_raw(
            label,
            tab.x + 8.0,
            tab.y + 10.0,
            13.0,
            if is_active {
                theme::text()
            } else {
                theme::text_muted()
            },
        );
    }
    renderer.draw_line(
        header.x,
        header.y + DOCK_TAB_HEIGHT,
        header.x + header.width,
        header.y + DOCK_TAB_HEIGHT,
        theme::border(),
        1.0,
    );
}

impl LayoutView for DockingWorkspace {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let width = self.sidebar_width + 400.0;
        let height = self.header_height + 300.0;
        Size { width, height }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

/// SplitPane divides the workspace into resizable sections.
pub struct SplitPane {
    pub(crate) orientation: Orientation,
    pub(crate) first: AnyView,
    pub(crate) second: AnyView,
    pub(crate) split_ratio: f32,
}

pub use cvkg_core::Orientation;

impl SplitPane {
    pub fn new(
        orientation: Orientation,
        first: impl View + Clone + 'static,
        second: impl View + Clone + 'static,
    ) -> Self {
        Self {
            orientation,
            first: first.erase(),
            second: second.erase(),
            split_ratio: 0.5,
        }
    }

    pub fn split_ratio(mut self, ratio: f32) -> Self {
        self.split_ratio = ratio.clamp(0.1, 0.9);
        self
    }
}

impl View for SplitPane {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.orientation == Orientation::Horizontal {
            let first_w = rect.width * self.split_ratio;
            let first_rect = Rect {
                x: rect.x,
                y: rect.y,
                width: first_w,
                height: rect.height,
            };
            let second_rect = Rect {
                x: rect.x + first_w,
                y: rect.y,
                width: rect.width - first_w,
                height: rect.height,
            };

            // Divider
            let divider_x = rect.x + first_w;
            renderer.draw_line(
                divider_x,
                rect.y,
                divider_x,
                rect.y + rect.height,
                [0.3, 0.4, 0.6, 1.0],
                2.0,
            );

            self.first.render(renderer, first_rect);
            self.second.render(renderer, second_rect);
        } else {
            let first_h = rect.height * self.split_ratio;
            let first_rect = Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: first_h,
            };
            let second_rect = Rect {
                x: rect.x,
                y: rect.y + first_h,
                width: rect.width,
                height: rect.height - first_h,
            };

            // Divider
            let divider_y = rect.y + first_h;
            renderer.draw_line(
                rect.x,
                divider_y,
                rect.x + rect.width,
                divider_y,
                [0.3, 0.4, 0.6, 1.0],
                2.0,
            );

            self.first.render(renderer, first_rect);
            self.second.render(renderer, second_rect);
        }
    }
}

impl LayoutView for SplitPane {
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

/// WorkspaceTabs provides tabbed interface for workspace panels.
pub struct WorkspaceTabs {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active_tab: Option<usize>,
}

pub struct Tab {
    pub label: String,
    pub content: AnyView,
}

impl Default for WorkspaceTabs {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceTabs {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    pub fn tab(mut self, label: impl Into<String>, content: impl View + Clone + 'static) -> Self {
        self.tabs.push(Tab {
            label: label.into(),
            content: content.erase(),
        });
        self
    }

    pub fn active(mut self, index: usize) -> Self {
        self.active_tab = Some(index.min(self.tabs.len().saturating_sub(1)));
        self
    }
}

impl View for WorkspaceTabs {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.tabs.is_empty() {
            return;
        }

        let tab_height = 32.0;
        let tab_width = rect.width / self.tabs.len() as f32;

        for (i, tab) in self.tabs.iter().enumerate() {
            let is_active = self.active_tab == Some(i);
            let tab_rect = Rect {
                x: rect.x + i as f32 * tab_width,
                y: rect.y,
                width: tab_width,
                height: tab_height,
            };

            let bg = if is_active {
                [0.1, 0.2, 0.3, 1.0]
            } else {
                theme::input_bg()
            };
            renderer.fill_rounded_rect(tab_rect, 4.0, bg);

            let color = if is_active {
                theme::text()
            } else {
                theme::text_muted()
            };
            renderer.draw_text_raw(&tab.label, tab_rect.x + 8.0, tab_rect.y + 10.0, 13.0, color);

            if is_active {
                renderer.stroke_rect(tab_rect, theme::accent(), 1.0);
            }
        }

        // Render active tab content
        if let Some(active_idx) = self.active_tab
            && let Some(tab) = self.tabs.get(active_idx)
        {
            let content_rect = Rect {
                x: rect.x,
                y: rect.y + tab_height,
                width: rect.width,
                height: rect.height - tab_height,
            };
            tab.content.render(renderer, content_rect);
        }
    }
}

impl LayoutView for WorkspaceTabs {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let width = (self.tabs.len() as f32 * 120.0).max(200.0);
        Size {
            width,
            height: 200.0,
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
