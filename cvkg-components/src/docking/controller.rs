//! Docking interaction state and pointer handlers for split resizing, tab clicks, and panel dragging.
//!
//! State is keyed by `workspace_id` inside `cvkg_core::load_system_state` so a
//! workspace survives re-renders without owning mutable state inside its `View`.

use std::collections::HashMap;

use cvkg_core::{
    Event, Rect,
    docking::{Axis, Layout, Node},
    load_system_state, update_system_state,
};

use crate::docking::layout_solver::{solve_layout, split_key, stable_group_key};

/// Width of the draggable split divider strip in logical pixels.
pub const DOCK_GUTTER: f32 = 6.0;
/// Height of the tab header strip in logical pixels (matches `WorkspaceTabs`).
pub const DOCK_TAB_HEIGHT: f32 = 32.0;
/// Height of the floating panel titlebar strip in logical pixels.
pub const DOCK_TITLEBAR_HEIGHT: f32 = 24.0;
/// Base hash for docking state storage in `AppState::component_states`.
pub const DOCK_STATE_BASE: u64 = 0x1D0C_0000;

/// Stable system-state hash for one docking workspace.
pub fn dock_state_hash(workspace_id: u64) -> u64 {
    DOCK_STATE_BASE ^ workspace_id.wrapping_mul(0x9E37_79B9)
}

/// Active pointer interaction in a docking workspace.
#[derive(Clone, Debug, PartialEq)]
pub enum DockDrag {
    /// Resizing a split along `axis` identified by `split_key`.
    SplitResize { key: String, axis: Axis },
    /// Clicking the tab at `index` within tab group `group`.
    TabClick { group: String, index: usize },
    /// Moving a floating panel by dragging its titlebar.
    PanelDrag { id: String, offset: [f32; 2] },
}

/// Persisted and in-flight docking interaction state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DockState {
    /// User-adjusted split ratios keyed by [`split_key`].
    pub ratios: HashMap<String, f32>,
    /// Selected tab index keyed by [`stable_group_key`].
    pub active_tabs: HashMap<String, usize>,
    /// User-moved floating panel rectangles keyed by panel id.
    pub floating_rects: HashMap<String, Rect>,
    /// Currently active pointer drag, if any.
    pub drag: Option<DockDrag>,
}

impl DockState {
    /// Get a stored split ratio, falling back to the layout's own ratio.
    pub fn ratio_or(&self, key: &str, default: f32) -> f32 {
        self.ratios.get(key).copied().unwrap_or(default)
    }

    /// Get a stored active tab index, falling back to the layout's active index.
    pub fn active_tab_or(&self, key: &str, default: usize) -> usize {
        self.active_tabs.get(key).copied().unwrap_or(default)
    }
}

/// Load a workspace's dock state from global system state.
pub fn load_dock_state(workspace_id: u64) -> DockState {
    let state = load_system_state();
    state
        .component_states
        .get(&dock_state_hash(workspace_id))
        .and_then(|any| any.downcast_ref::<DockState>())
        .cloned()
        .unwrap_or_default()
}

/// Persist a workspace's dock state into global system state.
pub fn save_dock_state(workspace_id: u64, state: DockState) {
    let hash = dock_state_hash(workspace_id);
    update_system_state(|current| {
        let mut next = current.clone();
        next.component_states
            .insert(hash, std::sync::Arc::new(state));
        next
    });
}

/// Apply one dock pointer event, returning true when `state` changed.
///
/// The `layout` and `bounds` are solved on demand so hit-testing follows the
/// same geometry as rendering: 6px divider strips, 32px tab headers, and 24px
/// floating titlebars. `floating_rects` in `state` overrides the layout's
/// floating geometry while dragging.
pub fn handle_dock_event(
    workspace_id: u64,
    layout: &Layout,
    bounds: Rect,
    state: &mut DockState,
    event: &Event,
) -> bool {
    match event {
        Event::PointerDown { x, y, button, .. } => {
            if *button != 0 || !point_in_rect(*x, *y, bounds) {
                return false;
            }
            if let Some((key, axis, divider_rect)) = find_divider(&layout.root, bounds, state) {
                if point_in_rect(*x, *y, divider_rect) {
                    state.drag = Some(DockDrag::SplitResize { key, axis });
                    return true;
                }
            }
            if let Some((group, tab_count, header_rect)) =
                find_tab_header(&layout.root, bounds, state)
            {
                if point_in_rect(*x, *y, header_rect) {
                    let cell_width = header_rect.width / tab_count.max(1) as f32;
                    let clicked = (((*x - header_rect.x) / cell_width.max(1.0)) as usize)
                        .min(tab_count.saturating_sub(1));
                    state.active_tabs.insert(group.clone(), clicked);
                    state.drag = Some(DockDrag::TabClick {
                        group,
                        index: clicked,
                    });
                    return true;
                }
            }
            if let Some((id, rect)) = find_floating(&layout.root, bounds, state) {
                if *x >= rect.x
                    && *x <= rect.x + rect.width
                    && *y >= rect.y
                    && *y <= rect.y + DOCK_TITLEBAR_HEIGHT
                {
                    state.drag = Some(DockDrag::PanelDrag {
                        id,
                        offset: [*x - rect.x, *y - rect.y],
                    });
                    return true;
                }
            }
            false
        }
        Event::PointerMove { x, y, .. } => match state.drag.clone() {
            Some(DockDrag::SplitResize { key, axis }) => {
                let total = match axis {
                    Axis::Horizontal => bounds.width - DOCK_GUTTER,
                    Axis::Vertical => bounds.height - DOCK_GUTTER,
                };
                if total <= 0.0 {
                    return false;
                }
                let raw = match axis {
                    Axis::Horizontal => (*x - bounds.x) / total,
                    Axis::Vertical => (*y - bounds.y) / total,
                };
                let ratio = raw.clamp(0.1, 0.9);
                let changed = state.ratios.get(&key).copied() != Some(ratio);
                state.ratios.insert(key, ratio);
                changed
            }
            Some(DockDrag::PanelDrag { id, offset }) => {
                let base = state
                    .floating_rects
                    .get(&id)
                    .copied()
                    .or_else(|| find_floating(&layout.root, bounds, state).map(|(_, r)| r));
                let Some(base) = base else { return false };
                let w = base.width.min(bounds.width);
                let h = base.height.min(bounds.height);
                let nx = (*x - offset[0]).clamp(bounds.x, bounds.x + (bounds.width - w).max(0.0));
                let ny = (*y - offset[1]).clamp(bounds.y, bounds.y + (bounds.height - h).max(0.0));
                let next = Rect::new(nx, ny, w, h);
                let changed = state.floating_rects.get(&id).copied() != Some(next);
                state.floating_rects.insert(id, next);
                changed
            }
            _ => false,
        },
        Event::PointerUp { .. } => {
            if state.drag.take().is_some() {
                save_dock_state(workspace_id, state.clone());
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

fn point_in_rect(x: f32, y: f32, rect: Rect) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

fn find_divider(node: &Node, bounds: Rect, state: &DockState) -> Option<(String, Axis, Rect)> {
    match node {
        Node::Split(split) => {
            let key = split_key(&split.first, &split.second);
            let effective = state
                .ratios
                .get(&key)
                .copied()
                .unwrap_or(split.ratio)
                .clamp(0.1, 0.9);
            let divider = match split.axis {
                Axis::Horizontal => {
                    let x = bounds.x + (bounds.width - DOCK_GUTTER).max(0.0) * effective;
                    Rect::new(x, bounds.y, DOCK_GUTTER, bounds.height)
                }
                Axis::Vertical => {
                    let y = bounds.y + (bounds.height - DOCK_GUTTER).max(0.0) * effective;
                    Rect::new(bounds.x, y, bounds.width, DOCK_GUTTER)
                }
            };
            if let Some(found) = find_divider(&split.first, bounds, state) {
                return Some(found);
            }
            if let Some(found) = find_divider(&split.second, bounds, state) {
                return Some(found);
            }
            Some((key, split.axis, divider))
        }
        _ => None,
    }
}

/// Find the first tab header and return `(group_key, tab_count, header_rect)`.
fn find_tab_header(node: &Node, bounds: Rect, state: &DockState) -> Option<(String, usize, Rect)> {
    match node {
        Node::Tabs(tabs) => {
            let group = stable_group_key(&tabs.tabs);
            let header = Rect::new(bounds.x, bounds.y, bounds.width, DOCK_TAB_HEIGHT);
            Some((group, tabs.tabs.len(), header))
        }
        Node::Split(split) => {
            let key = split_key(&split.first, &split.second);
            let effective = state
                .ratios
                .get(&key)
                .copied()
                .unwrap_or(split.ratio)
                .clamp(0.1, 0.9);
            let (first_bounds, second_bounds) = match split.axis {
                Axis::Horizontal => {
                    let first_w = (bounds.width - DOCK_GUTTER).max(0.0) * effective;
                    (
                        Rect::new(bounds.x, bounds.y, first_w, bounds.height),
                        Rect::new(
                            bounds.x + first_w + DOCK_GUTTER,
                            bounds.y,
                            (bounds.width - DOCK_GUTTER - first_w).max(0.0),
                            bounds.height,
                        ),
                    )
                }
                Axis::Vertical => {
                    let first_h = (bounds.height - DOCK_GUTTER).max(0.0) * effective;
                    (
                        Rect::new(bounds.x, bounds.y, bounds.width, first_h),
                        Rect::new(
                            bounds.x,
                            bounds.y + first_h + DOCK_GUTTER,
                            bounds.width,
                            (bounds.height - DOCK_GUTTER - first_h).max(0.0),
                        ),
                    )
                }
            };
            find_tab_header(&split.first, first_bounds, state)
                .or_else(|| find_tab_header(&split.second, second_bounds, state))
        }
        _ => None,
    }
}

fn find_floating(node: &Node, bounds: Rect, state: &DockState) -> Option<(String, Rect)> {
    match node {
        Node::Floating(f) => {
            let rect = state
                .floating_rects
                .get(&f.panel_id)
                .copied()
                .unwrap_or_else(|| {
                    let w = f.width.max(0.0).min(bounds.width);
                    let h = f.height.max(0.0).min(bounds.height);
                    Rect::new(
                        f.x.clamp(bounds.x, bounds.x + (bounds.width - w).max(0.0)),
                        f.y.clamp(bounds.y, bounds.y + (bounds.height - h).max(0.0)),
                        w,
                        h,
                    )
                });
            Some((f.panel_id.clone(), rect))
        }
        Node::Split(split) => {
            let key = split_key(&split.first, &split.second);
            let effective = state
                .ratios
                .get(&key)
                .copied()
                .unwrap_or(split.ratio)
                .clamp(0.1, 0.9);
            let (first_bounds, second_bounds) = match split.axis {
                Axis::Horizontal => {
                    let first_w = (bounds.width - DOCK_GUTTER).max(0.0) * effective;
                    (
                        Rect::new(bounds.x, bounds.y, first_w, bounds.height),
                        Rect::new(
                            bounds.x + first_w + DOCK_GUTTER,
                            bounds.y,
                            (bounds.width - DOCK_GUTTER - first_w).max(0.0),
                            bounds.height,
                        ),
                    )
                }
                Axis::Vertical => {
                    let first_h = (bounds.height - DOCK_GUTTER).max(0.0) * effective;
                    (
                        Rect::new(bounds.x, bounds.y, bounds.width, first_h),
                        Rect::new(
                            bounds.x,
                            bounds.y + first_h + DOCK_GUTTER,
                            bounds.width,
                            (bounds.height - DOCK_GUTTER - first_h).max(0.0),
                        ),
                    )
                }
            };
            find_floating(&split.first, first_bounds, state)
                .or_else(|| find_floating(&split.second, second_bounds, state))
        }
        _ => None,
    }
}

/// Return the solved rectangles for `layout` using persisted state overrides.
pub fn effective_layout(
    layout: &Layout,
    bounds: Rect,
    state: &DockState,
) -> Vec<crate::docking::layout_solver::DockRect> {
    solve_layout(&layout.root, bounds, DOCK_GUTTER, 0.1, &state.ratios)
}
