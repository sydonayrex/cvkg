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
    LinearVertical {
        top: SurfaceColor,
        bottom: SurfaceColor,
    },
    LinearHorizontal {
        left: SurfaceColor,
        right: SurfaceColor,
    },
    Radial {
        inner: SurfaceColor,
        outer: SurfaceColor,
    },
}

impl SurfaceFill {
    fn color_at(&self, t: f32) -> SurfaceColor {
        match *self {
            SurfaceFill::Solid(c) => c,
            SurfaceFill::LinearVertical { top, bottom } => lerp_color(top, bottom, t),
            SurfaceFill::LinearHorizontal { left, right } => lerp_color(left, right, t),
            SurfaceFill::Radial { inner, outer } => lerp_color(inner, outer, t),
        }
    }
}

/// Geometric clip shape for a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SurfaceClip {
    #[default]
    Rounded,
    /// Sharp rectangular corners.
    Rect,
    /// Six-sided crest/hex shape.
    Hex,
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
        Self {
            color,
            width,
            inset: 0.0,
        }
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
    /// Backdrop blur intensity (uses native `fill_glass_rect`).
    pub backdrop_blur: Option<f32>,
    /// Geometric clip shape.
    pub clip: SurfaceClip,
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
            style = style.fill(SurfaceFill::Solid(SurfaceColor::rgba(
                c[0], c[1], c[2], c[3],
            )));
        }
        if let Some((c, w)) = r.resolved_border(palette) {
            style = style.border(SurfaceStroke::new(
                SurfaceColor::rgba(c[0], c[1], c[2], c[3]),
                w,
            ));
        }
        if let Some((c, w, inset)) = r.resolved_inset_hairline(palette) {
            style = style.inset_hairline(
                SurfaceStroke::new(SurfaceColor::rgba(c[0], c[1], c[2], c[3]), w).inset(inset),
            );
        }
        if let Some((c, y, blur, spread)) = r.shadow {
            style = style.shadow(SurfaceShadow {
                color: SurfaceColor::rgba(c[0], c[1], c[2], c[3]),
                y,
                blur,
                spread,
            });
        }
        style
    }
    pub fn fill(mut self, fill: SurfaceFill) -> Self {
        self.fill = Some(fill);
        self
    }
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }
    pub fn border(mut self, border: SurfaceStroke) -> Self {
        self.border = Some(border);
        self
    }
    pub fn inset_hairline(mut self, stroke: SurfaceStroke) -> Self {
        self.inset_hairline = Some(stroke);
        self
    }
    pub fn shadow(mut self, shadow: SurfaceShadow) -> Self {
        self.shadow = Some(shadow);
        self
    }
    pub fn backdrop_blur(mut self, blur: f32) -> Self {
        self.backdrop_blur = Some(blur);
        self
    }
    pub fn clip(mut self, clip: SurfaceClip) -> Self {
        self.clip = clip;
        self
    }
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

    /// Build a surface directly from a utility-first declaration and token palette.
    pub fn from_utility(u: &cvkg_layout::Utility, palette: &cvkg_layout::TokenPalette) -> Self {
        Self::new(SurfaceStyle::from_resolved(&u.resolve(), palette))
    }

    fn draw_fill(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Backdrop blur uses the renderer's native glass primitive.
        if let Some(blur) = self.style.backdrop_blur {
            renderer.fill_glass_rect(rect, self.style.radius, blur);
        }
        let Some(fill) = self.style.fill else { return };

        // Hex crest shape uses native polygon fill/stroke.
        if self.style.clip == SurfaceClip::Hex {
            let verts = hex_vertices(rect);
            if let Some(color) = solid_color(fill) {
                renderer.fill_polygon(&verts, color.to_array());
                if let Some(stroke) = self.style.border {
                    renderer.stroke_polygon(&verts, stroke.color.to_array(), stroke.width);
                }
            } else {
                // Gradient inside hex: clip vertical strips to the hex horizontal profile.
                let steps = 20i32;
                for i in 0..steps {
                    let t0 = i as f32 / steps as f32;
                    let t1 = (i + 1) as f32 / steps as f32;
                    let y0 = rect.y + rect.height * t0;
                    let y1 = rect.y + rect.height * t1;
                    let inset = hex_row_inset(rect, (t0 + t1) * 0.5);
                    renderer.fill_rect(
                        Rect::new(
                            rect.x + inset,
                            y0,
                            (rect.width - inset * 2.0).max(0.0),
                            (y1 - y0).ceil().max(1.0),
                        ),
                        fill.color_at((t0 + t1) * 0.5).to_array(),
                    );
                }
                if let Some(stroke) = self.style.border {
                    renderer.stroke_polygon(&verts, stroke.color.to_array(), stroke.width);
                }
            }
            return;
        }

        match fill {
            SurfaceFill::Solid(c) => {
                if self.style.radius <= 0.0 || self.style.clip == SurfaceClip::Rect {
                    renderer.fill_rect(rect, c.to_array());
                } else {
                    renderer.fill_rounded_rect(rect, self.style.radius, c.to_array());
                }
            }
            SurfaceFill::LinearVertical { top, bottom } if self.style.radius <= 0.0 => {
                renderer.draw_linear_gradient(
                    rect,
                    top.to_array(),
                    bottom.to_array(),
                    std::f32::consts::FRAC_PI_2,
                );
            }
            SurfaceFill::LinearHorizontal { left, right } if self.style.radius <= 0.0 => {
                renderer.draw_linear_gradient(rect, left.to_array(), right.to_array(), 0.0);
            }
            SurfaceFill::Radial { inner, outer } if self.style.radius <= 0.0 => {
                renderer.draw_radial_gradient(rect, inner.to_array(), outer.to_array());
            }
            _ => {
                // Gradient with rounded corners: N strips clipped to the rounded
                // silhouette (renderer gradient primitives are rectangular).
                let steps = 32i32;
                let radius = if self.style.clip == SurfaceClip::Rect {
                    0.0
                } else {
                    self.style.radius
                };
                for i in 0..steps {
                    let t0 = i as f32 / steps as f32;
                    let t1 = (i + 1) as f32 / steps as f32;
                    let c = fill.color_at((t0 + t1) * 0.5).to_array();
                    let r = match fill {
                        SurfaceFill::LinearVertical { .. } | SurfaceFill::Radial { .. } => {
                            let y0 = rect.y + rect.height * t0;
                            let y1 = rect.y + rect.height * t1;
                            let inset =
                                rounded_row_inset(rect.height, radius, (y0 + y1) * 0.5 - rect.y);
                            Rect::new(
                                rect.x + inset,
                                y0,
                                (rect.width - inset * 2.0).max(0.0),
                                (y1 - y0).ceil().max(1.0),
                            )
                        }
                        SurfaceFill::LinearHorizontal { .. } => {
                            let x0 = rect.x + rect.width * t0;
                            let x1 = rect.x + rect.width * t1;
                            let inset =
                                rounded_col_inset(rect.width, radius, (x0 + x1) * 0.5 - rect.x);
                            Rect::new(
                                x0,
                                rect.y + inset,
                                (x1 - x0).ceil().max(1.0),
                                (rect.height - inset * 2.0).max(0.0),
                            )
                        }
                        _ => rect,
                    };
                    renderer.fill_rect(r, c);
                }
            }
        }
    }
}

fn solid_color(fill: SurfaceFill) -> Option<SurfaceColor> {
    match fill {
        SurfaceFill::Solid(c) => Some(c),
        _ => None,
    }
}

/// Vertices of a pointy-top hexagon inscribed in `rect`.
fn hex_vertices(rect: Rect) -> [[f32; 2]; 6] {
    [
        [rect.x + rect.width * 0.5, rect.y],
        [rect.x + rect.width, rect.y + rect.height * 0.25],
        [rect.x + rect.width, rect.y + rect.height * 0.75],
        [rect.x + rect.width * 0.5, rect.y + rect.height],
        [rect.x, rect.y + rect.height * 0.75],
        [rect.x, rect.y + rect.height * 0.25],
    ]
}

/// Horizontal inset of a rounded rectangle at offset `dy` from its top.
fn rounded_row_inset(height: f32, radius: f32, dy: f32) -> f32 {
    let r = radius.min(height * 0.5).min(radius.max(0.0));
    if r <= 0.0 {
        return 0.0;
    }
    let d = if dy < r {
        r - dy
    } else if dy > height - r {
        dy - (height - r)
    } else {
        return 0.0;
    };
    r - (r * r - d.clamp(0.0, r) * d.clamp(0.0, r)).max(0.0).sqrt()
}

/// Vertical inset of a rounded rectangle at offset `dx` from its left.
fn rounded_col_inset(width: f32, radius: f32, dx: f32) -> f32 {
    rounded_row_inset(width, radius, dx)
}

/// Horizontal inset of the hex boundary at normalized vertical position `t`.
fn hex_row_inset(rect: Rect, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let frac = if t < 0.25 {
        t / 0.25
    } else if t > 0.75 {
        (1.0 - t) / 0.25
    } else {
        1.0
    };
    rect.width * 0.5 * (1.0 - frac)
}

impl View for Surface {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Surface is a primitive view")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if let Some(shadow) = self.style.shadow {
            renderer.draw_drop_shadow(
                Rect::new(rect.x, rect.y + shadow.y, rect.width, rect.height),
                self.style.radius,
                shadow.color.to_array(),
                shadow.blur,
                shadow.spread,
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

#[cfg(test)]
mod surface_tests {
    use super::*;

    #[test]
    fn gradient_blur_and_hex_surfaces_render() {
        let mut renderer = cvkg_render_software::SoftwareRenderer::new(120, 160);
        let rect = Rect::new(0.0, 0.0, 120.0, 60.0);
        let style = SurfaceStyle::new()
            .fill(SurfaceFill::LinearVertical {
                top: SurfaceColor::hex_rgb(0x113322),
                bottom: SurfaceColor::hex_rgb(0x335511),
            })
            .backdrop_blur(4.0);
        Surface::new(style).render(&mut renderer, rect);

        let hex = SurfaceStyle::new()
            .clip(SurfaceClip::Hex)
            .fill(SurfaceFill::Radial {
                inner: SurfaceColor::hex_rgb(0xc9a24d),
                outer: SurfaceColor::hex_rgb(0x332200),
            })
            .border(SurfaceStroke::new(SurfaceColor::hex_rgb(0xe2c36f), 1.0));
        Surface::new(hex).render(&mut renderer, Rect::new(0.0, 70.0, 120.0, 80.0));

        assert!(renderer.framebuffer().pixels().iter().any(|&px| px != 0));
    }

    #[test]
    fn rounded_gradient_clips_corners() {
        assert_eq!(rounded_row_inset(100.0, 12.0, 0.0), 12.0);
        assert_eq!(rounded_row_inset(100.0, 12.0, 12.0), 0.0);
        assert!(rounded_row_inset(100.0, 12.0, 6.0) > 0.0);
        assert_eq!(rounded_row_inset(100.0, 0.0, 0.0), 0.0);

        let mut renderer = cvkg_render_software::SoftwareRenderer::new(80, 80);
        Surface::new(
            SurfaceStyle::new()
                .radius(12.0)
                .fill(SurfaceFill::LinearVertical {
                    top: SurfaceColor::hex_rgb(0x224466),
                    bottom: SurfaceColor::hex_rgb(0x668844),
                }),
        )
        .render(&mut renderer, Rect::new(0.0, 0.0, 80.0, 80.0));
        // Corner pixel stays transparent while center is painted.
        assert_eq!(renderer.framebuffer().pixels()[0], 0);
        assert_ne!(renderer.framebuffer().pixels()[40 * 80 + 40], 0);
    }
}
