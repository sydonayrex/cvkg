pub use cvkg_core::layout::EdgeInsets;
use cvkg_core::{LayoutCache, LayoutView, Rect, Size, SizeProposal};

/// A layout view that adds padding around its child.
pub struct Padding {
    pub insets: EdgeInsets,
}

impl Padding {
    /// Creates a new Padding layout view with margins on each side.
    pub fn new(insets: EdgeInsets) -> Self {
        Self { insets }
    }

    /// Creates a Padding layout with uniform margin.
    pub fn uniform(value: f32) -> Self {
        Self {
            insets: EdgeInsets::all(value),
        }
    }

    /// Creates a Padding layout with symmetric horizontal and vertical margins.
    pub fn symmetric(horizontal: f32, vertical: f32) -> Self {
        Self {
            insets: EdgeInsets {
                top: vertical,
                bottom: vertical,
                leading: horizontal,
                trailing: horizontal,
            },
        }
    }
}

impl LayoutView for Padding {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let inner_proposal = SizeProposal::new(
            proposal
                .width
                .map(|w| (w - self.insets.leading - self.insets.trailing).max(0.0)),
            proposal
                .height
                .map(|h| (h - self.insets.top - self.insets.bottom).max(0.0)),
        );
        let self_hash = self.view_hash();
        let child_size = if subviews.is_empty() {
            Size::ZERO
        } else {
            let child_hash = subviews[0].view_hash();
            if self_hash != 0 && child_hash != 0 {
                cache.register_parent(child_hash, self_hash);
            }
            crate::with_layout_cycle_guard(child_hash, Size::ZERO, || {
                subviews[0].size_that_fits(inner_proposal, &[], cache)
            })
        };
        Size {
            width: child_size.width + self.insets.leading + self.insets.trailing,
            height: child_size.height + self.insets.top + self.insets.bottom,
        }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let inner = Rect {
            x: bounds.x + self.insets.leading,
            y: bounds.y + self.insets.top,
            width: (bounds.width - self.insets.leading - self.insets.trailing).max(0.0),
            height: (bounds.height - self.insets.top - self.insets.bottom).max(0.0),
        };
        let self_hash = self.view_hash();
        for child in subviews.iter_mut() {
            let child_hash = child.view_hash();
            if self_hash != 0 && child_hash != 0 {
                cache.register_parent(child_hash, self_hash);
            }
            let is_visible = if let Some(viewport) = cache.viewport {
                inner.intersects(&viewport)
            } else {
                true
            };
            if is_visible {
                crate::with_layout_cycle_guard_void(child_hash, || {
                    child.place_subviews(inner, &mut [], cache);
                });
            }
        }
    }
}

/// A layout view that respects safe area insets (notches, status bars).
pub struct SafeArea {
    pub edges: SafeAreaEdges,
}

/// Active safe-area edge constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeAreaEdges {
    pub top: bool,
    pub bottom: bool,
    pub leading: bool,
    pub trailing: bool,
}

impl Default for SafeAreaEdges {
    fn default() -> Self {
        Self {
            top: true,
            bottom: true,
            leading: false,
            trailing: false,
        }
    }
}

impl SafeArea {
    /// Enables safe area on all four sides.
    pub fn all() -> Self {
        Self {
            edges: SafeAreaEdges {
                top: true,
                bottom: true,
                leading: true,
                trailing: true,
            },
        }
    }

    /// Enables safe area vertical edges only (top and bottom).
    pub fn vertical() -> Self {
        Self {
            edges: SafeAreaEdges::default(),
        }
    }

    fn insets(&self) -> EdgeInsets {
        EdgeInsets {
            top: if self.edges.top { 44.0 } else { 0.0 },
            bottom: if self.edges.bottom { 34.0 } else { 0.0 },
            leading: 0.0,
            trailing: 0.0,
        }
    }
}

impl LayoutView for SafeArea {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        Padding::new(self.insets()).size_that_fits(proposal, subviews, cache)
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        Padding::new(self.insets()).place_subviews(bounds, subviews, cache);
    }
}

/// Constrains a child to a specific aspect ratio.
pub struct AspectRatio {
    pub ratio: f32,
}

impl AspectRatio {
    /// Creates a new AspectRatio.
    pub fn new(ratio: f32) -> Self {
        Self {
            ratio: ratio.max(0.01),
        }
    }

    /// Square aspect ratio (1.0).
    pub fn square() -> Self {
        Self::new(1.0)
    }

    /// Widescreen aspect ratio (16:9).
    pub fn widescreen() -> Self {
        Self::new(16.0 / 9.0)
    }

    /// Portrait aspect ratio (9:16).
    pub fn portrait() -> Self {
        Self::new(9.0 / 16.0)
    }

    fn fitted_size(&self, proposal: SizeProposal) -> Size {
        let max_w = proposal.width.unwrap_or(f32::MAX);
        let max_h = proposal.height.unwrap_or(f32::MAX);
        let w = max_w;
        let h = w / self.ratio;
        if h <= max_h {
            return Size {
                width: w,
                height: h,
            };
        }
        Size {
            width: max_h * self.ratio,
            height: max_h,
        }
    }
}

impl LayoutView for AspectRatio {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        if subviews.is_empty() {
            return self.fitted_size(proposal);
        }
        let self_hash = self.view_hash();
        let child = subviews[0];
        let child_hash = child.view_hash();
        if self_hash != 0 && child_hash != 0 {
            cache.register_parent(child_hash, self_hash);
        }
        let child_size = crate::with_layout_cycle_guard(child_hash, Size::ZERO, || {
            child.size_that_fits(
                SizeProposal::new(Some(f32::MAX), Some(f32::MAX)),
                &[],
                cache,
            )
        });
        let intrinsic_ratio = child_size.width / child_size.height.max(0.01);
        if !intrinsic_ratio.is_finite()
            || intrinsic_ratio <= 1e-6
            || (intrinsic_ratio - self.ratio).abs() < 0.01
        {
            return self.fitted_size(proposal);
        }
        let fit = self.fitted_size(proposal);
        let child_w = fit.width.min(child_size.width);
        let child_h = child_w / intrinsic_ratio;
        let final_h = child_h.min(fit.height);
        let final_w = final_h * intrinsic_ratio;
        Size {
            width: final_w,
            height: final_h,
        }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let fit = self.fitted_size(SizeProposal::new(Some(bounds.width), Some(bounds.height)));
        let x = bounds.x + (bounds.width - fit.width) * 0.5;
        let y = bounds.y + (bounds.height - fit.height) * 0.5;
        let inner = Rect {
            x,
            y,
            width: fit.width,
            height: fit.height,
        };
        let self_hash = self.view_hash();
        for child in subviews.iter_mut() {
            let child_hash = child.view_hash();
            if self_hash != 0 && child_hash != 0 {
                cache.register_parent(child_hash, self_hash);
            }
            let is_visible = if let Some(viewport) = cache.viewport {
                inner.intersects(&viewport)
            } else {
                true
            };
            if is_visible {
                crate::with_layout_cycle_guard_void(child_hash, || {
                    child.place_subviews(inner, &mut [], cache);
                });
            }
        }
    }
}

/// Common responsive breakpoints for CVKG layout composition.
pub struct Breakpoints;

impl Breakpoints {
    pub const SM: f32 = 640.0;
    pub const MD: f32 = 768.0;
    pub const LG: f32 = 1024.0;
    pub const XL: f32 = 1280.0;
    pub const XXL: f32 = 1440.0;
}

/// Selects a value by viewport width (mobile-first).
pub fn responsive<T: Clone>(
    width: f32,
    base: T,
    sm: Option<T>,
    md: Option<T>,
    lg: Option<T>,
    xl: Option<T>,
) -> T {
    let mut out = base;
    if width >= Breakpoints::SM
        && let Some(v) = sm
    {
        out = v;
    }
    if width >= Breakpoints::MD
        && let Some(v) = md
    {
        out = v;
    }
    if width >= Breakpoints::LG
        && let Some(v) = lg
    {
        out = v;
    }
    if width >= Breakpoints::XL
        && let Some(v) = xl
    {
        out = v;
    }
    out
}

/// Convenience for 2-way desktop/mobile layout selection.
pub fn responsive_two<T: Clone>(width: f32, mobile: T, desktop: T, breakpoint: f32) -> T {
    if width >= breakpoint { desktop } else { mobile }
}

/// A layout wrapper that applies per-child flex/size constraints.
///
/// Use this to express CSS-like `flex-grow/shrink/basis`, `align-self`,
/// `min/max width/height`, and `line-clamp` in CVKG layout trees.
pub struct Constrained<V> {
    inner: V,
    flex_grow: f32,
    flex_shrink: f32,
    flex_basis: Option<f32>,
    align_self_override: Option<cvkg_core::Alignment>,
    min_w: Option<f32>,
    min_h: Option<f32>,
    max_w: Option<f32>,
    max_h: Option<f32>,
    line_clamp: Option<usize>,
}

impl<V: LayoutView> Constrained<V> {
    pub fn new(inner: V) -> Self {
        Self {
            inner,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: None,
            align_self_override: None,
            min_w: None,
            min_h: None,
            max_w: None,
            max_h: None,
            line_clamp: None,
        }
    }

    pub fn flex_grow(mut self, v: f32) -> Self {
        self.flex_grow = v;
        self
    }
    pub fn flex_shrink(mut self, v: f32) -> Self {
        self.flex_shrink = v;
        self
    }
    pub fn flex_basis(mut self, px: f32) -> Self {
        self.flex_basis = Some(px);
        self
    }
    pub fn align_self(mut self, a: cvkg_core::Alignment) -> Self {
        self.align_self_override = Some(a);
        self
    }
    pub fn min_width(mut self, px: f32) -> Self {
        self.min_w = Some(px);
        self
    }
    pub fn min_height(mut self, px: f32) -> Self {
        self.min_h = Some(px);
        self
    }
    pub fn max_width(mut self, px: f32) -> Self {
        self.max_w = Some(px);
        self
    }
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_h = Some(px);
        self
    }
    pub fn line_clamp(mut self, lines: usize) -> Self {
        self.line_clamp = Some(lines.max(1));
        self
    }
}

impl<V: LayoutView> LayoutView for Constrained<V> {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let mut p = proposal;
        if let Some(min_w) = self.min_w {
            p.width = Some(p.width.unwrap_or(min_w).max(min_w));
        }
        if let Some(min_h) = self.min_h {
            p.height = Some(p.height.unwrap_or(min_h).max(min_h));
        }
        if let Some(max_w) = self.max_w {
            p.width = Some(p.width.unwrap_or(max_w).min(max_w));
        }
        if let Some(max_h) = self.max_h {
            p.height = Some(p.height.unwrap_or(max_h).min(max_h));
        }
        let mut size = self.inner.size_that_fits(p, subviews, cache);
        if let Some(min_w) = self.min_w {
            size.width = size.width.max(min_w);
        }
        if let Some(min_h) = self.min_h {
            size.height = size.height.max(min_h);
        }
        if let Some(max_w) = self.max_w {
            size.width = size.width.min(max_w);
        }
        if let Some(max_h) = self.max_h {
            size.height = size.height.min(max_h);
        }
        size
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        self.inner.place_subviews(bounds, subviews, cache);
    }

    fn flex_weight(&self) -> f32 {
        self.flex_grow
    }
    fn flex_shrink(&self) -> f32 {
        self.flex_shrink
    }
    fn flex_basis(&self) -> Option<f32> {
        self.flex_basis
    }
    fn align_self(&self) -> Option<cvkg_core::Alignment> {
        self.align_self_override
    }
    fn min_width(&self) -> Option<f32> {
        self.min_w
    }
    fn min_height(&self) -> Option<f32> {
        self.min_h
    }
    fn max_width(&self) -> Option<f32> {
        self.max_w
    }
    fn max_height(&self) -> Option<f32> {
        self.max_h
    }
    fn line_clamp(&self) -> Option<usize> {
        self.line_clamp
    }
    fn view_hash(&self) -> u64 {
        self.inner.view_hash()
    }
    fn changed(&self) -> bool {
        self.inner.changed()
    }
    fn needs_update(&self) -> bool {
        self.inner.needs_update()
    }
    fn debug_layout(&self, indent: usize) -> String {
        self.inner.debug_layout(indent)
    }
}
