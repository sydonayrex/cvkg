//! Small app-shell helper layer on top of CVKG primitives used by the UI replicas.
//!
//! Everything here is a real CVKG `View`; the helpers just remove boilerplate
//! (stack defaults, palette, typography, icon lookups, rules/shapes).

use std::sync::OnceLock;

use cvkg::core::{
    Alignment, Distribution, Event, LayoutCache, LayoutView, Never, Rect, Renderer, Size,
    SizeProposal, View,
};
use cvkg::prelude::*;
use cvkg_icons::{Icon, IconRegistry};
use std::sync::Arc;

/// Convert a `0xRRGGBB` hex color into CVKG RGBA floats.
pub const fn hex(value: u32) -> [f32; 4] {
    [
        ((value >> 16) & 0xFF) as f32 / 255.0,
        ((value >> 8) & 0xFF) as f32 / 255.0,
        (value & 0xFF) as f32 / 255.0,
        1.0,
    ]
}

pub const fn alpha(mut color: [f32; 4], a: f32) -> [f32; 4] {
    color[3] = a;
    color
}

static ICONS: OnceLock<IconRegistry> = OnceLock::new();

fn icons() -> &'static IconRegistry {
    ICONS.get_or_init(IconRegistry::with_defaults)
}

/// A named vector icon from the bundled registry.
pub fn icon(name: &'static str, size: f32, color: [f32; 4]) -> Icon<'static> {
    Icon::new(icons(), name)
        .size(size)
        .with_color(color)
        .decorative()
}

/// Single-line text (unwrapped).
pub fn t(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text).font_size(size).color(color).wrap(false)
}

/// Single-line bold text.
pub fn strong(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text)
        .font_size(size)
        .color(color)
        .bold()
        .wrap(false)
}

/// Wrapping paragraph text.
pub fn para(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text).font_size(size).color(color).wrap(true)
}

/// Truncating single-line text.
pub fn ellipsize(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text).font_size(size).color(color).truncate(true)
}

/// Monospace inline code text.
pub fn mono(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text)
        .font_size(size)
        .color(color)
        .monospace()
        .wrap(false)
}

/// G.I. font text (bundled demo font).
pub fn gi(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    t(text, size, color).family("G.I. 530")
}

/// G.I. font bold/strong text.
pub fn gi_strong(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    strong(text, size, color).family("G.I. 750")
}

/// Vertical stack: children stretch to the available width, packed from the top.
pub fn vstack(spacing: f32) -> VStack {
    VStack::new(spacing)
        .alignment(Alignment::Stretch)
        .distribution(Distribution::Leading)
}

/// Horizontal stack: vertically centered, packed from the start.
pub fn hstack(spacing: f32) -> HStack {
    HStack::new(spacing)
        .alignment(Alignment::Center)
        .distribution(Distribution::Leading)
}

/// Horizontal stack: top-aligned, packed from the start.
pub fn hstack_top(spacing: f32) -> HStack {
    HStack::new(spacing)
        .alignment(Alignment::Leading)
        .distribution(Distribution::Leading)
}

/// Horizontal stack with space between children (left/right groups).
pub fn between(spacing: f32) -> HStack {
    HStack::new(spacing)
        .alignment(Alignment::Center)
        .distribution(Distribution::SpaceBetween)
}

/// Horizontal stack centered as a group.
pub fn hcenter(spacing: f32) -> HStack {
    HStack::new(spacing)
        .alignment(Alignment::Center)
        .distribution(Distribution::Center)
}

/// Vertical stack centered as a group.
pub fn vcenter(spacing: f32) -> VStack {
    VStack::new(spacing)
        .alignment(Alignment::Center)
        .distribution(Distribution::Leading)
}

/// A rounded panel (card / button / input surface).
pub fn panel<V: View + Clone + 'static>(content: V) -> Surface<V> {
    Surface::new(content)
}

/// A 1px horizontal rule.
#[derive(Clone)]
pub struct Rule {
    pub color: [f32; 4],
    pub thickness: f32,
}

impl Rule {
    pub fn h(color: [f32; 4]) -> Self {
        Self {
            color,
            thickness: 1.0,
        }
    }
    pub fn thickness(mut self, thickness: f32) -> Self {
        self.thickness = thickness.max(0.5);
        self
    }
}

impl View for Rule {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(
            Rect {
                x: rect.x,
                y: rect.y + (rect.height - self.thickness) * 0.5,
                width: rect.width,
                height: self.thickness,
            },
            self.color,
        );
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 0.0,
            height: self.thickness,
        }
    }
    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Rule {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: proposal.width.unwrap_or(0.0),
            height: self.thickness,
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

/// A filled rounded shape (dot, avatar, logo block, accent bar).
#[derive(Clone)]
pub struct Shape {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub radius: f32,
    pub fill: [f32; 4],
    pub border: Option<([f32; 4], f32)>,
}

impl Shape {
    pub fn new(width: f32, height: f32, radius: f32, fill: [f32; 4]) -> Self {
        Self {
            width: Some(width),
            height: Some(height),
            radius,
            fill,
            border: None,
        }
    }
    pub fn dot(size: f32, fill: [f32; 4]) -> Self {
        Self::new(size, size, size * 0.5, fill)
    }
    pub fn bordered(mut self, color: [f32; 4], width: f32) -> Self {
        self.border = Some((color, width));
        self
    }
}

impl View for Shape {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let w = self.width.unwrap_or(rect.width);
        let h = self.height.unwrap_or(rect.height);
        let draw = Rect {
            x: rect.x,
            y: rect.y,
            width: w,
            height: h,
        };
        renderer.fill_rounded_rect(draw, self.radius, self.fill);
        if let Some((color, width)) = self.border {
            renderer.stroke_rounded_rect(draw, self.radius, color, width);
        }
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size {
            width: self.width.unwrap_or(proposal.width.unwrap_or(0.0)),
            height: self.height.unwrap_or(proposal.height.unwrap_or(0.0)),
        }
    }
    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Shape {
    fn size_that_fits(
        &self,
        proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: self.width.unwrap_or(proposal.width.unwrap_or(0.0)),
            height: self.height.unwrap_or(proposal.height.unwrap_or(0.0)),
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

/// A flexible spacer (grows along the parent stack's main axis).
#[derive(Clone)]
pub struct Spacer;

impl View for Spacer {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, _renderer: &mut dyn Renderer, _rect: Rect) {}
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size::ZERO
    }
    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for Spacer {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size::ZERO
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

pub fn spacer() -> Spacer {
    Spacer
}

/// A raw SVG markup view scaled into its layout box.
#[derive(Clone)]
pub struct SvgMark {
    pub width: f32,
    pub height: f32,
    pub svg: &'static str,
}

impl SvgMark {
    pub fn new(width: f32, height: f32, svg: &'static str) -> Self {
        Self { width, height, svg }
    }
}

impl View for SvgMark {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let target = Rect {
            x: rect.x,
            y: rect.y,
            width: self.width.min(rect.width.max(self.width)),
            height: self.height.min(rect.height.max(self.height)),
        };
        renderer.draw_svg_with_offset(self.svg, target, 0.0);
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.width,
            height: self.height,
        }
    }
    fn layout(&self) -> Option<&dyn LayoutView> {
        Some(self)
    }
}

impl LayoutView for SvgMark {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        Size {
            width: self.width,
            height: self.height,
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

/// Text label with accurate measured size (single line).
pub fn text_width(text: &str, size: f32, bold: bool) -> f32 {
    cvkg_runic_text::measure_text(text, "Inter", size, if bold { 700 } else { 400 }, None).0
}

/// A pill/button surface with centered content.
pub fn pill<V: View + Clone + 'static>(
    content: V,
    pad_x: f32,
    pad_y: f32,
    radius: f32,
    background: Option<[f32; 4]>,
    border: Option<([f32; 4], f32)>,
) -> Surface<V> {
    let mut p = Surface::new(content)
        .padding_xy(pad_x, pad_y)
        .radius(radius);
    if let Some(bg) = background {
        p = p.background(bg);
    }
    if let Some((color, width)) = border {
        p = p.border(color, width);
    }
    p
}

/// Simple click handler helper for custom views.
pub fn click_rect<F: Fn() + Send + Sync + 'static>(
    renderer: &mut dyn Renderer,
    rect: Rect,
    on_click: Arc<F>,
) {
    renderer.register_handler(
        "pointerclick",
        Arc::new(move |event| {
            if let Event::PointerClick { x, y, .. } = event
                && rect.contains(x, y)
            {
                on_click();
            }
        }),
    );
}

/// A transparent vertical gap of `height` logical pixels.
pub fn gap(height: f32) -> Shape {
    Shape::new(0.0, height, 0.0, [0.0, 0.0, 0.0, 0.0])
}

/// A transparent flexible horizontal spacer with a minimum width.
pub fn hspace(width: f32) -> Shape {
    Shape::new(width, 0.0, 0.0, [0.0, 0.0, 0.0, 0.0])
}

/// Render a view at an absolute screen rectangle.
///
/// CVKG renderers track the current node origin on a translation stack:
/// `push_vnode(rect)` shifts that origin, and the view itself must then render
/// in local coordinates starting at `(0, 0)`. Passing an absolute rect straight
/// to a view that pushes its own vnode (Text, Surface, cards, lists) would apply
/// the offset twice. This helper keeps the two conventions aligned for scenes
/// that place views by hand.
pub fn view_at<V: View>(r: &mut dyn Renderer, view: V, rect: Rect) {
    r.push_vnode(rect, "ReplicaView");
    view.render(r, Rect::new(0.0, 0.0, rect.width, rect.height));
    r.pop_vnode();
}
