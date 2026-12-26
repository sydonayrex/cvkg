//! Pure `cvkg_core::docking::Node` to `Rect` solver for split, tabbed, and floating panes.
//!
//! Geometry is derived solely from the persisted layout tree, outer bounds, and
//! user-adjusted ratios so rendering and hit-testing share one source of truth.
//! Tab groups reserve their full bounds; the renderer draws the 32px tab header
//! inside that rect and clips the active body below it.

use std::collections::HashMap;

use cvkg_core::{
    Rect,
    docking::{Axis, Floating, Node, Panel, Split, Tabs},
};

/// Resolved geometry for one active panel or tab group.
#[derive(Clone, Debug, PartialEq)]
pub struct DockRect {
    /// Host-owned panel id whose body should be drawn in `rect`.
    pub id: String,
    /// Screen-space rectangle reserved for this dock item.
    pub rect: Rect,
    /// Stable key of the tab group when the node is `Node::Tabs`.
    pub tab_group: Option<String>,
    /// True for floating panels whose geometry comes from `Node::Floating`.
    pub is_floating: bool,
}

/// Collect every panel id in a subtree, sorted and joined by `"|"`.
///
/// Sorting makes the key independent of split order and tab order so a persisted
/// ratio survives reordering or serialization differences.
pub fn collect_subtree_ids(node: &Node, ids: &mut Vec<String>) {
    match node {
        Node::Panel(Panel { id }) | Node::Floating(Floating { panel_id: id, .. }) => {
            ids.push(id.clone());
        }
        Node::Tabs(Tabs { tabs, .. }) => ids.extend(tabs.iter().cloned()),
        Node::Split(Split { first, second, .. }) => {
            collect_subtree_ids(first, ids);
            collect_subtree_ids(second, ids);
        }
    }
}

/// Stable string of sorted panel ids from both subtrees of a split joined by `"|"`.
pub fn split_key(first: &Node, second: &Node) -> String {
    let mut ids = Vec::new();
    collect_subtree_ids(first, &mut ids);
    collect_subtree_ids(second, &mut ids);
    ids.sort();
    ids.dedup();
    ids.join("|")
}

/// Sorted tab ids joined by `"|"`, stable regardless of tab order.
pub fn stable_group_key(tabs: &[String]) -> String {
    let mut ids = tabs.to_vec();
    ids.sort();
    ids.dedup();
    ids.join("|")
}

/// Solve a docking tree into screen-space rectangles.
///
/// - `gutter` is subtracted from the available extent of a `Split` before applying `ratio`.
/// - `min_ratio` clamps the effective ratio to `[min_ratio, 1.0 - min_ratio]`.
/// - `ratios` overrides split ratios by [`split_key`], letting interactive resizing
///   persist without rewriting the layout model.
/// - `Node::Tabs` reserves all of `bounds`; the caller draws the tab header in the
///   top 32px and clips the body below it.
/// - `Node::Floating` clamps its geometry inside `bounds`.
pub fn solve_layout(
    root: &Node,
    bounds: Rect,
    gutter: f32,
    min_ratio: f32,
    ratios: &HashMap<String, f32>,
) -> Vec<DockRect> {
    let mut out = Vec::new();
    solve_node(root, bounds, gutter, min_ratio, ratios, &mut out);
    out
}

fn solve_node(
    node: &Node,
    bounds: Rect,
    gutter: f32,
    min_ratio: f32,
    ratios: &HashMap<String, f32>,
    out: &mut Vec<DockRect>,
) {
    match node {
        Node::Panel(Panel { id }) => out.push(DockRect {
            id: id.clone(),
            rect: bounds,
            tab_group: None,
            is_floating: false,
        }),
        Node::Tabs(Tabs { tabs, active }) => {
            if let Some(id) = tabs.get(*active) {
                out.push(DockRect {
                    id: id.clone(),
                    rect: bounds,
                    tab_group: Some(stable_group_key(tabs)),
                    is_floating: false,
                });
            }
        }
        Node::Floating(Floating {
            panel_id,
            x,
            y,
            width,
            height,
        }) => {
            let w = width.max(0.0).min(bounds.width);
            let h = height.max(0.0).min(bounds.height);
            let cx = x.clamp(bounds.x, bounds.x + (bounds.width - w).max(0.0));
            let cy = y.clamp(bounds.y, bounds.y + (bounds.height - h).max(0.0));
            out.push(DockRect {
                id: panel_id.clone(),
                rect: Rect::new(cx, cy, w, h),
                tab_group: None,
                is_floating: true,
            });
        }
        Node::Split(Split {
            axis,
            ratio,
            first,
            second,
        }) => {
            let key = split_key(first, second);
            let lo = min_ratio.clamp(0.0, 0.5);
            let hi = (1.0 - min_ratio).clamp(0.5, 1.0);
            let effective = ratios
                .get(&key)
                .copied()
                .unwrap_or(*ratio)
                .clamp(lo, hi);
            let (first_bounds, second_bounds) = match axis {
                Axis::Horizontal => {
                    let avail = (bounds.width - gutter).max(0.0);
                    let first_w = avail * effective;
                    (
                        Rect::new(bounds.x, bounds.y, first_w, bounds.height),
                        Rect::new(
                            bounds.x + first_w + gutter,
                            bounds.y,
                            (avail - first_w).max(0.0),
                            bounds.height,
                        ),
                    )
                }
                Axis::Vertical => {
                    let avail = (bounds.height - gutter).max(0.0);
                    let first_h = avail * effective;
                    (
                        Rect::new(bounds.x, bounds.y, bounds.width, first_h),
                        Rect::new(
                            bounds.x,
                            bounds.y + first_h + gutter,
                            bounds.width,
                            (avail - first_h).max(0.0),
                        ),
                    )
                }
            };
            solve_node(first, first_bounds, gutter, min_ratio, ratios, out);
            solve_node(second, second_bounds, gutter, min_ratio, ratios, out);
        }
    }
}
