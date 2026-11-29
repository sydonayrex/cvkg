//! A small, geometry-aware accessibility tree shared by the canvas input layer
//! and the offscreen DOM bridge (P1-5 continuation).
//!
//! The web demo used to describe hit testing with a fixed three-element
//! [`Region`](../web_input/struct.Region.html) table. This module replaces that
//! idea with an ordered tree of labelled nodes that carry canvas-space
//! geometry. It is deliberately **small and hand-authored**: the nodes mirror
//! the handful of panels the demo paints, not a real scene graph, and nothing
//! here derives nodes from CVKG draw calls. It is however a genuine tree —
//! nodes have parents, document order, focusability and text values, hit
//! testing picks the deepest matching node, and focus traversal is
//! deterministic.
//!
//! The type is pure Rust (no `web-sys`) so it is also available to the host
//! test suite. All operations are fallible-by-value: lookups and mutations
//! return `Option`/`bool` instead of panicking on unknown ids.

/// Stable id of a node in the tree. `0` is reserved as "no node".
pub type NodeId = u64;

/// Sentinel returned by operations that do not resolve to a node.
pub const NO_NODE: NodeId = 0;

/// Accessible role of a node, mirroring a standard ARIA `role` token.
///
/// Keeping the set closed means every node has a well-formed role string; the
/// demo's DOM bridge can pass [`Role::as_str`] straight to `setAttribute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A containment node (a panel or the canvas root).
    Group,
    /// A page/system title.
    Heading,
    /// An editable text field (the demo's search box).
    Textbox,
    /// An activatable control.
    Button,
    /// A block of static text.
    Paragraph,
    /// A node with no more specific role.
    Generic,
}

impl Role {
    /// The ARIA role token used by the DOM bridge and browser tests.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Group => "group",
            Self::Heading => "heading",
            Self::Textbox => "textbox",
            Self::Button => "button",
            Self::Paragraph => "paragraph",
            Self::Generic => "generic",
        }
    }
}

/// An axis-aligned rectangle in canvas-local pixels: `x`, `y`, width, height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left edge in canvas pixels.
    pub x: f32,
    /// Top edge in canvas pixels.
    pub y: f32,
    /// Width in canvas pixels.
    pub width: f32,
    /// Height in canvas pixels.
    pub height: f32,
}

impl Rect {
    /// Construct a rectangle from its top-left corner and size.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Whether the point `(x, y)` lies on or inside this rectangle.
    ///
    /// Both edges are inclusive so points on panel borders still hit.
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    /// Non-negative area, used to break ties between equally deep hit targets.
    pub fn area(self) -> f32 {
        (self.width * self.height).max(0.0)
    }
}

/// One node of the accessibility tree.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeNode {
    /// Stable id; unique within a tree.
    pub id: NodeId,
    /// Parent id, or `None` for a root node.
    pub parent: Option<NodeId>,
    /// ARIA role of the node.
    pub role: Role,
    /// Human-readable accessible name.
    pub label: String,
    /// Canvas-space geometry used for hit testing and DOM mirroring.
    pub rect: Rect,
    /// Whether the node participates in keyboard focus traversal.
    pub focusable: bool,
    /// Optional current text value (used by the search field).
    pub value: Option<String>,
}

impl TreeNode {
    /// Construct a node without a text value.
    pub fn new(
        id: NodeId,
        parent: Option<NodeId>,
        role: Role,
        label: impl Into<String>,
        rect: Rect,
        focusable: bool,
    ) -> Self {
        Self {
            id,
            parent,
            role,
            label: label.into(),
            rect,
            focusable,
            value: None,
        }
    }

    /// Attach a text value to a node built with [`TreeNode::new`].
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }
}

// Ids used by the small demo tree. They sit in their own range so they never
// collide with the two example bridge nodes (1, 2), the old region buttons
// (11..=13), or the VDom mirror (1000+).
/// Root node covering the whole 800×600 canvas.
pub const ROOT_ID: NodeId = 100;
/// Canvas title node.
pub const HEADING_ID: NodeId = 101;
/// Left sidebar panel (region index 0).
pub const SIDEBAR_ID: NodeId = 102;
/// A focusable filter button inside the sidebar.
pub const TECH_FILTER_ID: NodeId = 103;
/// A second focusable filter button inside the sidebar.
pub const COMPONENTS_FILTER_ID: NodeId = 104;
/// Top search panel (region index 1).
pub const SEARCH_PANEL_ID: NodeId = 110;
/// Editable search field nested in the search panel.
pub const SEARCH_FIELD_ID: NodeId = 111;
/// Right detail panel (region index 2).
pub const DETAIL_PANEL_ID: NodeId = 120;
/// An action button nested in the detail panel.
pub const OPEN_DETAILS_ID: NodeId = 121;

/// Top-level region ids, in the order used by the legacy `focused_region`
/// snapshot field: sidebar, search panel, detail panel.
pub const REGION_IDS: [NodeId; 3] = [SIDEBAR_ID, SEARCH_PANEL_ID, DETAIL_PANEL_ID];

/// Maximum number of parent hops followed by ancestor walks.
///
/// Bounding the walk keeps [`A11yTree::depth_of`] and
/// [`A11yTree::region_index`] safe even if a caller builds a malformed tree.
const MAX_DEPTH: usize = 64;

/// An ordered accessibility tree.
///
/// Nodes are stored in document (tree) order: updating an existing id keeps
/// its position, and new nodes are appended. That order is the single source
/// of truth for Tab/Shift+Tab traversal, so focus movement is deterministic
/// and independent of `HashMap` iteration.
#[derive(Debug, Default, Clone)]
pub struct A11yTree {
    nodes: Vec<TreeNode>,
    focused: Option<NodeId>,
}

impl A11yTree {
    /// Create an empty tree.
    ///
    /// Const so it can seed a `thread_local!` without runtime allocation.
    pub const fn new() -> Self {
        Self {
            nodes: Vec::new(),
            focused: None,
        }
    }

    /// Number of nodes in the tree.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the tree has no nodes.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// All nodes in document order.
    pub fn nodes(&self) -> impl Iterator<Item = &TreeNode> {
        self.nodes.iter()
    }

    /// Look up a node by id.
    pub fn get(&self, id: NodeId) -> Option<&TreeNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    /// Insert or replace a node.
    ///
    /// Updating an existing id keeps its document position. Unknown parents,
    /// self-parents and cycles are treated as `None` so the tree can never
    /// become malformed through this API.
    pub fn upsert(&mut self, node: TreeNode) {
        let safe_parent = node
            .parent
            .filter(|parent| *parent != node.id && !self.would_cycle(node.id, *parent));
        let node = TreeNode {
            parent: safe_parent,
            ..node
        };
        let (id, focusable) = (node.id, node.focusable);
        if let Some(existing) = self.nodes.iter_mut().find(|n| n.id == id) {
            *existing = node;
        } else {
            self.nodes.push(node);
        }
        if self.focused == Some(id) && !focusable {
            // A focused node that becomes non-focusable should not keep a
            // stale focus id hanging around.
            self.focused = None;
        }
    }

    /// Remove a node, reparenting its direct children to its own parent.
    ///
    /// Returns the removed node, or `None` if the id was unknown. Clearing
    /// focus when the focused node is removed keeps traversal consistent.
    pub fn remove(&mut self, id: NodeId) -> Option<TreeNode> {
        let index = self.nodes.iter().position(|node| node.id == id)?;
        let removed = self.nodes.remove(index);
        for node in &mut self.nodes {
            if node.parent == Some(id) {
                node.parent = removed.parent;
            }
        }
        if self.focused == Some(id) {
            self.focused = None;
        }
        Some(removed)
    }

    /// Number of ancestors of `id`, capped at [`MAX_DEPTH`].
    pub fn depth_of(&self, id: NodeId) -> usize {
        let mut current = id;
        let mut depth = 0;
        while depth < MAX_DEPTH {
            match self.get(current).and_then(|node| node.parent) {
                Some(parent) if parent != current => {
                    current = parent;
                    depth += 1;
                }
                _ => break,
            }
        }
        depth
    }

    /// Whether `id` exists and is focusable.
    pub fn is_focusable(&self, id: NodeId) -> bool {
        self.get(id).is_some_and(|node| node.focusable)
    }

    /// Focusable node ids in deterministic document order.
    pub fn focusable_ids(&self) -> Vec<NodeId> {
        self.nodes
            .iter()
            .filter(|node| node.focusable)
            .map(|node| node.id)
            .collect()
    }

    /// Id of the currently focused node, if any.
    pub fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    /// Set focus, returning `true` when the id exists and is focusable.
    ///
    /// `None` clears focus. Focus is never moved to an unknown or
    /// non-focusable node, so callers can use the return value to decide
    /// whether to announce a change.
    pub fn set_focus(&mut self, id: Option<NodeId>) -> bool {
        match id {
            Some(id) if self.is_focusable(id) => {
                self.focused = Some(id);
                true
            }
            Some(_) => false,
            None => {
                self.focused = None;
                true
            }
        }
    }

    /// Resolve a pointer target to the nearest focusable node at or above it.
    ///
    /// Non-focusable decorations (the root and heading) defer to a focusable
    /// ancestor; returns `None` when there is none.
    pub fn focus_target(&self, id: NodeId) -> Option<NodeId> {
        let mut current = id;
        for _ in 0..MAX_DEPTH {
            if self.is_focusable(current) {
                return Some(current);
            }
            current = self.get(current)?.parent?;
        }
        None
    }

    /// Move focus to the next focusable node in document order, wrapping.
    ///
    /// Returns the newly focused id, or `None` if the tree has no focusable
    /// nodes. When nothing is focused, traversal starts at the first node.
    pub fn focus_next(&mut self) -> Option<NodeId> {
        self.step_focus(1)
    }

    /// Move focus to the previous focusable node in document order, wrapping.
    ///
    /// Returns the newly focused id, or `None` if the tree has no focusable
    /// nodes. When nothing is focused, traversal starts at the last node.
    pub fn focus_prev(&mut self) -> Option<NodeId> {
        self.step_focus(-1)
    }

    fn step_focus(&mut self, delta: isize) -> Option<NodeId> {
        let order = self.focusable_ids();
        if order.is_empty() {
            self.focused = None;
            return None;
        }
        let current = self
            .focused
            .and_then(|id| order.iter().position(|candidate| *candidate == id));
        let next = match current {
            Some(index) => {
                let len = order.len() as isize;
                (index as isize + delta).rem_euclid(len) as usize
            }
            None if delta > 0 => 0,
            None => order.len() - 1,
        };
        let id = order[next];
        self.focused = Some(id);
        Some(id)
    }

    /// Deepest node containing `(x, y)`.
    ///
    /// Containment is inclusive on all edges. Nodes at the same depth are
    /// ranked by smaller area (more specific geometry), then by document
    /// order, so the result is stable and does not depend on hash iteration.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<NodeId> {
        let mut best: Option<(usize, usize, f32)> = None; // (index, depth, area)
        for (index, node) in self.nodes.iter().enumerate() {
            if !node.rect.contains(x, y) {
                continue;
            }
            let candidate = (index, self.depth_of(node.id), node.rect.area());
            let better = match best {
                None => true,
                Some((_, best_depth, best_area)) => {
                    candidate.1 > best_depth
                        || (candidate.1 == best_depth && candidate.2 < best_area)
                }
            };
            if better {
                best = Some(candidate);
            }
        }
        best.map(|(index, _, _)| self.nodes[index].id)
    }

    /// Update the text value of a node, returning `false` for unknown ids.
    pub fn set_value(&mut self, id: NodeId, value: Option<String>) -> bool {
        match self.nodes.iter_mut().find(|node| node.id == id) {
            Some(node) => {
                node.value = value;
                true
            }
            None => false,
        }
    }

    /// Index of the top-level demo region (0 sidebar, 1 search, 2 detail)
    /// containing `id`, or `None` when the node is outside those subtrees.
    pub fn region_index(&self, id: NodeId) -> Option<usize> {
        let mut current = id;
        for _ in 0..MAX_DEPTH {
            if let Some(index) = REGION_IDS.iter().position(|region| *region == current) {
                return Some(index);
            }
            current = self.get(current)?.parent?;
        }
        None
    }

    /// True when `parent` is `id` or one of its descendants, which would make
    /// `upsert` introduce a cycle.
    fn would_cycle(&self, id: NodeId, parent: NodeId) -> bool {
        let mut current = parent;
        for _ in 0..MAX_DEPTH {
            if current == id {
                return true;
            }
            match self.get(current).and_then(|node| node.parent) {
                Some(next) if next != current => current = next,
                _ => return false,
            }
        }
        false
    }
}

/// Build the demo's small tree from the current search text.
///
/// The geometry matches the panels painted by `web_render::draw_demo_frame`,
/// with the textbox nested inside the search panel so hit testing has a
/// genuinely deeper target to resolve.
pub fn demo_tree(text: &str) -> A11yTree {
    let mut tree = A11yTree::new();
    tree.upsert(TreeNode::new(
        ROOT_ID,
        None,
        Role::Group,
        "Explorer",
        Rect::new(0.0, 0.0, 800.0, 600.0),
        false,
    ));
    tree.upsert(TreeNode::new(
        HEADING_ID,
        Some(ROOT_ID),
        Role::Heading,
        "ADELE design systems explorer",
        Rect::new(24.0, 0.0, 752.0, 24.0),
        false,
    ));
    tree.upsert(TreeNode::new(
        SIDEBAR_ID,
        Some(ROOT_ID),
        Role::Group,
        "Sidebar",
        Rect::new(24.0, 24.0, 220.0, 552.0),
        true,
    ));
    tree.upsert(TreeNode::new(
        TECH_FILTER_ID,
        Some(SIDEBAR_ID),
        Role::Button,
        "Technology filter",
        Rect::new(35.0, 150.0, 180.0, 24.0),
        true,
    ));
    tree.upsert(TreeNode::new(
        COMPONENTS_FILTER_ID,
        Some(SIDEBAR_ID),
        Role::Button,
        "Components filter",
        Rect::new(35.0, 300.0, 180.0, 24.0),
        true,
    ));
    tree.upsert(TreeNode::new(
        SEARCH_PANEL_ID,
        Some(ROOT_ID),
        Role::Group,
        "Search panel",
        Rect::new(268.0, 24.0, 508.0, 150.0),
        true,
    ));
    tree.upsert(
        TreeNode::new(
            SEARCH_FIELD_ID,
            Some(SEARCH_PANEL_ID),
            Role::Textbox,
            "Search field",
            Rect::new(288.0, 60.0, 320.0, 100.0),
            true,
        )
        .with_value(text),
    );
    tree.upsert(TreeNode::new(
        DETAIL_PANEL_ID,
        Some(ROOT_ID),
        Role::Group,
        "Detail panel",
        Rect::new(268.0, 190.0, 508.0, 150.0),
        true,
    ));
    tree.upsert(TreeNode::new(
        OPEN_DETAILS_ID,
        Some(DETAIL_PANEL_ID),
        Role::Button,
        "Open details",
        Rect::new(288.0, 224.0, 240.0, 24.0),
        true,
    ));
    tree
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_tree_has_nine_nodes_in_tree_order() {
        let tree = demo_tree("");
        assert_eq!(tree.len(), 9);
        assert_eq!(tree.get(ROOT_ID).map(|node| node.role), Some(Role::Group));
        assert_eq!(
            tree.focusable_ids(),
            vec![
                SIDEBAR_ID,
                TECH_FILTER_ID,
                COMPONENTS_FILTER_ID,
                SEARCH_PANEL_ID,
                SEARCH_FIELD_ID,
                DETAIL_PANEL_ID,
                OPEN_DETAILS_ID,
            ]
        );
    }

    #[test]
    fn hit_test_prefers_the_deepest_specific_node() {
        let tree = demo_tree("");
        assert_eq!(tree.hit_test(100.0, 100.0), Some(SIDEBAR_ID));
        assert_eq!(tree.hit_test(100.0, 160.0), Some(TECH_FILTER_ID));
        assert_eq!(tree.hit_test(400.0, 100.0), Some(SEARCH_FIELD_ID));
        assert_eq!(tree.hit_test(400.0, 165.0), Some(SEARCH_PANEL_ID));
        assert_eq!(tree.hit_test(400.0, 250.0), Some(DETAIL_PANEL_ID));
        assert_eq!(tree.hit_test(400.0, 236.0), Some(OPEN_DETAILS_ID));
        // Outside every panel the root still matches.
        assert_eq!(tree.hit_test(790.0, 590.0), Some(ROOT_ID));
        assert_eq!(tree.hit_test(-10.0, -10.0), None);
    }

    #[test]
    fn focus_traversal_wraps_and_reverses() {
        let mut tree = demo_tree("");
        assert_eq!(tree.focus_next(), Some(SIDEBAR_ID));
        assert_eq!(tree.focus_prev(), Some(OPEN_DETAILS_ID));
        assert!(tree.set_focus(Some(SEARCH_FIELD_ID)));
        assert_eq!(tree.focus_next(), Some(DETAIL_PANEL_ID));
        assert_eq!(tree.focus_prev(), Some(SEARCH_FIELD_ID));
    }

    #[test]
    fn focus_rejects_unknown_and_non_focusable_nodes() {
        let mut tree = demo_tree("");
        assert!(!tree.set_focus(Some(9999)));
        assert!(!tree.set_focus(Some(ROOT_ID)));
        assert_eq!(tree.focused(), None);
        assert_eq!(tree.focus_target(SEARCH_FIELD_ID), Some(SEARCH_FIELD_ID));
        assert_eq!(tree.focus_target(HEADING_ID), None);
    }

    #[test]
    fn upsert_remove_and_region_index_stay_consistent() {
        let mut tree = demo_tree("");
        assert_eq!(tree.region_index(SEARCH_FIELD_ID), Some(1));
        assert_eq!(tree.region_index(TECH_FILTER_ID), Some(0));
        assert_eq!(tree.region_index(OPEN_DETAILS_ID), Some(2));
        assert_eq!(tree.region_index(HEADING_ID), None);
        assert!(tree.set_value(SEARCH_FIELD_ID, Some("hi".to_string())));
        assert_eq!(
            tree.get(SEARCH_FIELD_ID)
                .and_then(|node| node.value.as_deref()),
            Some("hi")
        );
        // Removing a parent reparents its children; a focused child stays
        // focusable even though its region ancestry is gone.
        assert!(tree.set_focus(Some(SEARCH_FIELD_ID)));
        let removed = tree.remove(SEARCH_PANEL_ID);
        assert!(removed.is_some());
        assert_eq!(
            tree.get(SEARCH_FIELD_ID).and_then(|node| node.parent),
            Some(ROOT_ID)
        );
        assert_eq!(tree.focused(), Some(SEARCH_FIELD_ID));
        // Removing the focused node itself does clear focus.
        tree.remove(SEARCH_FIELD_ID);
        assert_eq!(tree.focused(), None);
        // A malformed parent is discarded rather than creating a cycle.
        tree.upsert(TreeNode::new(
            9999,
            Some(9999),
            Role::Button,
            "self parent",
            Rect::new(0.0, 0.0, 1.0, 1.0),
            true,
        ));
        assert_eq!(tree.get(9999).and_then(|node| node.parent), None);
        assert!(!tree.set_value(9998, None));
    }
}
