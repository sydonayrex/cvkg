use crate::computed_signal::ComputedSignal;
use crate::theme;
use crate::{RADIUS_LG, RADIUS_MD};
use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Event, Never, Rect, Renderer, Size, View};
use std::sync::{Arc, Mutex};

pub use crate::form_validation::FieldDescriptor;

// Overlay & Disclosure
#[derive(Clone, Default)]
pub struct FafnirAccordion<H, C> {
    items: Vec<(H, C)>,
    open_index: Option<usize>,
}

impl<H, C> FafnirAccordion<H, C> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            open_index: None,
        }
    }

    pub fn item(mut self, header: H, content: C) -> Self {
        self.items.push((header, content));
        self
    }

    pub fn open_index(mut self, index: usize) -> Self {
        self.open_index = Some(index);
        self
    }
}

impl<H: View, C: View> View for FafnirAccordion<H, C> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "FafnirAccordion");

        let mut y_offset = 0.0;
        let spacing = crate::theme::density_scale(8.0);

        for (i, (header, content)) in self.items.iter().enumerate() {
            let is_open = self.open_index == Some(i);

            // Render Header
            let header_size = header.intrinsic_size(renderer, SizeProposal::width(rect.width));
            let header_rect = Rect::new(rect.x, rect.y + y_offset, rect.width, header_size.height);

            // Header background
            if crate::theme::glassmorphism_enabled() {
                renderer.bifrost(header_rect, 8.0, 1.0, 0.8);
            }
            renderer.stroke_rounded_rect(header_rect, RADIUS_LG, theme::border(), 1.0);

            header.render(renderer, header_rect.inset(12.0)); // 12px padding
            y_offset += header_size.height + spacing;

            // Render Content if open
            if is_open {
                let content_size =
                    content.intrinsic_size(renderer, SizeProposal::width(rect.width));
                let content_rect =
                    Rect::new(rect.x, rect.y + y_offset, rect.width, content_size.height);

                // Content background
                renderer.fill_rounded_rect(
                    content_rect,
                    RADIUS_LG,
                    theme::with_alpha(theme::surface_elevated(), 0.6),
                );

                content.render(renderer, content_rect.inset(12.0));
                y_offset += content_size.height + spacing;
            }
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let mut total_height = 0.0;
        let mut max_width = 0.0_f32;
        let spacing = crate::theme::density_scale(8.0);

        for (i, (header, content)) in self.items.iter().enumerate() {
            let header_size = header.intrinsic_size(renderer, proposal);
            total_height += header_size.height + spacing;
            max_width = max_width.max(header_size.width);

            if self.open_index == Some(i) {
                let content_size = content.intrinsic_size(renderer, proposal);
                total_height += content_size.height + spacing;
                max_width = max_width.max(content_size.width);
            }
        }

        Size {
            width: max_width.max(proposal.width.unwrap_or(200.0)),
            height: total_height,
        }
    }
}

#[derive(Clone)]
pub struct SvadilVeil<V> {
    content: Option<V>,
    is_active: bool,
}
impl<V> SvadilVeil<V> {
    pub fn new() -> Self {
        Self {
            content: None,
            is_active: false,
        }
    }
    pub fn content(mut self, c: V) -> Self {
        self.content = Some(c);
        self
    }
    pub fn active(mut self, a: bool) -> Self {
        self.is_active = a;
        self
    }
}
impl<V> Default for SvadilVeil<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for SvadilVeil<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.is_active {
            return;
        }
        renderer.push_vnode(rect, "SvadilVeil");
        // Apply full screen blur / frosted glass background
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(rect, 0.0, 10.0, 0.6);
        }
        renderer.fill_rect(rect, theme::bg()); // Dark dim

        if let Some(content) = &self.content {
            let size =
                content.intrinsic_size(renderer, SizeProposal::tight(rect.width, rect.height));
            // Delegate centering to the layout engine via HStack+VStack
            // (Phase 3d: switched to *_local — content rendered at
            // (0, 0, w, h) lands via the renderer's translation stack)
            let inner = Rect::new(rect.x, rect.y, rect.width, rect.height);
            let mut cache = LayoutCache::new();
            let layouts: Vec<&dyn LayoutView> = vec![];
            let row = cvkg_layout::HStack::compute_layout_local(
                0.0,
                cvkg_core::Alignment::Center,
                cvkg_core::Distribution::Center,
                &layouts,
                &mut cache,
                Some(inner.width),
                Some(inner.height),
            );
            let cx = if !row.is_empty() { row[0].x } else { 0.0 };
            let cy = if !row.is_empty() { row[0].y } else { 0.0 };
            content.render(renderer, Rect::new(cx, cy, size.width, size.height));
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(100.0),
            height: proposal.height.unwrap_or(100.0),
        } // Fills available space
    }
}

#[derive(Clone)]
pub struct HuginHoverCard<V> {
    content: Option<V>,
    is_active: bool,
}
impl<V> HuginHoverCard<V> {
    pub fn new() -> Self {
        Self {
            content: None,
            is_active: false,
        }
    }
    pub fn content(mut self, c: V) -> Self {
        self.content = Some(c);
        self
    }
    pub fn active(mut self, a: bool) -> Self {
        self.is_active = a;
        self
    }
}
impl<V> Default for HuginHoverCard<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for HuginHoverCard<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.is_active {
            return;
        }
        renderer.push_vnode(rect, "HuginHoverCard");

        if let Some(content) = &self.content {
            let _size = content.intrinsic_size(renderer, SizeProposal::unspecified());
            // Draw card background with shadow
            renderer.push_shadow(12.0, theme::shadow(), [0.0, 4.0]);
            if crate::theme::glassmorphism_enabled() {
                renderer.bifrost(rect, 8.0, 1.5, 0.9);
            }
            renderer.stroke_rounded_rect(rect, RADIUS_LG, theme::border(), 1.0);
            renderer.pop_shadow();

            content.render(renderer, rect.inset(8.0));
        }

        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        if !self.is_active {
            return Size {
                width: 0.0,
                height: 0.0,
            };
        }
        if let Some(content) = &self.content {
            let size = content.intrinsic_size(renderer, proposal);
            Size {
                width: size.width + 16.0,
                height: size.height + 16.0,
            }
        } else {
            Size {
                width: 0.0,
                height: 0.0,
            }
        }
    }
}

// Display & Utility
#[derive(Clone, Default)]
pub struct SkollTimeline<V> {
    items: Vec<V>,
}

impl<V: View> SkollTimeline<V> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn item(mut self, item: V) -> Self {
        self.items.push(item);
        self
    }
}

impl<V: View> View for SkollTimeline<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SkollTimeline");

        let mut y_offset = 0.0;
        let spacing = crate::theme::density_scale(16.0);
        let dot_radius = 6.0;
        let line_x = rect.x + 16.0;
        let content_x = line_x + 24.0;
        let content_w = (rect.width - 40.0).max(0.0);

        let item_count = self.items.len();

        for (i, item) in self.items.iter().enumerate() {
            let item_size = item.intrinsic_size(renderer, SizeProposal::width(content_w));
            let content_rect = Rect::new(content_x, rect.y + y_offset, content_w, item_size.height);

            let dot_y = rect.y + y_offset + 12.0; // Align dot with the first line of content

            // Draw connecting line to the next item
            if i < item_count - 1 {
                let _next_item_size =
                    self.items[i + 1].intrinsic_size(renderer, SizeProposal::width(content_w));
                let next_dot_y = rect.y + y_offset + item_size.height + spacing + 12.0;
                renderer.draw_line(line_x, dot_y, line_x, next_dot_y, theme::border(), 2.0);
            }

            // Draw dot
            renderer.fill_ellipse(
                Rect::new(
                    line_x - dot_radius,
                    dot_y - dot_radius,
                    dot_radius * 2.0,
                    dot_radius * 2.0,
                ),
                theme::accent(),
            );

            // Render content
            item.render(renderer, content_rect);

            y_offset += item_size.height + spacing;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let mut total_height = 0.0;
        let mut max_width = 0.0_f32;
        let spacing = crate::theme::density_scale(16.0);
        let content_w = (proposal.width.unwrap_or(300.0) - 40.0).max(0.0);

        for item in &self.items {
            let item_size = item.intrinsic_size(renderer, SizeProposal::width(content_w));
            total_height += item_size.height + spacing;
            max_width = max_width.max(item_size.width);
        }

        Size {
            width: max_width + 40.0,
            height: (total_height - spacing).max(0.0),
        }
    }
}

#[derive(Clone)]
pub struct NidhugMasonry<V> {
    items: Vec<V>,
    columns: usize,
}

impl<V> NidhugMasonry<V> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            columns: 2,
        } // default to 2 columns
    }

    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    pub fn item(mut self, item: V) -> Self {
        self.items.push(item);
        self
    }
}

impl<V> Default for NidhugMasonry<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for NidhugMasonry<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "NidhugMasonry");

        let spacing = crate::theme::density_scale(16.0);
        let col_width =
            ((rect.width - (self.columns - 1) as f32 * spacing) / self.columns as f32).max(0.0);

        // Track the current Y offset for each column
        let mut column_heights = vec![0.0_f32; self.columns];

        for item in &self.items {
            // Find the shortest column
            let (col_idx, &min_h) = column_heights
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((0, &0.0));

            let item_x = rect.x + col_idx as f32 * (col_width + spacing);
            let item_y = rect.y + min_h;

            let item_size = item.intrinsic_size(renderer, SizeProposal::width(col_width));
            let item_rect = Rect::new(item_x, item_y, col_width, item_size.height);

            // Render the item at the calculated position
            item.render(renderer, item_rect);

            // Update column height
            column_heights[col_idx] += item_size.height + spacing;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let spacing = crate::theme::density_scale(16.0);
        let width = proposal.width.unwrap_or(400.0);
        let col_width =
            ((width - (self.columns - 1) as f32 * spacing) / self.columns as f32).max(0.0);

        let mut column_heights = vec![0.0_f32; self.columns];

        for item in &self.items {
            let (col_idx, &_min_h) = column_heights
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((0, &0.0));

            let item_size = item.intrinsic_size(renderer, SizeProposal::width(col_width));
            column_heights[col_idx] += item_size.height + spacing;
        }

        let max_height = column_heights
            .into_iter()
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0.0);

        Size {
            width,
            height: (max_height - spacing).max(0.0),
        }
    }

    fn layout(&self) -> Option<&dyn cvkg_core::layout::LayoutView> {
        Some(self)
    }
}

impl<V: View> cvkg_core::layout::LayoutView for NidhugMasonry<V> {
    fn size_that_fits(
        &self,
        proposal: cvkg_core::layout::SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        cache: &mut cvkg_core::layout::LayoutCache,
    ) -> cvkg_core::Size {
        let spacing = crate::theme::density_scale(16.0);
        let width = proposal.width.unwrap_or(400.0);
        let col_width =
            ((width - (self.columns - 1) as f32 * spacing) / self.columns as f32).max(0.0);

        let mut column_heights = vec![0.0_f32; self.columns];

        for item in &self.items {
            let (col_idx, _) = column_heights
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((0, &0.0));

            let item_size = if let Some(l) = item.layout() {
                l.size_that_fits(
                    cvkg_core::layout::SizeProposal::width(col_width),
                    &[],
                    cache,
                )
            } else {
                cvkg_core::Size::ZERO
            };

            column_heights[col_idx] += item_size.height + spacing;
        }

        let max_height = column_heights
            .into_iter()
            .max_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
            .unwrap_or(0.0);

        cvkg_core::Size {
            width,
            height: (max_height - spacing).max(0.0),
        }
    }

    fn place_subviews(
        &self,
        bounds: cvkg_core::Rect,
        subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        cache: &mut cvkg_core::layout::LayoutCache,
    ) {
        let n = subviews.len();
        if n == 0 {
            return;
        }
        let spacing = crate::theme::density_scale(16.0);
        let columns = self.columns;
        let col_width = ((bounds.width - (columns - 1) as f32 * spacing) / columns as f32).max(0.0);

        // Measure all subviews first
        let mut child_sizes: Vec<cvkg_core::Size> = Vec::with_capacity(n);
        for sv in subviews.iter() {
            let sz = sv.size_that_fits(
                cvkg_core::layout::SizeProposal::width(col_width),
                &[],
                cache,
            );
            child_sizes.push(sz);
        }

        // Bin-packing: assign to shortest column
        let mut column_heights = vec![0.0_f32; columns];
        for (i, sv) in subviews.iter_mut().enumerate() {
            let (col_idx, &min_h) = column_heights
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or((0, &0.0));
            let item_x = bounds.x + col_idx as f32 * (col_width + spacing);
            let item_y = bounds.y + min_h;
            let child_h = child_sizes[i].height;
            let child_rect = cvkg_core::Rect::new(item_x, item_y, col_width, child_h);
            sv.place_subviews(child_rect, &mut [], cache);
            column_heights[col_idx] += child_h + spacing;
        }
    }
}

#[derive(Clone)]
pub struct VedrHero<V> {
    content: Option<V>,
}
impl<V> VedrHero<V> {
    pub fn new() -> Self {
        Self { content: None }
    }
    pub fn content(mut self, c: V) -> Self {
        self.content = Some(c);
        self
    }
}
impl<V> Default for VedrHero<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for VedrHero<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "VedrHero");

        // Vibrant hero background
        renderer.fill_rect(rect, theme::surface_elevated());
        // Hero visual accent (glowing orb behind content)
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(rect, 15.0, 1.0, 0.5);
        }
        renderer.fill_ellipse(
            Rect::new(
                rect.x + rect.width / 2.0 - 150.0,
                rect.y + rect.height / 2.0 - 150.0,
                300.0,
                300.0,
            ),
            theme::with_alpha(theme::accent(), 0.2),
        );

        if let Some(content) = &self.content {
            let size = content.intrinsic_size(
                renderer,
                SizeProposal::tight(rect.width * 0.8, rect.height * 0.8),
            );
            let cx = rect.x + (rect.width - size.width) / 2.0;
            let cy = rect.y + (rect.height - size.height) / 2.0;
            content.render(renderer, Rect::new(cx, cy, size.width, size.height));
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        // Hero takes full available space, minimum 300 height
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: proposal.height.unwrap_or(400.0).max(300.0),
        }
    }
}

/// Injectable color palette for [`GullinStat`], derived from [`crate::theme`].
///
/// Apps with custom themes can override individual roles via `.with_*` builders
/// instead of hardcoding RGBA values in their component trees.
#[derive(Debug, Clone)]
pub struct StatPalette {
    pub surface: [f32; 4],
    pub border: [f32; 4],
    pub label: [f32; 4],
    pub value: [f32; 4],
    pub positive: [f32; 4],
    pub negative: [f32; 4],
    pub sparkline: [f32; 4],
}

impl Default for StatPalette {
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            border: theme::border_strong(),
            label: theme::text_muted(),
            value: theme::text(),
            positive: theme::success(),
            negative: theme::error_color(),
            sparkline: theme::accent(),
        }
    }
}

impl StatPalette {
    /// Override the tile surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the tile border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the label color.
    pub fn with_label(mut self, c: [f32; 4]) -> Self {
        self.label = c;
        self
    }
    /// Override the primary value color.
    pub fn with_value(mut self, c: [f32; 4]) -> Self {
        self.value = c;
        self
    }
    /// Override the positive-delta color.
    pub fn with_positive(mut self, c: [f32; 4]) -> Self {
        self.positive = c;
        self
    }
    /// Override the negative-delta color.
    pub fn with_negative(mut self, c: [f32; 4]) -> Self {
        self.negative = c;
        self
    }
    /// Override the sparkline color.
    pub fn with_sparkline(mut self, c: [f32; 4]) -> Self {
        self.sparkline = c;
        self
    }
}

/// Compact KPI/stat tile for agent token, cost and latency readouts.
///
/// Displays a label, large value, directional delta with an explicit `▲`/`▼`
/// glyph (never color alone), and an optional normalized `0.0..=1.0` sparkline.
/// Generic parameter `V` is retained for API compatibility with the original
/// experimental placeholder; any optional body is rendered below the tile.
#[derive(Clone)]
pub struct GullinStat<V> {
    label: String,
    value: String,
    delta: Option<(String, bool)>,
    sparkline: Vec<f32>,
    palette: Option<StatPalette>,
    computed: Option<Arc<ComputedSignal<String>>>,
    content: Option<V>,
}

impl<V> Default for GullinStat<V> {
    fn default() -> Self {
        Self {
            label: "Metric".into(),
            value: "0".into(),
            delta: None,
            sparkline: Vec::new(),
            palette: None,
            computed: None,
            content: None,
        }
    }
}

impl<V> GullinStat<V> {
    /// Set the KPI label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// Set the primary KPI value text.
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }
    /// Set the delta text and whether the trend is positive (up = `▲`, down = `▼`).
    pub fn delta(mut self, text: impl Into<String>, positive: bool) -> Self {
        self.delta = Some((text.into(), positive));
        self
    }
    /// Set normalized sparkline sample points (`0.0..=1.0`).
    pub fn sparkline(mut self, samples: Vec<f32>) -> Self {
        self.sparkline = samples;
        self
    }
    /// Override the tile palette.
    pub fn palette(mut self, palette: StatPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    /// Bind the displayed value to a derived [`ComputedSignal`].
    ///
    /// Each render pulls `signal.get()`, which lazily recomputes only when an
    /// input `State` generation changed. This adopts reactive derived state in
    /// a real IDE/KPI surface.
    pub fn computed(mut self, signal: Arc<ComputedSignal<String>>) -> Self {
        self.computed = Some(signal);
        self
    }
    /// Optional child content rendered below the stat row.
    pub fn content(mut self, content: V) -> Self {
        self.content = Some(content);
        self
    }
}

impl<V: View> View for GullinStat<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "GullinStat");
        let p = self.palette.clone().unwrap_or_default();
        renderer.fill_rounded_rect(rect, RADIUS_MD, p.surface);
        renderer.stroke_rounded_rect(rect, RADIUS_MD, p.border, 1.0);

        let pad = crate::theme::density_scale(14.0);
        renderer.draw_text_raw(&self.label, rect.x + pad, rect.y + 12.0, crate::theme::font_scale(12.0), p.label);
        let value = self
            .computed
            .as_ref()
            .map(|signal| signal.get())
            .unwrap_or_else(|| self.value.clone());
        renderer.draw_text_raw(&value, rect.x + pad, rect.y + 34.0, crate::theme::font_scale(28.0), p.value);

        if let Some((text, positive)) = &self.delta {
            let glyph = if *positive { "▲" } else { "▼" };
            let color = if *positive { p.positive } else { p.negative };
            let text = format!("{glyph} {text}");
            renderer.draw_text_raw(&text, rect.x + pad, rect.y + 72.0, crate::theme::font_scale(12.0), color);
        }

        if !self.sparkline.is_empty() {
            let sx = rect.x + rect.width * 0.52;
            let sw = (rect.width * 0.42).max(20.0);
            let sy = rect.y + rect.height * 0.68;
            let sh = (rect.height * 0.34).max(16.0);
            let n = self.sparkline.len();
            for i in 1..n {
                let x0 = sx + (i - 1) as f32 / (n - 1).max(1) as f32 * sw;
                let x1 = sx + i as f32 / (n - 1).max(1) as f32 * sw;
                let y0 = sy - self.sparkline[i - 1].clamp(0.0, 1.0) * sh;
                let y1 = sy - self.sparkline[i].clamp(0.0, 1.0) * sh;
                renderer.draw_line(x0, y0, x1, y1, p.sparkline, 2.0);
            }
        }

        if let Some(content) = &self.content {
            let child_rect = Rect::new(
                rect.x + pad,
                rect.y + 92.0,
                (rect.width - 2.0 * pad).max(0.0),
                (rect.height - 96.0).max(0.0),
            );
            if child_rect.height > 0.0 {
                content.render(renderer, child_rect);
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(260.0),
            height: 120.0,
        }
    }
}

/// Authenticator type for a security key / passkey enrollment or assertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AuthenticatorKind {
    /// Device-bound platform authenticator (Touch ID, Windows Hello).
    Platform,
    /// Roaming authenticator over USB/NFC/BLE.
    Roaming,
    /// Dedicated hardware security key.
    #[default]
    SecurityKey,
}

impl AuthenticatorKind {
    /// Human-readable label for the authenticator category.
    pub fn label(self) -> &'static str {
        match self {
            Self::Platform => "Platform authenticator",
            Self::Roaming => "Roaming authenticator",
            Self::SecurityKey => "Hardware security key",
        }
    }
}

/// Interaction state of a [`RatatoKey`] passkey/security-key prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum KeyPromptState {
    /// Waiting for the user to touch the hardware key.
    #[default]
    TouchKey,
    /// PIN entry required before the key can be used.
    PinRequired,
    /// Biometric gesture required.
    BiometricPrompt,
    /// Credential decision succeeded.
    Success,
    /// Credential decision failed or was declined.
    Error,
}

/// Injectable palette for [`RatatoKey`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct KeyPalette {
    pub surface: [f32; 4],
    pub border: [f32; 4],
    pub label: [f32; 4],
    pub status: [f32; 4],
    pub success: [f32; 4],
    pub error: [f32; 4],
}

impl Default for KeyPalette {
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            border: theme::border_strong(),
            label: theme::text_muted(),
            status: theme::accent(),
            success: theme::success(),
            error: theme::error_color(),
        }
    }
}

impl KeyPalette {
    /// Override the card surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the card border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the secondary label color.
    pub fn with_label(mut self, c: [f32; 4]) -> Self {
        self.label = c;
        self
    }
    /// Override the waiting-state status color.
    pub fn with_status(mut self, c: [f32; 4]) -> Self {
        self.status = c;
        self
    }
    /// Override the success color.
    pub fn with_success(mut self, c: [f32; 4]) -> Self {
        self.success = c;
        self
    }
    /// Override the error color.
    pub fn with_error(mut self, c: [f32; 4]) -> Self {
        self.error = c;
        self
    }
}

/// Security key / passkey authentication prompt UI.
///
/// Renders the key label, authenticator type, PIN/biometric or "Touch your key"
/// waiting state, and success/error feedback. A typed callback emits the
/// credential decision (`true` = approve/touch, `false` = cancel/decline).
/// Crypto and WebAuthn transport stay in the app layer, never in CVKG core.
#[derive(Clone)]
pub struct RatatoKey<V> {
    label: String,
    authenticator: AuthenticatorKind,
    state: KeyPromptState,
    on_decision: Option<Arc<dyn Fn(bool) + Send + Sync>>,
    palette: Option<KeyPalette>,
    /// Mutable PIN buffer shared with the keydown handler.
    pin: Arc<Mutex<String>>,
    content: Option<V>,
}

impl<V> Default for RatatoKey<V> {
    fn default() -> Self {
        Self {
            label: "Security key".into(),
            authenticator: AuthenticatorKind::default(),
            state: KeyPromptState::default(),
            on_decision: None,
            palette: None,
            pin: Arc::new(Mutex::new(String::new())),
            content: None,
        }
    }
}

impl<V> RatatoKey<V> {
    /// Set the human-readable key label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
    /// Set the authenticator category.
    pub fn authenticator(mut self, kind: AuthenticatorKind) -> Self {
        self.authenticator = kind;
        self
    }
    /// Set the current credential prompt state.
    pub fn state(mut self, state: KeyPromptState) -> Self {
        self.state = state;
        self
    }
    /// Register the typed credential-decision callback.
    pub fn on_decision(mut self, cb: impl Fn(bool) + Send + Sync + 'static) -> Self {
        self.on_decision = Some(Arc::new(cb));
        self
    }
    /// Override the palette.
    pub fn palette(mut self, palette: KeyPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    /// Optional child content below the key prompt.
    pub fn content(mut self, content: V) -> Self {
        self.content = Some(content);
        self
    }
}

impl<V: View> View for RatatoKey<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "RatatoKey");
        let p = self.palette.clone().unwrap_or_default();
        renderer.fill_rounded_rect(rect, RADIUS_LG, p.surface);
        renderer.stroke_rounded_rect(rect, RADIUS_LG, p.border, 1.0);

        let pad = crate::theme::density_scale(16.0);
        renderer.draw_text_raw(
            &self.label,
            rect.x + pad,
            rect.y + 14.0,
            crate::theme::font_scale(18.0),
            theme::text(),
        );
        renderer.draw_text_raw(
            self.authenticator.label(),
            rect.x + pad,
            rect.y + 42.0,
            crate::theme::font_scale(12.0),
            p.label,
        );

        let (status_text, status_color) = match self.state {
            KeyPromptState::TouchKey => ("Touch your key", p.status),
            KeyPromptState::PinRequired => ("PIN", p.status),
            KeyPromptState::BiometricPrompt => ("biometric prompt", p.status),
            KeyPromptState::Success => ("✓ Verified", p.success),
            KeyPromptState::Error => ("✗ Failed", p.error),
        };
        renderer.draw_text_raw(status_text, rect.x + pad, rect.y + 72.0, crate::theme::font_scale(16.0), status_color);

        // Status indicator pill: glyph plus text never relies on color alone.
        let indicator = Rect::new(rect.x + pad, rect.y + 106.0, rect.width - 2.0 * pad, 28.0);
        renderer.fill_rounded_rect(indicator, RADIUS_MD, theme::surface());
        renderer.stroke_rounded_rect(indicator, RADIUS_MD, p.border, 1.0);
        let action = match self.state {
            KeyPromptState::TouchKey
            | KeyPromptState::PinRequired
            | KeyPromptState::BiometricPrompt => "Confirm [Enter]",
            _ => "Dismiss [Esc]",
        };
        renderer.draw_text_raw(
            action,
            indicator.x + 10.0,
            indicator.y + 7.0,
            crate::theme::font_scale(12.0),
            theme::text(),
        );

        if let Some(cb) = self.on_decision.clone() {
            let pointer_cb = cb.clone();
            let rect_copy = crate::to_world(renderer, rect);
            renderer.register_handler(
                "pointerdown",
                Arc::new(move |e| {
                    if let Event::PointerDown { x, y, .. } = e
                        && x >= rect_copy.x
                        && x <= rect_copy.x + rect_copy.width
                        && y >= indicator_y(rect_copy)
                        && y <= indicator_y(rect_copy) + 28.0
                    {
                        pointer_cb(true);
                    }
                }),
            );
            let pin_buf = self.pin.clone();
            renderer.register_handler(
                "keydown",
                Arc::new(move |e| match e {
                    Event::KeyDown { key, .. } if key == "Enter" => cb(true),
                    Event::KeyDown { key, .. } if key == "Escape" => cb(false),
                    Event::KeyDown { key, .. } => {
                        if let Ok(mut pin) = pin_buf.lock() {
                            if key.len() == 1 {
                                pin.push_str(&key);
                            } else if key == "Backspace" {
                                pin.pop();
                            }
                        }
                    }
                    _ => {}
                }),
            );
        }

        if let Some(content) = &self.content {
            content.render(
                renderer,
                Rect::new(rect.x + pad, rect.y + 142.0, rect.width - 2.0 * pad, 24.0),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(360.0),
            height: 180.0,
        }
    }
}

/// Y coordinate of the decision button inside [`RatatoKey`].
fn indicator_y(rect: Rect) -> f32 {
    rect.y + 106.0
}

// Navigation
#[derive(Clone)]
pub struct GraniBreadcrumb<V> {
    crumbs: Vec<V>,
}
impl<V> GraniBreadcrumb<V> {
    pub fn new() -> Self {
        Self { crumbs: Vec::new() }
    }
    pub fn crumb(mut self, item: V) -> Self {
        self.crumbs.push(item);
        self
    }
}
impl<V> Default for GraniBreadcrumb<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for GraniBreadcrumb<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "GraniBreadcrumb");
        let mut x_offset = 0.0;
        let spacing = crate::theme::density_scale(8.0);

        for (i, crumb) in self.crumbs.iter().enumerate() {
            let size = crumb.intrinsic_size(renderer, SizeProposal::unspecified());
            crumb.render(
                renderer,
                Rect::new(rect.x + x_offset, rect.y, size.width, size.height),
            );
            x_offset += size.width + spacing;

            if i < self.crumbs.len() - 1 {
                renderer.draw_text_raw(
                    "/",
                    rect.x + x_offset,
                    rect.y + size.height * 0.7,
                    crate::theme::font_scale(14.0),
                    theme::text_muted(),
                );
                x_offset += 10.0 + spacing;
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let mut total_width = 0.0;
        let mut max_height = 0.0_f32;
        let spacing = crate::theme::density_scale(8.0);

        for (i, crumb) in self.crumbs.iter().enumerate() {
            let size = crumb.intrinsic_size(renderer, SizeProposal::unspecified());
            total_width += size.width + spacing;
            max_height = max_height.max(size.height);
            if i < self.crumbs.len() - 1 {
                total_width += 10.0 + spacing;
            }
        }
        Size {
            width: (total_width - spacing).max(0.0),
            height: max_height,
        }
    }
}

#[derive(Clone)]
pub struct FrekiBottomNav<V> {
    items: Vec<V>,
}
impl<V> FrekiBottomNav<V> {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }
    pub fn item(mut self, item: V) -> Self {
        self.items.push(item);
        self
    }
}
impl<V> Default for FrekiBottomNav<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for FrekiBottomNav<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "FrekiBottomNav");
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(rect, 0.0, 2.0, 0.9); // Frosted bar
        }
        renderer.draw_line(
            rect.x,
            rect.y,
            rect.x + rect.width,
            rect.y,
            theme::border(),
            1.0,
        ); // Top border

        let count = self.items.len();
        if count > 0 {
            let item_width = rect.width / count as f32;
            for (i, item) in self.items.iter().enumerate() {
                let item_rect = Rect::new(
                    rect.x + (i as f32) * item_width,
                    rect.y,
                    item_width,
                    rect.height,
                );
                item.render(renderer, item_rect.inset(8.0));
            }
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(400.0),
            height: 60.0,
        }
    }
}

#[derive(Clone)]
pub struct GarmSpeedDial<V> {
    items: Vec<V>,
    is_open: bool,
}
impl<V> GarmSpeedDial<V> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            is_open: false,
        }
    }
    pub fn item(mut self, item: V) -> Self {
        self.items.push(item);
        self
    }
    pub fn open(mut self, open: bool) -> Self {
        self.is_open = open;
        self
    }
}
impl<V> Default for GarmSpeedDial<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for GarmSpeedDial<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "GarmSpeedDial");

        let main_radius = 28.0;
        let spacing = crate::theme::density_scale(12.0);

        // Main button at bottom
        let main_rect = Rect::new(
            rect.x + rect.width / 2.0 - main_radius,
            rect.y + rect.height - main_radius * 2.0,
            main_radius * 2.0,
            main_radius * 2.0,
        );
        renderer.fill_ellipse(main_rect, theme::primary());
        renderer.stroke_ellipse(main_rect, theme::with_alpha(theme::primary(), 0.8), 2.0);

        // Draw cross icon
        let cx = main_rect.x + main_radius;
        let cy = main_rect.y + main_radius;
        renderer.draw_line(cx - 10.0, cy, cx + 10.0, cy, theme::text(), 2.0);
        if !self.is_open {
            renderer.draw_line(cx, cy - 10.0, cx, cy + 10.0, theme::text(), 2.0);
        }

        if self.is_open {
            let mut current_y = main_rect.y - spacing;
            for item in self.items.iter().rev() {
                let size = item.intrinsic_size(renderer, SizeProposal::unspecified());
                let item_rect = Rect::new(
                    rect.x + rect.width / 2.0 - size.width / 2.0,
                    current_y - size.height,
                    size.width,
                    size.height,
                );
                item.render(renderer, item_rect);
                current_y -= size.height + spacing;
            }
        }

        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let main_radius = 28.0;
        let spacing = crate::theme::density_scale(12.0);
        let mut total_height = main_radius * 2.0;
        let mut max_width = main_radius * 2.0;

        if self.is_open {
            for item in &self.items {
                let size = item.intrinsic_size(renderer, SizeProposal::unspecified());
                total_height += size.height + spacing;
                max_width = max_width.max(size.width);
            }
        }
        Size {
            width: max_width,
            height: total_height,
        }
    }
}

#[derive(Clone, Default)]
pub struct MuninMenubar<V> {
    items: Vec<V>,
}
impl<V: View> View for MuninMenubar<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MuninMenubar");
        renderer.fill_rect(rect, theme::surface());

        let layouts: Vec<&dyn cvkg_core::layout::LayoutView> =
            self.items.iter().filter_map(|c| c.layout()).collect();
        let mut cache = cvkg_core::layout::LayoutCache::new();
        let inner_rect = Rect::new(rect.x + 8.0, rect.y, rect.width - 16.0, rect.height);

        // Delegate structural geometry to the layout engine.
        // Phase 3d: switched to *_local. The 8-pixel left/right gutters
        // are still OPTED INTO via the bounds passed to taffy; the
        // output rects are local-anchored at (0, 0) and the renderer's
        // translation stack carries the rect.x + 8 to the children
        // when they call fill_rect etc.
        let rects = cvkg_layout::HStack::compute_layout_local(
            12.0,
            cvkg_core::Alignment::Center,
            cvkg_core::Distribution::Leading,
            &layouts,
            &mut cache,
            Some(inner_rect.width),
            Some(inner_rect.height),
        );

        let mut idx = 0;
        for item in &self.items {
            if item.layout().is_some() && idx < rects.len() {
                item.render(renderer, rects[idx]);
                idx += 1;
            }
        }
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let layouts: Vec<&dyn cvkg_core::layout::LayoutView> =
            self.items.iter().filter_map(|c| c.layout()).collect();
        let mut cache = cvkg_core::layout::LayoutCache::new();
        let mut w = 16.0;
        for l in layouts {
            w += l
                .size_that_fits(SizeProposal::unspecified(), &[], &mut cache)
                .width
                + 12.0;
        }
        Size {
            width: proposal.width.unwrap_or(w),
            height: proposal.height.unwrap_or(32.0),
        }
    }

    fn layout(&self) -> Option<&dyn cvkg_core::layout::LayoutView> {
        Some(self)
    }
}

impl<V: View> cvkg_core::layout::LayoutView for MuninMenubar<V> {
    fn size_that_fits(
        &self,
        proposal: cvkg_core::layout::SizeProposal,
        _subviews: &[&dyn cvkg_core::layout::LayoutView],
        cache: &mut cvkg_core::layout::LayoutCache,
    ) -> cvkg_core::Size {
        let layouts: Vec<&dyn cvkg_core::layout::LayoutView> =
            self.items.iter().filter_map(|c| c.layout()).collect();
        let mut w = 16.0;
        for l in layouts {
            w += l
                .size_that_fits(cvkg_core::layout::SizeProposal::unspecified(), &[], cache)
                .width
                + 12.0;
        }
        cvkg_core::Size {
            width: proposal.width.unwrap_or(w),
            height: proposal.height.unwrap_or(32.0),
        }
    }

    fn place_subviews(
        &self,
        bounds: cvkg_core::Rect,
        subviews: &mut [&mut dyn cvkg_core::layout::LayoutView],
        cache: &mut cvkg_core::layout::LayoutCache,
    ) {
        let layouts: Vec<&dyn cvkg_core::layout::LayoutView> =
            self.items.iter().filter_map(|c| c.layout()).collect();
        if layouts.is_empty() {
            return;
        }
        let inner_rect =
            cvkg_core::Rect::new(bounds.x + 8.0, bounds.y, bounds.width - 16.0, bounds.height);
        // Phase 3d: switch to *_local — same behavior, local-anchored output.
        let rects = cvkg_layout::HStack::compute_layout_local(
            12.0,
            cvkg_core::Alignment::Center,
            cvkg_core::Distribution::Leading,
            &layouts,
            cache,
            Some(inner_rect.width),
            Some(inner_rect.height),
        );
        // Delegate each subview into its computed rect
        for (i, sv) in subviews.iter_mut().enumerate() {
            if i < rects.len() {
                sv.place_subviews(rects[i], &mut [], cache);
            }
        }
    }
}

#[derive(Clone)]
pub struct MuninSpy<V> {
    items: Vec<V>,
    active_index: usize,
}
impl<V> MuninSpy<V> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            active_index: 0,
        }
    }
    pub fn item(mut self, item: V) -> Self {
        self.items.push(item);
        self
    }
    pub fn active(mut self, idx: usize) -> Self {
        self.active_index = idx;
        self
    }
}
impl<V> Default for MuninSpy<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: View> View for MuninSpy<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MuninSpy");
        let mut y_offset = 0.0;
        let spacing = crate::theme::density_scale(8.0);
        let content_x = rect.x + 12.0;

        // Draw track line
        renderer.draw_line(
            rect.x + 2.0,
            rect.y,
            rect.x + 2.0,
            rect.y + rect.height,
            theme::border(),
            2.0,
        );

        for (i, item) in self.items.iter().enumerate() {
            let size = item.intrinsic_size(renderer, SizeProposal::width(rect.width - 12.0));

            if i == self.active_index {
                // Draw active indicator bar
                renderer.draw_line(
                    rect.x + 2.0,
                    rect.y + y_offset,
                    rect.x + 2.0,
                    rect.y + y_offset + size.height,
                    theme::accent(),
                    4.0,
                );
            }

            item.render(
                renderer,
                Rect::new(content_x, rect.y + y_offset, size.width, size.height),
            );
            y_offset += size.height + spacing;
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        let mut total_height = 0.0;
        let mut max_width = 0.0_f32;
        let spacing = crate::theme::density_scale(8.0);

        for item in &self.items {
            let size = item.intrinsic_size(
                renderer,
                SizeProposal::width(proposal.width.unwrap_or(200.0) - 12.0),
            );
            total_height += size.height + spacing;
            max_width = max_width.max(size.width);
        }
        Size {
            width: max_width + 12.0,
            height: (total_height - spacing).max(0.0),
        }
    }
}

// Advanced Data & Input
/// A selectable timezone offset with a stable label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockZone {
    pub label: &'static str,
    /// Fixed offset from UTC in minutes.
    pub offset_minutes: i32,
}

/// Built-in clock zones selectable by [`SkollTime`].
pub const CLOCK_ZONES: &[ClockZone] = &[
    ClockZone {
        label: "UTC",
        offset_minutes: 0,
    },
    ClockZone {
        label: "America/New_York",
        offset_minutes: -300,
    },
    ClockZone {
        label: "Europe/London",
        offset_minutes: 0,
    },
    ClockZone {
        label: "Asia/Tokyo",
        offset_minutes: 540,
    },
];

/// Palette for [`SkollTime`], derived from [`crate::theme`].
#[derive(Debug, Clone)]
pub struct ClockPalette {
    pub surface: [f32; 4],
    pub border: [f32; 4],
    pub text: [f32; 4],
    pub muted: [f32; 4],
}

impl Default for ClockPalette {
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            border: theme::border_strong(),
            text: theme::text(),
            muted: theme::text_muted(),
        }
    }
}

impl ClockPalette {
    /// Override the surface color.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the border color.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the clock text color.
    pub fn with_text(mut self, c: [f32; 4]) -> Self {
        self.text = c;
        self
    }
    /// Override the zone label color.
    pub fn with_muted(mut self, c: [f32; 4]) -> Self {
        self.muted = c;
        self
    }
}

/// Shared interactive clock settings so `&self` handlers can update render state.
#[derive(Debug, Clone)]
struct ClockState {
    zone_index: usize,
    use_24h: bool,
}

/// Live timezone/clock display with 12/24-hour formatting and zone selection.
///
/// Click the left zone pill to cycle through [`CLOCK_ZONES`] and the right
/// format pill to toggle 12/24h. `.fixed_epoch(secs)` injects a deterministic
/// wall-clock value for tests; otherwise the system clock is read at render.
#[derive(Clone)]
pub struct SkollTime<V> {
    fixed_epoch: Option<i64>,
    state: Arc<Mutex<ClockState>>,
    palette: Option<ClockPalette>,
    content: Option<V>,
}

impl<V> Default for SkollTime<V> {
    fn default() -> Self {
        Self {
            fixed_epoch: None,
            state: Arc::new(Mutex::new(ClockState {
                zone_index: 0,
                use_24h: true,
            })),
            palette: None,
            content: None,
        }
    }
}

impl<V> SkollTime<V> {
    /// Inject a fixed Unix epoch (seconds) for deterministic rendering.
    pub fn fixed_epoch(mut self, secs: i64) -> Self {
        self.fixed_epoch = Some(secs);
        self
    }
    /// Select the initial timezone by label (defaults to `"UTC"`).
    pub fn zone(self, label: &str) -> Self {
        if let Some(idx) = CLOCK_ZONES.iter().position(|z| z.label == label)
            && let Ok(mut s) = self.state.lock()
        {
            s.zone_index = idx;
        }
        self
    }
    /// Choose 24-hour (`true`) or 12-hour (`false`) display.
    pub fn use_24h(self, use_24h: bool) -> Self {
        if let Ok(mut s) = self.state.lock() {
            s.use_24h = use_24h;
        }
        self
    }
    /// Override the clock palette.
    pub fn palette(mut self, palette: ClockPalette) -> Self {
        self.palette = Some(palette);
        self
    }
    /// Optional child content below the clock.
    pub fn content(mut self, content: V) -> Self {
        self.content = Some(content);
        self
    }
}

/// Format an epoch into `HH:MM` or `h:MM AM/PM` for a fixed UTC offset.
fn format_clock(epoch: i64, offset_minutes: i32, use_24h: bool) -> String {
    let shifted = epoch + offset_minutes as i64 * 60;
    let day_secs = shifted.rem_euclid(86_400);
    let hour = (day_secs / 3600) as u32;
    let minute = ((day_secs % 3600) / 60) as u32;
    if use_24h {
        format!("{hour:02}:{minute:02}")
    } else {
        let h12 = match hour % 12 {
            0 => 12,
            h => h,
        };
        let suffix = if hour < 12 { "AM" } else { "PM" };
        format!("{h12:02}:{minute:02} {suffix}")
    }
}

impl<V: View> View for SkollTime<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "SkollTime");
        let p = self.palette.clone().unwrap_or_default();
        let (zone_index, use_24h) = self
            .state
            .lock()
            .map(|s| (s.zone_index, s.use_24h))
            .unwrap_or((0, true));
        let zone = CLOCK_ZONES[zone_index % CLOCK_ZONES.len()];
        let now = self.fixed_epoch.unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });
        let time_text = format_clock(now, zone.offset_minutes, use_24h);

        renderer.fill_rounded_rect(rect, RADIUS_MD, p.surface);
        renderer.stroke_rounded_rect(rect, RADIUS_MD, p.border, 1.0);
        renderer.draw_text_raw(&time_text, rect.x + 14.0, rect.y + 12.0, crate::theme::font_scale(24.0), p.text);
        renderer.draw_text_raw(zone.label, rect.x + 14.0, rect.y + 48.0, crate::theme::font_scale(11.0), p.muted);

        // Zone button (left) and format toggle (right).
        let btn_y = rect.y + rect.height - 28.0;
        let zone_btn = Rect::new(rect.x + 8.0, btn_y, rect.width * 0.55, 22.0);
        let fmt_btn = Rect::new(rect.x + rect.width * 0.60, btn_y, rect.width * 0.36, 22.0);
        renderer.fill_rounded_rect(zone_btn, 4.0, theme::surface());
        renderer.stroke_rounded_rect(zone_btn, 4.0, p.border, 1.0);
        renderer.draw_text_raw("Zone ▸", zone_btn.x + 8.0, zone_btn.y + 4.0, crate::theme::font_scale(11.0), p.muted);
        renderer.fill_rounded_rect(fmt_btn, 4.0, theme::surface());
        renderer.stroke_rounded_rect(fmt_btn, 4.0, p.border, 1.0);
        renderer.draw_text_raw(
            if use_24h { "24h" } else { "12h" },
            fmt_btn.x + 8.0,
            fmt_btn.y + 4.0,
            crate::theme::font_scale(11.0),
            p.muted,
        );

        let state = self.state.clone();
        let (zb, fb) = (
            crate::to_world(renderer, zone_btn),
            crate::to_world(renderer, fmt_btn),
        );
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |e| {
                if let Event::PointerDown { x, y, .. } = e
                    && let Ok(mut s) = state.lock()
                {
                    if x >= zb.x && x <= zb.x + zb.width && y >= zb.y && y <= zb.y + zb.height {
                        s.zone_index = (s.zone_index + 1) % CLOCK_ZONES.len();
                    } else if x >= fb.x
                        && x <= fb.x + fb.width
                        && y >= fb.y
                        && y <= fb.y + fb.height
                    {
                        s.use_24h = !s.use_24h;
                    }
                }
            }),
        );

        if let Some(content) = &self.content {
            content.render(
                renderer,
                Rect::new(rect.x + 8.0, rect.y + 70.0, rect.width - 16.0, 20.0),
            );
        }
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(280.0),
            height: 90.0,
        }
    }
}

/// Swipe axis for [`HatiSwipe`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwipeAxis {
    /// Detect left/right gestures.
    #[default]
    Horizontal,
    /// Detect up/down gestures.
    Vertical,
    /// Detect the dominant axis of motion.
    Both,
}

/// Direction of a completed swipe gesture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwipeDirection {
    Left,
    Right,
    Up,
    Down,
}

/// Shared mutable drag state for [`HatiSwipe`] handlers.
#[derive(Debug, Clone, Default)]
struct SwipeState {
    start: Option<(f32, f32)>,
    drag_offset: [f32; 2],
}

/// Injectable palette for [`HatiSwipe`].
#[derive(Debug, Clone)]
pub struct SwipePalette {
    pub surface: [f32; 4],
    pub border: [f32; 4],
    pub hint: [f32; 4],
}

impl Default for SwipePalette {
    fn default() -> Self {
        Self {
            surface: theme::surface_elevated(),
            border: theme::border_strong(),
            hint: theme::text_muted(),
        }
    }
}

impl SwipePalette {
    /// Override the container surface.
    pub fn with_surface(mut self, c: [f32; 4]) -> Self {
        self.surface = c;
        self
    }
    /// Override the container border.
    pub fn with_border(mut self, c: [f32; 4]) -> Self {
        self.border = c;
        self
    }
    /// Override the hint text color.
    pub fn with_hint(mut self, c: [f32; 4]) -> Self {
        self.hint = c;
        self
    }
}

/// Touch/pointer swipe gesture container with threshold, drag-follow and
/// dismiss-to-remove support.
///
/// Registers `pointerdown`, `pointermove` and `pointerup` handlers; on release
/// past `threshold` pixels, invokes `on_swipe(SwipeDirection)`. `dismissible`
/// collapses the container's visible height once a horizontal swipe completes.
#[derive(Clone)]
pub struct HatiSwipe<V> {
    axis: SwipeAxis,
    threshold: f32,
    dismissible: bool,
    on_swipe: Option<Arc<dyn Fn(SwipeDirection) + Send + Sync>>,
    palette: Option<SwipePalette>,
    state: Arc<Mutex<SwipeState>>,
    content: Option<V>,
}

impl<V> Default for HatiSwipe<V> {
    fn default() -> Self {
        Self {
            axis: SwipeAxis::Horizontal,
            threshold: 48.0,
            dismissible: false,
            on_swipe: None,
            palette: None,
            state: Arc::new(Mutex::new(SwipeState::default())),
            content: None,
        }
    }
}

impl<V> HatiSwipe<V> {
    /// Set the detected gesture axis.
    pub fn axis(mut self, axis: SwipeAxis) -> Self {
        self.axis = axis;
        self
    }
    /// Set the minimum displacement in pixels that triggers `on_swipe`.
    pub fn threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold;
        self
    }
    /// Collapse the row visually after a completed horizontal swipe.
    pub fn dismissible(mut self, dismissible: bool) -> Self {
        self.dismissible = dismissible;
        self
    }
    /// Register the completed-swipe callback.
    pub fn on_swipe(mut self, cb: impl Fn(SwipeDirection) + Send + Sync + 'static) -> Self {
        self.on_swipe = Some(Arc::new(cb));
        self
    }
    /// Override the palette.
    pub fn palette(mut self, palette: SwipePalette) -> Self {
        self.palette = Some(palette);
        self
    }
    /// Set the child view rendered inside the swipe container.
    pub fn content(mut self, content: V) -> Self {
        self.content = Some(content);
        self
    }
    /// Current drag-follow offset `[dx, dy]` in pixels.
    pub fn drag_offset(&self) -> [f32; 2] {
        self.state
            .lock()
            .map(|s| s.drag_offset)
            .unwrap_or([0.0, 0.0])
    }
}

impl<V: View> View for HatiSwipe<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HatiSwipe");
        let p = self.palette.clone().unwrap_or_default();
        let offset = self.drag_offset();
        let dismissed = self.dismissible && offset[0].abs() >= self.threshold;
        let draw_rect = if dismissed {
            Rect::new(rect.x, rect.y, rect.width, 12.0)
        } else {
            rect
        };

        renderer.fill_rounded_rect(draw_rect, RADIUS_MD, p.surface);
        renderer.stroke_rounded_rect(draw_rect, RADIUS_MD, p.border, 1.0);

        if !dismissed {
            renderer.fill_rounded_rect(
                Rect::new(
                    draw_rect.x + 6.0,
                    draw_rect.y + 6.0,
                    58.0,
                    draw_rect.height - 12.0,
                ),
                4.0,
                theme::surface(),
            );
            renderer.draw_text_raw(
                "Swipe",
                draw_rect.x + 12.0 + offset[0],
                draw_rect.y + draw_rect.height * 0.5 - 7.0,
                crate::theme::font_scale(14.0),
                theme::text(),
            );
            // Drag track ticks give a tactile gesture affordance.
            let ticks = 12;
            for i in 0..=ticks {
                let tx = draw_rect.x + 80.0 + i as f32 * (draw_rect.width - 126.0) / ticks as f32;
                renderer.draw_line(
                    tx,
                    draw_rect.y + draw_rect.height - 16.0,
                    tx,
                    draw_rect.y + draw_rect.height - 10.0,
                    p.border,
                    1.0,
                );
            }
            renderer.fill_ellipse(
                Rect::new(
                    draw_rect.x + 78.0 + offset[0].clamp(0.0, draw_rect.width - 120.0),
                    draw_rect.y + draw_rect.height - 20.0,
                    8.0,
                    8.0,
                ),
                theme::accent(),
            );
            renderer.draw_text_raw(
                "Drag to dismiss",
                draw_rect.x + 80.0 + offset[0],
                draw_rect.y + 14.0,
                crate::theme::font_scale(12.0),
                p.hint,
            );
            renderer.draw_text_raw(
                "↔",
                draw_rect.x + draw_rect.width - 28.0,
                draw_rect.y + draw_rect.height * 0.5 - 8.0,
                crate::theme::font_scale(14.0),
                p.hint,
            );
            if let Some(content) = &self.content {
                content.render(
                    renderer,
                    Rect::new(
                        draw_rect.x + 70.0 + offset[0],
                        draw_rect.y + 12.0,
                        (draw_rect.width - 100.0).max(0.0),
                        (draw_rect.height - 24.0).max(0.0),
                    ),
                );
            }
        }

        let state = self.state.clone();
        let axis = self.axis;
        let threshold = self.threshold;
        let cb = self.on_swipe.clone();
        let bounds = crate::to_world(renderer, rect);
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |e| {
                if let Event::PointerDown { x, y, .. } = e
                    && x >= bounds.x
                    && x <= bounds.x + bounds.width
                    && y >= bounds.y
                    && y <= bounds.y + bounds.height
                    && let Ok(mut s) = state.lock()
                {
                    s.start = Some((x, y));
                }
            }),
        );
        let state = self.state.clone();
        renderer.register_handler(
            "pointermove",
            Arc::new(move |e| {
                if let Event::PointerMove { x, y, .. } = e
                    && let Ok(mut s) = state.lock()
                    && let Some((sx, sy)) = s.start
                {
                    let dx = if axis == SwipeAxis::Vertical {
                        0.0
                    } else {
                        x - sx
                    };
                    let dy = if axis == SwipeAxis::Horizontal {
                        0.0
                    } else {
                        y - sy
                    };
                    s.drag_offset = [dx, dy];
                }
            }),
        );
        let state = self.state.clone();
        let dismissible = self.dismissible;
        renderer.register_handler(
            "pointerup",
            Arc::new(move |e| {
                let Event::PointerUp { x, y, .. } = e else {
                    return;
                };
                let gesture = if let Ok(mut s) = state.lock() {
                    let (dx, dy) = s
                        .start
                        .take()
                        .map(|(sx, sy)| (x - sx, y - sy))
                        .unwrap_or((s.drag_offset[0], s.drag_offset[1]));
                    let chosen_axis = match axis {
                        SwipeAxis::Horizontal => 'h',
                        SwipeAxis::Vertical => 'v',
                        SwipeAxis::Both => {
                            if dx.abs() >= dy.abs() {
                                'h'
                            } else {
                                'v'
                            }
                        }
                    };
                    let direction = if chosen_axis == 'h' {
                        if dx.abs() >= threshold {
                            Some(if dx < 0.0 {
                                SwipeDirection::Left
                            } else {
                                SwipeDirection::Right
                            })
                        } else {
                            None
                        }
                    } else if dy.abs() >= threshold {
                        Some(if dy < 0.0 {
                            SwipeDirection::Up
                        } else {
                            SwipeDirection::Down
                        })
                    } else {
                        None
                    };
                    // Snap back after release unless the row was dismissed.
                    if direction.is_none() || !dismissible {
                        s.drag_offset = [0.0, 0.0];
                    }
                    direction
                } else {
                    None
                };
                if let (Some(dir), Some(cb)) = (gesture, cb.as_ref()) {
                    cb(dir);
                }
            }),
        );
        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: proposal.width.unwrap_or(300.0),
            height: 100.0,
        }
    }
}

#[derive(Clone)]
pub struct FafnirOTP {
    length: usize,
    value: String,
}
impl FafnirOTP {
    pub fn new() -> Self {
        Self {
            length: 6,
            value: String::new(),
        }
    }
    pub fn length(mut self, l: usize) -> Self {
        self.length = l;
        self
    }
    pub fn value(mut self, v: &str) -> Self {
        self.value = v.to_string();
        self
    }
}
impl Default for FafnirOTP {
    fn default() -> Self {
        Self::new()
    }
}

impl View for FafnirOTP {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "FafnirOTP");

        let box_size = 48.0;
        let spacing = crate::theme::density_scale(12.0);
        let chars: Vec<char> = self.value.chars().collect();

        for i in 0..self.length {
            let box_x = rect.x + (i as f32) * (box_size + spacing);
            let box_rect = Rect::new(box_x, rect.y, box_size, box_size);

            renderer.fill_rounded_rect(box_rect, RADIUS_MD, theme::surface_elevated());

            // Highlight focused/next box
            if i == chars.len() {
                renderer.stroke_rounded_rect(box_rect, RADIUS_MD, theme::focus_ring(), 2.0);
            } else {
                renderer.stroke_rounded_rect(box_rect, RADIUS_MD, theme::border(), 1.0);
            }

            if let Some(&c) = chars.get(i) {
                renderer.draw_text_raw(
                    &c.to_string(),
                    box_rect.x + box_size / 2.0 - 6.0,
                    box_rect.y + box_size / 2.0 + 6.0,
                    crate::theme::font_scale(24.0),
                    theme::text(),
                );
            }
        }

        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        let box_size = 48.0;
        let spacing = crate::theme::density_scale(12.0);
        let total_width = (self.length as f32) * box_size + ((self.length - 1) as f32) * spacing;
        Size {
            width: total_width,
            height: box_size,
        }
    }
}

#[derive(Clone)]
pub struct NidhugSplitter<L, R> {
    left: Option<L>,
    right: Option<R>,
    ratio: f32,
}
impl<L, R> NidhugSplitter<L, R> {
    pub fn new() -> Self {
        Self {
            left: None,
            right: None,
            ratio: 0.5,
        }
    }
    pub fn left(mut self, l: L) -> Self {
        self.left = Some(l);
        self
    }
    pub fn right(mut self, r: R) -> Self {
        self.right = Some(r);
        self
    }
    pub fn ratio(mut self, r: f32) -> Self {
        self.ratio = r.clamp(0.1, 0.9);
        self
    }
}
impl<L, R> Default for NidhugSplitter<L, R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<L: View, R: View> View for NidhugSplitter<L, R> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "NidhugSplitter");

        let split_x = rect.x + rect.width * self.ratio;
        let divider_width = 4.0;

        if let Some(l) = &self.left {
            let l_rect = Rect::new(
                rect.x,
                rect.y,
                rect.width * self.ratio - divider_width / 2.0,
                rect.height,
            );
            l.render(renderer, l_rect);
        }

        if let Some(r) = &self.right {
            let r_rect = Rect::new(
                split_x + divider_width / 2.0,
                rect.y,
                rect.width * (1.0 - self.ratio) - divider_width / 2.0,
                rect.height,
            );
            r.render(renderer, r_rect);
        }

        // Render Splitter Handle
        let handle_rect = Rect::new(
            split_x - divider_width / 2.0,
            rect.y,
            divider_width,
            rect.height,
        );
        renderer.fill_rect(handle_rect, theme::border());

        renderer.pop_vnode();
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        // Typically a splitter fills available space
        Size {
            width: proposal.width.unwrap_or(800.0),
            height: proposal.height.unwrap_or(400.0),
        }
    }
}
