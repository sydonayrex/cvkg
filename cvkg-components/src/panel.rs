//! Rounded surface container with background, border and padding.
//!
//! A small app-shell primitive: wrap any view to get a consistent card/panel
//! surface without hand-rolling `fill_rounded_rect` + `push_clip_rect` around
//! every call site.

use cvkg_core::layout::{LayoutCache, LayoutView, SizeProposal};
use cvkg_core::{Event, Never, Rect, Renderer, Size, SizeProposal as CoreProposal, View};
use std::sync::Arc;

/// A rounded container that paints a background and optional border behind
/// its content, inset by `padding`.
#[derive(Clone)]
pub struct Surface<V> {
    content: V,
    padding_x: f32,
    padding_y: f32,
    width: Option<f32>,
    height: Option<f32>,
    radius: f32,
    background: Option<[f32; 4]>,
    border: Option<([f32; 4], f32)>,
    on_click: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl<V: View + Clone + 'static> Surface<V> {
    /// Create a panel around `content` with a 12px radius and 16px padding.
    pub fn new(content: V) -> Self {
        Self {
            content,
            padding_x: 16.0,
            padding_y: 16.0,
            width: None,
            height: None,
            radius: 12.0,
            background: None,
            border: None,
            on_click: None,
        }
    }

    /// Set the inner padding (default 16).
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding_x = padding.max(0.0);
        self.padding_y = padding.max(0.0);
        self
    }

    /// Set horizontal and vertical padding independently.
    pub fn padding_xy(mut self, x: f32, y: f32) -> Self {
        self.padding_x = x.max(0.0);
        self.padding_y = y.max(0.0);
        self
    }

    /// Fix the panel's outer width in logical pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width.max(0.0));
        self
    }

    /// Fix the panel's outer height in logical pixels.
    pub fn height(mut self, height: f32) -> Self {
        self.height = Some(height.max(0.0));
        self
    }

    /// Set the corner radius (default 12).
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius.max(0.0);
        self
    }

    /// Set the background fill color.
    pub fn background(mut self, color: [f32; 4]) -> Self {
        self.background = Some(color);
        self
    }

    /// Set the border color and width.
    pub fn border(mut self, color: [f32; 4], width: f32) -> Self {
        self.border = Some((color, width.max(0.5)));
        self
    }

    /// Register a click handler for the whole panel (button-like usage).
    pub fn on_click(mut self, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_click = Some(Arc::new(callback));
        self
    }

    /// Access the wrapped content.
    pub fn content(&self) -> &V {
        &self.content
    }
}

impl<V: View + Clone + 'static> View for Surface<V> {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Surface is a layout container")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "Surface");
        if let Some(bg) = self.background {
            renderer.fill_rounded_rect(rect, self.radius, bg);
        }
        if let Some((color, width)) = self.border {
            renderer.stroke_rounded_rect(rect, self.radius, color, width);
        }
        let inner = Rect {
            x: rect.x + self.padding_x,
            y: rect.y + self.padding_y,
            width: (rect.width - self.padding_x * 2.0).max(0.0),
            height: (rect.height - self.padding_y * 2.0).max(0.0),
        };
        if inner.width > 0.0 && inner.height > 0.0 {
            self.content.render(renderer, inner);
        }
        if let Some(on_click) = &self.on_click {
            let on_click = on_click.clone();
            let hit = crate::to_world(renderer, rect);
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event| {
                    if let Event::PointerClick { x, y, .. } = event
                        && hit.contains(x, y)
                    {
                        on_click();
                    }
                }),
            );
        }
        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, renderer: &mut dyn Renderer, proposal: CoreProposal) -> Size {
        let inner_proposal = SizeProposal::new(
            proposal.width.map(|w| (w - self.padding_x * 2.0).max(0.0)),
            proposal.height.map(|h| (h - self.padding_y * 2.0).max(0.0)),
        );
        let child = self.content.intrinsic_size(renderer, inner_proposal);
        Size {
            width: self.width.unwrap_or(child.width + self.padding_x * 2.0),
            height: self.height.unwrap_or(child.height + self.padding_y * 2.0),
        }
    }

    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl<V: View + Clone + 'static> LayoutView for Surface<V> {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        cache: &mut LayoutCache,
    ) -> Size {
        let inner_proposal = SizeProposal::new(
            proposal.width.map(|w| (w - self.padding_x * 2.0).max(0.0)),
            proposal.height.map(|h| (h - self.padding_y * 2.0).max(0.0)),
        );
        let child = match self.content.layout() {
            Some(layout) => layout.size_that_fits(inner_proposal, &[], cache),
            None => Size::ZERO,
        };
        Size {
            width: self.width.unwrap_or(child.width + self.padding_x * 2.0),
            height: self.height.unwrap_or(child.height + self.padding_y * 2.0),
        }
    }

    fn place_subviews(
        &self,
        bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        cache: &mut LayoutCache,
    ) {
        let inner = Rect {
            x: bounds.x + self.padding_x,
            y: bounds.y + self.padding_y,
            width: (bounds.width - self.padding_x * 2.0).max(0.0),
            height: (bounds.height - self.padding_y * 2.0).max(0.0),
        };
        if let Some(layout) = self.content.layout() {
            layout.place_subviews(inner, &mut [], cache);
        }
    }
}
