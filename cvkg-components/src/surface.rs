//! Surface styling primitive for mockup-style composition.
//!
//! Provides a small, renderer-friendly surface: solid/gradient fill, radius,
//! border, inset hairline, and soft shadow. Intentionally conservative;
//! unsupported effects degrade to simpler drawing.

use cvkg_core::{Never, Rect, Renderer, View};

/// A simple RGBA color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl SurfaceColor {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
    pub const fn hex_rgb(hex: u32) -> Self {
        Self {
            r: (((hex >> 16) & 0xFF) as f32) / 255.0,
            g: (((hex >> 8) & 0xFF) as f32) / 255.0,
            b: ((hex & 0xFF) as f32) / 255.0,
            a: 1.0,
        }
    }
    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// Surface fill.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SurfaceFill {
    Solid(SurfaceColor),
    LinearVertical { top: SurfaceColor, bottom: SurfaceColor },
    LinearHorizontal { left: SurfaceColor, right: SurfaceColor },
}

impl SurfaceFill {
    fn color_at(&self, t: f32) -> SurfaceColor {
        match *self {
            SurfaceFill::Solid(c) => c,
            SurfaceFill::LinearVertical { top, bottom } => lerp_color(top, bottom, t),
            SurfaceFill::LinearHorizontal { left, right } => lerp_color(left, right, t),
        }
    }
}

fn lerp_color(a: SurfaceColor, b: SurfaceColor, t: f32) -> SurfaceColor {
    let t = t.clamp(0.0, 1.0);
    SurfaceColor::rgba(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

/// Border/inset line style.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceStroke {
    pub color: SurfaceColor,
    pub width: f32,
    pub inset: f32,
}

impl SurfaceStroke {
    pub const fn new(color: SurfaceColor, width: f32) -> Self {
        Self { color, width, inset: 0.0 }
    }
    pub const fn inset(mut self, inset: f32) -> Self {
        self.inset = inset;
        self
    }
}

/// Soft shadow (best-effort approximation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceShadow {
    pub color: SurfaceColor,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
}

/// Composable surface style.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceStyle {
    pub fill: Option<SurfaceFill>,
    pub radius: f32,
    pub border: Option<SurfaceStroke>,
    pub inset_hairline: Option<SurfaceStroke>,
    pub shadow: Option<SurfaceShadow>,
}

impl SurfaceStyle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Build a surface style from resolved atomic utilities and a token palette.
    pub fn from_resolved(
        r: &cvkg_layout::ResolvedStyle,
        palette: &cvkg_layout::TokenPalette,
    ) -> Self {
        let mut style = Self::new().radius(r.radius);
        if let Some(c) = r.resolved_fill(palette) {
            style = style.fill(SurfaceFill::Solid(SurfaceColor::rgba(c[0], c[1], c[2], c[3])));
        }
        if let Some((c, w)) = r.resolved_border(palette) {
            style = style.border(SurfaceStroke::new(SurfaceColor::rgba(c[0], c[1], c[2], c[3]), w));
        }
        if let Some((c, w, inset)) = r.resolved_inset_hairline(palette) {
            style = style.inset_hairline(
                SurfaceStroke::new(SurfaceColor::rgba(c[0], c[1], c[2], c[3]), w).inset(inset),
            );
        }
        style
    }
    pub fn fill(mut self, fill: SurfaceFill) -> Self { self.fill = Some(fill); self }
    pub fn radius(mut self, radius: f32) -> Self { self.radius = radius; self }
    pub fn border(mut self, border: SurfaceStroke) -> Self { self.border = Some(border); self }
    pub fn inset_hairline(mut self, stroke: SurfaceStroke) -> Self { self.inset_hairline = Some(stroke); self }
    pub fn shadow(mut self, shadow: SurfaceShadow) -> Self { self.shadow = Some(shadow); self }
}

/// A non-interactive visual surface. Draws background/border effects for `rect`.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub style: SurfaceStyle,
}

impl Surface {
    pub fn new(style: SurfaceStyle) -> Self {
        Self { style }
    }

    fn draw_fill(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let Some(fill) = self.style.fill else { return };
        match fill {
            SurfaceFill::Solid(c) => {
                renderer.fill_rounded_rect(rect, self.style.radius, c.to_array());
            }
            SurfaceFill::LinearVertical { .. } | SurfaceFill::LinearHorizontal { .. } => {
                // Conservative gradient approximation: N strips (best-effort; no radius clipping).
                let steps = 24i32;
                for i in 0..steps {
                    let t0 = i as f32 / steps as f32;
                    let t1 = (i + 1) as f32 / steps as f32;
                    let c = fill.color_at((t0 + t1) * 0.5).to_array();
                    let r = match fill {
                        SurfaceFill::LinearVertical { .. } => Rect::new(
                            rect.x,
                            rect.y + rect.height * t0,
                            rect.width,
                            (rect.height * (t1 - t0)).ceil().max(1.0),
                        ),
                        SurfaceFill::LinearHorizontal { .. } => Rect::new(
                            rect.x + rect.width * t0,
                            rect.y,
                            (rect.width * (t1 - t0)).ceil().max(1.0),
                            rect.height,
                        ),
                        _ => rect,
                    };
                    renderer.fill_rect(r, c);
                }
            }
        }
    }
}

impl View for Surface {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Surface is a primitive view")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if let Some(shadow) = self.style.shadow {
            let srect = Rect::new(
                rect.x - shadow.spread,
                rect.y + shadow.y - shadow.spread / 2.0,
                rect.width + shadow.spread * 2.0,
                rect.height + shadow.blur + shadow.spread,
            );
            renderer.fill_rounded_rect(
                srect,
                self.style.radius + shadow.blur * 0.25,
                shadow.color.to_array(),
            );
        }

        self.draw_fill(renderer, rect);

        if let Some(stroke) = self.style.border {
            let r = Rect::new(
                rect.x + stroke.inset,
                rect.y + stroke.inset,
                (rect.width - stroke.inset * 2.0).max(0.0),
                (rect.height - stroke.inset * 2.0).max(0.0),
            );
            renderer.stroke_rounded_rect(
                r,
                (self.style.radius - stroke.inset).max(0.0),
                stroke.color.to_array(),
                stroke.width,
            );
        }
        if let Some(stroke) = self.style.inset_hairline {
            let r = Rect::new(
                rect.x + stroke.inset,
                rect.y + stroke.inset,
                (rect.width - stroke.inset * 2.0).max(0.0),
                (rect.height - stroke.inset * 2.0).max(0.0),
            );
            renderer.stroke_rounded_rect(
                r,
                (self.style.radius - stroke.inset).max(0.0),
                stroke.color.to_array(),
                stroke.width,
            );
        }
    }
}
