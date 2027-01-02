use cvkg_core::{Alignment, Distribution, LayoutCache, LayoutView, Rect, Size, SizeProposal};
use std::collections::HashMap;
use taffy::prelude::*;

/// Wrapper that makes TaffyTree Send+Sync.
/// taffy 0.11's CompactLengthInner uses *const () for NaN-boxing (tag, not a real pointer).
///
/// SAFETY: The inner *const () is a data tag, never dereferenced as a pointer.
/// If taffy changes its internal representation, the size assertion below will fail at compile time.
pub struct SyncTaffyTree(taffy::TaffyTree);
const _: () = {
    // Verify TaffyTree size hasn't changed unexpectedly between versions.
    // If this fails, the unsafe Send+Sync impl must be re-evaluated.
    assert!(
        std::mem::size_of::<taffy::TaffyTree>() <= 4096,
        "TaffyTree size changed significantly — verify NaN-boxing before keeping Send+Sync"
    );
};
unsafe impl Send for SyncTaffyTree {}
unsafe impl Sync for SyncTaffyTree {}
impl std::ops::Deref for SyncTaffyTree {
    type Target = taffy::TaffyTree;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for SyncTaffyTree {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// The central Taffy engine that computes flexbox and grid layouts.
/// Stored opaquely inside `cvkg_core::LayoutCache::engine`.
// NOTE: The `compute_layout` functions on HStack/VStack/Grid have both
// absolute-mode (legacy, kept for backward compatibility) and local-mode
// variants. New code should use `compute_layout_local` /
// `compute_layout_rects_local`. See `docs/nodal-coordinate-migration.md`
// Phase 3.
pub struct TaffyLayoutEngine {
    pub tree: SyncTaffyTree,
    pub node_map: HashMap<u64, taffy::NodeId>,
}

impl Default for TaffyLayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TaffyLayoutEngine {
    /// Creates a new TaffyLayoutEngine.
    pub fn new() -> Self {
        Self {
            tree: SyncTaffyTree(taffy::TaffyTree::new()),
            node_map: HashMap::new(),
        }
    }

    /// Retrieves or initializes the TaffyLayoutEngine in the layout cache.
    pub fn get_or_insert_engine(cache: &mut LayoutCache) -> &mut Self {
        if !cache
            .engine
            .as_ref()
            .is_some_and(|e| e.is::<TaffyLayoutEngine>())
        {
            cache.engine = Some(Box::new(TaffyLayoutEngine::new()));
        }
        match cache
            .engine
            .as_mut()
            .and_then(|e| e.downcast_mut::<TaffyLayoutEngine>())
        {
            Some(engine) => engine,
            None => unreachable!("TaffyLayoutEngine was just inserted"),
        }
    }
}

pub fn taffy_alignment(alignment: cvkg_core::Alignment) -> Option<taffy::AlignItems> {
    match alignment {
        cvkg_core::Alignment::Leading => Some(taffy::AlignItems::START),
        cvkg_core::Alignment::Center => Some(taffy::AlignItems::CENTER),
        cvkg_core::Alignment::Trailing => Some(taffy::AlignItems::END),
        cvkg_core::Alignment::Top => Some(taffy::AlignItems::START),
        cvkg_core::Alignment::Bottom => Some(taffy::AlignItems::END),
        cvkg_core::Alignment::Stretch => Some(taffy::AlignItems::STRETCH),
    }
}

pub fn taffy_distribution(dist: cvkg_core::Distribution) -> Option<taffy::JustifyContent> {
    match dist {
        cvkg_core::Distribution::Leading => Some(taffy::JustifyContent::START),
        cvkg_core::Distribution::Center => Some(taffy::JustifyContent::CENTER),
        cvkg_core::Distribution::Trailing => Some(taffy::JustifyContent::END),
        cvkg_core::Distribution::SpaceBetween => Some(taffy::JustifyContent::SPACE_BETWEEN),
        cvkg_core::Distribution::Fill => Some(taffy::JustifyContent::STRETCH),
        _ => None,
    }
}

/// Taffy flex layout parameters.
#[derive(Clone, Copy)]
pub struct FlexParams {
    pub dir: taffy::FlexDirection,
    pub spacing: f32,
    pub alignment: cvkg_core::Alignment,
    pub distribution: cvkg_core::Distribution,
    pub bounds: Rect,
    pub container_hash: u64,
    /// When true, child rects are returned in LOCAL coordinates (offsets
    /// from parent's content origin: `(0,0)`-anchored) instead of ABSOLUTE
    /// rects (offset accumulated from `bounds.x/y`). Defaults to false to
    /// preserve existing callers' behavior.
    ///
    /// See `docs/nodal-coordinate-migration.md` Phase 3. Opt-in
    /// because flipping it true at the call site requires the caller
    /// to also update its `child.render(renderer, child_rect)` walk
    /// downstream — every absolute rect assumption has to be reversed
    /// in pairs.
    pub local_mode: bool,
}

/// Per-child layout constraints collected from `LayoutView`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChildLayoutConstraints {
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Option<f32>,
    pub align_self: Option<cvkg_core::Alignment>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
}

/// Collect intrinsic sizes and constraints for all children without running the Taffy solver.
pub fn collect_child_sizes(
    subviews: &[&dyn LayoutView],
    bounds: Rect,
    cache: &mut LayoutCache,
) -> (Vec<u64>, Vec<ChildLayoutConstraints>, Vec<Size>) {
    let mut sizes = Vec::with_capacity(subviews.len());
    let mut hashes = Vec::with_capacity(subviews.len());
    let mut constraints = Vec::with_capacity(subviews.len());

    for child in subviews {
        let hash = child.view_hash();
        hashes.push(hash);
        constraints.push(ChildLayoutConstraints {
            flex_grow: child.flex_weight(),
            flex_shrink: child.flex_shrink(),
            flex_basis: child.flex_basis(),
            align_self: child.align_self(),
            min_width: child.min_width(),
            min_height: child.min_height(),
            max_width: child.max_width(),
            max_height: child.max_height(),
        });

        let proposal = SizeProposal::new(Some(bounds.width), Some(bounds.height));
        let cached_size = if hash != 0 {
            cache.get_size(hash, proposal)
        } else {
            None
        };

        let size = match cached_size {
            Some(sz) => sz,
            None => {
                let sz = crate::with_layout_cycle_guard(hash, Size::ZERO, || {
                    child.size_that_fits(proposal, &[], cache)
                });
                if hash != 0 {
                    cache.set_size(hash, proposal, sz);
                }
                sz
            }
        };
        if hash != 0 {
            cache.register_parent(hash, 0);
        }
        sizes.push(size);
    }

    (hashes, constraints, sizes)
}

/// Compute the natural (intrinsic) size of a flex container from child sizes.
pub fn intrinsic_flex_size(dir: taffy::FlexDirection, spacing: f32, sizes: &[Size]) -> Size {
    if sizes.is_empty() {
        return Size::ZERO;
    }
    let n = sizes.len();
    match dir {
        taffy::FlexDirection::Row | taffy::FlexDirection::RowReverse => {
            let total_width: f32 = sizes.iter().map(|s| s.width).sum();
            let max_height: f32 = sizes.iter().map(|s| s.height).fold(0.0, f32::max);
            Size {
                width: total_width + spacing * (n.saturating_sub(1) as f32),
                height: max_height,
            }
        }
        taffy::FlexDirection::Column | taffy::FlexDirection::ColumnReverse => {
            let max_width: f32 = sizes.iter().map(|s| s.width).fold(0.0, f32::max);
            let total_height: f32 = sizes.iter().map(|s| s.height).sum();
            Size {
                width: max_width,
                height: total_height + spacing * (n.saturating_sub(1) as f32),
            }
        }
    }
}

pub fn compute_taffy_flex(
    params: &FlexParams,
    subviews: &[&dyn LayoutView],
    cache: &mut LayoutCache,
) -> Vec<Rect> {
    if cache.is_over_budget() {
        let all_cached = subviews.iter().all(|child| {
            let hash = child.view_hash();
            hash != 0 && cache.previous_rects.contains_key(&hash)
        });
        if all_cached {
            let mut rects = Vec::with_capacity(subviews.len());
            for child in subviews {
                let hash = child.view_hash();
                if let Some(rect) = cache.previous_rects.get(&hash) {
                    rects.push(*rect);
                }
            }
            return rects;
        }
    }

    let (hashes, constraints, sizes) = collect_child_sizes(subviews, params.bounds, cache);

    for &hash in &hashes {
        if hash != 0 && params.container_hash != 0 {
            cache.register_parent(hash, params.container_hash);
        }
    }

    let engine = TaffyLayoutEngine::get_or_insert_engine(cache);
    let mut child_nodes = Vec::with_capacity(subviews.len());

    let is_row = matches!(
        params.dir,
        taffy::FlexDirection::Row | taffy::FlexDirection::RowReverse
    );
    let stretch_cross = params.alignment == cvkg_core::Alignment::Stretch;
    for ((&hash, &c), &size) in hashes.iter().zip(&constraints).zip(&sizes) {
        let flex_basis = c
            .flex_basis
            .map(taffy::Dimension::length)
            .unwrap_or_else(|| {
                if c.flex_grow > 0.0 {
                    taffy::Dimension::percent(0.0)
                } else {
                    taffy::Dimension::auto()
                }
            });
        let mut style = if c.flex_grow > 0.0 {
            taffy::Style {
                size: taffy::Size {
                    width: if is_row || stretch_cross {
                        taffy::Dimension::auto()
                    } else {
                        taffy::Dimension::length(size.width)
                    },
                    height: if !is_row || stretch_cross {
                        taffy::Dimension::auto()
                    } else {
                        taffy::Dimension::length(size.height)
                    },
                },
                flex_grow: c.flex_grow,
                flex_shrink: c.flex_shrink,
                flex_basis,
                ..Default::default()
            }
        } else {
            taffy::Style {
                size: taffy::Size {
                    width: if stretch_cross && !is_row {
                        taffy::Dimension::auto()
                    } else {
                        taffy::Dimension::length(size.width)
                    },
                    height: if stretch_cross && is_row {
                        taffy::Dimension::auto()
                    } else {
                        taffy::Dimension::length(size.height)
                    },
                },
                flex_shrink: c.flex_shrink,
                flex_basis,
                ..Default::default()
            }
        };
        if let Some(v) = c.min_width {
            style.min_size.width = taffy::prelude::length(v);
        }
        if let Some(v) = c.min_height {
            style.min_size.height = taffy::prelude::length(v);
        }
        if let Some(v) = c.max_width {
            style.max_size.width = taffy::prelude::length(v);
        }
        if let Some(v) = c.max_height {
            style.max_size.height = taffy::prelude::length(v);
        }
        if let Some(a) = c.align_self {
            style.align_self = taffy_alignment(a);
        }

        let node = if hash != 0 {
            if let Some(&existing) = engine.node_map.get(&hash) {
                let _ = engine.tree.set_style(existing, style);
                existing
            } else {
                let new_node = engine.tree.new_leaf(style).unwrap_or_else(|e| {
                    tracing::warn!("[Layout] new_leaf failed: {e}, using fallback node");
                    taffy::NodeId::new(0)
                });
                engine.node_map.insert(hash, new_node);
                new_node
            }
        } else {
            engine.tree.new_leaf(style).unwrap_or_else(|e| {
                tracing::warn!("[Layout] new_leaf failed: {e}, using fallback node");
                taffy::NodeId::new(0)
            })
        };
        child_nodes.push(node);
    }

    let gap_val = taffy::LengthPercentage::length(params.spacing);
    let container_style = taffy::Style {
        display: taffy::Display::Flex,
        flex_direction: params.dir,
        gap: taffy::Size {
            width: if params.dir == taffy::FlexDirection::Row {
                gap_val
            } else {
                taffy::LengthPercentage::length(0.0)
            },
            height: if params.dir == taffy::FlexDirection::Column {
                gap_val
            } else {
                taffy::LengthPercentage::length(0.0)
            },
        },
        align_items: taffy_alignment(params.alignment).unwrap_or(taffy::AlignItems::NORMAL),
        justify_content: taffy_distribution(params.distribution)
            .unwrap_or(taffy::JustifyContent::NORMAL),
        size: taffy::Size {
            width: taffy::Dimension::length(params.bounds.width),
            height: taffy::Dimension::length(params.bounds.height),
        },
        ..Default::default()
    };

    let root_node = if params.container_hash != 0 {
        if let Some(&existing) = engine.node_map.get(&params.container_hash) {
            let _ = engine.tree.set_style(existing, container_style);
            let _ = engine.tree.set_children(existing, &child_nodes);
            existing
        } else {
            let new_node = match engine
                .tree
                .new_with_children(container_style, &child_nodes)
            {
                Ok(n) => n,
                Err(e) => {
                    tracing::warn!("[Layout] new_with_children failed: {e}, using zero rects");
                    return vec![Rect::zero(); subviews.len()];
                }
            };
            engine.node_map.insert(params.container_hash, new_node);
            new_node
        }
    } else {
        match engine
            .tree
            .new_with_children(container_style, &child_nodes)
        {
            Ok(n) => n,
            Err(e) => {
                tracing::warn!("[Layout] new_with_children failed: {e}, using zero rects");
                return vec![Rect::zero(); subviews.len()];
            }
        }
    };

    engine
        .tree
        .compute_layout(root_node, taffy::Size::MAX_CONTENT)
        .unwrap_or_else(|e| {
            tracing::warn!("[Layout] compute_layout failed: {e}, using zero rects");
        });

    let mut rects = Vec::with_capacity(subviews.len());
    for &node in &child_nodes {
        match engine.tree.layout(node) {
            Ok(layout) => {
                let rect = Rect {
                    x: if params.local_mode {
                        layout.location.x
                    } else {
                        params.bounds.x + layout.location.x
                    },
                    y: if params.local_mode {
                        layout.location.y
                    } else {
                        params.bounds.y + layout.location.y
                    },
                    width: layout.size.width,
                    height: layout.size.height,
                };
                if !rect.x.is_finite()
                    || !rect.y.is_finite()
                    || !rect.width.is_finite()
                    || !rect.height.is_finite()
                {
                    tracing::warn!("[Layout] NaN/Inf rect at node {:?}, using zero", node);
                    rects.push(Rect::zero());
                } else {
                    rects.push(rect);
                }
            }
            Err(e) => {
                tracing::warn!(
                    "[Layout] layout failed for node {:?}: {e}, using zero",
                    node
                );
                rects.push(Rect::zero());
            }
        }
    }

    if params.container_hash == 0 {
        let _ = engine.tree.remove(root_node);
    }

    rects
}

/// HStack - lays out children horizontally
pub struct HStack {
    spacing: f32,
    alignment: Alignment,
    distribution: Distribution,
}

impl HStack {
    /// Create a new HStack with the given spacing, alignment, and distribution.
    pub fn new(spacing: f32, alignment: Alignment, distribution: Distribution) -> Self {
        Self {
            spacing,
            alignment,
            distribution,
        }
    }

    /// Compute the layout rects for children without placing them,
    /// returning LOCAL rects (offsets relative to parent's content
    /// origin) instead of ABSOLUTE rects.
    ///
    /// Opt-in counterpart of `compute_layout`. Used by callers adopting
    /// `docs/nodal-coordinate-migration.md` Phase 3 — every caller that
    /// takes the rects and forwards them to `child.render(renderer,
    /// child_rect)` must be updated to NOT call `push_vnode`/`fill_rect`
    /// with absolute coords anymore. See `docs/nodal-coordinate-migration-status.md`.
    ///
    /// Returns Rects whose `width`/`height` are real sizes; `x`/`y` are
    /// anchored to (0, 0) regardless of what coordinates the caller
    /// passes in `bounds.x/y`. `bounds.width` and `bounds.height` are
    /// honored by taffy for size constraints.
    pub fn compute_layout_local(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
        width: Option<f32>,
        height: Option<f32>,
    ) -> Vec<Rect> {
        compute_taffy_flex(
            &FlexParams {
                dir: taffy::FlexDirection::Row,
                spacing,
                alignment,
                distribution,
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: width.unwrap_or(f32::MAX),
                    height: height.unwrap_or(f32::MAX),
                },
                container_hash: 0,
                local_mode: true,
            },
            subviews,
            cache,
        )
    }

    /// Compute the layout rects for children without placing them.
    ///
    /// Legacy absolute-mode API. New code should use `compute_layout_local`.
    /// See `docs/nodal-coordinate-migration.md` Phase 3.
    pub fn compute_layout(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        bounds: Rect,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        Self::compute_layout_incremental(
            spacing,
            alignment,
            distribution,
            bounds,
            0,
            subviews,
            cache,
        )
    }

    pub fn compute_layout_incremental(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        bounds: Rect,
        container_hash: u64,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        compute_taffy_flex(
            &FlexParams {
                dir: taffy::FlexDirection::Row,
                spacing,
                alignment,
                distribution,
                bounds,
                container_hash,
                local_mode: false,
            },
            subviews,
            cache,
        )
    }

    /// Opt-in counterpart of `compute_layout_incremental`. Used by callers
    /// adopting local-rect semantics (Phase 3c).
    pub fn compute_layout_incremental_local(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        bounds: Rect,
        container_hash: u64,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        compute_taffy_flex(
            &FlexParams {
                dir: taffy::FlexDirection::Row,
                spacing,
                alignment,
                distribution,
                bounds,
                container_hash,
                local_mode: true,
            },
            subviews,
            cache,
        )
    }
}

impl LayoutView for HStack {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: proposal.width.unwrap_or(10000.0),
            height: proposal.height.unwrap_or(10000.0),
        };
        let (_, _, sizes) = collect_child_sizes(subviews, bounds, cache);
        intrinsic_flex_size(taffy::FlexDirection::Row, self.spacing, &sizes)
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let views: Vec<&dyn LayoutView> =
            subviews.iter().map(|v| &**v as &dyn LayoutView).collect();
        let rects = Self::compute_layout_incremental(
            self.spacing,
            self.alignment,
            self.distribution,
            bounds,
            self.view_hash(),
            &views,
            cache,
        );
        crate::animation::apply_layout_animations(rects, subviews, cache);
    }
}

/// VStack - lays out children vertically
pub struct VStack {
    spacing: f32,
    alignment: Alignment,
    distribution: Distribution,
}

impl VStack {
    /// Create a new VStack with the given spacing, alignment, and distribution.
    pub fn new(spacing: f32, alignment: Alignment, distribution: Distribution) -> Self {
        Self {
            spacing,
            alignment,
            distribution,
        }
    }

    /// Compute the layout rects for children without placing them,
    /// returning LOCAL rects (offsets relative to parent's content
    /// origin) instead of ABSOLUTE rects.
    ///
    /// Opt-in counterpart of `compute_layout`. Used by callers adopting
    /// `docs/nodal-coordinate-migration.md` Phase 3 — every caller that
    /// takes the rects and forwards them to `child.render(renderer,
    /// child_rect)` must be updated to NOT call `push_vnode`/`fill_rect`
    /// with absolute coords anymore. See `docs/nodal-coordinate-migration-status.md`.
    ///
    /// Returns Rects whose `width`/`height` are real sizes; `x`/`y` are
    /// anchored to (0, 0) regardless of what coordinates the caller
    /// passes in `bounds.x/y`. `bounds.width` and `bounds.height` are
    /// honored by taffy for size constraints.
    pub fn compute_layout_local(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
        width: Option<f32>,
        height: Option<f32>,
    ) -> Vec<Rect> {
        compute_taffy_flex(
            &FlexParams {
                dir: taffy::FlexDirection::Column,
                spacing,
                alignment,
                distribution,
                bounds: Rect {
                    x: 0.0,
                    y: 0.0,
                    width: width.unwrap_or(f32::MAX),
                    height: height.unwrap_or(f32::MAX),
                },
                container_hash: 0,
                local_mode: true,
            },
            subviews,
            cache,
        )
    }

    /// Compute the layout rects for children without placing them.
    ///
    /// Legacy absolute-mode API. New code should use `compute_layout_local`.
    /// See `docs/nodal-coordinate-migration.md` Phase 3.
    pub fn compute_layout(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        bounds: Rect,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        Self::compute_layout_incremental(
            spacing,
            alignment,
            distribution,
            bounds,
            0,
            subviews,
            cache,
        )
    }

    pub fn compute_layout_incremental(
        spacing: f32,
        alignment: Alignment,
        distribution: Distribution,
        bounds: Rect,
        container_hash: u64,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        compute_taffy_flex(
            &FlexParams {
                dir: taffy::FlexDirection::Column,
                spacing,
                alignment,
                distribution,
                bounds,
                container_hash,
                local_mode: false,
            },
            subviews,
            cache,
        )
    }
}

impl LayoutView for VStack {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let bounds = Rect {
            x: 0.0,
            y: 0.0,
            width: proposal.width.unwrap_or(10000.0),
            height: proposal.height.unwrap_or(10000.0),
        };
        let (_, _, sizes) = collect_child_sizes(subviews, bounds, cache);
        intrinsic_flex_size(taffy::FlexDirection::Column, self.spacing, &sizes)
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let views: Vec<&dyn LayoutView> =
            subviews.iter().map(|v| &**v as &dyn LayoutView).collect();
        let rects = Self::compute_layout_incremental(
            self.spacing,
            self.alignment,
            self.distribution,
            bounds,
            self.view_hash(),
            &views,
            cache,
        );
        crate::animation::apply_layout_animations(rects, subviews, cache);
    }
}

/// ZStack - lays out children on top of each other
pub struct ZStack {}

impl Default for ZStack {
    fn default() -> Self {
        Self::new()
    }
}

impl ZStack {
    /// Create a new ZStack.
    pub fn new() -> Self {
        Self {}
    }
}

impl LayoutView for ZStack {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let mut width = 0.0f32;
        let mut height = 0.0f32;
        let self_hash = self.view_hash();

        for child in subviews.iter() {
            let child_hash = child.view_hash();
            if self_hash != 0 && child_hash != 0 {
                cache.register_parent(child_hash, self_hash);
            }
            let child_size = crate::with_layout_cycle_guard(child_hash, Size::ZERO, || {
                child.size_that_fits(proposal, &[], cache)
            });
            width = width.max(child_size.width);
            height = height.max(child_size.height);
        }

        Size { width, height }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let self_hash = self.view_hash();
        for child in subviews.iter_mut() {
            let child_hash = child.view_hash();
            if self_hash != 0 && child_hash != 0 {
                cache.register_parent(child_hash, self_hash);
            }
            let is_visible = if let Some(viewport) = cache.viewport {
                bounds.intersects(&viewport)
            } else {
                true
            };
            if is_visible {
                crate::with_layout_cycle_guard_void(child_hash, || {
                    child.place_subviews(bounds, &mut [], cache);
                });
            }
        }
    }
}

/// Spacer - a layout view that expands to fill available space
pub struct Spacer;

impl LayoutView for Spacer {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(0.0),
            height: proposal.height.unwrap_or(0.0),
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

/// Flex - a container that distributes space among its children flexibly
pub struct Flex {
    pub orientation: cvkg_core::Orientation,
    pub spacing: f32,
}

impl Flex {
    pub fn new(orientation: cvkg_core::Orientation, spacing: f32) -> Self {
        Self {
            orientation,
            spacing,
        }
    }
}

impl LayoutView for Flex {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(100.0),
            height: proposal.height.unwrap_or(100.0),
        }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        if subviews.is_empty() {
            return;
        }

        let self_hash = self.view_hash();
        let n = subviews.len() as f32;
        match self.orientation {
            cvkg_core::Orientation::Horizontal => {
                let total_spacing = self.spacing * (n - 1.0);
                let item_width = (bounds.width - total_spacing) / n;
                for (i, child) in subviews.iter_mut().enumerate() {
                    let child_rect = Rect {
                        x: bounds.x + i as f32 * (item_width + self.spacing),
                        y: bounds.y,
                        width: item_width,
                        height: bounds.height,
                    };
                    let child_hash = child.view_hash();
                    if self_hash != 0 && child_hash != 0 {
                        cache.register_parent(child_hash, self_hash);
                    }
                    let is_visible = if let Some(viewport) = cache.viewport {
                        child_rect.intersects(&viewport)
                    } else {
                        true
                    };
                    if is_visible {
                        crate::with_layout_cycle_guard_void(child_hash, || {
                            child.place_subviews(child_rect, &mut [], cache);
                        });
                    }
                }
            }
            cvkg_core::Orientation::Vertical => {
                let total_spacing = self.spacing * (n - 1.0);
                let item_height = (bounds.height - total_spacing) / n;
                for (i, child) in subviews.iter_mut().enumerate() {
                    let child_rect = Rect {
                        x: bounds.x,
                        y: bounds.y + i as f32 * (item_height + self.spacing),
                        width: bounds.width,
                        height: item_height,
                    };
                    let child_hash = child.view_hash();
                    if self_hash != 0 && child_hash != 0 {
                        cache.register_parent(child_hash, self_hash);
                    }
                    let is_visible = if let Some(viewport) = cache.viewport {
                        child_rect.intersects(&viewport)
                    } else {
                        true
                    };
                    if is_visible {
                        crate::with_layout_cycle_guard_void(child_hash, || {
                            child.place_subviews(child_rect, &mut [], cache);
                        });
                    }
                }
            }
        }
    }
}

/// Track sizing strategy for a single grid track (row or column).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridTrack {
    /// Exact pixel size.
    Fixed(f32),
    /// Proportional weight compared to other flex tracks.
    Flex(f32),
    /// Size based on the intrinsic size of the grid item.
    Auto,
    /// Size clamped between minimum and maximum bounds.
    MinMax(f32, f32),
}

pub fn taffy_track(track: GridTrack) -> taffy::TrackSizingFunction {
    match track {
        GridTrack::Fixed(v) => taffy::prelude::length(v),
        GridTrack::Flex(v) => taffy::prelude::fr(v),
        GridTrack::Auto => taffy::prelude::auto(),
        GridTrack::MinMax(min, max) => {
            taffy::prelude::minmax(taffy::prelude::length(min), taffy::prelude::length(max))
        }
    }
}

/// A layout engine that computes coordinates for children positioned in a 2D grid.
pub struct Grid {
    pub columns: Vec<GridTrack>,
    pub rows: Vec<GridTrack>,
    pub column_gap: f32,
    pub row_gap: f32,
}

impl Grid {
    /// Creates a new Grid layout engine.
    pub fn new(
        columns: Vec<GridTrack>,
        rows: Vec<GridTrack>,
        column_gap: f32,
        row_gap: f32,
    ) -> Self {
        Self {
            columns,
            rows,
            column_gap,
            row_gap,
        }
    }

    /// Convenience: N equal fractional columns (`repeat(n, 1fr)`).
    pub fn columns_fr(count: usize, fr: f32) -> Vec<GridTrack> {
        vec![GridTrack::Flex(fr); count]
    }

    /// Convenience: N fixed columns.
    pub fn columns_fixed(values: &[f32]) -> Vec<GridTrack> {
        values.iter().copied().map(GridTrack::Fixed).collect()
    }

    /// Convenience: repeat a track pattern N times.
    pub fn repeat(count: usize, track: GridTrack) -> Vec<GridTrack> {
        vec![track; count]
    }

    /// Convenience: single-row auto grid with equal columns.
    pub fn auto_columns(count: usize, column_gap: f32) -> Self {
        Self::new(
            Self::columns_fr(count, 1.0),
            vec![GridTrack::Auto],
            column_gap,
            0.0,
        )
    }

    /// Sets column gap.
    pub fn with_column_gap(mut self, gap: f32) -> Self {
        self.column_gap = gap;
        self
    }

    /// Sets row gap.
    pub fn with_row_gap(mut self, gap: f32) -> Self {
        self.row_gap = gap;
        self
    }

    /// Computes the rects for children based on track sizing and grid
    /// placements, returning LOCAL rects (anchored to (0, 0)) instead
    /// of ABSOLUTE rects.
    ///
    /// Opt-in counterpart of `compute_layout_rects`. See
    /// `docs/nodal-coordinate-migration.md` Phase 3 and
    /// `docs/nodal-coordinate-migration-status.md`.
    /// Compute child rects in the container's local coordinate space.
    ///
    /// `bounds` supplies the ACTUAL container size for track resolution —
    /// flex tracks cannot resolve against a zero-sized container. Returned
    /// locations remain relative to the container origin.
    pub fn compute_layout_rects_local(
        &self,
        bounds: Rect,
        subviews: &[&dyn LayoutView],
        placements: &[Option<cvkg_core::GridPlacement>],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        self.compute_layout_rects_incremental(bounds, 0, subviews, placements, cache, true)
    }

    /// Computes the rects for children based on track sizing and grid placements.
    ///
    /// Legacy absolute-mode API. New code should use `compute_layout_rects_local`.
    /// See `docs/nodal-coordinate-migration.md` Phase 3.
    pub fn compute_layout_rects(
        &self,
        bounds: Rect,
        subviews: &[&dyn LayoutView],
        placements: &[Option<cvkg_core::GridPlacement>],
        cache: &mut LayoutCache,
    ) -> Vec<Rect> {
        self.compute_layout_rects_incremental(bounds, 0, subviews, placements, cache, false)
    }

    pub fn compute_layout_rects_incremental(
        &self,
        bounds: Rect,
        container_hash: u64,
        subviews: &[&dyn LayoutView],
        placements: &[Option<cvkg_core::GridPlacement>],
        cache: &mut LayoutCache,
        local_mode: bool,
    ) -> Vec<Rect> {
        if cache.is_over_budget() {
            let mut rects = Vec::with_capacity(subviews.len());
            for child in subviews {
                let hash = child.view_hash();
                let r = if hash != 0 {
                    cache
                        .previous_rects
                        .get(&hash)
                        .copied()
                        .unwrap_or(Rect::zero())
                } else {
                    Rect::zero()
                };
                rects.push(r);
            }
            return rects;
        }

        let mut hashes = Vec::with_capacity(subviews.len());
        for child in subviews {
            let hash = child.view_hash();
            hashes.push(hash);
            if container_hash != 0 && hash != 0 {
                cache.register_parent(hash, container_hash);
            }
        }

        // Taffy leaves have no content, so their measured size must come from
        // the child LayoutViews; otherwise every grid item lays out at 0x0.
        let proposal = cvkg_core::layout::SizeProposal {
            width: Some(bounds.width),
            height: Some(bounds.height),
        };
        let child_sizes: Vec<cvkg_core::Size> = subviews
            .iter()
            .map(|child| child.size_that_fits(proposal, &[], cache))
            .collect();

        let engine = TaffyLayoutEngine::get_or_insert_engine(cache);
        let mut child_nodes = Vec::with_capacity(subviews.len());

        for (hash, placement) in hashes.iter().zip(placements.iter()) {
            let style = if let Some(p) = placement.as_ref() {
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::auto(),
                        height: taffy::Dimension::auto(),
                    },
                    grid_column: taffy::Line {
                        start: taffy::prelude::line((p.column + 1) as i16),
                        end: taffy::prelude::span(p.column_span as u16),
                    },
                    grid_row: taffy::Line {
                        start: taffy::prelude::line((p.row + 1) as i16),
                        end: taffy::prelude::span(p.row_span as u16),
                    },
                    ..Default::default()
                }
            } else {
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::auto(),
                        height: taffy::Dimension::auto(),
                    },
                    ..Default::default()
                }
            };

            let node = if *hash != 0 {
                if let Some(&existing) = engine.node_map.get(hash) {
                    let _ = engine.tree.set_style(existing, style);
                    existing
                } else {
                    let new_node = match engine.tree.new_leaf(style) {
                        Ok(n) => n,
                        Err(e) => {
                            tracing::warn!("[Layout] grid new_leaf failed: {e}, using zero rects");
                            return vec![Rect::zero(); subviews.len()];
                        }
                    };
                    engine.node_map.insert(*hash, new_node);
                    new_node
                }
            } else {
                match engine.tree.new_leaf(style) {
                    Ok(n) => n,
                    Err(e) => {
                        tracing::warn!("[Layout] grid new_leaf failed: {e}, using zero rects");
                        return vec![Rect::zero(); subviews.len()];
                    }
                }
            };
            child_nodes.push(node);
        }

        let container_style = taffy::Style {
            display: taffy::Display::Grid,
            grid_template_columns: self
                .columns
                .iter()
                .copied()
                .map(|t| taffy::GridTemplateComponent::Single(taffy_track(t)))
                .collect(),
            grid_template_rows: self
                .rows
                .iter()
                .copied()
                .map(|t| taffy::GridTemplateComponent::Single(taffy_track(t)))
                .collect(),
            gap: taffy::Size {
                width: taffy::LengthPercentage::length(self.column_gap),
                height: taffy::LengthPercentage::length(self.row_gap),
            },
            size: taffy::Size {
                width: taffy::Dimension::length(bounds.width),
                height: taffy::Dimension::length(bounds.height),
            },
            ..Default::default()
        };

        let root_node = if container_hash != 0 {
            if let Some(&existing) = engine.node_map.get(&container_hash) {
                let _ = engine.tree.set_style(existing, container_style);
                let _ = engine.tree.set_children(existing, &child_nodes);
                existing
            } else {
                let new_node = match engine
                    .tree
                    .new_with_children(container_style, &child_nodes)
                {
                    Ok(n) => n,
                    Err(e) => {
                        tracing::warn!(
                            "[Layout] grid new_with_children failed: {e}, using zero rects"
                        );
                        return vec![Rect::zero(); subviews.len()];
                    }
                };
                engine.node_map.insert(container_hash, new_node);
                new_node
            }
        } else {
            match engine
                .tree
                .new_with_children(container_style, &child_nodes)
            {
                Ok(n) => n,
                Err(e) => {
                    tracing::warn!(
                        "[Layout] grid new_with_children failed: {e}, using zero rects"
                    );
                    return vec![Rect::zero(); subviews.len()];
                }
            }
        };

        let measure_nodes = child_nodes.clone();
        engine
            .tree
            .compute_layout_with_measure(
                root_node,
                taffy::Size::MAX_CONTENT,
                |known, node, _context, _style| {
                    let size = match measure_nodes
                        .iter()
                        .position(|candidate| *candidate == node)
                    {
                        Some(index) => taffy::Size {
                            width: known
                                .known_dimensions
                                .width
                                .unwrap_or(child_sizes[index].width),
                            height: known
                                .known_dimensions
                                .height
                                .unwrap_or(child_sizes[index].height),
                        },
                        None => taffy::Size {
                            width: known.known_dimensions.width.unwrap_or(0.0),
                            height: known.known_dimensions.height.unwrap_or(0.0),
                        },
                    };
                    taffy::LayoutOutput::from_sizes(size, taffy::ScrollableOverflow::ZERO)
                },
            )
            .unwrap_or_else(|e| {
                tracing::warn!("[Layout] compute_layout failed: {e}, using zero rects");
            });

        let mut rects = Vec::with_capacity(subviews.len());
        for &node in &child_nodes {
            let default_layout = taffy::Layout::new();
            let layout = match engine.tree.layout(node) {
                Ok(l) => l,
                Err(e) => {
                    tracing::warn!("[Layout] failed to get layout for node: {e}");
                    &default_layout
                }
            };
            let rect = Rect {
                x: if local_mode {
                    layout.location.x
                } else {
                    bounds.x + layout.location.x
                },
                y: if local_mode {
                    layout.location.y
                } else {
                    bounds.y + layout.location.y
                },
                width: layout.size.width,
                height: layout.size.height,
            };
            if !rect.x.is_finite()
                || !rect.y.is_finite()
                || !rect.width.is_finite()
                || !rect.height.is_finite()
            {
                tracing::warn!("[Layout] NaN/Inf grid rect at node {:?}, using zero", node);
                rects.push(Rect::zero());
            } else {
                rects.push(rect);
            }
        }

        if container_hash == 0 {
            let _ = engine.tree.remove(root_node);
        }
        rects
    }
}

impl LayoutView for Grid {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(200.0),
            height: proposal.height.unwrap_or(200.0),
        }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let views: Vec<&dyn LayoutView> =
            subviews.iter().map(|v| &**v as &dyn LayoutView).collect();
        let placements = vec![None; subviews.len()];
        let rects = self.compute_layout_rects_incremental(
            bounds,
            self.view_hash(),
            &views,
            &placements,
            cache,
            false,
        );
        crate::animation::apply_layout_animations(rects, subviews, cache);
    }
}
