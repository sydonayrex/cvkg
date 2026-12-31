//! Virtual DOM diffing and reconciliation for CVKG.
//!
//! Computes minimal mutation sequences between view trees for efficient scene updates.
//!
//! # CVKG Agentic Development Guidelines (v1.2)
//!
//! All AI agents contributing to this crate MUST follow ALL seven rules:
//!
//! ── Karpathy Guidelines (1–4) ────────────────────────────────────────────
//! 1. THINK FIRST     -- State assumptions. Surface ambiguity. Push back on complexity.
//! 2. STAY SIMPLE     -- Minimum code. No speculative features. No unasked-for abstractions.
//! 3. BE SURGICAL     -- Touch only what's required. Own your orphans. Don't improve neighbors.
//! 4. VERIFY GOALS    -- Turn tasks into checkable criteria. Loop until they pass. Never commit broken.
//!
//! ── CVKG Extended Protocols (5–7) ────────────────────────────────────────
//! 5. TRIPLE-PASS     -- Read the target, its surrounding context, and its full call graph
//!                      at least THREE TIMES before making any edit or revision.
//! 6. COMMENT ALL     -- Every major pub fn, unsafe block, and non-trivial algorithm in
//!                      every .rs/.ts/.h/.wgsl file MUST have a descriptive doc comment.
//!                      Comments describe WHY and WHAT CONTRACT, not HOW mechanically.
//! 7. MONITOR LOOPS   -- Check every tool call / command for progress every 30 seconds.
//!                      After 3 consecutive identical failures, stop, write BLOCKED.md,
//!                      and move to unblocked work. Never silently accept a broken state.
//!
//! Sources:
//!   Karpathy: https://github.com/multica-ai/andrej-karpathy-skills
//!   CVKG Extended: Section 2 of the CVKG Design Specification

//! Virtual DOM implementation for CVKG

pub mod accesskit_bridge;
pub mod animated;
pub mod diff;
pub mod physics;
pub mod signals;
pub mod vnode;

pub use cvkg_core::KvasirId;
use cvkg_core::Renderer;
use std::collections::HashMap;

// Public re-exports to ensure zero breaking changes for callers
pub use accesskit_bridge::A11yNodeEntry;
pub use diff::VDomPatch;
pub use vnode::{
    AriaProps, DecorativeCmd, EventHandlerMap, LayoutRect, NodeEventHandlerMap, NodeId,
    ResolvedPosition, VNode, WorldSpacePanel, WorldSpaceResolvedPos,
};

/// The root container for the Virtual DOM state.
/// Stable identity of a focused node, used to preserve focus across rebuilds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusSignature {
    pub component_type: String,
    pub aria_role: String,
    pub aria_label: Option<String>,
    /// Optional key assigned by the host for keyed diffing.
    pub key: Option<String>,
}

pub struct VDom {
    /// The root node ID
    pub root: Option<NodeId>,
    /// Flattened map of all nodes currently in the VDOM
    pub nodes: HashMap<NodeId, VNode>,
    /// Parent mapping for O(1) event bubbling
    pub parents: HashMap<NodeId, NodeId>,
    /// Currently focused node for keyboard events
    pub focused_node: std::sync::Mutex<Option<NodeId>>,
    /// Currently captured node for pointer events
    pub captured_node: std::sync::Mutex<Option<NodeId>>,
    /// Currently hovered node for pointer events
    pub hovered_node: std::sync::Mutex<Option<NodeId>>,
    /// Focus traps (modal/popup order stacks); innermost trap confines Tab cycling.
    pub focus_traps: std::sync::Mutex<Vec<Vec<NodeId>>>,
    /// Centralized event handlers for efficient delegation
    pub event_handlers: NodeEventHandlerMap,
}

impl Default for VDom {
    fn default() -> Self {
        Self::new()
    }
}

impl VDom {
    /// Create a new empty VDom.
    pub fn new() -> Self {
        Self {
            root: None,
            nodes: HashMap::new(),
            parents: HashMap::new(),
            focused_node: std::sync::Mutex::new(None),
            captured_node: std::sync::Mutex::new(None),
            hovered_node: std::sync::Mutex::new(None),
            focus_traps: std::sync::Mutex::new(Vec::new()),
            event_handlers: HashMap::new(),
        }
    }

    /// Build a VDom tree from a view by performing a virtual render pass.
    pub fn build<V: cvkg_core::View>(view: &V, rect: cvkg_core::Rect) -> Self {
        let mut renderer = VNodeRenderer::with_viewport(rect);
        view.render(&mut renderer, rect);
        renderer.into_vdom()
    }

    /// Extract WorldSpacePanel subtrees from this VDOM.
    ///
    /// Returns a vector of (panel_id, panel_config, panel_vdom) tuples for each
    /// node that has a `world_space` configuration. The panel_vdom contains
    /// the complete subtree rooted at that node, ready for offscreen rendering.
    pub fn extract_panels(&self) -> Vec<(NodeId, WorldSpacePanel, VDom)> {
        let mut panels = Vec::new();

        // Find all nodes with world_space configuration
        for (node_id, node) in &self.nodes {
            if let Some(panel) = &node.world_space {
                // Build a subtree VDom for this panel
                let panel_vdom = self.build_subtree_vdom(*node_id);
                panels.push((*node_id, panel.clone(), panel_vdom));
            }
        }

        panels
    }

    /// Compute a node's world-space (absolute) rect by composing local
    /// offsets up the parent chain.
    ///
    /// This is the single source of truth for "where is this node on
    /// screen" — no other type stores absolute positions. `VNode.layout`
    /// is local; everything that needs absolute bounds (hit-testing,
    /// AccessKit, scene graph sync, focus/capture rects) MUST call this.
    ///
    /// If the node's ancestor chain passes through a panel with
    /// `world_space: Some(_)`, this method returns `None` and emits
    /// `tracing::warn!` — composition past a `WorldSpacePanel`
    /// requires `world_space_position` instead, since the panel's own
    /// `Transform3D` projects into a different coordinate space. See
    /// `docs/nodal-coordinate-migration.md` Phase 6.
    pub fn world_rect(&self, id: NodeId) -> Option<LayoutRect> {
        let node = self.nodes.get(&id)?;
        let mut x = node.layout.x;
        let mut y = node.layout.y;
        let width = node.layout.width;
        let height = node.layout.height;
        let mut current = id;
        while let Some(&parent_id) = self.parents.get(&current) {
            let parent = self.nodes.get(&parent_id)?;
            if parent.world_space.is_some() {
                tracing::warn!(
                    "VDom::world_rect({:?}) reached WorldSpacePanel ancestor {:?} \
                     — composition is 3D-projected past this point, \
                     returning None. Use VDom::world_space_position() instead.",
                    id,
                    parent_id
                );
                return None;
            }
            x += parent.layout.x;
            y += parent.layout.y;
            current = parent_id;
        }
        Some(LayoutRect {
            x,
            y,
            width,
            height,
        })
    }

    /// Resolve a node's position when it is inside a WorldSpacePanel subtree.
    ///
    /// Returns the local 2D offset within the panel's offscreen-texture space,
    /// combined with the panel's `Transform3D` and `pixels_per_unit` for the
    /// renderer to composite the offscreen quad.
    ///
    /// Returns `None` if the node has no `WorldSpacePanel` ancestor (use
    /// `world_rect` for pure 2D nodes instead).
    pub fn world_space_position(&self, id: NodeId) -> Option<WorldSpaceResolvedPos> {
        let node = self.nodes.get(&id)?;
        let mut x = node.layout.x;
        let mut y = node.layout.y;
        let width = node.layout.width;
        let height = node.layout.height;
        let mut current = id;

        // Check if the node itself is a WorldSpacePanel root.
        if let Some(panel) = &node.world_space {
            return Some(WorldSpaceResolvedPos {
                panel_id: id,
                panel_transform: panel.transform,
                pixels_per_unit: panel.pixels_per_unit,
                world_size: panel.world_size,
                local_offset: (x, y),
                size: (width, height),
            });
        }

        // Walk up the parent chain, accumulating local offsets until we hit
        // a WorldSpacePanel ancestor.
        while let Some(&parent_id) = self.parents.get(&current) {
            let parent = self.nodes.get(&parent_id)?;
            if let Some(panel) = &parent.world_space {
                // Found the panel — compose the local offset within its space.
                return Some(WorldSpaceResolvedPos {
                    panel_id: parent_id,
                    panel_transform: panel.transform,
                    pixels_per_unit: panel.pixels_per_unit,
                    world_size: panel.world_size,
                    local_offset: (x, y),
                    size: (width, height),
                });
            }
            x += parent.layout.x;
            y += parent.layout.y;
            current = parent_id;
        }

        // No WorldSpacePanel ancestor — this node is pure 2D.
        // Caller should use `world_rect` instead.
        None
    }

    /// Resolve a node's position regardless of whether it's in 2D screen
    /// space or inside a WorldSpacePanel subtree.
    ///
    /// This is the single dispatcher that consumers (hit-testing, AccessKit,
    /// scene graph sync) should call instead of re-implementing the
    /// WorldSpacePanel check themselves.
    pub fn resolved_position(&self, id: NodeId) -> Option<ResolvedPosition> {
        if let Some(wsp) = self.world_space_position(id) {
            Some(ResolvedPosition::WorldSpace(wsp))
        } else {
            self.world_rect(id).map(ResolvedPosition::ScreenSpace)
        }
    }

    /// Build a VDom containing only the subtree rooted at `root_id`.
    fn build_subtree_vdom(&self, root_id: NodeId) -> VDom {
        let mut new_vdom = VDom::new();

        // Collect all nodes in the subtree
        let mut subtree_nodes = Vec::new();
        self.collect_subtree_nodes(root_id, &mut subtree_nodes);

        // Copy nodes and parent relationships
        for &node_id in &subtree_nodes {
            if let Some(node) = self.nodes.get(&node_id) {
                new_vdom.nodes.insert(node_id, node.clone());
                if let Some(parent_id) = self.parents.get(&node_id) {
                    // Only insert parent if it's also in the subtree (or is the root)
                    if subtree_nodes.contains(parent_id) || *parent_id == root_id {
                        new_vdom.parents.insert(node_id, *parent_id);
                    }
                }
            }
        }

        new_vdom.root = Some(root_id);

        // Copy event handlers for nodes in subtree
        for &node_id in &subtree_nodes {
            if let Some(handlers) = self.event_handlers.get(&node_id) {
                new_vdom.event_handlers.insert(node_id, handlers.clone());
            }
        }

        new_vdom
    }

    /// Recursively collect all node IDs in the subtree rooted at `node_id`.
    fn collect_subtree_nodes(&self, node_id: NodeId, collected: &mut Vec<NodeId>) {
        collected.push(node_id);
        if let Some(node) = self.nodes.get(&node_id) {
            for child_id in &node.children {
                self.collect_subtree_nodes(*child_id, collected);
            }
        }
    }

    /// Remove a node and its descendants from node/parent/handler maps.
    ///
    /// Used by patch application to avoid leaking detached subtrees and stale
    /// event handlers after structural removals.
    fn remove_subtree(&mut self, node_id: NodeId) {
        let mut stack = vec![node_id];
        while let Some(id) = stack.pop() {
            if let Some(node) = self.nodes.remove(&id) {
                for child_id in node.children {
                    self.parents.remove(&child_id);
                    stack.push(child_id);
                }
            }
            self.parents.remove(&id);
            self.event_handlers.remove(&id);
        }
    }

    /// Returns true when `needle` is `root` or any descendant of `root`.
    fn collect_subtree_nodes_contains(&self, root: NodeId, needle: NodeId) -> bool {
        if root == needle {
            return true;
        }
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if let Some(node) = self.nodes.get(&id) {
                for child in &node.children {
                    if *child == needle {
                        return true;
                    }
                    stack.push(*child);
                }
            }
        }
        false
    }

    /// Apply a set of patches to the host's DOM environment.
    pub fn apply_to_dom(&self, patches: &[VDomPatch]) {
        // This is a bridge to the platform-specific accessibility tree (ShieldWall).
        tracing::debug!("Applying {} patches to host ShieldWall", patches.len());
        for patch in patches {
            match patch {
                VDomPatch::Create(node) => tracing::debug!("ShieldWall: Create node {}", node.id.0),
                VDomPatch::Update { id, .. } => tracing::debug!("ShieldWall: Update node {}", id.0),
                VDomPatch::Remove(id) => tracing::debug!("ShieldWall: Remove node {}", id.0),
                VDomPatch::Replace { id, .. } => {
                    tracing::debug!("ShieldWall: Replace node {}", id.0)
                }
                VDomPatch::Move { id, .. } => tracing::debug!("ShieldWall: Move node {}", id.0),
                VDomPatch::SetRoot(id) => tracing::debug!("ShieldWall: SetRoot {:?}", id),
                VDomPatch::ClearHandlers { id } => {
                    tracing::debug!("ShieldWall: ClearHandlers for node {}", id.0)
                }
            }
        }
    }

    /// Check if the VDOM and a SceneGraph are in perfect synchronization.
    /// Returns Err if corruption is detected, signaling a full rebuild is required.
    pub fn validate_sync(&self, scene: &cvkg_scene::SceneGraph) -> Result<(), String> {
        let _span = tracing::info_span!("vdom_validate_sync").entered();

        // 1. Root parity
        match (self.root, scene.root) {
            (None, None) => return Ok(()),
            (Some(vr), Some(sr)) if vr.0 == sr.0 => {}
            _ => return Err("Root node mismatch".to_string()),
        }

        // 2. Node count parity (approximate check for performance)
        if self.nodes.len() != scene.nodes.len() {
            return Err(format!(
                "Node count mismatch: VDom({}) vs SceneGraph({})",
                self.nodes.len(),
                scene.nodes.len()
            ));
        }

        // 3. Hierarchical Consistency Check (DFS)
        if let Some(root_id) = self.root {
            self.validate_node_sync(root_id, scene)?;
        }

        Ok(())
    }

    fn validate_node_sync(&self, id: NodeId, scene: &cvkg_scene::SceneGraph) -> Result<(), String> {
        let vnode = self
            .nodes
            .get(&id)
            .ok_or_else(|| format!("Node {} missing in VDom", id.0))?;
        let snode = scene
            .nodes
            .get(&cvkg_core::KvasirId(id.0))
            .ok_or_else(|| format!("Node {} missing in SceneGraph", id.0))?;

        // Check child count and IDs
        if vnode.children.len() != snode.children.len() {
            return Err(format!("Child count mismatch for node {}", id.0));
        }

        for (v_child, s_child) in vnode.children.iter().zip(snode.children.iter()) {
            if v_child.0 != s_child.0 {
                return Err(format!(
                    "Child ID mismatch in node {}: {} != {}",
                    id.0, v_child.0, s_child.0
                ));
            }
            self.validate_node_sync(*v_child, scene)?;
        }

        // Check visual bounds (within tolerance). Both VDOM and SceneGraph
        // store LOCAL rects now (`docs/nodal-coordinate-migration.md`
        // Phase 2), so compare like-for-like. Previously this compared
        // VDom's local against SceneGraph's world, which would always
        // fail below the root once Phase 3 stops the calling-flatten step.
        let tolerance = 0.5;
        if (vnode.layout.x - snode.local_rect.x).abs() > tolerance
            || (vnode.layout.y - snode.local_rect.y).abs() > tolerance
            || (vnode.layout.width - snode.local_rect.width).abs() > tolerance
            || (vnode.layout.height - snode.local_rect.height).abs() > tolerance
        {
            return Err(format!(
                "Spatial drift detected in node {}: vdom.local={:?} vs scene.local={:?}",
                id.0, vnode.layout, snode.local_rect
            ));
        }

        Ok(())
    }

    /// Mutate the Virtual DOM state by applying a sequence of patches.
    #[tracing::instrument(skip(self, patches))]
    pub fn apply_patches(&mut self, patches: Vec<VDomPatch>) {
        if !patches.is_empty() {
            tracing::debug!("VDom: Applying {} patches", patches.len());
        }
        let _span = tracing::info_span!("vdom_apply_patches").entered();
        for patch in patches {
            match patch {
                VDomPatch::Create(node) => {
                    for child_id in &node.children {
                        self.parents.insert(*child_id, node.id);
                    }
                    self.nodes.insert(node.id, node);
                }
                VDomPatch::Update {
                    id,
                    props,
                    layout,
                    aria_props,
                    aria_role,
                    children,
                    handlers,
                    sdf_shape,
                    world_space,
                    theme_override,
                    color_palette,
                } => {
                    if let Some(node) = self.nodes.get_mut(&id) {
                        if let Some(p) = props {
                            node.props = p;
                        }
                        if let Some(l) = layout {
                            node.layout = l;
                        }
                        if let Some(ap) = aria_props {
                            node.aria_props = ap;
                        }
                        if let Some(ar) = aria_role {
                            node.aria_role = ar;
                        }
                        if let Some(c) = children {
                            // Update children and parents map
                            for child_id in &node.children {
                                self.parents.remove(child_id);
                            }
                            node.children = c;
                            for child_id in &node.children {
                                self.parents.insert(*child_id, id);
                            }
                        }
                        if let Some(h) = handlers {
                            self.event_handlers.insert(id, h);
                        }
                        if let Some(s) = sdf_shape {
                            node.sdf_shape = Some(s);
                        }
                        if let Some(ws) = world_space {
                            node.world_space = Some(ws);
                        }
                        if let Some(to) = theme_override {
                            node.theme_override = to;
                        }
                        if let Some(cp) = color_palette {
                            node.color_palette = cp;
                        }
                    }
                }
                VDomPatch::Remove(id) => {
                    // Clear focus/capture/hover if they point at the removed subtree.
                    if let Ok(mut capture) = self.captured_node.lock()
                        && capture.as_ref().is_some_and(|c| {
                            *c == id || self.collect_subtree_nodes_contains(id, *c)
                        })
                    {
                        *capture = None;
                    }
                    if let Ok(mut focus) = self.focused_node.lock()
                        && focus.as_ref().is_some_and(|f| {
                            *f == id || self.collect_subtree_nodes_contains(id, *f)
                        })
                    {
                        *focus = None;
                    }
                    if let Ok(mut hover) = self.hovered_node.lock()
                        && hover.as_ref().is_some_and(|h| {
                            *h == id || self.collect_subtree_nodes_contains(id, *h)
                        })
                    {
                        *hover = None;
                    }
                    if let Ok(mut traps) = self.focus_traps.lock() {
                        traps.retain_mut(|trap| {
                            trap.retain(|node_id| {
                                *node_id != id && !self.collect_subtree_nodes_contains(id, *node_id)
                            });
                            !trap.is_empty()
                        });
                    }
                    self.remove_subtree(id);
                }
                VDomPatch::Replace { id, node } => {
                    let is_root = self.root == Some(id);
                    let new_id = node.id;

                    // Cleanup old children from parents map
                    if let Some(old_node) = self.nodes.get(&id) {
                        for child_id in &old_node.children {
                            self.parents.remove(child_id);
                        }
                    }
                    for child_id in &node.children {
                        self.parents.insert(*child_id, new_id);
                    }

                    // Update nodes map. We use the new_id as the key to keep it consistent.
                    self.nodes.remove(&id);
                    self.event_handlers.remove(&id);
                    self.nodes.insert(new_id, node);

                    if is_root {
                        self.root = Some(new_id);
                    }

                    // Migrate capture and focus state
                    if let Ok(mut capture) = self.captured_node.lock()
                        && *capture == Some(id)
                    {
                        *capture = Some(new_id);
                    }
                    if let Ok(mut focus) = self.focused_node.lock()
                        && *focus == Some(id)
                    {
                        *focus = Some(new_id);
                    }
                }
                VDomPatch::Move { id, new_index } => {
                    if let Some(&p_id) = self.parents.get(&id)
                        && let Some(parent) = self.nodes.get_mut(&p_id)
                        && let Some(old_pos) = parent.children.iter().position(|&x| x == id)
                    {
                        parent.children.remove(old_pos);
                        let target_pos = new_index.min(parent.children.len());
                        parent.children.insert(target_pos, id);
                    }
                }
                VDomPatch::SetRoot(id) => {
                    self.root = id;
                }
                VDomPatch::ClearHandlers { id } => {
                    // P0-6 fix: explicitly clear handlers for this node
                    self.event_handlers.remove(&id);
                }
            }
        }
    }

    /// SDF distance for hit testing. Correctly handles inside points (returns
    /// negative distance) so proximity = 1.0 for points strictly inside the rect.
    fn hit_test_sdf_distance(
        shape: Option<&cvkg_core::layout::SdfShape>,
        layout: &LayoutRect,
        x: f32,
        y: f32,
    ) -> f32 {
        let shape =
            shape
                .copied()
                .unwrap_or(cvkg_core::layout::SdfShape::Rect(cvkg_core::layout::Rect {
                    x: layout.x,
                    y: layout.y,
                    width: layout.width,
                    height: layout.height,
                }));
        match shape {
            cvkg_core::layout::SdfShape::Rect(r) => {
                let dx = (r.x - x).max(x - (r.x + r.width)).max(0.0);
                let dy = (r.y - y).max(y - (r.y + r.height)).max(0.0);
                if dx <= 0.0 && dy <= 0.0 {
                    let in_x = (x - r.x).min(r.x + r.width - x);
                    let in_y = (y - r.y).min(r.y + r.height - y);
                    // Interior points must be NEGATIVE (inside the SDF), so
                    // that `hit_test` sees `dist <= 0.0` as "inside" and
                    // assigns proximity = 1.0. A positive interior distance
                    // breaks hit-testing for events with pointer_precision 0
                    // (e.g. PointerWheel), because the fallback
                    // `(1 - dist/limit)` is skipped and proximity stays 0.
                    -in_x.min(in_y)
                } else {
                    (dx * dx + dy * dy).sqrt()
                }
            }
            cvkg_core::layout::SdfShape::RoundedRect { rect: r, radius } => {
                let hw = r.width / 2.0;
                let hh = r.height / 2.0;
                let cx = r.x + hw;
                let cy = r.y + hh;
                let dx = (x - cx).abs() - hw + radius;
                let dy = (y - cy).abs() - hh + radius;
                dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
            }
            cvkg_core::layout::SdfShape::Circle { center, radius } => {
                ((x - center[0]).powi(2) + (y - center[1]).powi(2)).sqrt() - radius
            }
        }
    }

    /// Perform hit testing to find the front-most node at the given coordinates.
    ///
    /// WHY: Looks up node at coordinates.
    /// CONTRACT: Uses pointer_precision to define the maximum expansion radius for hit matching.
    pub fn hit_test(&self, x: f32, y: f32, pointer_precision: f32) -> Option<(NodeId, f32)> {
        let r = self.root.and_then(|root_id| {
            // The offset parameter is a node's own world origin; the root's is
            // its layout position (its parent is the world at the origin).
            let (origin_x, origin_y) = self
                .nodes
                .get(&root_id)
                .map(|node| (node.layout.x, node.layout.y))
                .unwrap_or((0.0, 0.0));
            self.hit_test_recursive(root_id, x, y, pointer_precision, origin_x, origin_y)
        });
        eprintln!("HIT_TEST_RESULT x={} y={} -> {:?}", x, y, r);
        r
    }

    /// Perform recursive hit-testing down the VDOM tree.
    ///
    /// `x`, `y` are absolute (screen/world) coordinates; `offset_x`,
    /// `offset_y` is the cumulative local-to-world offset of the
    /// ancestor chain walked so far (per `docs/nodal-coordinate-migration.md`
    /// Phase 2, this avoids recomputing the full ancestor chain at
    /// every node — which would be O(n*depth)).
    ///
    /// For each node, we shift (x, y) by (-offset_x, -offset_y) to obtain
    /// the point's local coordinates within this node's frame, and use
    /// that for SDF testing — `VNode.layout` is local (Phase 1).
    fn hit_test_recursive(
        &self,
        node_id: NodeId,
        x: f32,
        y: f32,
        pointer_precision: f32,
        offset_x: f32,
        offset_y: f32,
    ) -> Option<(NodeId, f32)> {
        let node = self.nodes.get(&node_id)?;

        // WorldSpacePanel ancestors project into a different coordinate
        // space; hit-testing through one is not meaningful until Phase 6
        // fixes `world_space_position`. For now, skip the subtree.
        if node.world_space.is_some() {
            return None;
        }

        // node.sdf_shape (if set) stores coordinates in the node's LOCAL
        // (parent-relative) frame, but the click point `x, y` and `offset_x,
        // offset_y` are in world space. `offset_x` is the node's OWN world
        // position (= parent world offset + node.layout.x), so the parent's
        // world offset is `offset_x - node.layout.x`. Translate the shape into
        // world space by that amount so the SDF compares like with like,
        // preserving non-rectangular shapes (RoundedRect / Circle).
        let parent_world_x = offset_x - node.layout.x;
        let parent_world_y = offset_y - node.layout.y;
        let world_shape = node.sdf_shape.as_ref().map(|s| match s {
            cvkg_core::layout::SdfShape::Rect(r) => {
                cvkg_core::layout::SdfShape::Rect(r.offset(parent_world_x, parent_world_y))
            }
            cvkg_core::layout::SdfShape::RoundedRect { rect, radius } => {
                cvkg_core::layout::SdfShape::RoundedRect {
                    rect: rect.offset(parent_world_x, parent_world_y),
                    radius: *radius,
                }
            }
            cvkg_core::layout::SdfShape::Circle { center, radius } => {
                cvkg_core::layout::SdfShape::Circle {
                    center: [center[0] + parent_world_x, center[1] + parent_world_y],
                    radius: *radius,
                }
            }
        });
        let world_layout = LayoutRect {
            x: offset_x,
            y: offset_y,
            width: node.layout.width,
            height: node.layout.height,
        };
        let dist = Self::hit_test_sdf_distance(world_shape.as_ref(), &world_layout, x, y);

        // Scale proximity limit based on the precision of the pointer device.
        let proximity_limit = pointer_precision.max(0.0);
        let proximity = if dist <= 0.0 {
            1.0
        } else if proximity_limit > 0.0 {
            (1.0 - (dist / proximity_limit)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Search children in reverse (front-to-back) to maintain proper Z-ordering.
        let mut best_child_hit: Option<(NodeId, f32)> = None;
        // Backdrop overlays (full-screen dismiss layers) are fallbacks: a
        // sibling control under the pointer wins, and the backdrop only takes
        // empty-area clicks. This is a generic policy, not a component special
        // case: any node whose type reads as an overlay/backdrop is deferred.
        let mut overlay_fallback: Option<(NodeId, f32)> = None;

        for child_id in node.children.iter().rev() {
            let (child_offset_x, child_offset_y) = self
                .nodes
                .get(child_id)
                .map(|c| (c.layout.x, c.layout.y))
                .unwrap_or((0.0, 0.0));
            let child_cumulative_x = offset_x + child_offset_x;
            let child_cumulative_y = offset_y + child_offset_y;
            if let Some((hit, hit_prox)) = self.hit_test_recursive(
                *child_id,
                x,
                y,
                pointer_precision,
                child_cumulative_x,
                child_cumulative_y,
            ) {
                let node_is_backdrop = self
                    .nodes
                    .get(&hit)
                    .is_some_and(|n| is_backdrop_overlay(&n.component_type));
                let node_is_blocking = self
                    .nodes
                    .get(&hit)
                    .is_some_and(|n| is_blocking_backdrop(&n.component_type));
                // Non-modal dismiss backdrops yield to controls beneath (except
                // inside top menu-bar chrome where the backdrop dismisses the
                // open menu). Modal/dialog/sheet/drawer backdrops remain
                // blocking so background controls cannot be click-through.
                if node_is_backdrop && !node_is_blocking && y >= MENU_BAR_HEIGHT {
                    if overlay_fallback
                        .as_ref()
                        .is_none_or(|(_, best_prox)| hit_prox > *best_prox)
                    {
                        overlay_fallback = Some((hit, hit_prox));
                    }
                    continue;
                }
                if hit_prox >= 1.0 - 1e-6 {
                    return Some((hit, hit_prox));
                }
                if best_child_hit
                    .as_ref()
                    .is_none_or(|(_, best_prox)| hit_prox > *best_prox)
                {
                    best_child_hit = Some((hit, hit_prox));
                }
            }
        }

        if let Some(bh) = best_child_hit {
            return Some(bh);
        }

        if let Some(of) = overlay_fallback {
            return Some(of);
        }

        // No child matched at all -- return this node if it's interactive (has handlers) and the point is inside
        if proximity > 0.0 && self.event_handlers.contains_key(&node_id) {
            return Some((node_id, proximity));
        }

        None
    }

    /// Dispatch an event to the VDOM by performing a hit test and calling the handler.
    pub fn dispatch_event(&self, mut event: cvkg_core::Event) -> cvkg_core::EventResponse {
        let _span = tracing::info_span!("vdom_dispatch_event").entered();
        let event_name = event.name();

        tracing::trace!("[VDOM] DISPATCH: {} (root={:?})", event_name, self.root);

        let captured_target = self
            .captured_node
            .lock()
            .ok()
            .and_then(|captured| *captured);
        let target_id = match event {
            cvkg_core::Event::PointerDown { x, y, .. }
            | cvkg_core::Event::PointerUp { x, y, .. }
            | cvkg_core::Event::PointerMove { x, y, .. }
            | cvkg_core::Event::PointerClick { x, y, .. }
            | cvkg_core::Event::PointerWheel { x, y, .. }
            | cvkg_core::Event::PointerDoubleClick { x, y, .. }
            | cvkg_core::Event::DragStart { x, y, .. }
            | cvkg_core::Event::DragMove { x, y, .. }
            | cvkg_core::Event::DragEnd { x, y, .. }
            | cvkg_core::Event::FileDrop { x, y, .. } => {
                let use_capture = matches!(
                    event,
                    cvkg_core::Event::PointerUp { .. }
                        | cvkg_core::Event::PointerClick { .. }
                        | cvkg_core::Event::DragMove { .. }
                        | cvkg_core::Event::DragEnd { .. }
                ) && captured_target.is_some();

                let (id, proximity) = if use_capture {
                    let captured = captured_target.filter(|id| self.nodes.contains_key(id));
                    if captured.is_some() {
                        tracing::trace!(
                            "[VDOM] Using captured target for {}: {:?}",
                            event_name,
                            captured
                        );
                        (captured, 1.0)
                    } else {
                        // Stale capture (node removed or missing) must not hijack events.
                        if let Ok(mut cap) = self.captured_node.lock() {
                            *cap = None;
                        }
                        let (id, proximity) = match self.hit_test(x, y, event.pointer_precision()) {
                            Some((i, p)) => (Some(i), p),
                            None => (None, 0.0),
                        };
                        tracing::trace!(
                            "[VDOM] Stale capture cleared; hit test result: {:?}, proximity: {}",
                            id,
                            proximity
                        );
                        (id, proximity)
                    }
                } else {
                    tracing::trace!(
                        "[VDOM] Hit testing at ({}, {}) with precision {}",
                        x,
                        y,
                        event.pointer_precision()
                    );
                    let (id, proximity) = match self.hit_test(x, y, event.pointer_precision()) {
                        Some((i, p)) => (Some(i), p),
                        None => (None, 0.0),
                    };
                    tracing::trace!("[VDOM] Hit test result: {:?}, proximity: {}", id, proximity);
                    (id, proximity)
                };

                if let cvkg_core::Event::PointerMove {
                    ref mut proximity_field,
                    ..
                } = event
                {
                    *proximity_field = proximity;
                }
                if let cvkg_core::Event::PointerDown {
                    ref mut proximity_field,
                    ..
                } = event
                {
                    *proximity_field = proximity;
                }

                // Update focus/capture/hover state
                if let cvkg_core::Event::PointerDown { .. } = event {
                    // Focus the nearest focusable ancestor of the hit node: a
                    // presentation child should not steal accessibility focus
                    // from the control that owns it.
                    let focus_target = id.map(|hit| {
                        let mut current = hit;
                        loop {
                            if self
                                .nodes
                                .get(&current)
                                .map(|node| node.is_focusable())
                                .unwrap_or(false)
                            {
                                return current;
                            }
                            match self.parents.get(&current) {
                                Some(parent) => current = *parent,
                                None => return hit,
                            }
                        }
                    });
                    if let Ok(mut focus) = self.focused_node.lock() {
                        *focus = focus_target;
                    }
                    if let Ok(mut capture) = self.captured_node.lock() {
                        *capture = id;
                    }
                }
                if let cvkg_core::Event::PointerUp { .. } = event
                    && let Ok(mut capture) = self.captured_node.lock()
                {
                    *capture = None;
                }

                // Handle hover transitions
                if let cvkg_core::Event::PointerMove { .. } = event {
                    let old_hover = if let Ok(mut hover) = self.hovered_node.lock() {
                        let prev = *hover;
                        *hover = id;
                        prev
                    } else {
                        None
                    };

                    if old_hover != id {
                        if let Some(old_id) = old_hover {
                            self.bubble_event(old_id, &cvkg_core::Event::PointerLeave);
                        }
                        if let Some(new_id) = id {
                            self.bubble_event(new_id, &cvkg_core::Event::PointerEnter);
                        }
                    }
                }

                id
            }
            cvkg_core::Event::FocusIn | cvkg_core::Event::FocusOut => {
                self.focused_node.lock().ok().and_then(|f| *f)
            }
            _ => self.focused_node.lock().ok().and_then(|f| *f),
        };

        if let Some(id) = target_id {
            tracing::trace!(
                "[VDOM] Dispatching {} to node {:?} ({})",
                event_name,
                id,
                self.nodes
                    .get(&id)
                    .map(|n| n.component_type.as_str())
                    .unwrap_or("UNKNOWN")
            );
            self.bubble_event_response(id, event)
        } else {
            tracing::trace!("[VDOM] No hit for event {} at {:?}", event_name, event);
            cvkg_core::EventResponse::Ignored
        }
    }

    /// Dispatch an event directly to a specific node and bubble upward from there.
    pub fn dispatch_event_to_target(
        &self,
        target: NodeId,
        event: cvkg_core::Event,
    ) -> cvkg_core::EventResponse {
        if matches!(
            event,
            cvkg_core::Event::PointerUp { .. } | cvkg_core::Event::PointerClick { .. }
        ) && let Ok(mut capture) = self.captured_node.lock()
        {
            *capture = None;
        }

        if self.nodes.contains_key(&target) {
            self.bubble_event_response(target, event)
        } else {
            cvkg_core::EventResponse::Ignored
        }
    }

    /// Bubble an event up the tree from a target node to the root.
    pub fn bubble_event(&self, target: NodeId, event: &cvkg_core::Event) -> bool {
        let event_name = event.name();
        let mut current_id = target;
        let mut processed = false;

        loop {
            if let Some(handlers) = self.event_handlers.get(&current_id)
                && let Some(handler) = handlers.get(event_name)
            {
                // Error boundary for handlers: a panicking handler must not crash the UI.
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    handler(event.clone());
                }));
                if let Err(payload) = result {
                    let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                        (*s).to_string()
                    } else if let Some(s) = payload.downcast_ref::<String>() {
                        s.clone()
                    } else {
                        "unknown panic".to_string()
                    };
                    tracing::error!(
                        "[VDOM] Event handler panicked (event={}, node={:?}, component={}): {}",
                        event_name,
                        current_id,
                        self.nodes
                            .get(&current_id)
                            .map(|n| n.component_type.as_str())
                            .unwrap_or("UNKNOWN"),
                        msg
                    );
                }
                processed = true;
            }

            if let Some(parent_id) = self.parents.get(&current_id) {
                current_id = *parent_id;
            } else {
                break;
            }
        }

        processed
    }

    /// Internal helper that dispatches and converts to EventResponse.
    fn bubble_event_response(
        &self,
        mut current_id: NodeId,
        event: cvkg_core::Event,
    ) -> cvkg_core::EventResponse {
        let event_name = event.name();
        let mut processed = false;
        let target = current_id;

        loop {
            if let Some(handlers) = self.event_handlers.get(&current_id) {
                tracing::trace!("[VDOM] Checking node {:?} for handlers", current_id);
                if let Some(handler) = handlers.get(event_name) {
                    tracing::debug!(
                        "[VDOM] Executing handler for '{}' on node {:?}",
                        event_name,
                        current_id
                    );
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        handler(event.clone());
                    }));
                    if let Err(payload) = result {
                        let msg = if let Some(s) = payload.downcast_ref::<&str>() {
                            (*s).to_string()
                        } else if let Some(s) = payload.downcast_ref::<String>() {
                            s.clone()
                        } else {
                            "unknown panic".to_string()
                        };
                        tracing::error!(
                            "[VDOM] Event handler panicked (event={}, node={:?}, component={}): {}",
                            event_name,
                            current_id,
                            self.nodes
                                .get(&current_id)
                                .map(|n| n.component_type.as_str())
                                .unwrap_or("UNKNOWN"),
                            msg
                        );
                    }
                    processed = true;
                }
            }

            if let Some(parent_id) = self.parents.get(&current_id) {
                current_id = *parent_id;
            } else {
                break;
            }
        }

        if !processed {
            let mut stack = vec![target];
            while let Some(node_id) = stack.pop() {
                if node_id != target
                    && let Some(handlers) = self.event_handlers.get(&node_id)
                    && let Some(handler) = handlers.get(event_name)
                {
                    tracing::debug!(
                        "[VDOM] Found descendant handler on {:?} for '{}'",
                        node_id,
                        event_name
                    );
                    // ponytail: panicking handler should not crash the render pass
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        handler(event.clone());
                    }));
                    processed = true;
                    break;
                }
                if let Some(node) = self.nodes.get(&node_id) {
                    for child_id in &node.children {
                        stack.push(*child_id);
                    }
                }
            }
        }

        if processed {
            cvkg_core::EventResponse::Handled
        } else {
            cvkg_core::EventResponse::Ignored
        }
    }

    /// Set the focused node by ID.
    pub fn focus_node(&self, id: NodeId) {
        if let Ok(mut focus) = self.focused_node.lock() {
            *focus = Some(id);
        }
    }

    /// Current focused node ID, if any.
    pub fn focused_node(&self) -> Option<NodeId> {
        self.focused_node.lock().ok().and_then(|f| *f)
    }

    /// Snapshot focus identity so callers can restore focus after a rebuild.
    pub fn focused_signature(&self) -> Option<FocusSignature> {
        let id = self.focused_node()?;
        let node = self.nodes.get(&id)?;
        Some(FocusSignature {
            component_type: node.component_type.clone(),
            aria_role: node.aria_role.clone(),
            aria_label: node.aria_props.label.clone(),
            key: node.key.clone(),
        })
    }

    /// Restore focus to the first node matching a previously captured signature.
    ///
    /// Keyed nodes are matched first by `(key, component_type, aria_role)`;
    /// unkeyed nodes fall back to `(component_type, aria_role, aria_label)`.
    pub fn restore_focus_signature(&self, sig: &FocusSignature) -> bool {
        let order = self.build_focus_order();
        if let Some(key) = sig.key.as_deref() {
            for id in &order {
                if let Some(node) = self.nodes.get(id)
                    && node.key.as_deref() == Some(key)
                    && node.component_type == sig.component_type
                    && node.aria_role == sig.aria_role
                {
                    self.focus_node(*id);
                    return true;
                }
            }
        }
        for id in order {
            if let Some(node) = self.nodes.get(&id)
                && node.component_type == sig.component_type
                && node.aria_role == sig.aria_role
                && node.aria_props.label == sig.aria_label
            {
                self.focus_node(id);
                return true;
            }
        }
        false
    }

    /// Clear the current focus.
    pub fn blur_node(&self) {
        if let Ok(mut focus) = self.focused_node.lock() {
            *focus = None;
        }
    }

    /// Push a focus trap: while active, Tab cycling is confined to `nodes`.
    /// Used for modals/popups (e.g. command palette overlays).
    pub fn push_focus_trap(&self, nodes: Vec<NodeId>) {
        if let Ok(mut traps) = self.focus_traps.lock() {
            traps.push(nodes);
        }
    }

    /// Pop the innermost focus trap; returns the removed order (or None).
    pub fn pop_focus_trap(&self) -> Option<Vec<NodeId>> {
        self.focus_traps
            .lock()
            .ok()
            .and_then(|mut traps| traps.pop())
    }

    /// Number of active focus traps.
    pub fn trap_count(&self) -> usize {
        self.focus_traps.lock().map(|t| t.len()).unwrap_or(0)
    }

    /// Build the document-order (DFS pre-order) list of node IDs.
    /// When a focus trap is active, the order is confined to the trap's nodes
    /// (document order preserved); an empty trap yields an empty order.
    fn build_focus_order(&self) -> Vec<NodeId> {
        let mut order = Vec::new();
        if let Some(root_id) = self.root {
            self.dfs_pre_order(root_id, &mut order);
        }
        if let Ok(traps) = self.focus_traps.lock()
            && let Some(innermost) = traps.last()
        {
            order.retain(|id| innermost.contains(id));
        }
        order
    }

    fn dfs_pre_order(&self, node_id: NodeId, order: &mut Vec<NodeId>) {
        order.push(node_id);
        if let Some(node) = self.nodes.get(&node_id) {
            for child_id in &node.children {
                self.dfs_pre_order(*child_id, order);
            }
        }
    }

    /// Move focus to the next node in document order (DFS pre-order).
    pub fn focus_next(&self) {
        let order = self.build_focus_order();
        if order.is_empty() {
            return;
        }

        let current = self.focused_node.lock().ok().and_then(|f| *f);
        match current {
            None => {
                if let Ok(mut focus) = self.focused_node.lock() {
                    *focus = Some(order[0]);
                }
            }
            Some(cur_id) => {
                if let Some(pos) = order.iter().position(|id| *id == cur_id) {
                    let next = (pos + 1) % order.len();
                    if let Ok(mut focus) = self.focused_node.lock() {
                        *focus = Some(order[next]);
                    }
                }
            }
        }
    }

    /// Move focus to the previous node in document order (DFS pre-order).
    pub fn focus_prev(&self) {
        let order = self.build_focus_order();
        if order.is_empty() {
            return;
        }

        let current = self.focused_node.lock().ok().and_then(|f| *f);
        match current {
            None => {
                if let Ok(mut focus) = self.focused_node.lock() {
                    *focus = Some(order[order.len() - 1]);
                }
            }
            Some(cur_id) => {
                if let Some(pos) = order.iter().position(|id| *id == cur_id) {
                    let prev = if pos == 0 { order.len() - 1 } else { pos - 1 };
                    if let Ok(mut focus) = self.focused_node.lock() {
                        *focus = Some(order[prev]);
                    }
                }
            }
        }
    }
}

/// A specialized renderer that captures the component hierarchy as a Virtual DOM.
pub struct VNodeRenderer {
    nodes: HashMap<NodeId, VNode>,
    event_handlers: NodeEventHandlerMap,
    next_id: u64,
    stack: Vec<NodeId>,
    clip_stack: Vec<cvkg_core::Rect>,
    root: Option<NodeId>,
    /// Phase 4.1: Accumulated decorative commands since last flush.
    decorative_batch: Vec<DecorativeCmd>,
    /// Phase 4.1: The node ID of the current batch VNode, if any.
    batch_node_id: Option<NodeId>,
    /// Text shaping goes through `cvkg_runic_text::with_shared_engine` so
    /// user-registered fonts apply to VDOM measurement as well as rendering.
    /// Phase 15: theme override stack for portal/subtree inheritance.
    theme_stack: Vec<cvkg_core::ColorTheme>,
    current_theme: cvkg_core::ColorTheme,
    /// Phase 3b: cumulative translation stack keyed by `push_translation`
    /// / `pop_translation`. Components adopting local-rect semantics (see
    /// `docs/nodal-coordinate-migration.md` Phase 3a) consult
    /// `current_translation()` from primitives that read screen pixel
    /// positions so local rects render at the right place.
    /// Stored as `[f32; 2]` (Δx, Δy) so cvkg-vdom doesn't pull in glam
    /// directly — the trait's `Vec2` is reconstructed on demand.
    translation_stack: Vec<[f32; 2]>,
    /// Clock used by `ElapsedTime` so VDOM-time animation works headlessly.
    start_time: std::time::Instant,
    last_frame: std::cell::Cell<std::time::Instant>,
    /// Manually controlled frame delta for deterministic tests (`None` = wall clock).
    forced_delta: Option<f32>,
    /// Viewport used for the auto-root node created when a view registers a
    /// handler without pushing its own VNode.
    viewport: cvkg_core::Rect,
    /// Implicit wrapper created when a view renders multiple sibling
    /// top-level VNodes. All siblings become children of this node so
    /// hit-testing/bubbling can reach every branch.
    implicit_root: Option<NodeId>,
    /// SVG accessible-name metadata (title, desc) keyed by source/name.
    svg_a11y: HashMap<String, (Option<String>, Option<String>)>,
}

impl Default for VNodeRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl VNodeRenderer {
    /// Register SVG accessible metadata (title, desc) for a loaded SVG name.
    pub fn register_svg_a11y(&mut self, name: &str, title: Option<String>, desc: Option<String>) {
        self.svg_a11y.insert(name.to_string(), (title, desc));
    }

    fn apply_svg_a11y(&mut self, name: &str) {
        if !self.svg_a11y.contains_key(name) {
            let (t, d) = cvkg_core::svg_animation::parse_svg_metadata(name.as_bytes());
            if t.is_some() || d.is_some() {
                self.register_svg_a11y(name, t, d);
            }
        }
        self.set_aria_role("img");
        let label = if let Some((title, desc)) = self.svg_a11y.get(name).cloned() {
            match (title, desc) {
                (Some(t), Some(d)) => format!("{t}: {d}"),
                (Some(t), None) => t,
                (None, Some(d)) => d,
                (None, None) => name.to_string(),
            }
        } else {
            name.to_string()
        };
        self.set_aria_label(&label);
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_role = "img".to_string();
            node.aria_props.label = Some(label);
        }
    }

    /// Create a new VNodeRenderer.
    pub fn new() -> Self {
        Self::with_viewport(cvkg_core::Rect::new(0.0, 0.0, 1920.0, 1080.0))
    }

    /// Create a VNodeRenderer whose implicit root covers `viewport`.
    pub fn with_viewport(viewport: cvkg_core::Rect) -> Self {
        Self {
            nodes: HashMap::new(),
            event_handlers: HashMap::new(),
            next_id: 1,
            stack: Vec::new(),
            clip_stack: Vec::new(),
            root: None,
            decorative_batch: Vec::new(),
            batch_node_id: None,
            theme_stack: Vec::new(),
            current_theme: cvkg_core::ColorTheme::default(),
            translation_stack: Vec::new(),
            start_time: std::time::Instant::now(),
            last_frame: std::cell::Cell::new(std::time::Instant::now()),
            forced_delta: None,
            viewport,
            implicit_root: None,
            svg_a11y: HashMap::new(),
        }
    }

    /// Set a fixed `delta_time()` for deterministic frame stepping in tests.
    pub fn set_forced_delta(&mut self, dt: f32) {
        self.forced_delta = Some(dt);
    }

    /// Reset the elapsed-time clock to zero.
    pub fn reset_clock(&mut self) {
        let now = std::time::Instant::now();
        self.start_time = now;
        self.last_frame.set(now);
    }

    /// Convert the captured nodes into a VDom instance.
    pub fn into_vdom(mut self) -> VDom {
        self.flush_decorative_batch();
        tracing::debug!("[VDOM] Built VDOM with {} nodes", self.nodes.len());
        let mut parents = HashMap::new();
        for (id, node) in &self.nodes {
            for child_id in &node.children {
                parents.insert(*child_id, *id);
            }
        }
        VDom {
            root: self.root,
            nodes: self.nodes,
            parents,
            focused_node: std::sync::Mutex::new(None),
            captured_node: std::sync::Mutex::new(None),
            hovered_node: std::sync::Mutex::new(None),
            focus_traps: std::sync::Mutex::new(Vec::new()),
            event_handlers: self.event_handlers,
        }
    }

    fn next_id(&mut self) -> NodeId {
        let id = KvasirId(self.next_id);
        self.next_id += 1;
        id
    }

    fn stable_id_for(&self, component_type: &str, key: Option<&str>) -> Option<NodeId> {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let key = key?;
        let mut hasher = DefaultHasher::new();
        component_type.hash(&mut hasher);
        key.hash(&mut hasher);
        let hash = hasher.finish();
        Some(KvasirId(
            0x8000_0000_0000_0000 | (hash & 0x7FFF_FFFF_FFFF_FFFF),
        ))
    }

    fn add_node(&mut self, mut node: VNode) -> NodeId {
        if let Some(stable_id) = self.stable_id_for(&node.component_type, node.key.as_deref()) {
            node.id = stable_id;
        }
        let id = node.id;
        tracing::trace!(
            "[VDOM] Adding node {:?} ({}): {:?}",
            id,
            node.component_type,
            node.layout
        );
        if let Some(parent_id) = self.stack.last().copied() {
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.push(id);
            }
        } else {
            match self.root {
                None => {
                    self.root = Some(id);
                }
                Some(old_root) => {
                    if self.implicit_root == Some(old_root) {
                        if let Some(root) = self.nodes.get_mut(&old_root) {
                            root.children.push(id);
                        }
                    } else {
                        // A second sibling root appeared. Wrap both under an
                        // implicit viewport root so neither branch is orphaned
                        // from hit-testing and event bubbling.
                        let ir_id = self.next_id();
                        let snapshot = self.viewport;
                        let ir = VNode {
                            id: ir_id,
                            key: None,
                            component_type: "Root".to_string(),
                            props: HashMap::new(),
                            state: None,
                            layout: LayoutRect {
                                x: 0.0,
                                y: 0.0,
                                width: snapshot.width,
                                height: snapshot.height,
                            },
                            children: vec![old_root, id],
                            aria_role: "application".to_string(),
                            aria_props: AriaProps::default(),
                            portal_target: None,
                            world_space: None,
                            theme_override: None,
                            color_palette: u16::MAX,
                            sdf_shape: None,
                            companions: HashMap::new(),
                        };
                        self.nodes.insert(ir_id, ir);
                        self.root = Some(ir_id);
                        self.implicit_root = Some(ir_id);
                    }
                }
            }
        }
        self.nodes.insert(id, node);
        id
    }

    fn flush_decorative_batch(&mut self) {
        if self.decorative_batch.is_empty() {
            return;
        }
        if let Some(batch_id) = self.batch_node_id {
            if let Some(node) = self.nodes.get_mut(&batch_id) {
                node.props.insert(
                    "commands".to_string(),
                    serde_json::to_value(&self.decorative_batch).unwrap_or_default(),
                );
            }
            if self.stack.last() == Some(&batch_id) {
                self.stack.pop();
            }
        }
        self.decorative_batch.clear();
        self.batch_node_id = None;
    }

    fn begin_decorative(&mut self, rect: cvkg_core::Rect) {
        if self.batch_node_id.is_none() {
            if self.stack.last().is_none() {
                return;
            }
            let id = self.next_id();
            self.batch_node_id = Some(id);
            let batch_node = VNode {
                id,
                key: None,
                component_type: "Primitive::DecorativeBatch".to_string(),
                props: HashMap::new(),
                state: None,
                layout: LayoutRect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
                children: Vec::new(),
                aria_role: "presentation".to_string(),
                aria_props: AriaProps::default(),
                portal_target: None,
                world_space: None,
                theme_override: None,
                color_palette: u16::MAX,
                sdf_shape: None,
                companions: HashMap::new(),
            };
            if let Some(parent_id) = self.stack.last()
                && let Some(parent) = self.nodes.get_mut(parent_id)
            {
                parent.children.push(id);
            }
            self.nodes.insert(id, batch_node);
        }
    }

    fn expand_batch_rect(&mut self, rect: cvkg_core::Rect) {
        if let Some(batch_id) = self.batch_node_id
            && let Some(node) = self.nodes.get_mut(&batch_id)
        {
            let new_left = node.layout.x.min(rect.x);
            let new_top = node.layout.y.min(rect.y);
            let new_right = (node.layout.x + node.layout.width).max(rect.x + rect.width);
            let new_bottom = (node.layout.y + node.layout.height).max(rect.y + rect.height);
            node.layout.x = new_left;
            node.layout.y = new_top;
            node.layout.width = new_right - new_left;
            node.layout.height = new_bottom - new_top;
        }
    }

    fn push_decorative_cmd(
        &mut self,
        cmd_type: &str,
        rect: cvkg_core::Rect,
        props: HashMap<String, serde_json::Value>,
    ) {
        self.expand_batch_rect(rect);
        self.decorative_batch.push(DecorativeCmd {
            cmd_type: cmd_type.to_string(),
            rect: LayoutRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            },
            props,
        });
    }
}

impl cvkg_core::ElapsedTime for VNodeRenderer {
    fn delta_time(&self) -> f32 {
        if let Some(dt) = self.forced_delta {
            return dt;
        }
        let now = std::time::Instant::now();
        let prev = self.last_frame.replace(now);
        now.duration_since(prev).as_secs_f32()
    }

    fn elapsed_time(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32()
    }
}

impl cvkg_core::RendererErrorHandler for VNodeRenderer {}

impl VNodeRenderer {
    /// Ensure sibling top-level nodes have a shared implicit root. Returns
    /// the implicit root id when one exists or was just created.
    fn ensure_implicit_root(&mut self) -> Option<NodeId> {
        let root = self.root?;
        if self.implicit_root == Some(root) {
            return Some(root);
        }
        let ir_id = self.next_id();
        let snapshot = self.viewport;
        let ir = VNode {
            id: ir_id,
            key: None,
            component_type: "Root".to_string(),
            props: HashMap::new(),
            state: None,
            layout: LayoutRect {
                x: 0.0,
                y: 0.0,
                width: snapshot.width,
                height: snapshot.height,
            },
            children: vec![root],
            aria_role: "application".to_string(),
            aria_props: AriaProps::default(),
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: HashMap::new(),
        };
        self.nodes.insert(ir_id, ir);
        self.root = Some(ir_id);
        self.implicit_root = Some(ir_id);
        Some(ir_id)
    }
}

impl cvkg_core::Renderer for VNodeRenderer {
    fn fill_rect(&mut self, rect: cvkg_core::Rect, _color: [f32; 4]) {
        self.begin_decorative(rect);
        self.push_decorative_cmd("fill_rect", rect, HashMap::new());
    }

    fn shape_rich_text(
        &mut self,
        spans: &[cvkg_runic_text::TextSpan],
        max_width: Option<f32>,
        align: cvkg_runic_text::TextAlign,
        overflow: cvkg_runic_text::TextOverflow,
    ) -> Option<cvkg_runic_text::ShapedText> {
        cvkg_runic_text::with_shared_engine(|engine| {
            engine.shape_layout(spans, max_width, align, overflow).ok()
        })
    }

    fn draw_shaped_text(&mut self, shaped: &cvkg_runic_text::ShapedText, x: f32, y: f32) {
        self.flush_decorative_batch();
        let id = self.next_id();
        let mut props = HashMap::new();
        let text = shaped
            .spans
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<&str>>()
            .join("");
        props.insert("text".to_string(), serde_json::Value::String(text.clone()));
        self.add_node(VNode {
            id,
            key: None,
            component_type: "Primitive::Text".to_string(),
            props,
            state: None,
            layout: LayoutRect {
                x,
                y,
                width: shaped.width,
                height: shaped.height,
            },
            children: Vec::new(),
            aria_role: "text".to_string(),
            aria_props: AriaProps {
                label: Some(text),
                ..Default::default()
            },
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: HashMap::new(),
        });
    }

    /// Push a VNode for the given rect and component name onto the VNode stack.
    ///
    /// # Coordinate contract (nodal/local rects)
    /// VDOM layout is local (offset from parent content origin). Hit-testing and
    /// `world_rect()` compose these local offsets up the parent chain.
    ///
    /// Legacy component producers still pass absolute/world rects. To keep hit
    /// boxes aligned with drawn geometry during the migration, accept both:
    /// - absolute rect (legacy, common): store `local = rect - parent_world`,
    ///   track translation as the node's world origin (`rect`).
    /// - local rect (new): store as-is, track translation as `parent + rect`.
    fn push_vnode(&mut self, rect: cvkg_core::Rect, name: &'static str) {
        let parent_offset = self.translation_stack.last().copied().unwrap_or([0.0, 0.0]);
        let (local_x, local_y, world_top) = if self.translation_stack.is_empty() {
            (rect.x, rect.y, [rect.x, rect.y])
        } else {
            let lx = rect.x - parent_offset[0];
            let ly = rect.y - parent_offset[1];
            // Heuristic: absolute rects (legacy) produce non-negative local offsets
            // in normal layout. If subtracting parent yields a result that's clearly
            // more "local-looking" than the original, use it. If the original is
            // already small/local (e.g. 0,0 within a parent at 500,500), keep it.
            let looks_absolute = rect.x >= parent_offset[0] - 0.5
                && rect.y >= parent_offset[1] - 0.5
                && (lx.abs() <= rect.x.abs() + 0.5 || ly.abs() <= rect.y.abs() + 0.5);
            if looks_absolute {
                (lx, ly, [rect.x, rect.y])
            } else {
                // Already local
                (
                    rect.x,
                    rect.y,
                    [parent_offset[0] + rect.x, parent_offset[1] + rect.y],
                )
            }
        };
        self.translation_stack.push(world_top);

        let id = self.next_id();
        let role = match name {
            "CornerButton" => "button",
            "BerserkerRoot" => "application",
            _ => "group",
        };

        self.add_node(VNode {
            id,
            key: None,
            component_type: name.to_string(),
            props: HashMap::new(),
            state: None,
            layout: LayoutRect {
                x: local_x,
                y: local_y,
                width: rect.width,
                height: rect.height,
            },
            children: Vec::new(),
            aria_role: role.to_string(),
            aria_props: AriaProps::default(),
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: HashMap::new(),
        });
        self.stack.push(id);
        self.flush_decorative_batch();
    }

    /// Push a VNode with companion state objects onto the VNode stack.
    ///
    /// Uses the same local/absolute normalization as `push_vnode`.
    fn push_vnode_with_companions(
        &mut self,
        rect: cvkg_core::Rect,
        name: &'static str,
        companions: Vec<Box<dyn cvkg_core::Companion>>,
    ) {
        let parent_offset = self.translation_stack.last().copied().unwrap_or([0.0, 0.0]);
        let (local_x, local_y, world_top) = if self.translation_stack.is_empty() {
            (rect.x, rect.y, [rect.x, rect.y])
        } else {
            let lx = rect.x - parent_offset[0];
            let ly = rect.y - parent_offset[1];
            let looks_absolute = rect.x >= parent_offset[0] - 0.5
                && rect.y >= parent_offset[1] - 0.5
                && (lx.abs() <= rect.x.abs() + 0.5 || ly.abs() <= rect.y.abs() + 0.5);
            if looks_absolute {
                (lx, ly, [rect.x, rect.y])
            } else {
                (
                    rect.x,
                    rect.y,
                    [parent_offset[0] + rect.x, parent_offset[1] + rect.y],
                )
            }
        };
        self.translation_stack.push(world_top);

        // Convert companions Vec to HashMap
        let mut companion_map: HashMap<String, Box<dyn cvkg_core::Companion>> = HashMap::new();
        for companion in companions {
            let key = companion.type_name().to_string();
            companion_map.insert(key, companion);
        }

        // Create VNode with companions
        let id = self.next_id();
        let role = match name {
            "CornerButton" => "button",
            "BerserkerRoot" => "application",
            _ => "group",
        };

        self.add_node(VNode {
            id,
            key: None,
            component_type: name.to_string(),
            props: HashMap::new(),
            state: None,
            layout: LayoutRect {
                x: local_x,
                y: local_y,
                width: rect.width,
                height: rect.height,
            },
            children: Vec::new(),
            aria_role: role.to_string(),
            aria_props: AriaProps::default(),
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: companion_map,
        });
        self.stack.push(id);
        self.flush_decorative_batch();
    }

    /// Compatibility shim: legacy "untranslated" push.
    ///
    /// Normalization now keeps layout local and translation world-correct, so
    /// the old translation-reset hack is no longer needed.
    fn push_vnode_with_companions_untranslated(
        &mut self,
        rect: cvkg_core::Rect,
        name: &'static str,
        companions: Vec<Box<dyn cvkg_core::Companion>>,
    ) {
        self.push_vnode_with_companions(rect, name, companions);
    }

    fn pop_vnode(&mut self) {
        self.stack.pop();
        // Mirror-pop translation to match push_vnode. GpuRenderer owns the
        // thread-local value; this stack is capture-time geometry only.
        self.translation_stack.pop();
    }

    /// Retrieve a companion state for the VNode currently at the top of the stack.
    /// Returns None if the companion type is not registered on this node.
    fn current_companion(&self) -> Option<&dyn cvkg_core::Companion> {
        let node_id = self.stack.last()?;
        let node = self.nodes.get(node_id)?;
        // Return the first companion (for testing purposes)
        node.companions.values().next().map(|c| c.as_ref())
    }

    fn fill_rounded_rect(&mut self, rect: cvkg_core::Rect, radius: f32, _color: [f32; 4]) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "radius".to_string(),
            serde_json::to_value(radius).unwrap_or_default(),
        );
        self.push_decorative_cmd("fill_rounded_rect", rect, props);
    }

    fn fill_ellipse(&mut self, rect: cvkg_core::Rect, _color: [f32; 4]) {
        self.begin_decorative(rect);
        self.push_decorative_cmd("fill_ellipse", rect, HashMap::new());
    }

    fn draw_3d_cube(&mut self, rect: cvkg_core::Rect, _color: [f32; 4], _rotation: [f32; 3]) {
        self.begin_decorative(rect);
        self.push_decorative_cmd("draw_3d_cube", rect, HashMap::new());
    }

    fn stroke_rect(&mut self, rect: cvkg_core::Rect, _color: [f32; 4], width: f32) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "width".to_string(),
            serde_json::to_value(width).unwrap_or_default(),
        );
        self.push_decorative_cmd("stroke_rect", rect, props);
    }

    fn stroke_rounded_rect(
        &mut self,
        rect: cvkg_core::Rect,
        radius: f32,
        _color: [f32; 4],
        width: f32,
    ) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "radius".to_string(),
            serde_json::to_value(radius).unwrap_or_default(),
        );
        props.insert(
            "width".to_string(),
            serde_json::to_value(width).unwrap_or_default(),
        );
        self.push_decorative_cmd("stroke_rounded_rect", rect, props);
    }

    fn stroke_ellipse(&mut self, rect: cvkg_core::Rect, _color: [f32; 4], width: f32) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "width".to_string(),
            serde_json::to_value(width).unwrap_or_default(),
        );
        self.push_decorative_cmd("stroke_ellipse", rect, props);
    }

    fn set_sdf_shape(&mut self, shape: cvkg_core::layout::SdfShape) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.sdf_shape = Some(shape);
        }
    }

    fn draw_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: [f32; 4], width: f32) {
        let rect = cvkg_core::Rect {
            x: x1.min(x2),
            y: y1.min(y2),
            width: (x1 - x2).abs(),
            height: (y1 - y2).abs(),
        };
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "x1".to_string(),
            serde_json::to_value(x1).unwrap_or_default(),
        );
        props.insert(
            "y1".to_string(),
            serde_json::to_value(y1).unwrap_or_default(),
        );
        props.insert(
            "x2".to_string(),
            serde_json::to_value(x2).unwrap_or_default(),
        );
        props.insert(
            "y2".to_string(),
            serde_json::to_value(y2).unwrap_or_default(),
        );
        props.insert(
            "color".to_string(),
            serde_json::to_value(color).unwrap_or_default(),
        );
        props.insert(
            "width".to_string(),
            serde_json::to_value(width).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_line", rect, props);
    }

    fn draw_texture(&mut self, _id: u32, _rect: cvkg_core::Rect) {}

    fn draw_image(&mut self, name: &str, rect: cvkg_core::Rect) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "src".to_string(),
            serde_json::to_value(name).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_image", rect, props);
    }

    fn load_image(&mut self, _name: &str, _data: &[u8]) {}

    fn load_svg(&mut self, name: &str, svg_data: &[u8]) {
        let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(svg_data);
        if title.is_some() || desc.is_some() {
            self.register_svg_a11y(name, title, desc);
        }
    }

    fn draw_svg(&mut self, name: &str, rect: cvkg_core::Rect) {
        self.begin_decorative(rect);
        self.apply_svg_a11y(name);
        let mut props = HashMap::new();
        props.insert(
            "src".to_string(),
            serde_json::to_value(name).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_svg", rect, props);
    }

    fn draw_svg_fit(
        &mut self,
        name: &str,
        rect: cvkg_core::Rect,
        fit: cvkg_core::SvgFit,
        animation_time_offset: f32,
    ) {
        self.begin_decorative(rect);
        self.apply_svg_a11y(name);
        let mut props = HashMap::new();
        props.insert(
            "src".to_string(),
            serde_json::to_value(name).unwrap_or_default(),
        );
        props.insert(
            "fit".to_string(),
            serde_json::to_value(format!("{:?}", fit)).unwrap_or_default(),
        );
        props.insert(
            "animation_time_offset".to_string(),
            serde_json::to_value(animation_time_offset).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_svg", rect, props);
    }

    fn svg_accessible_name(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        self.svg_a11y.get(name).cloned()
    }
    fn push_clip_rect(&mut self, rect: cvkg_core::Rect) {
        self.clip_stack.push(rect);
    }
    fn pop_clip_rect(&mut self) {
        self.clip_stack.pop();
    }
    fn current_clip_rect(&self) -> cvkg_core::Rect {
        self.clip_stack
            .last()
            .copied()
            .unwrap_or(cvkg_core::Rect::new(-10000.0, -10000.0, 20000.0, 20000.0))
    }
    fn memoize(&mut self, _id: u64, _data_hash: u64, render_fn: &dyn Fn(&mut dyn Renderer)) {
        render_fn(self);
    }
    fn push_opacity(&mut self, _opacity: f32) {}
    fn pop_opacity(&mut self) {}
    fn bifrost(&mut self, _rect: cvkg_core::Rect, _blur: f32, _sat: f32, _op: f32) {}
    fn pop_mjolnir_slice(&mut self) {}

    fn begin_world_space_panel(
        &mut self,
        _node_id: u64,
        transform: &cvkg_core::Transform3D,
        glass: Option<cvkg_materials::GlassMaterial>,
        pixels_per_unit: f32,
        world_size: (f32, f32),
    ) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.world_space = Some(WorldSpacePanel {
                transform: *transform,
                glass,
                pixels_per_unit,
                world_size,
                ..Default::default()
            });
        }
    }

    fn begin_world_space_panel_full(
        &mut self,
        params: cvkg_core::renderer_trait::WorldSpacePanelFullParams<'_>,
    ) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.world_space = Some(WorldSpacePanel {
                transform: *params.transform,
                glass: params.glass,
                spring: params.spring,
                physics: params.physics,
                pixels_per_unit: params.pixels_per_unit,
                world_size: params.world_size,
            });
        }
    }

    fn end_world_space_panel(&mut self, _node_id: u64) {}

    fn mjolnir_shatter(&mut self, rect: cvkg_core::Rect, pieces: u32, force: f32, color: [f32; 4]) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "pieces".to_string(),
            serde_json::to_value(pieces).unwrap_or_default(),
        );
        props.insert(
            "force".to_string(),
            serde_json::to_value(force).unwrap_or_default(),
        );
        props.insert(
            "color".to_string(),
            serde_json::to_value(color).unwrap_or_default(),
        );
        self.push_decorative_cmd("mjolnir_shatter", rect, props);
    }

    fn render_scene_node_3d(
        &mut self,
        position: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
        color: [f32; 4],
        _meshes: &[cvkg_core::Mesh],
    ) {
        let rect = cvkg_core::Rect {
            x: position[0] - scale[0] / 2.0,
            y: position[1] - scale[1] / 2.0,
            width: scale[0],
            height: scale[1],
        };
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "position".to_string(),
            serde_json::to_value(position).unwrap_or_default(),
        );
        props.insert(
            "rotation".to_string(),
            serde_json::to_value(rotation).unwrap_or_default(),
        );
        props.insert(
            "scale".to_string(),
            serde_json::to_value(scale).unwrap_or_default(),
        );
        props.insert(
            "color".to_string(),
            serde_json::to_value(color).unwrap_or_default(),
        );
        self.push_decorative_cmd("render_scene_node_3d", rect, props);
    }

    fn draw_mjolnir_bolt(&mut self, _from: [f32; 2], _to: [f32; 2], _color: [f32; 4]) {}

    fn draw_linear_gradient(
        &mut self,
        rect: cvkg_core::Rect,
        start_color: [f32; 4],
        end_color: [f32; 4],
        angle: f32,
    ) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "start_color".to_string(),
            serde_json::to_value(start_color).unwrap_or_default(),
        );
        props.insert(
            "end_color".to_string(),
            serde_json::to_value(end_color).unwrap_or_default(),
        );
        props.insert(
            "angle".to_string(),
            serde_json::to_value(angle).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_linear_gradient", rect, props);
    }

    fn draw_radial_gradient(
        &mut self,
        rect: cvkg_core::Rect,
        inner_color: [f32; 4],
        outer_color: [f32; 4],
    ) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "inner_color".to_string(),
            serde_json::to_value(inner_color).unwrap_or_default(),
        );
        props.insert(
            "outer_color".to_string(),
            serde_json::to_value(outer_color).unwrap_or_default(),
        );
        self.push_decorative_cmd("draw_radial_gradient", rect, props);
    }

    fn gungnir(&mut self, rect: cvkg_core::Rect, color: [f32; 4], radius: f32, intensity: f32) {
        self.begin_decorative(rect);
        let mut props = HashMap::new();
        props.insert(
            "radius".to_string(),
            serde_json::to_value(radius).unwrap_or_default(),
        );
        props.insert(
            "intensity".to_string(),
            serde_json::to_value(intensity).unwrap_or_default(),
        );
        props.insert(
            "color".to_string(),
            serde_json::to_value(color).unwrap_or_default(),
        );
        self.push_decorative_cmd("gungnir", rect, props);
    }

    fn set_aria_role(&mut self, role: &str) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_role = role.to_string();
        }
    }

    fn set_aria_label(&mut self, label: &str) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_props.label = Some(label.to_string());
        }
    }

    fn set_aria_valuemin(&mut self, min: f32) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_props.aria_valuemin = Some(min);
        }
    }

    fn set_aria_valuemax(&mut self, max: f32) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_props.aria_valuemax = Some(max);
        }
    }

    fn set_aria_valuenow(&mut self, now: f32) {
        if let Some(id) = self.stack.last()
            && let Some(node) = self.nodes.get_mut(id)
        {
            node.aria_props.aria_valuenow = Some(now);
        }
    }

    fn register_shared_element(&mut self, _id: &str, _rect: cvkg_core::Rect) {}

    fn set_key(&mut self, key: &str) {
        // Determine which node is currently on top of the stack.
        let old_id = match self.stack.last().copied() {
            Some(id) => id,
            None => return,
        };

        // Compute the stable ID from the component type and key.
        let component_type = match self.nodes.get(&old_id) {
            Some(n) => n.component_type.clone(),
            None => return,
        };
        let stable_id = match self.stable_id_for(&component_type, Some(key)) {
            Some(id) => id,
            None => {
                // Fallback: just set the key field without remapping.
                if let Some(node) = self.nodes.get_mut(&old_id) {
                    node.key = Some(key.to_string());
                }
                return;
            }
        };

        // If the IDs already match (push_vnode was called with key set), nothing to do.
        if stable_id == old_id {
            return;
        }

        // ── Migrate the node from old_id to stable_id ──

        // 1. Remove the node from the map and update its id + key.
        let mut node = match self.nodes.remove(&old_id) {
            Some(n) => n,
            None => return,
        };
        node.id = stable_id;
        node.key = Some(key.to_string());

        // 2. Re-insert under the stable id.
        self.nodes.insert(stable_id, node);

        // 3. Migrate any event handlers registered under the old id.
        if let Some(handlers) = self.event_handlers.remove(&old_id) {
            self.event_handlers.insert(stable_id, handlers);
        }

        // 4. Update the stack entry (the node is still being built).
        if let Some(top) = self.stack.last_mut()
            && *top == old_id
        {
            *top = stable_id;
        }

        // 5. Update the parent's children list so the tree stays consistent.
        // During building, the parent is the second-to-last item on the stack.
        let parent_id = if self.stack.len() >= 2 {
            self.stack.get(self.stack.len() - 2).copied()
        } else {
            None
        };
        if let Some(parent_id) = parent_id {
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                for child_ref in &mut parent.children {
                    if *child_ref == old_id {
                        *child_ref = stable_id;
                    }
                }
            }
        } else {
            // This is the root node.
            if self.root == Some(old_id) {
                self.root = Some(stable_id);
            }
        }
        // Also cover implicit-root/sibling trees whose parent is not on the
        // active stack during set_key().
        for node in self.nodes.values_mut() {
            for child_ref in &mut node.children {
                if *child_ref == old_id {
                    *child_ref = stable_id;
                }
            }
        }

        // 6. Children's parent pointers are built by into_vdom(), not here,
        //    so no action needed for the renderer's build phase.
    }

    fn register_handler(
        &mut self,
        event_type: &str,
        handler: std::sync::Arc<dyn Fn(cvkg_core::Event) + Send + Sync>,
    ) {
        self.flush_decorative_batch();
        let node_id = if let Some(id) = self.stack.last().copied() {
            id
        } else if let Some(root) = self.root {
            if self.implicit_root == Some(root) {
                root
            } else {
                self.ensure_implicit_root().unwrap_or(root)
            }
        } else {
            let id = self.next_id();
            let vp = self.viewport;
            self.nodes.insert(
                id,
                VNode {
                    id,
                    key: None,
                    component_type: "Root".to_string(),
                    props: HashMap::new(),
                    state: None,
                    layout: LayoutRect {
                        x: vp.x,
                        y: vp.y,
                        width: vp.width,
                        height: vp.height,
                    },
                    children: Vec::new(),
                    aria_role: "group".to_string(),
                    aria_props: AriaProps::default(),
                    portal_target: None,
                    world_space: None,
                    theme_override: None,
                    color_palette: u16::MAX,
                    sdf_shape: None,
                    companions: HashMap::new(),
                },
            );
            self.root = Some(id);
            self.stack.push(id);
            id
        };
        tracing::trace!(
            "[VDOM] Registering handler '{}' on node {:?}",
            event_type,
            node_id
        );
        let handlers = self.event_handlers.entry(node_id).or_default();
        if let Some(existing) = handlers.get(event_type).cloned() {
            // A node can register several handlers for the same event
            // (e.g. one click target per breadcrumb item, or popover
            // trigger + backdrop). Chain them instead of silently
            // dropping every handler except the most recent one.
            handlers.insert(
                event_type.to_string(),
                std::sync::Arc::new(move |event| {
                    existing(event.clone());
                    handler(event);
                }),
            );
        } else {
            handlers.insert(event_type.to_string(), handler);
        }
    }

    // ── Phase 15: Theme stack ─────────────────────────────────────────────

    fn push_theme(&mut self, theme: cvkg_core::ColorTheme) {
        let prev = self.current_theme;
        self.current_theme = theme;
        self.theme_stack.push(prev);
        cvkg_core::set_theme_context(cvkg_core::ThemeContext::from_color_theme(&theme));
    }

    fn pop_theme(&mut self) {
        if let Some(parent_theme) = self.theme_stack.pop() {
            self.current_theme = parent_theme;
            cvkg_core::set_theme_context(cvkg_core::ThemeContext::from_color_theme(&parent_theme));
        }
    }

    fn current_theme(&self) -> cvkg_core::ColorTheme {
        self.current_theme
    }

    // ── Phase 3b: Translation stack ───────────────────────────────────
    //
    // Tracks cumulative translation pushed by components/primitives via
    // `push_translation` / `pop_translation`. Components that adopt
    // `cvkg_layout::*::compute_layout_local` (Phase 3a) push their
    // node-local offset here so primitives reading `current_translation()`
    // render at the correct screen position.
    //
    // Note: VNodeRenderer is the capture-time renderer used by
    // `VDom::build`. Components here record *layout* rects and other
    // state into the VDOM, but most primitives no-op (returning a recorded
    // command). The translation stack isn't required for correctness in
    // this capture path itself; it's wired up so that consumers of
    // `Renderer::current_translation` see a stable value during the
    // walk (peeled by `pop_translation` at VDOM close).
    fn push_translation(&mut self, translation: glam::Vec2) {
        self.translation_stack.push([translation.x, translation.y]);
        // Capture-time geometry only. GpuRenderer owns the renderer
        // thread-local translation.
    }

    fn pop_translation(&mut self) {
        self.translation_stack.pop();
    }

    fn current_translation(&self) -> glam::Vec2 {
        self.translation_stack
            .last()
            .copied()
            .map(|[x, y]| glam::Vec2::new(x, y))
            .unwrap_or(glam::Vec2::ZERO)
    }

    fn viewport_size(&self) -> cvkg_core::Rect {
        self.viewport
    }
}

/// State management hook primitive for the Virtual DOM.
///
/// Returns a tuple containing:
/// 1. The current state value of type `T`.
/// 2. A setter `Arc<dyn Fn(T)>` to update the state.
pub fn use_state<T: Clone + Send + Sync + 'static>(
    id_hash: u64,
    default: T,
) -> (T, std::sync::Arc<dyn Fn(T) + Send + Sync>) {
    let current = {
        let s = cvkg_core::load_system_state();
        match s.get_component_state::<T>(id_hash) {
            Some(arc_val) => arc_val.read().unwrap_or_else(|e| e.into_inner()).clone(),
            None => {
                cvkg_core::update_system_state(|s| {
                    let mut s = s.clone();
                    s.set_component_state(id_hash, default.clone());
                    s
                });
                default.clone()
            }
        }
    };

    let setter = std::sync::Arc::new(move |new_val: T| {
        cvkg_core::update_system_state(move |s| {
            let mut s = s.clone();
            s.set_component_state(id_hash, new_val.clone());
            s
        });
    });

    (current, setter)
}

/// Height of the desktop menu-bar chrome. A backdrop overlay inside it is
/// treated as part of the bar; below it, the backdrop is a dismiss fallback.
const MENU_BAR_HEIGHT: f32 = 28.0;

/// Whether a component type names a backdrop/overlay layer.
fn is_backdrop_overlay(component_type: &str) -> bool {
    let name = component_type.to_ascii_lowercase();
    name.ends_with("overlay") || name.ends_with("backdrop")
}

/// Modal backdrops must block interaction with underlying content.
fn is_blocking_backdrop(component_type: &str) -> bool {
    let name = component_type.to_ascii_lowercase();
    name.contains("dialog")
        || name.contains("modal")
        || name.contains("sheet")
        || name.contains("drawer")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vnode::{AriaProps, LayoutRect, NodeId, VNode};
    use std::collections::HashMap;

    fn node(id: u64, children: Vec<NodeId>) -> VNode {
        VNode {
            id: NodeId::from(id),
            key: None,
            component_type: "group".to_string(),
            props: HashMap::new(),
            state: None,
            layout: LayoutRect {
                x: 0.0,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
            children,
            aria_role: "group".to_string(),
            aria_props: AriaProps::default(),
            portal_target: None,
            world_space: None,
            theme_override: None,
            color_palette: u16::MAX,
            sdf_shape: None,
            companions: HashMap::new(),
        }
    }

    #[test]
    fn focus_signature_restores_keyed_and_unkeyed_nodes() {
        let mut vdom = VDom::new();
        let root = NodeId::from(1);
        let mut a = node(2, vec![]);
        a.key = Some("row-1".into());
        a.component_type = "Input".into();
        a.aria_role = "textbox".into();
        a.aria_props.label = Some("Amount".into());
        vdom.root = Some(root);
        vdom.nodes.insert(root, node(1, vec![NodeId::from(2)]));
        vdom.nodes.insert(NodeId::from(2), a.clone());
        vdom.parents.insert(NodeId::from(2), root);
        vdom.focus_node(NodeId::from(2));
        let sig = vdom.focused_signature().expect("focused signature");
        assert_eq!(sig.key.as_deref(), Some("row-1"));

        // Simulate a rebuild with new node ids and changed label, same key.
        let mut rebuilt = VDom::new();
        let mut b = a.clone();
        b.id = NodeId::from(42);
        b.aria_props.label = Some("Renamed".into());
        rebuilt.root = Some(root);
        rebuilt.nodes.insert(root, node(1, vec![NodeId::from(42)]));
        rebuilt.nodes.insert(NodeId::from(42), b);
        rebuilt.parents.insert(NodeId::from(42), root);
        assert!(rebuilt.restore_focus_signature(&sig));
        assert_eq!(rebuilt.focused_node(), Some(NodeId::from(42)));
    }

    #[test]
    fn remove_patch_clears_subtree_handlers_and_focus() {
        let mut vdom = VDom::new();
        let root = NodeId::from(1);
        let child = NodeId::from(2);
        let grand = NodeId::from(3);
        vdom.root = Some(root);
        vdom.nodes.insert(root, node(1, vec![child]));
        vdom.nodes.insert(child, node(2, vec![grand]));
        vdom.nodes.insert(grand, node(3, vec![]));
        vdom.parents.insert(child, root);
        vdom.parents.insert(grand, child);
        vdom.event_handlers.insert(
            child,
            HashMap::from([(
                "click".to_string(),
                std::sync::Arc::new(|_| {})
                    as std::sync::Arc<dyn Fn(cvkg_core::Event) + Send + Sync>,
            )]),
        );
        vdom.event_handlers.insert(
            grand,
            HashMap::from([(
                "click".to_string(),
                std::sync::Arc::new(|_| {})
                    as std::sync::Arc<dyn Fn(cvkg_core::Event) + Send + Sync>,
            )]),
        );
        if let Ok(mut focus) = vdom.focused_node.lock() {
            *focus = Some(grand);
        }
        if let Ok(mut capture) = vdom.captured_node.lock() {
            *capture = Some(child);
        }

        vdom.apply_patches(vec![VDomPatch::Remove(child)]);

        assert!(vdom.nodes.contains_key(&root));
        assert!(!vdom.nodes.contains_key(&child));
        assert!(!vdom.nodes.contains_key(&grand));
        assert!(!vdom.event_handlers.contains_key(&child));
        assert!(!vdom.event_handlers.contains_key(&grand));
        assert_eq!(vdom.focused_node.lock().ok().and_then(|f| *f), None);
        assert_eq!(vdom.captured_node.lock().ok().and_then(|c| *c), None);
    }

    #[test]
    fn resolved_position_prefers_world_space_panel() {
        let mut vdom = VDom::new();
        let panel_id = NodeId::from(10);
        let child_id = NodeId::from(11);
        let mut panel = node(10, vec![child_id]);
        panel.world_space = Some(crate::vnode::WorldSpacePanel::default());
        let mut child = node(11, vec![]);
        child.layout = LayoutRect {
            x: 5.0,
            y: 7.0,
            width: 20.0,
            height: 30.0,
        };
        vdom.nodes.insert(panel_id, panel);
        vdom.nodes.insert(child_id, child);
        vdom.parents.insert(child_id, panel_id);
        vdom.root = Some(panel_id);

        let Some(pos) = vdom.resolved_position(child_id) else {
            panic!("resolved position missing");
        };
        match pos {
            crate::vnode::ResolvedPosition::WorldSpace(wsp) => {
                assert_eq!(wsp.panel_id, panel_id);
                assert_eq!(wsp.local_offset, (5.0, 7.0));
            }
            other => panic!("expected world-space, got {other:?}"),
        }
    }
    #[test]
    fn svg_title_desc_autopropagates_to_vdom_node_a11y() {
        let mut r = VNodeRenderer::with_viewport(cvkg_core::Rect::new(0.0, 0.0, 100.0, 100.0));
        let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"><title>Gauge</title><desc>Shows pressure</desc><rect id=\"r\" width=\"10\" height=\"10\"/></svg>";
        r.load_svg("gauge", svg.as_bytes());
        r.push_vnode(cvkg_core::Rect::new(0.0, 0.0, 20.0, 20.0), "Icon");
        cvkg_core::Renderer::draw_svg(&mut r, "gauge", cvkg_core::Rect::new(0.0, 0.0, 20.0, 20.0));
        r.pop_vnode();
        let vdom = r.into_vdom();
        let has_a11y = vdom.nodes.values().any(|n| {
            n.aria_role == "img" && n.aria_props.label.as_deref() == Some("Gauge: Shows pressure")
        });
        assert!(
            has_a11y,
            "expected VDOM node with img role and SVG title/desc label"
        );
    }
}
