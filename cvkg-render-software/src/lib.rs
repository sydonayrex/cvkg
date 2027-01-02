//! # CVKG Software Renderer
//!
//! CPU fallback renderer for environments without GPU/WebGPU access (CI servers,
//! headless testing, embedded systems). Implements the `Renderer` trait with
//! pure-software rasterization into an RGBA pixel buffer.
//!
//! ## Capabilities
//!
//! - Opaque rectangles (trivial)
//! - Rounded rectangles (analytical AA via signed distance)
//! - Ellipses (analytical AA)
//! - Stroked shapes (rect, rounded rect, ellipse)
//! - Lines (Bresenham with AA)
//! - Basic text (via cvkg-runic-text, bitmap glyph blitting)
//! - Linear gradients (horizontal only)
//! - Solid glass fallback (tint only, no refraction)
//!
//! ## Limitations
//!
//! - No glass refraction/software ray-tracing (degrades to solid tint)
//! - No SVG path rendering
//! - No texture sampling (named PBR maps use deterministic analytic fallbacks)
//! - 3D mesh PBR rasterization (Cook-Torrance GGX, 4x MSAA with per-subsample
//!   Z-buffer, coverage-weighted resolve, ACES tone mapping)
//! - 4x MSAA for 3D triangles; analytical AA for rounded shapes, ellipses,
//!   strokes, and diagonal lines

mod pbr3d;

use cvkg_core::{
    Camera3D, DirtyRegionManager, ElapsedTime, Material3D, Mesh, Rect, Renderer, SdfPanel,
    Transform3D,
};
use glam::{Mat4, Vec3};
use pbr3d::{PbrSurface, ScreenVertex, edge, shade_fragment, to_screen};
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

/// Monotonic-ish timestamp type for this target.
///
/// `std::time::Instant::now()` is unimplemented on `wasm32-unknown-unknown`
/// and panics, so browsers use the JS clock through `js_sys::Date`.
#[cfg(target_arch = "wasm32")]
type TimeStamp = f64;
#[cfg(not(target_arch = "wasm32"))]
type TimeStamp = Instant;

/// Current timestamp in the target's native unit.
#[cfg(target_arch = "wasm32")]
fn now() -> TimeStamp {
    js_sys::Date::now() / 1000.0
}
#[cfg(not(target_arch = "wasm32"))]
fn now() -> TimeStamp {
    Instant::now()
}

/// R32F scalar texture uploaded via `Renderer::upload_data_texture`.
#[derive(Clone, Debug)]
struct DataTexture {
    width: u32,
    height: u32,
    data: Vec<f32>,
}

#[derive(Clone)]
struct SvgAsset {
    tree: usvg::Tree,
    source_xml: String,
    animations: Vec<cvkg_core::svg_animation::SvgAnimation>,
    title: Option<String>,
    desc: Option<String>,
}

// --- Framebuffer ---

/// 2x2 sub-sample grid offsets (in pixel coordinates).
const MSAA_OFFSETS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];

/// Four subsample color/Z slots for one pixel of the 3D MSAA target.
#[derive(Debug, Clone)]
struct MsaaPixel {
    /// Linear shaded RGBA for each covered subsample (straight, non-premultiplied).
    color: [[f32; 4]; 4],
    /// Per-subsample NDC depth (smaller = closer), `INFINITY` when uncovered.
    depth: [f32; 4],
    /// Bitmask of subsamples that have been shaded.
    covered: u8,
}

impl MsaaPixel {
    fn empty() -> Self {
        Self {
            color: [[0.0; 4]; 4],
            depth: [f32::INFINITY; 4],
            covered: 0,
        }
    }
}

/// RGBA8 pixel buffer with 4x MSAA 3D target and depth buffer.
#[derive(Debug, Clone)]
pub struct Framebuffer {
    width: u32,
    height: u32,
    pixels: Vec<u32>, // RGBA8 packed (R in lowest byte on little-endian)
    depth: Vec<f32>,  // nearest sub-sample NDC depth (smaller = closer)
    /// Color layer beneath the active 3D MSAA samples. 2D draws compose onto
    /// both `pixels` and `backdrop`, and 3D resolve composites over `backdrop`
    /// so repeated 3D passes never double-blend the 2D background.
    backdrop: Vec<u32>,
    /// Per-pixel 4x MSAA color + depth samples for the current frame.
    msaa: Vec<MsaaPixel>,
    /// Active clip rectangle in framebuffer pixels (x0, y0, x1, y1 exclusive).
    clip: Option<(u32, u32, u32, u32)>,
}

impl Framebuffer {
    /// Creates a new framebuffer filled with transparent black.
    pub fn new(width: u32, height: u32) -> Self {
        // Use usize multiplication to avoid u32 overflow on large dimensions
        let size = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![0; size],
            backdrop: vec![0; size],
            msaa: vec![MsaaPixel::empty(); size],
            depth: vec![f32::INFINITY; size],
            clip: None,
        }
    }

    /// Restrict subsequent pixel writes to `clip` (framebuffer pixels).
    pub(crate) fn set_clip(&mut self, clip: Option<(u32, u32, u32, u32)>) {
        self.clip = clip;
    }

    /// Creates a new framebuffer filled with a solid color.
    pub fn with_color(width: u32, height: u32, color: [f32; 4]) -> Self {
        let mut fb = Self::new(width, height);
        let packed = pack_rgba(color);
        fb.pixels.fill(packed);
        fb.backdrop.fill(packed);
        fb
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns a reference to the raw RGBA8 pixel data.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// Returns a mutable reference to the raw RGBA8 pixel data.
    /// Selective bloom: extract bright emissive/cyan pixels above `threshold`,
    /// blur them with two separable passes approximating dual Kawase, and
    /// additively composite the halo back over the frame.
    pub fn apply_selective_bloom(&mut self, threshold: f32, radius: u32, strength: f32) {
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 || radius == 0 {
            return;
        }
        let mut bright = vec![[0.0_f32; 3]; w * h];
        for (i, &px) in self.pixels.iter().enumerate() {
            let r = (px & 0xff) as f32 / 255.0;
            let g = ((px >> 8) & 0xff) as f32 / 255.0;
            let b = ((px >> 16) & 0xff) as f32 / 255.0;
            let lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            if lum > threshold {
                let k = ((lum - threshold) / (1.0 - threshold).max(0.01)).min(1.0);
                bright[i] = [r * k, g * k, b * k];
            }
        }
        // Separable box blur, two iterations for a soft wide halo.
        let mut tmp = bright.clone();
        for _ in 0..2 {
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0.0_f32; 3];
                    let mut n = 0.0_f32;
                    for dx in -(radius as isize)..=(radius as isize) {
                        let xx = (x as isize + dx).clamp(0, w as isize - 1) as usize;
                        let c = bright[y * w + xx];
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                        n += 1.0;
                    }
                    tmp[y * w + x] = [acc[0] / n, acc[1] / n, acc[2] / n];
                }
            }
            for y in 0..h {
                for x in 0..w {
                    let mut acc = [0.0_f32; 3];
                    let mut n = 0.0_f32;
                    for dy in -(radius as isize)..=(radius as isize) {
                        let yy = (y as isize + dy).clamp(0, h as isize - 1) as usize;
                        let c = tmp[yy * w + x];
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                        n += 1.0;
                    }
                    bright[y * w + x] = [acc[0] / n, acc[1] / n, acc[2] / n];
                }
            }
        }
        for (i, halo) in bright.iter().enumerate() {
            let px = self.pixels[i];
            let r = ((px & 0xff) as f32 / 255.0 + halo[0] * strength).min(1.0);
            let g = (((px >> 8) & 0xff) as f32 / 255.0 + halo[1] * strength).min(1.0);
            let b = (((px >> 16) & 0xff) as f32 / 255.0 + halo[2] * strength).min(1.0);
            self.pixels[i] = (r * 255.0) as u32
                | (((g * 255.0) as u32) << 8)
                | (((b * 255.0) as u32) << 16)
                | (px & 0xff00_0000);
        }
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        self.backdrop.copy_from_slice(&self.pixels);
        self.reset_msaa();
        &mut self.pixels
    }

    /// Clears the framebuffer to transparent black and resets the Z-buffer.
    pub fn clear(&mut self) {
        self.pixels.fill(0);
        self.backdrop.fill(0);
        self.depth.fill(f32::INFINITY);
        self.reset_msaa();
    }

    /// Clears the framebuffer to a solid color and resets the Z-buffer.
    pub fn clear_color(&mut self, color: [f32; 4]) {
        let packed = pack_rgba(color);
        self.pixels.fill(packed);
        self.backdrop.fill(packed);
        self.depth.fill(f32::INFINITY);
        self.reset_msaa();
    }

    /// Resets the Z-buffer for a new frame without touching color pixels.
    pub(crate) fn clear_depth(&mut self) {
        self.depth.fill(f32::INFINITY);
        self.reset_msaa();
        // A fresh 3D pass composites over the preserved 2D backdrop.
        self.backdrop.copy_from_slice(&self.pixels);
    }

    fn reset_msaa(&mut self) {
        self.msaa.fill(MsaaPixel::empty());
    }

    /// Returns the nearest sub-sample Z-buffer depth at `(x, y)` (used by headless tests).
    pub fn depth_at(&self, x: u32, y: u32) -> Option<f32> {
        if x >= self.width || y >= self.height {
            return None;
        }
        Some(self.depth[(y * self.width + x) as usize])
    }

    /// Porter-Duff "over" of straight `src` onto straight `dst`, returning packed RGBA8.
    fn over_packed(dst: u32, src: [f32; 4]) -> u32 {
        let sa = src[3].clamp(0.0, 1.0);
        if sa >= 1.0 {
            return pack_rgba(src);
        }
        let dst = unpack_rgba(dst);
        let da = dst[3];
        let ao = sa + da * (1.0 - sa);
        if ao < 0.001 {
            return 0;
        }
        pack_rgba([
            (src[0] * sa + dst[0] * da * (1.0 - sa)) / ao,
            (src[1] * sa + dst[1] * da * (1.0 - sa)) / ao,
            (src[2] * sa + dst[2] * da * (1.0 - sa)) / ao,
            ao,
        ])
    }

    /// Blends a single 2D pixel using Porter-Duff "over" compositing, keeping
    /// the 3D backdrop coherent and dropping MSAA samples at this pixel.
    fn blend_pixel(&mut self, x: u32, y: u32, color: [f32; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        if let Some((x0, y0, x1, y1)) = self.clip
            && (x < x0 || y < y0 || x >= x1 || y >= y1)
        {
            return;
        }
        let idx = (y * self.width + x) as usize;
        if color[3] <= 0.0 {
            return;
        }
        self.backdrop[idx] = Self::over_packed(self.backdrop[idx], color);
        self.pixels[idx] = Self::over_packed(self.pixels[idx], color);
        // A 2D draw over this pixel replaces its current 3D samples; keep the
        // depth values so later 3D draws still respect existing occlusion.
        self.msaa[idx].covered = 0;
        self.msaa[idx].color = [[0.0; 4]; 4];
    }

    /// Composites a straight RGBA color directly onto a pixel (used by SVG).
    /// Assumes clip/bounds were already checked by the caller.
    fn overlay_pixel(&mut self, idx: usize, color: [f32; 4]) {
        if color[3] <= 0.0 {
            return;
        }
        self.backdrop[idx] = Self::over_packed(self.backdrop[idx], color);
        self.pixels[idx] = Self::over_packed(self.pixels[idx], color);
        self.msaa[idx].covered = 0;
        self.msaa[idx].color = [[0.0; 4]; 4];
    }

    /// Resolves the 4x MSAA subsamples within `bbox` into the RGBA8 framebuffer.
    ///
    /// Coverage-weighted Porter-Duff "over" composites the averaged subsample
    /// radiance over the 2D backdrop, so partially covered diagonal edges get
    /// smooth intermediate luma/alpha instead of binary stair steps.
    fn resolve_msaa(&mut self, bbox: (u32, u32, u32, u32)) {
        let (x0, y0, x1, y1) = bbox;
        let cx0 = self.clip.map(|c| c.0).unwrap_or(0).max(x0);
        let cy0 = self.clip.map(|c| c.1).unwrap_or(0).max(y0);
        let cx1 = self.clip.map(|c| c.2).unwrap_or(self.width).min(x1);
        let cy1 = self.clip.map(|c| c.3).unwrap_or(self.height).min(y1);
        for py in cy0..cy1 {
            for px in cx0..cx1 {
                let idx = (py * self.width + px) as usize;
                let sample = &self.msaa[idx];
                if sample.covered == 0 {
                    continue;
                }
                // Average premultiplied contribution of all four subsamples.
                // Uncovered subsamples contribute zero coverage (background).
                let mut r = 0.0f32;
                let mut g = 0.0f32;
                let mut b = 0.0f32;
                let mut a = 0.0f32;
                for k in 0..4 {
                    if sample.covered & (1 << k) == 0 {
                        continue;
                    }
                    let c = sample.color[k];
                    let alpha = c[3].clamp(0.0, 1.0);
                    r += c[0] * alpha;
                    g += c[1] * alpha;
                    b += c[2] * alpha;
                    a += alpha;
                }
                let avg_a = a / 4.0;
                if avg_a <= 0.0 {
                    continue;
                }
                let straight = [r / a, g / a, b / a, avg_a];
                self.pixels[idx] = Self::over_packed(self.backdrop[idx], straight);
            }
        }
    }
}

/// Exact area-weighted RGBA resample (box filter when downscaling, bilinear
/// when upscaling/1:1) with Porter-Duff alpha compositing into `fb`.
fn blit_rgba(fb: &mut Framebuffer, img: &image::RgbaImage, target: Rect, opacity: f32) {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return;
    }
    let (iw_f, ih_f) = (iw as f32, ih as f32);
    let x0 = target.x.max(0.0) as u32;
    let y0 = target.y.max(0.0) as u32;
    let x1 = (target.x + target.width).min(fb.width() as f32) as u32;
    let y1 = (target.y + target.height).min(fb.height() as f32) as u32;
    let sx = iw_f / target.width;
    let sy = ih_f / target.height;

    for py in y0..y1 {
        let (wy, ny) = axis_weights(py as f32 - target.y, sy, ih);
        for px in x0..x1 {
            let (wx, nx) = axis_weights(px as f32 - target.x, sx, iw);
            let mut sum = [0.0_f32; 4];
            let mut alpha_w = 0.0_f32;
            for &(ty, fy) in &wy[..ny] {
                for &(tx, fx) in &wx[..nx] {
                    let w = fx * fy;
                    let c = img.get_pixel(tx, ty).0;
                    let a = c[3] as f32 / 255.0;
                    let wa = w * a;
                    sum[0] += c[0] as f32 / 255.0 * wa;
                    sum[1] += c[1] as f32 / 255.0 * wa;
                    sum[2] += c[2] as f32 / 255.0 * wa;
                    sum[3] += wa;
                    alpha_w += w;
                }
            }
            if alpha_w <= 0.0 {
                continue;
            }
            let alpha = sum[3] / alpha_w;
            let color = if sum[3] > 0.0 {
                [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], alpha]
            } else {
                [0.0; 4]
            };
            fb.blend_pixel(px, py, [color[0], color[1], color[2], color[3] * opacity]);
        }
    }
}

/// Per-axis sample weights `(texel_index, weight)` for one output pixel.
fn axis_weights(offset: f32, scale: f32, size: u32) -> ([(u32, f32); 64], usize) {
    const MAX_TEXELS: usize = 64;
    let mut out = [(0u32, 0.0f32); MAX_TEXELS];
    let size_f = size as f32;
    let n = if scale > 1.0 {
        // Downscale: box-filter all texels covered by the output footprint.
        let p0 = (offset * scale).clamp(0.0, size_f);
        let p1 = ((offset + 1.0) * scale).clamp(0.0, size_f);
        let t0 = p0.floor() as u32;
        let t1 = (p1.ceil() as u32).min(size);
        let mut count = 0usize;
        for t in t0..t1 {
            let w = (p1.min(t as f32 + 1.0) - p0.max(t as f32)).max(0.0);
            if w > 0.0 && count < MAX_TEXELS {
                out[count] = (t, w);
                count += 1;
            }
        }
        count
    } else {
        // Upscale / 1:1: bilinear between two neighboring texels.
        let u = ((offset + 0.5) * scale - 0.5).clamp(0.0, (size - 1) as f32);
        let u0 = u.floor() as u32;
        let u1 = (u0 + 1).min(size - 1);
        let fu = u - u0 as f32;
        out[0] = (u0, 1.0 - fu);
        out[1] = (u1, fu);
        2
    };
    (out, n)
}

/// Software approximation of the GPU `heatmap_palette` (low navy -> cyan -> hot).
fn heatmap_palette(t: f32) -> [f32; 3] {
    let smooth = |x: f32| -> f32 {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let low = [0.0, 0.05, 0.2];
    let mid = [0.10, 0.80, 0.90];
    let high = [1.0, 0.30, 0.60];
    let a = smooth(t * 2.0);
    let b = smooth((t - 0.5) * 2.0);
    let mut out = [0.0; 3];
    for ch in 0..3 {
        out[ch] = (low[ch] + (mid[ch] - low[ch]) * a) * (1.0 - b) + high[ch] * b;
    }
    out
}

fn pack_rgba(c: [f32; 4]) -> u32 {
    let r = (c[0].clamp(0.0, 1.0) * 255.0) as u32;
    let g = (c[1].clamp(0.0, 1.0) * 255.0) as u32;
    let b = (c[2].clamp(0.0, 1.0) * 255.0) as u32;
    let a = (c[3].clamp(0.0, 1.0) * 255.0) as u32;
    r | (g << 8) | (b << 16) | (a << 24)
}

fn unpack_rgba(packed: u32) -> [f32; 4] {
    [
        (packed & 0xFF) as f32 / 255.0,
        ((packed >> 8) & 0xFF) as f32 / 255.0,
        ((packed >> 16) & 0xFF) as f32 / 255.0,
        ((packed >> 24) & 0xFF) as f32 / 255.0,
    ]
}

// --- Software Renderer ---

/// CPU rasterizer implementing the `Renderer` trait.
///
/// All drawing operations write into an internal RGBA8 framebuffer.
/// The framebuffer can be read back via `framebuffer()` or `into_framebuffer()`.
/// 2D affine transform (x' = a*x + c*y + e, y' = b*x + d*y + f).
#[derive(Clone, Copy)]
pub(crate) struct Affine2D {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine2D {
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn compose(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            e: self.a * other.e + self.c * other.f + self.e,
            f: self.b * other.e + self.d * other.f + self.f,
        }
    }

    fn apply(self, x: f32, y: f32) -> (f32, f32) {
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

pub struct SoftwareRenderer {
    fb: Framebuffer,
    start_time: TimeStamp,
    last_frame: TimeStamp,
    /// Phase 2 fix: long-lived text engine, constructed once.
    #[cfg(feature = "text")]
    // Text shaping and rasterization use `cvkg_runic_text::with_shared_engine`
    // so user-registered fonts apply here too.
    /// Memoize cache: tracks (id, data_hash) of the last memoized render.
    /// If the same id+hash is seen again, the render is skipped.
    memoize_cache: Option<(u64, u64)>,
    /// Absolute origin of each pushed VDOM node (nodal translation stack).
    vnode_stack: Vec<(f32, f32)>,
    /// Active clip rectangles in screen coordinates (nested via intersection).
    clip_stack: Vec<Rect>,
    /// Active 2D transforms (translation + scale, composed outermost first).
    transform_stack: Vec<Affine2D>,
    /// Screen-space regions touched since the last `clear()`; coalesces overlaps
    /// so hosts can repaint only changed areas without unbounded region lists.
    dirty_regions: DirtyRegionManager,
    /// Active 3D camera for mesh projection. Defaults to a studio three-quarter view.
    camera_3d: Camera3D,
    /// Composed 3D model transform stack (`push_transform_3d` / `pop_transform_3d`).
    transform_stack_3d: Vec<Mat4>,
    /// Global opacity multiplier stack (`push_opacity` / `pop_opacity`).
    opacity_stack: Vec<f32>,
    /// Decoded RGBA8 images registered via `Renderer::load_image`.
    images: HashMap<String, image::RgbaImage>,
    /// Parsed SVG trees registered via `Renderer::load_svg` (avoid re-parsing per draw).
    svgs: HashMap<String, SvgAsset>,
    /// Numeric RGBA textures registered via `register_texture`.
    textures: Vec<image::RgbaImage>,
    /// Scalar R32F textures uploaded via `upload_data_texture`.
    data_textures: HashMap<String, DataTexture>,
    /// Deterministic animation seek time (seconds).
    animation_time: f32,
    /// SVG names whose a11y metadata has been announced.
    announced_svg_a11y: std::collections::HashSet<String>,
}

fn convert_usvg_path(
    data: &usvg::tiny_skia_path::Path,
    transform: usvg::Transform,
) -> Option<tiny_skia::Path> {
    let mut builder = tiny_skia::PathBuilder::new();
    let p = |pt: usvg::tiny_skia_path::Point, tx: &usvg::Transform| -> (f32, f32) {
        let mut point = pt;
        tx.map_point(&mut point);
        (point.x, point.y)
    };
    for seg in data.segments() {
        match seg {
            usvg::tiny_skia_path::PathSegment::MoveTo(pt) => {
                let (x, y) = p(pt, &transform);
                builder.move_to(x, y);
            }
            usvg::tiny_skia_path::PathSegment::LineTo(pt) => {
                let (x, y) = p(pt, &transform);
                builder.line_to(x, y);
            }
            usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                let (x1, y1) = p(p1, &transform);
                let (x, y) = p(p2, &transform);
                builder.quad_to(x1, y1, x, y);
            }
            usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                let (x1, y1) = p(p1, &transform);
                let (x2, y2) = p(p2, &transform);
                let (x, y) = p(p3, &transform);
                builder.cubic_to(x1, y1, x2, y2, x, y);
            }
            usvg::tiny_skia_path::PathSegment::Close => builder.close(),
        }
    }
    builder.finish()
}

/// Convert usvg gradient stops into tiny-skia stops with fill opacity applied.
fn svg_gradient_stops(stops: &[usvg::Stop], opacity: f32) -> Vec<tiny_skia::GradientStop> {
    stops
        .iter()
        .map(|s| {
            let c = s.color();
            let a = ((s.opacity().get() * opacity).clamp(0.0, 1.0) * 255.0).round() as u8;
            tiny_skia::GradientStop::new(
                s.offset().get(),
                tiny_skia::Color::from_rgba8(c.red, c.green, c.blue, a),
            )
        })
        .collect()
}

fn svg_spread(mode: usvg::SpreadMethod) -> tiny_skia::SpreadMode {
    match mode {
        usvg::SpreadMethod::Pad => tiny_skia::SpreadMode::Pad,
        usvg::SpreadMethod::Reflect => tiny_skia::SpreadMode::Reflect,
        usvg::SpreadMethod::Repeat => tiny_skia::SpreadMode::Repeat,
    }
}

fn map_svg_point(t: usvg::Transform, x: f32, y: f32) -> tiny_skia::Point {
    tiny_skia::Point::from_xy(t.sx * x + t.kx * y + t.tx, t.ky * x + t.sy * y + t.ty)
}

fn svg_linear_shader(
    g: &usvg::LinearGradient,
    composed: usvg::Transform,
    opacity: f32,
) -> Option<tiny_skia::Shader<'static>> {
    let start = map_svg_point(composed, g.x1(), g.y1());
    let end = map_svg_point(composed, g.x2(), g.y2());
    tiny_skia::LinearGradient::new(
        start,
        end,
        svg_gradient_stops(g.stops(), opacity),
        svg_spread(g.spread_method()),
        tiny_skia::Transform::identity(),
    )
}

fn svg_radial_shader(
    g: &usvg::RadialGradient,
    composed: usvg::Transform,
    opacity: f32,
) -> Option<tiny_skia::Shader<'static>> {
    let focal = map_svg_point(composed, g.fx(), g.fy());
    let center = map_svg_point(composed, g.cx(), g.cy());
    let scale = (composed.sx.abs() + composed.sy.abs()) * 0.5;
    let radius = (g.r().get() * scale).max(0.001);
    tiny_skia::RadialGradient::new(
        focal,
        center,
        radius,
        svg_gradient_stops(g.stops(), opacity),
        svg_spread(g.spread_method()),
        tiny_skia::Transform::identity(),
    )
}

fn parse_key_splines_software(s: Option<&str>) -> Vec<[f32; 4]> {
    let Some(s) = s else {
        return Vec::new();
    };
    s.split(';')
        .filter_map(|seg| {
            let nums: Vec<f32> = seg
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|p| !p.is_empty())
                .filter_map(|p| p.parse().ok())
                .collect();
            if nums.len() == 4 {
                Some([nums[0], nums[1], nums[2], nums[3]])
            } else {
                None
            }
        })
        .collect()
}

fn parse_svg_animations_software(data: &[u8]) -> Vec<cvkg_core::svg_animation::SvgAnimation> {
    let Ok(xml) = std::str::from_utf8(data) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(pos) = xml[i..].find("<animate").or_else(|| xml[i..].find("<set ")) {
        let start = i + pos;
        let Some(end_rel) = xml[start..].find('>') else {
            break;
        };
        let end = start + end_rel;
        let tag = &xml[start..=end];
        let is_motion = tag.starts_with("<animateMotion");
        let is_set = tag.starts_with("<set ");
        let attr = |k: &str| -> Option<String> {
            let needle = format!("{k}=\"");
            let p = tag.find(&needle)? + needle.len();
            let rest = &tag[p..];
            let q = rest.find('"')?;
            Some(rest[..q].to_string())
        };
        let target_id = attr("href")
            .or_else(|| attr("xlink:href"))
            .unwrap_or_default()
            .trim_start_matches('#')
            .to_string();
        let target_id = if target_id.is_empty() {
            let before = &xml[..start];
            if let Some(idp) = before.rfind(" id=\"") {
                let rest = &before[idp + 5..];
                rest.find('"')
                    .map(|q| rest[..q].to_string())
                    .unwrap_or_default()
            } else {
                String::new()
            }
        } else {
            target_id
        };
        if !target_id.is_empty() {
            let attribute_name = if is_motion {
                "motion".to_string()
            } else {
                attr("attributeName").unwrap_or_else(|| "transform".to_string())
            };
            let dur_s = attr("dur").unwrap_or_else(|| "1s".to_string());
            let duration = if dur_s.ends_with("ms") {
                dur_s
                    .trim_end_matches("ms")
                    .parse::<f32>()
                    .unwrap_or(1000.0)
                    / 1000.0
            } else if dur_s == "indefinite" {
                f32::INFINITY
            } else {
                dur_s.trim_end_matches('s').parse::<f32>().unwrap_or(1.0)
            };
            let begin_s = attr("begin").unwrap_or_else(|| "0s".to_string());
            let begin = if begin_s.ends_with("ms") {
                begin_s.trim_end_matches("ms").parse::<f32>().unwrap_or(0.0) / 1000.0
            } else {
                begin_s.trim_end_matches('s').parse::<f32>().unwrap_or(0.0)
            };
            let fill_freeze = attr("fill").map(|v| v == "freeze").unwrap_or(false);
            let repeat_count = attr("repeatCount").and_then(|v| {
                if v == "indefinite" {
                    None
                } else {
                    v.parse::<f32>().ok().map(|n| n.floor() as u32)
                }
            });
            let is_numeric = !matches!(
                attribute_name.as_str(),
                "d" | "stop-color" | "fill" | "stroke" | "motion"
            );
            let (keyframe_values, keyframe_strings) = if let Some(values) = attr("values") {
                if is_numeric {
                    (
                        values
                            .split(';')
                            .filter_map(|p| p.trim().parse::<f32>().ok())
                            .collect(),
                        Vec::new(),
                    )
                } else {
                    (
                        Vec::new(),
                        values
                            .split(';')
                            .map(|p| p.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect(),
                    )
                }
            } else if is_set {
                let to_s = attr("to").unwrap_or_default();
                if is_numeric {
                    (vec![to_s.parse::<f32>().unwrap_or(0.0)], Vec::new())
                } else {
                    (Vec::new(), vec![to_s])
                }
            } else {
                let from_s = attr("from");
                let to_s = attr("to");
                if is_numeric {
                    let from = from_s
                        .unwrap_or_else(|| {
                            if attribute_name == "stroke-dashoffset" {
                                "1".into()
                            } else {
                                "0".into()
                            }
                        })
                        .parse::<f32>()
                        .unwrap_or(0.0);
                    let to = to_s
                        .unwrap_or_else(|| match attribute_name.as_str() {
                            "stroke-dashoffset" => "0".into(),
                            "opacity" => "1".into(),
                            _ => "360".into(),
                        })
                        .parse::<f32>()
                        .unwrap_or(0.0);
                    (vec![from, to], Vec::new())
                } else {
                    (
                        Vec::new(),
                        vec![from_s.unwrap_or_default(), to_s.unwrap_or_default()]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect(),
                    )
                }
            };
            let motion_path = if is_motion {
                attr("path")
                    .or_else(|| {
                        attr("href").or_else(|| attr("xlink:href")).and_then(|h| {
                            cvkg_core::svg_animation::parse_mpath_data(
                                xml,
                                h.trim_start_matches('#'),
                            )
                        })
                    })
                    .map(|p| cvkg_core::svg_animation::parse_motion_path_points(&p))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let motion_rotate = if is_motion {
                attr("rotate").unwrap_or_default()
            } else {
                String::new()
            };
            let motion_key_points = if is_motion {
                attr("keyPoints")
                    .map(|s| {
                        s.split(';')
                            .filter_map(|p| p.trim().parse::<f32>().ok())
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let motion_origin = if is_motion {
                attr("origin").unwrap_or_default()
            } else {
                String::new()
            };
            let motion_key_times = if is_motion {
                attr("keyTimes")
                    .map(|s| {
                        s.split(';')
                            .filter_map(|p| p.trim().parse::<f32>().ok())
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            out.push(cvkg_core::svg_animation::SvgAnimation {
                target_id,
                attribute_name,
                keyframe_values,
                keyframe_strings,
                key_times: attr("keyTimes")
                    .map(|s| {
                        s.split(';')
                            .filter_map(|p| p.trim().parse::<f32>().ok())
                            .collect()
                    })
                    .unwrap_or_default(),
                key_splines: parse_key_splines_software(attr("keySplines").as_deref()),
                calc_mode: match attr("calcMode").as_deref() {
                    Some("spline") => cvkg_core::svg_animation::CalcMode::Spline,
                    Some("discrete") => cvkg_core::svg_animation::CalcMode::Discrete,
                    _ => cvkg_core::svg_animation::CalcMode::Linear,
                },
                begin,
                duration,
                repeat_count,
                fill_freeze,
                transform_type: attr("type").unwrap_or_default(),
                vertex_range: 0..0,
                path_length: 0.0,
                motion_path,
                motion_rotate,
                motion_key_points,
                motion_origin,
                motion_key_times,
            });
        }
        i = end + 1;
    }
    out
}
fn render_usvg_node(node: &usvg::Node, fit: usvg::Transform, pixmap: &mut tiny_skia::Pixmap) {
    match node {
        usvg::Node::Group(group) => {
            for child in group.children() {
                render_usvg_node(child, fit, pixmap);
            }
        }
        usvg::Node::Path(path) => {
            let abs = path.abs_transform();
            // abs is usvg (tiny-skia-path 0.12) transform; compose scale/translate fit.
            let composed = usvg::Transform::from_row(
                abs.sx * fit.sx,
                abs.ky * fit.sx,
                abs.kx * fit.sy,
                abs.sy * fit.sy,
                abs.tx * fit.sx + fit.tx,
                abs.ty * fit.sy + fit.ty,
            );
            let Some(ts_path) = convert_usvg_path(path.data(), composed) else {
                return;
            };
            if let Some(fill) = path.fill() {
                let rule = match fill.rule() {
                    usvg::FillRule::NonZero => tiny_skia::FillRule::Winding,
                    usvg::FillRule::EvenOdd => tiny_skia::FillRule::EvenOdd,
                };
                let mut paint_sk = tiny_skia::Paint::default();
                match fill.paint() {
                    usvg::Paint::Color(c) => {
                        paint_sk.set_color(tiny_skia::Color::from_rgba8(
                            c.red,
                            c.green,
                            c.blue,
                            (fill.opacity().get() * 255.0).round() as u8,
                        ));
                    }
                    usvg::Paint::LinearGradient(g) => {
                        if let Some(shader) = svg_linear_shader(g, composed, fill.opacity().get()) {
                            paint_sk.shader = shader;
                        } else {
                            paint_sk.set_color(tiny_skia::Color::TRANSPARENT);
                        }
                    }
                    usvg::Paint::RadialGradient(g) => {
                        if let Some(shader) = svg_radial_shader(g, composed, fill.opacity().get()) {
                            paint_sk.shader = shader;
                        } else {
                            paint_sk.set_color(tiny_skia::Color::TRANSPARENT);
                        }
                    }
                    usvg::Paint::Pattern(_) => {
                        paint_sk.set_color(tiny_skia::Color::TRANSPARENT);
                    }
                }
                paint_sk.anti_alias = true;
                pixmap.fill_path(
                    &ts_path,
                    &paint_sk,
                    rule,
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
            if let Some(stroke) = path.stroke() {
                let paint = match stroke.paint() {
                    usvg::Paint::Color(c) => tiny_skia::Color::from_rgba8(
                        c.red,
                        c.green,
                        c.blue,
                        (stroke.opacity().get() * 255.0).round() as u8,
                    ),
                    _ => tiny_skia::Color::TRANSPARENT,
                };
                let mut paint_sk = tiny_skia::Paint::default();
                paint_sk.set_color(paint);
                paint_sk.anti_alias = true;
                let tiny_stroke = tiny_skia::Stroke {
                    width: stroke.width().get(),
                    miter_limit: stroke.miterlimit().get(),
                    line_cap: match stroke.linecap() {
                        usvg::LineCap::Butt => tiny_skia::LineCap::Butt,
                        usvg::LineCap::Round => tiny_skia::LineCap::Round,
                        usvg::LineCap::Square => tiny_skia::LineCap::Square,
                    },
                    line_join: match stroke.linejoin() {
                        usvg::LineJoin::Miter => tiny_skia::LineJoin::Miter,
                        usvg::LineJoin::MiterClip => tiny_skia::LineJoin::MiterClip,
                        usvg::LineJoin::Round => tiny_skia::LineJoin::Round,
                        usvg::LineJoin::Bevel => tiny_skia::LineJoin::Bevel,
                    },
                    dash: stroke.dasharray().and_then(|arr| {
                        if arr.len() >= 2 && arr.len() % 2 == 0 {
                            tiny_skia::StrokeDash::new(arr.to_vec(), stroke.dashoffset())
                        } else {
                            None
                        }
                    }),
                };
                pixmap.stroke_path(
                    &ts_path,
                    &paint_sk,
                    &tiny_stroke,
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
        }
        _ => {}
    }
}

impl SoftwareRenderer {
    fn draw_sdf_panel_impl(&mut self, panel: &SdfPanel) {
        let offset = self.vnode_stack.last().copied().unwrap_or((0.0, 0.0));
        let clip = self.clip_stack.last().copied();
        self.mark_dirty(Rect::new(
            panel.rect.x + offset.0 - panel.shadow_blur,
            panel.rect.y + offset.1 - panel.shadow_blur,
            panel.rect.width + panel.shadow_blur * 2.0,
            panel.rect.height + panel.shadow_blur * 2.0,
        ));
        pbr3d::rasterize_sdf_panel(&mut self.fb, panel, [offset.0, offset.1], clip);
    }

    fn init_common(width: u32, height: u32) -> (TimeStamp, Camera3D) {
        let now = now();
        let aspect = width as f32 / height.max(1) as f32;
        (now, pbr3d::default_camera(aspect))
    }

    /// Creates a software renderer with the given framebuffer dimensions.
    pub fn new(width: u32, height: u32) -> Self {
        let (now, camera_3d) = Self::init_common(width, height);
        Self {
            fb: Framebuffer::new(width, height),
            start_time: now,
            last_frame: now,
            #[cfg(feature = "text")]
            memoize_cache: None,
            vnode_stack: Vec::new(),
            clip_stack: Vec::new(),
            transform_stack: Vec::new(),
            dirty_regions: DirtyRegionManager::new(),
            camera_3d,
            transform_stack_3d: Vec::new(),
            opacity_stack: Vec::new(),
            images: HashMap::new(),
            svgs: HashMap::new(),
            textures: Vec::new(),
            data_textures: HashMap::new(),
            animation_time: 0.0,
            announced_svg_a11y: std::collections::HashSet::new(),
        }
    }

    /// Creates a software renderer with a solid background color.
    pub fn with_color(width: u32, height: u32, color: [f32; 4]) -> Self {
        let (now, camera_3d) = Self::init_common(width, height);
        Self {
            fb: Framebuffer::with_color(width, height, color),
            start_time: now,
            last_frame: now,
            #[cfg(feature = "text")]
            memoize_cache: None,
            vnode_stack: Vec::new(),
            clip_stack: Vec::new(),
            transform_stack: Vec::new(),
            dirty_regions: DirtyRegionManager::new(),
            camera_3d,
            transform_stack_3d: Vec::new(),
            opacity_stack: Vec::new(),
            images: HashMap::new(),
            svgs: HashMap::new(),
            textures: Vec::new(),
            data_textures: HashMap::new(),
            animation_time: 0.0,
            announced_svg_a11y: std::collections::HashSet::new(),
        }
    }

    /// Set deterministic animation time for SVG evaluation.
    pub fn set_animation_time(&mut self, secs: f32) {
        self.animation_time = secs;
    }
    /// Fixed-step clock for deterministic frame advancement.
    pub fn fixed_step_clock(&self) -> cvkg_core::timing::FixedStepClock {
        cvkg_core::timing::FixedStepClock::new(1.0 / 60.0)
    }

    /// Dispose cached SVG assets.
    pub fn clear_svg_assets(&mut self) {
        self.svgs.clear();
        self.announced_svg_a11y.clear();
    }
    /// Dispose cached image assets.
    pub fn clear_image_assets(&mut self) {
        self.images.clear();
    }
    /// Dispose all cached assets/textures.
    pub fn clear_assets(&mut self) {
        self.svgs.clear();
        self.images.clear();
        self.textures.clear();
        self.data_textures.clear();
    }

    /// Return SVG `<title>`/`<desc>` metadata for a loaded asset.
    pub fn svg_metadata(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        self.svgs
            .get(name)
            .map(|a| (a.title.clone(), a.desc.clone()))
    }

    /// Clears both color and Z-buffer for a new frame.
    pub fn clear(&mut self) {
        self.fb.clear();
        self.last_frame = now();
    }

    /// Clears color to `color` and resets the Z-buffer for a new frame.
    pub fn clear_color(&mut self, color: [f32; 4]) {
        self.fb.clear_color(color);
        self.last_frame = now();
    }

    /// Resets only the Z-buffer (e.g. when starting a fresh 3D pass over a
    /// preserved 2D backdrop).
    pub fn clear_depth(&mut self) {
        self.fb.clear_depth();
    }

    /// True when an image with `name` has been registered via `Renderer::load_image`.
    pub fn has_image(&self, name: &str) -> bool {
        self.images.contains_key(name)
    }

    /// Decode `bytes` as an image and register it for `Renderer::draw_texture`.
    ///
    /// Returns the numeric texture id to pass to `draw_texture`, or `None` if
    /// decoding failed.
    pub fn register_texture(&mut self, bytes: &[u8]) -> Option<u32> {
        let img = image::load_from_memory(bytes).ok()?.to_rgba8();
        let id = self.textures.len() as u32;
        self.textures.push(img);
        Some(id)
    }

    /// Register raw RGBA8 pixels for `Renderer::draw_texture`.
    ///
    /// Returns `None` when `rgba.len() != width * height * 4`.
    pub fn register_rgba(&mut self, width: u32, height: u32, rgba: &[u8]) -> Option<u32> {
        let expected = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if rgba.len() != expected {
            return None;
        }
        let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
        let id = self.textures.len() as u32;
        self.textures.push(img);
        Some(id)
    }

    /// True when a numeric texture with `id` has been registered.
    pub fn has_texture(&self, id: u32) -> bool {
        (id as usize) < self.textures.len()
    }

    /// Returns the coalesced screen-space regions modified by draw calls and
    /// clip pushes since construction or the last `dirty_regions_mut().clear()`.
    pub fn dirty_regions(&self) -> &DirtyRegionManager {
        &self.dirty_regions
    }

    /// Mutable access so hosts can clear dirty regions after presenting a frame.
    pub fn dirty_regions_mut(&mut self) -> &mut DirtyRegionManager {
        &mut self.dirty_regions
    }

    /// Record a screen-space rect as dirty, clamped to the current clip and framebuffer.
    fn mark_dirty(&mut self, rect: Rect) {
        let clip = self.current_clip_rect();
        let x0 = rect.x.max(clip.x).max(0.0);
        let y0 = rect.y.max(clip.y).max(0.0);
        let x1 = (rect.x + rect.width)
            .min(clip.x + clip.width)
            .min(self.fb.width() as f32);
        let y1 = (rect.y + rect.height)
            .min(clip.y + clip.height)
            .min(self.fb.height() as f32);
        if x1 > x0 && y1 > y0 {
            self.dirty_regions
                .mark_dirty(Rect::new(x0, y0, x1 - x0, y1 - y0));
        }
    }

    /// Returns a reference to the internal framebuffer.
    pub fn framebuffer(&self) -> &Framebuffer {
        &self.fb
    }

    /// Returns the framebuffer mutably, for hosts that composite into it.
    pub fn framebuffer_mut(&mut self) -> &mut Framebuffer {
        &mut self.fb
    }

    /// Returns the width of the framebuffer.
    pub fn width(&self) -> u32 {
        self.fb.width()
    }

    /// Returns the height of the framebuffer.
    pub fn height(&self) -> u32 {
        self.fb.height()
    }

    /// The absolute translation of the innermost pushed VDOM node.
    fn translation(&self) -> (f32, f32) {
        self.vnode_stack.last().copied().unwrap_or((0.0, 0.0))
    }

    fn current_affine(&self) -> Affine2D {
        self.transform_stack
            .last()
            .copied()
            .unwrap_or(Affine2D::IDENTITY)
    }

    /// Map a local point through vnode translation and the active transform.
    fn transform_point(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = self.translation();
        self.current_affine().apply(x + dx, y + dy)
    }

    fn apply_fb_clip(&mut self) {
        let clip = self.clip_stack.last().copied().map(|r| {
            (
                r.x.max(0.0).floor() as u32,
                r.y.max(0.0).floor() as u32,
                (r.x + r.width).max(0.0).ceil() as u32,
                (r.y + r.height).max(0.0).ceil() as u32,
            )
        });
        self.fb.set_clip(clip);
    }

    /// Translate + transform a rect by the current VDOM translation and 2D affine.
    fn offset_rect(&self, rect: Rect) -> Rect {
        let affine = self.current_affine();
        let (dx, dy) = self.translation();
        let (x0, y0) = affine.apply(rect.x + dx, rect.y + dy);
        let (x1, y1) = affine.apply(rect.x + dx + rect.width, rect.y + dy + rect.height);
        Rect {
            x: x0.min(x1),
            y: y0.min(y1),
            width: (x1 - x0).abs(),
            height: (y1 - y0).abs(),
        }
    }

    fn fill_rect_internal(&mut self, rect: Rect, color: [f32; 4]) {
        // Clamp coordinates to valid range before casting to avoid UB
        let x0 = (rect.x.max(0.0) as u32).min(self.fb.width());
        let y0 = (rect.y.max(0.0) as u32).min(self.fb.height());
        let x1 = ((rect.x + rect.width).max(0.0) as u32).min(self.fb.width());
        let y1 = ((rect.y + rect.height).max(0.0) as u32).min(self.fb.height());
        for y in y0..y1 {
            for x in x0..x1 {
                self.fb.blend_pixel(x, y, color);
            }
        }
    }

    fn fill_rounded_rect_internal(&mut self, rect: Rect, radius: f32, color: [f32; 4]) {
        let r = radius.min(rect.width * 0.5).min(rect.height * 0.5);
        let x0 = rect.x.max(0.0) as u32;
        let y0 = rect.y.max(0.0) as u32;
        let x1 = (rect.x + rect.width).min(self.fb.width() as f32) as u32;
        let y1 = (rect.y + rect.height).min(self.fb.height() as f32) as u32;

        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let hw = rect.width * 0.5 - r;
        let hh = rect.height * 0.5 - r;

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                // Signed distance to a rounded box: distance to the inner box,
                // clamped, plus the radius. Negative means inside.
                let qx = (fx - cx).abs() - hw;
                let qy = (fy - cy).abs() - hh;
                let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
                let d = outside + qx.max(qy).min(0.0) - r;
                if d <= 0.0 {
                    let alpha = if d > -1.0 {
                        (1.0 + d).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let mut c = color;
                    c[3] *= alpha;
                    self.fb.blend_pixel(px, py, c);
                }
            }
        }
    }

    /// Rasterize a 3D mesh with full PBR shading and per-frame Z-buffer.
    fn rasterize_mesh(&mut self, mesh: &Mesh, material: &Material3D, model: Mat4) {
        if mesh.vertices.is_empty() || mesh.indices.len() < 3 {
            return;
        }
        let view_proj = self.camera_3d.projection_matrix() * self.camera_3d.view_matrix();
        let Some(verts) = pbr3d::prepare_vertices(mesh, model, view_proj, material) else {
            return;
        };
        let surface = PbrSurface::from_material(material);
        let view_pos = self.camera_3d.position;
        let width = self.fb.width();
        let height = self.fb.height();

        // Determine outward winding from signed volume so closed meshes can be
        // backface-culled regardless of whether the source used CCW or CW winding.
        // Open surfaces (volume ~ 0) are shaded two-sided instead.
        let winding = mesh_signed_winding(mesh);

        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;
        let mut touched = false;

        for chunk in mesh.indices.as_chunks::<3>().0 {
            let (i0, i1, i2) = (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
            if i0 >= verts.len() || i1 >= verts.len() || i2 >= verts.len() {
                continue;
            }
            let tri = [verts[i0].clone(), verts[i1].clone(), verts[i2].clone()];

            // Backface cull using the geometric face normal, oriented by the
            // mesh's dominant winding. Zero-volume meshes are not culled.
            if let Some(sign) = winding {
                let p0 = tri[0].world_pos;
                let face_n = (tri[1].world_pos - p0).cross(tri[2].world_pos - p0);
                let centroid = (p0 + tri[1].world_pos + tri[2].world_pos) / 3.0;
                let to_eye = view_pos - centroid;
                if face_n.dot(to_eye) * sign < 0.0 {
                    continue;
                }
            }

            for clipped in pbr3d::clip_near(&tri) {
                let Some(s0) = to_screen(&clipped.v[0], width, height) else {
                    continue;
                };
                let Some(s1) = to_screen(&clipped.v[1], width, height) else {
                    continue;
                };
                let Some(s2) = to_screen(&clipped.v[2], width, height) else {
                    continue;
                };
                let area = edge(s0.x, s0.y, s1.x, s1.y, s2.x, s2.y);
                if !area.is_finite() || area.abs() < 1e-5 {
                    continue;
                }
                min_x = min_x.min(s0.x.min(s1.x).min(s2.x));
                min_y = min_y.min(s0.y.min(s1.y).min(s2.y));
                max_x = max_x.max(s0.x.max(s1.x).max(s2.x));
                max_y = max_y.max(s0.y.max(s1.y).max(s2.y));
                touched = true;

                self.rasterize_triangle(&clipped.v, [s0, s1, s2], area, view_pos, &surface);
            }
        }

        if touched && min_x.is_finite() && max_x.is_finite() {
            let bbox = (
                min_x.max(0.0).floor() as u32,
                min_y.max(0.0).floor() as u32,
                (max_x.ceil() as u32).min(width),
                (max_y.ceil() as u32).min(height),
            );
            self.fb.resolve_msaa(bbox);
            self.mark_dirty(Rect::new(
                min_x.max(0.0),
                min_y.max(0.0),
                (max_x - min_x).max(0.0),
                (max_y - min_y).max(0.0),
            ));
        }
    }

    /// Rasterize one clipped triangle with 4x MSAA (2x2 sub-sample grid) and
    /// perspective-correct barycentric interpolation of depth, world position,
    /// normal, tangent, and UV. Each sub-sample has its own Z-buffer slot.
    fn rasterize_triangle(
        &mut self,
        verts: &[pbr3d::Vertex3D; 3],
        screen: [ScreenVertex; 3],
        area: f32,
        view_pos: Vec3,
        surface: &PbrSurface,
    ) {
        let width = self.fb.width();
        let height = self.fb.height();
        let clip_x0 = self.fb.clip.map(|c| c.0).unwrap_or(0);
        let clip_y0 = self.fb.clip.map(|c| c.1).unwrap_or(0);
        let clip_x1 = self.fb.clip.map(|c| c.2).unwrap_or(width);
        let clip_y1 = self.fb.clip.map(|c| c.3).unwrap_or(height);

        let bb_x0 = screen[0]
            .x
            .min(screen[1].x)
            .min(screen[2].x)
            .max(clip_x0 as f32)
            .floor()
            .max(0.0) as u32;
        let bb_y0 = screen[0]
            .y
            .min(screen[1].y)
            .min(screen[2].y)
            .max(clip_y0 as f32)
            .floor()
            .max(0.0) as u32;
        let bb_x1 = screen[0]
            .x
            .max(screen[1].x)
            .max(screen[2].x)
            .min(clip_x1 as f32)
            .min(width as f32)
            .ceil()
            .max(0.0) as u32;
        let bb_y1 = screen[0]
            .y
            .max(screen[1].y)
            .max(screen[2].y)
            .min(clip_y1 as f32)
            .min(height as f32)
            .ceil()
            .max(0.0) as u32;

        if bb_x0 >= bb_x1 || bb_y0 >= bb_y1 {
            return;
        }
        let inv_area = 1.0 / area;
        let [s0, s1, s2] = screen;
        let iw = [s0.inv_w, s1.inv_w, s2.inv_w];
        let global_opacity = self
            .opacity_stack
            .last()
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);

        for py in bb_y0..bb_y1 {
            for px in bb_x0..bb_x1 {
                let idx = (py * width + px) as usize;
                for (k, &(ox, oy)) in MSAA_OFFSETS.iter().enumerate() {
                    let cx = px as f32 + ox;
                    let cy = py as f32 + oy;
                    let w0 = edge(s1.x, s1.y, s2.x, s2.y, cx, cy) * inv_area;
                    let w1 = edge(s2.x, s2.y, s0.x, s0.y, cx, cy) * inv_area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-5 || w1 < -1e-5 || w2 < -1e-5 {
                        continue;
                    }
                    let b0 = w0 * iw[0];
                    let b1 = w1 * iw[1];
                    let b2 = w2 * iw[2];
                    let sum = b0 + b1 + b2;
                    if !sum.is_finite() || sum <= 1e-12 {
                        continue;
                    }
                    let z = (b0 * s0.z + b1 * s1.z + b2 * s2.z) / sum;
                    if !z.is_finite() || z < -1.0 || z > 1.0 {
                        continue;
                    }
                    if z >= self.fb.msaa[idx].depth[k] {
                        continue;
                    }

                    let world_pos = (verts[0].world_pos * b0
                        + verts[1].world_pos * b1
                        + verts[2].world_pos * b2)
                        / sum;
                    let normal = (verts[0].world_normal * b0
                        + verts[1].world_normal * b1
                        + verts[2].world_normal * b2)
                        / sum;
                    let tangent =
                        (verts[0].tangent * b0 + verts[1].tangent * b1 + verts[2].tangent * b2)
                            / sum;
                    let uv = (verts[0].uv * b0 + verts[1].uv * b1 + verts[2].uv * b2) / sum;

                    let mut rgba =
                        shade_fragment(world_pos, normal, tangent, uv, view_pos, surface);
                    rgba[3] *= global_opacity;
                    if rgba[3] <= 0.0 {
                        continue;
                    }
                    self.fb.msaa[idx].color[k] = rgba;
                    self.fb.msaa[idx].depth[k] = z;
                    self.fb.msaa[idx].covered |= 1 << k;
                    if z < self.fb.depth[idx] {
                        self.fb.depth[idx] = z;
                    }
                }
            }
        }
    }
}

/// Returns `Some(+1)` for outward CCW winding, `Some(-1)` for outward CW
/// winding, or `None` for open / degenerate meshes that should not be culled.
fn mesh_signed_winding(mesh: &Mesh) -> Option<f32> {
    let mut volume6 = 0.0f32;
    for chunk in mesh.indices.as_chunks::<3>().0 {
        let (i0, i1, i2) = (chunk[0] as usize, chunk[1] as usize, chunk[2] as usize);
        if i0 >= mesh.vertices.len() || i1 >= mesh.vertices.len() || i2 >= mesh.vertices.len() {
            continue;
        }
        let p0 = Vec3::from(mesh.vertices[i0]);
        let p1 = Vec3::from(mesh.vertices[i1]);
        let p2 = Vec3::from(mesh.vertices[i2]);
        volume6 += p0.dot(p1.cross(p2));
        if !volume6.is_finite() {
            return None;
        }
    }
    if volume6.abs() < 1e-6 {
        None
    } else if volume6 > 0.0 {
        Some(1.0)
    } else {
        Some(-1.0)
    }
}

impl ElapsedTime for SoftwareRenderer {
    fn elapsed_time(&self) -> f32 {
        #[cfg(target_arch = "wasm32")]
        {
            (now() - self.start_time) as f32
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.start_time.elapsed().as_secs_f32()
        }
    }

    fn delta_time(&self) -> f32 {
        #[cfg(target_arch = "wasm32")]
        {
            (now() - self.last_frame) as f32
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.last_frame.elapsed().as_secs_f32()
        }
    }
}

impl cvkg_core::RendererErrorHandler for SoftwareRenderer {}

impl Renderer for SoftwareRenderer {
    fn push_vnode(&mut self, rect: Rect, _name: &'static str) {
        let (dx, dy) = self.translation();
        self.vnode_stack.push((dx + rect.x, dy + rect.y));
    }

    fn push_vnode_with_companions_untranslated(
        &mut self,
        _rect: Rect,
        _name: &'static str,
        _companions: Vec<Box<dyn cvkg_core::Companion>>,
    ) {
        let (dx, dy) = self.translation();
        self.vnode_stack.push((dx, dy));
    }

    fn pop_vnode(&mut self) {
        self.vnode_stack.pop();
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        let screen = self.offset_rect(rect);
        let previous = self.clip_stack.last().copied().unwrap_or(Rect {
            x: 0.0,
            y: 0.0,
            width: self.fb.width() as f32,
            height: self.fb.height() as f32,
        });
        let x0 = previous.x.max(screen.x).max(0.0);
        let y0 = previous.y.max(screen.y).max(0.0);
        let x1 = (previous.x + previous.width)
            .min(screen.x + screen.width)
            .min(self.fb.width() as f32);
        let y1 = (previous.y + previous.height)
            .min(screen.y + screen.height)
            .min(self.fb.height() as f32);
        let clipped = Rect {
            x: x0,
            y: y0,
            width: (x1 - x0).max(0.0),
            height: (y1 - y0).max(0.0),
        };
        self.clip_stack.push(clipped);
        self.apply_fb_clip();
        if clipped.width > 0.0 && clipped.height > 0.0 {
            self.dirty_regions.mark_dirty(clipped);
        }
    }

    fn pop_clip_rect(&mut self) {
        self.clip_stack.pop();
        self.apply_fb_clip();
    }

    fn current_clip_rect(&self) -> Rect {
        self.clip_stack.last().copied().unwrap_or(Rect {
            x: 0.0,
            y: 0.0,
            width: self.fb.width() as f32,
            height: self.fb.height() as f32,
        })
    }

    fn push_transform(&mut self, translation: [f32; 2], scale: [f32; 2], rotation: f32) {
        let (sin, cos) = rotation.sin_cos();
        let local = Affine2D {
            a: scale[0] * cos,
            b: scale[0] * sin,
            c: -scale[1] * sin,
            d: scale[1] * cos,
            e: translation[0],
            f: translation[1],
        };
        let composed = self.current_affine().compose(local);
        self.transform_stack.push(composed);
    }

    fn push_affine(&mut self, transform: [f32; 6]) {
        // [m11, m12, m21, m22, tx, ty] -> a, b, c, d, e, f
        let local = Affine2D {
            a: transform[0],
            b: transform[1],
            c: transform[2],
            d: transform[3],
            e: transform[4],
            f: transform[5],
        };
        let composed = self.current_affine().compose(local);
        self.transform_stack.push(composed);
    }

    fn pop_transform(&mut self) {
        self.transform_stack.pop();
    }

    fn push_opacity(&mut self, opacity: f32) {
        let parent = self.opacity_stack.last().copied().unwrap_or(1.0);
        self.opacity_stack.push(parent * opacity.clamp(0.0, 1.0));
    }

    fn pop_opacity(&mut self) {
        self.opacity_stack.pop();
    }

    fn fill_rect(&mut self, rect: Rect, color: [f32; 4]) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        self.fill_rect_internal(rect, color);
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4]) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        self.fill_rounded_rect_internal(rect, radius, color);
    }

    fn fill_ellipse(&mut self, rect: Rect, color: [f32; 4]) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let rx = rect.width * 0.5;
        let ry = rect.height * 0.5;
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }

        let x0 = (cx - rx).max(0.0) as u32;
        let y0 = (cy - ry).max(0.0) as u32;
        let x1 = (cx + rx).min(self.fb.width() as f32) as u32;
        let y1 = (cy + ry).min(self.fb.height() as f32) as u32;

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let dx = (fx - cx) / rx;
                let dy = (fy - cy) / ry;
                let dist = dx * dx + dy * dy;
                if dist <= 1.0 {
                    let alpha = if dist > 0.75 {
                        ((1.0 - dist) * 4.0).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let mut c = color;
                    c[3] *= alpha;
                    self.fb.blend_pixel(px, py, c);
                }
            }
        }
    }

    fn fill_glass_rect(&mut self, rect: Rect, radius: f32, blur_radius: f32) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        // No GPU blur -- degrade to semi-transparent solid with slight alpha boost
        let alpha = (0.3 + blur_radius * 0.01).min(0.8);
        let tint = [1.0, 1.0, 1.0, alpha];
        self.fill_rounded_rect_internal(rect, radius, tint);
    }

    fn fill_glass_rect_with_intensity(
        &mut self,
        rect: Rect,
        radius: f32,
        blur_radius: f32,
        glass_intensity: f32,
    ) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        let alpha = (0.3 + blur_radius * 0.01 * glass_intensity).min(0.8) * glass_intensity;
        let tint = [1.0, 1.0, 1.0, alpha];
        self.fill_rounded_rect_internal(rect, radius, tint);
    }

    fn stroke_rect(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        let sw = stroke_width.max(0.5);
        // Top
        self.fill_rect_internal(
            Rect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: sw,
            },
            color,
        );
        // Bottom
        self.fill_rect_internal(
            Rect {
                x: rect.x,
                y: rect.y + rect.height - sw,
                width: rect.width,
                height: sw,
            },
            color,
        );
        // Left
        self.fill_rect_internal(
            Rect {
                x: rect.x,
                y: rect.y,
                width: sw,
                height: rect.height,
            },
            color,
        );
        // Right
        self.fill_rect_internal(
            Rect {
                x: rect.x + rect.width - sw,
                y: rect.y,
                width: sw,
                height: rect.height,
            },
            color,
        );
    }

    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4], stroke_width: f32) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        let r = radius.min(rect.width * 0.5).min(rect.height * 0.5);
        let sw = stroke_width.max(0.5);
        let x0 = rect.x.max(0.0) as u32;
        let y0 = rect.y.max(0.0) as u32;
        let x1 = (rect.x + rect.width).min(self.fb.width() as f32).ceil() as u32;
        let y1 = (rect.y + rect.height).min(self.fb.height() as f32).ceil() as u32;
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let hw = (rect.width * 0.5 - r).max(0.0);
        let hh = (rect.height * 0.5 - r).max(0.0);

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                // Signed distance to the rounded box (negative inside).
                let qx = (fx - cx).abs() - hw;
                let qy = (fy - cy).abs() - hh;
                let outside = (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt();
                let d = outside + qx.max(qy).min(0.0) - r;
                // Stroke sits inside the shape edge: [-sw, 0].
                if d <= 0.5 && d >= -sw - 0.5 {
                    let inner = (d + sw).clamp(0.0, 1.0);
                    let outer = (0.5 - d).clamp(0.0, 1.0);
                    let alpha = inner.min(outer);
                    if alpha > 0.0 {
                        let mut c = color;
                        c[3] *= alpha;
                        self.fb.blend_pixel(px, py, c);
                    }
                }
            }
        }
    }

    fn stroke_ellipse(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let rx = rect.width * 0.5;
        let ry = rect.height * 0.5;
        let sw = stroke_width.max(0.5);

        if rx <= 0.0 || ry <= 0.0 {
            return;
        }

        let x0 = (cx - rx).max(0.0) as u32;
        let y0 = (cy - ry).max(0.0) as u32;
        let x1 = (cx + rx).min(self.fb.width() as f32) as u32;
        let y1 = (cy + ry).min(self.fb.height() as f32) as u32;

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                let dx = (fx - cx) / rx;
                let dy = (fy - cy) / ry;
                let edge = (dx * dx + dy * dy).sqrt();
                let band = sw / rx.max(ry);
                let inner = 1.0 - band;
                // Coverage fades over one band width at both edges.
                let outer_coverage = ((1.0 - edge) / band + 0.5).clamp(0.0, 1.0);
                let inner_coverage = ((edge - inner) / band + 0.5).clamp(0.0, 1.0);
                let coverage = outer_coverage.min(inner_coverage);
                if coverage > 0.0 {
                    let mut c = color;
                    c[3] *= coverage;
                    self.fb.blend_pixel(px, py, c);
                }
            }
        }
    }

    fn draw_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [f32; 4],
        stroke_width: f32,
    ) {
        let (nx1, ny1) = self.transform_point(x1, y1);
        let (nx2, ny2) = self.transform_point(x2, y2);
        let (x1, y1, x2, y2) = (nx1, ny1, nx2, ny2);
        self.mark_dirty(Rect::new(
            x1.min(x2) - stroke_width,
            y1.min(y2) - stroke_width,
            (x2 - x1).abs() + stroke_width * 2.0,
            (y2 - y1).abs() + stroke_width * 2.0,
        ));
        // Analytic coverage from distance to the line segment: smooth 1px
        // falloff eliminates stair-stepping on diagonal lines (>30 deg).
        let half_w = (stroke_width * 0.5).max(0.5);
        let min_x = (x1.min(x2) - half_w - 1.0).max(0.0) as u32;
        let min_y = (y1.min(y2) - half_w - 1.0).max(0.0) as u32;
        let max_x = ((x1.max(x2) + half_w + 1.0).min(self.fb.width() as f32)).max(0.0) as u32;
        let max_y = ((y1.max(y2) + half_w + 1.0).min(self.fb.height() as f32)).max(0.0) as u32;
        let vx = x2 - x1;
        let vy = y2 - y1;
        let len_sq = vx * vx + vy * vy;

        for py in min_y..max_y {
            let fy = py as f32 + 0.5;
            for px in min_x..max_x {
                let fx = px as f32 + 0.5;
                let t = if len_sq > 1e-8 {
                    (((fx - x1) * vx + (fy - y1) * vy) / len_sq).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let cx = x1 + vx * t;
                let cy = y1 + vy * t;
                let dist = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
                let coverage = ((half_w + 0.5 - dist) / 1.0).clamp(0.0, 1.0);
                if coverage > 0.0 {
                    let mut c = color;
                    c[3] *= coverage;
                    self.fb.blend_pixel(px, py, c);
                }
            }
        }
    }

    fn draw_focus_ring(
        &mut self,
        rect: Rect,
        radius: f32,
        offset: f32,
        width: f32,
        color: [f32; 4],
    ) {
        let rect = self.offset_rect(rect);
        let ring_rect = Rect {
            x: rect.x - offset,
            y: rect.y - offset,
            width: rect.width + 2.0 * offset,
            height: rect.height + 2.0 * offset,
        };
        self.stroke_rounded_rect(ring_rect, radius + offset, color, width);
    }

    fn draw_sdf_panel(&mut self, panel: &SdfPanel) {
        self.draw_sdf_panel_impl(panel);
    }

    fn apply_selective_bloom(&mut self, threshold: f32, radius: u32, strength: f32) {
        self.fb.apply_selective_bloom(threshold, radius, strength);
    }

    fn draw_volumetric_core(
        &mut self,
        center: [f32; 2],
        radius: f32,
        core_color: [f32; 4],
        rim_color: [f32; 4],
        density: f32,
    ) {
        let offset = self.vnode_stack.last().copied().unwrap_or((0.0, 0.0));
        let clip = self.clip_stack.last().copied();
        let clip = clip.map(|c| {
            (
                c.x.max(0.0) as u32,
                c.y.max(0.0) as u32,
                (c.x + c.width).max(0.0) as u32,
                (c.y + c.height).max(0.0) as u32,
            )
        });
        if let Some(c) = clip {
            self.fb.clip = Some(c);
        }
        pbr3d::rasterize_volumetric_core(
            &mut self.fb,
            center,
            radius,
            core_color,
            rim_color,
            density,
            [offset.0, offset.1],
            1.0,
        );
        self.fb.clip = None;
    }

    fn draw_volumetric_ribbon(
        &mut self,
        rect: [f32; 4],
        amplitude: f32,
        frequency: f32,
        phase: f32,
        core_color: [f32; 3],
        glow_color: [f32; 3],
        intensity: f32,
    ) {
        let offset = self.vnode_stack.last().copied().unwrap_or((0.0, 0.0));
        pbr3d::rasterize_volumetric_ribbon(
            &mut self.fb,
            rect,
            amplitude,
            frequency,
            phase,
            core_color,
            glow_color,
            intensity,
            [offset.0, offset.1],
            1.0,
        );
    }

    fn draw_linear_gradient(
        &mut self,
        rect: Rect,
        start_color: [f32; 4],
        end_color: [f32; 4],
        angle: f32,
    ) {
        let rect = self.offset_rect(rect);
        self.mark_dirty(rect);
        // Angle 0 = left-to-right; PI/2 = top-to-bottom. Project each pixel onto
        // the gradient direction and normalize into [0, 1].
        let (dx, dy) = (angle.cos(), angle.sin());
        let h = rect.height.max(1.0);
        let w = rect.width.max(1.0);
        let span = (w * dx.abs() + h * dy.abs()).max(1.0);
        let x0 = rect.x.max(0.0) as u32;
        let x1 = (rect.x + rect.width).min(self.fb.width() as f32) as u32;
        let y0 = rect.y.max(0.0) as u32;
        let y1 = (rect.y + rect.height).min(self.fb.height() as f32) as u32;

        for py in y0..y1 {
            for px in x0..x1 {
                let u = (px as f32 + 0.5 - rect.x) * dx + (py as f32 + 0.5 - rect.y) * dy;
                let t = (u / span).clamp(0.0, 1.0);
                let color = [
                    start_color[0] + (end_color[0] - start_color[0]) * t,
                    start_color[1] + (end_color[1] - start_color[1]) * t,
                    start_color[2] + (end_color[2] - start_color[2]) * t,
                    start_color[3] + (end_color[3] - start_color[3]) * t,
                ];
                self.fb.blend_pixel(px, py, color);
            }
        }
    }

    // ==========================================
    // P1-8: SoftwareRenderer missing core methods
    // ==========================================
    // The SoftwareRenderer only implements basic shapes, text,
    // and linear gradients. The following methods are NOT
    // implemented in software and would be silent no-ops if
    // inherited from the default trait impls. We override them
    // with explicit stubs that log a warning so callers know
    // the operation is unsupported on this backend.

    /// Software fallback for frosted glass (`bifrost`): renders a translucent
    /// tinted rounded rectangle with a subtle rim stroke instead of a silent no-op.
    fn bifrost(&mut self, rect: Rect, corner_radius: f32, _refraction: f32, opacity: f32) {
        let a = if opacity.is_finite() {
            opacity.clamp(0.0, 1.0)
        } else {
            0.4
        };
        self.fill_rounded_rect(rect, corner_radius, [0.12, 0.16, 0.24, a * 0.65]);
        self.stroke_rounded_rect(
            rect,
            corner_radius,
            [0.0, 0.9, 0.85, (a * 0.85).min(1.0)],
            1.5,
        );
    }

    /// Software radial gradient rendered pixel-by-pixel inside `rect`.
    fn draw_radial_gradient(
        &mut self,
        rect: Rect,
        inner_color: [f32; 4],
        outer_color: [f32; 4],
    ) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;
        let rx = (rect.width * 0.5).max(1.0);
        let ry = (rect.height * 0.5).max(1.0);
        let x0 = (rect.x.floor() as i32).max(0) as u32;
        let y0 = (rect.y.floor() as i32).max(0) as u32;
        let x1 = ((rect.x + rect.width).ceil() as i32).clamp(0, self.fb.width as i32) as u32;
        let y1 = ((rect.y + rect.height).ceil() as i32).clamp(0, self.fb.height as i32) as u32;
        for py in y0..y1 {
            let dy = (py as f32 + 0.5 - cy) / ry;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5 - cx) / rx;
                let t = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0);
                let c = [
                    inner_color[0] + (outer_color[0] - inner_color[0]) * t,
                    inner_color[1] + (outer_color[1] - inner_color[1]) * t,
                    inner_color[2] + (outer_color[2] - inner_color[2]) * t,
                    inner_color[3] + (outer_color[3] - inner_color[3]) * t,
                ];
                self.fb.blend_pixel(px, py, c);
            }
        }
    }

    /// Software drop shadow approximation using concentric translucent rounded rects.
    fn draw_drop_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        color: [f32; 4],
        blur: f32,
        spread: f32,
    ) {
        let blur = if blur.is_finite() { blur.max(0.0) } else { 0.0 };
        let spread = if spread.is_finite() { spread } else { 0.0 };
        let steps = 4usize;
        for i in 0..steps {
            let frac = (i as f32 + 1.0) / steps as f32;
            let grow = spread + blur * frac;
            let alpha = color[3] * (1.0 - frac * 0.75) / steps as f32;
            if alpha <= 0.001 {
                continue;
            }
            let r = Rect {
                x: rect.x - grow,
                y: rect.y - grow,
                width: (rect.width + grow * 2.0).max(0.0),
                height: (rect.height + grow * 2.0).max(0.0),
            };
            self.fill_rounded_rect(r, (radius + grow).max(0.0), [color[0], color[1], color[2], alpha]);
        }
    }

    /// Software polygon outline via `draw_line` between consecutive vertices.
    fn stroke_polygon(&mut self, vertices: &[[f32; 2]], color: [f32; 4], stroke_width: f32) {
        if vertices.len() < 2 {
            return;
        }
        for i in 0..vertices.len() {
            let a = vertices[i];
            let b = vertices[(i + 1) % vertices.len()];
            self.draw_line(a[0], a[1], b[0], b[1], color, stroke_width);
        }
    }

    /// Software polygon fill using even-odd scanline intersection.
    fn fill_polygon(&mut self, vertices: &[[f32; 2]], color: [f32; 4]) {
        if vertices.len() < 3 {
            return;
        }
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for v in vertices {
            if !v[0].is_finite() || !v[1].is_finite() {
                return;
            }
            min_y = min_y.min(v[1]);
            max_y = max_y.max(v[1]);
        }
        let y0 = (min_y.floor() as i32).max(0) as u32;
        let y1 = (max_y.ceil() as i32).clamp(0, self.fb.height as i32) as u32;
        let mut xs = Vec::with_capacity(vertices.len());
        for py in y0..y1 {
            let y = py as f32 + 0.5;
            xs.clear();
            for i in 0..vertices.len() {
                let a = vertices[i];
                let b = vertices[(i + 1) % vertices.len()];
                if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
                    let t = (y - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + t * (b[0] - a[0]));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.as_chunks::<2>().0 {
                let x0 = (pair[0].floor() as i32).max(0) as u32;
                let x1 = (pair[1].ceil() as i32).clamp(0, self.fb.width as i32) as u32;
                for px in x0..x1 {
                    self.fb.blend_pixel(px, py, color);
                }
            }
        }
    }

    /// Measures text dimensions using the Runic text shaping engine when the
    /// `"text"` feature is enabled, falling back to a monospace estimate when
    /// text shaping is disabled or unavailable.
    fn measure_text(&mut self, text: &str, size: f32) -> (f32, f32) {
        #[cfg(feature = "text")]
        {
            if !text.is_empty() && size.is_finite() && size > 0.0 {
                let style = cvkg_runic_text::TextStyle::new(
                    &cvkg_runic_text::effective_default_family(),
                    size,
                );
                let spans = [cvkg_runic_text::TextSpan::new(text, style)];
                if let Some(shaped) = self.shape_rich_text(
                    &spans,
                    None,
                    cvkg_runic_text::TextAlign::Start,
                    cvkg_runic_text::TextOverflow::Visible,
                ) {
                    let h = if shaped.height > 0.0 {
                        shaped.height
                    } else {
                        size
                    };
                    return (shaped.width, h);
                }
            } else if text.is_empty() {
                return (0.0, size);
            }
        }
        (text.chars().count() as f32 * size * 0.6, size)
    }

    /// Shapes rich text spans using the Runic text layout engine.
    /// Returns None if the "text" feature is disabled.
    fn shape_rich_text(
        &mut self,
        spans: &[cvkg_runic_text::TextSpan],
        max_width: Option<f32>,
        align: cvkg_runic_text::TextAlign,
        overflow: cvkg_runic_text::TextOverflow,
    ) -> Option<cvkg_runic_text::ShapedText> {
        #[cfg(feature = "text")]
        {
            cvkg_runic_text::with_shared_engine(|engine| {
                engine.shape_layout(spans, max_width, align, overflow).ok()
            })
        }
        #[cfg(not(feature = "text"))]
        {
            None
        }
    }

    /// Renders pre-shaped text by rasterizing each glyph and blending its
    /// coverage mask into the framebuffer.
    fn draw_shaped_text(&mut self, text: &cvkg_runic_text::ShapedText, x: f32, y: f32) {
        let affine = self.current_affine();
        let (screen_x, screen_y) = self.transform_point(x, y);
        let (x, y) = (screen_x, screen_y);
        self.mark_dirty(Rect::new(
            x,
            y - text.ascent * affine.d,
            text.width * affine.a,
            (text.ascent + text.descent).abs() * affine.d,
        ));
        for glyph in &text.glyphs {
            // The color of the span this glyph's cluster belongs to.
            let byte_index = text
                .grapheme_boundaries
                .get(glyph.cluster as usize)
                .copied()
                .unwrap_or(0);
            let mut color = [1.0f32, 1.0, 1.0, 1.0];
            for span in &text.spans {
                if byte_index >= span.byte_offset && byte_index < span.byte_offset + span.text.len()
                {
                    color = [
                        span.style.color[0] as f32 / 255.0,
                        span.style.color[1] as f32 / 255.0,
                        span.style.color[2] as f32 / 255.0,
                        span.style.color[3] as f32 / 255.0,
                    ];
                    break;
                }
            }

            let rasterized =
                cvkg_runic_text::with_shared_engine(|engine| engine.rasterize(glyph.cache_key));
            let Some(image) = rasterized else {
                continue;
            };
            if image.width == 0 || image.height == 0 {
                continue;
            }
            let left = x + glyph.x * affine.a + image.x_offset * affine.a;
            let top = y + glyph.y * affine.d - image.y_offset * affine.d;
            let pixel_count = (image.width * image.height) as usize;
            let is_rgba = image.data.len() >= pixel_count * 4;

            for iy in 0..image.height {
                for ix in 0..image.width {
                    let index = (iy * image.width + ix) as usize;
                    let (r, g, b, a) = if is_rgba {
                        let at = index * 4;
                        let mut alpha = image.data[at + 3];
                        let channels = [image.data[at], image.data[at + 1], image.data[at + 2]];
                        // The subpixel mask carries coverage in RGB with a zero
                        // alpha byte; recover it as the GPU path does.
                        if alpha == 0 && channels.iter().any(|c| *c > 0) {
                            alpha = channels[0].max(channels[1]).max(channels[2]);
                            (
                                color[0],
                                color[1],
                                color[2],
                                alpha as f32 / 255.0 * color[3],
                            )
                        } else {
                            (
                                channels[0] as f32 / 255.0,
                                channels[1] as f32 / 255.0,
                                channels[2] as f32 / 255.0,
                                alpha as f32 / 255.0,
                            )
                        }
                    } else {
                        let coverage = image.data.get(index).copied().unwrap_or(0) as f32 / 255.0;
                        (color[0], color[1], color[2], coverage * color[3])
                    };
                    if a <= 0.0 {
                        continue;
                    }
                    let px = left + ix as f32;
                    let py = top + iy as f32;
                    if px < 0.0 || py < 0.0 {
                        continue;
                    }
                    self.fb.blend_pixel(px as u32, py as u32, [r, g, b, a]);
                }
            }
        }
    }

    fn load_image(&mut self, name: &str, data: &[u8]) {
        match image::load_from_memory(data) {
            Ok(decoded) => {
                self.images.insert(name.to_string(), decoded.to_rgba8());
            }
            Err(e) => {
                tracing::warn!("[SoftwareRenderer] load_image('{}') failed: {}", name, e);
            }
        }
    }

    fn draw_image(&mut self, image_name: &str, rect: Rect) {
        let target = self.offset_rect(rect);
        self.mark_dirty(target);
        if target.width <= 0.0 || target.height <= 0.0 {
            return;
        }
        let Some(img) = self.images.get(image_name) else {
            tracing::warn!(
                "[SoftwareRenderer] draw_image('{}'): image not loaded; call load_image first. \
                 The image will not appear in the output.",
                image_name
            );
            return;
        };
        let opacity = self
            .opacity_stack
            .last()
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        blit_rgba(&mut self.fb, img, target, opacity);
    }

    fn draw_texture(&mut self, texture_id: u32, rect: Rect) {
        let target = self.offset_rect(rect);
        self.mark_dirty(target);
        if target.width <= 0.0 || target.height <= 0.0 {
            return;
        }
        let Some(img) = self.textures.get(texture_id as usize) else {
            tracing::warn!(
                "[SoftwareRenderer] draw_texture({}): texture not registered; \
                 call register_texture or register_rgba first.",
                texture_id
            );
            return;
        };
        let opacity = self
            .opacity_stack
            .last()
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        blit_rgba(&mut self.fb, img, target, opacity);
    }

    fn upload_data_texture(&mut self, id: &str, data: &[f32], width: u32, height: u32) {
        let Some(expected) = (width as usize).checked_mul(height as usize) else {
            tracing::warn!(
                "[SoftwareRenderer] upload_data_texture('{}'): dimensions overflow",
                id
            );
            return;
        };
        if data.len() != expected {
            tracing::warn!(
                "[SoftwareRenderer] upload_data_texture('{}'): expected {} samples, got {}",
                id,
                expected,
                data.len()
            );
            return;
        }
        self.data_textures.insert(
            id.to_string(),
            DataTexture {
                width,
                height,
                data: data.to_vec(),
            },
        );
    }

    fn draw_heatmap(&mut self, texture_id: &str, rect: Rect, _palette: &str) {
        let target = self.offset_rect(rect);
        self.mark_dirty(target);
        if target.width <= 0.0 || target.height <= 0.0 {
            return;
        }
        let Some(tex) = self.data_textures.get(texture_id) else {
            tracing::warn!(
                "[SoftwareRenderer] draw_heatmap('{}'): data texture not uploaded",
                texture_id
            );
            return;
        };
        let opacity = self
            .opacity_stack
            .last()
            .copied()
            .unwrap_or(1.0)
            .clamp(0.0, 1.0);
        let x0 = target.x.max(0.0) as u32;
        let y0 = target.y.max(0.0) as u32;
        let x1 = (target.x + target.width).min(self.fb.width() as f32) as u32;
        let y1 = (target.y + target.height).min(self.fb.height() as f32) as u32;
        let (tw, th) = (tex.width as f32, tex.height as f32);
        let max_u = (tex.width.saturating_sub(1)) as f32;
        let max_v = (tex.height.saturating_sub(1)) as f32;
        for py in y0..y1 {
            let v = ((py as f32 + 0.5 - target.y) / target.height * th - 0.5).clamp(0.0, max_v);
            let v0 = v.floor() as u32;
            let v1 = (v0 + 1).min(tex.height - 1);
            let fv = v - v0 as f32;
            for px in x0..x1 {
                let u = ((px as f32 + 0.5 - target.x) / target.width * tw - 0.5).clamp(0.0, max_u);
                let u0 = u.floor() as u32;
                let u1 = (u0 + 1).min(tex.width - 1);
                let fu = u - u0 as f32;
                let s00 = tex.data[(v0 * tex.width + u0) as usize];
                let s10 = tex.data[(v0 * tex.width + u1) as usize];
                let s01 = tex.data[(v1 * tex.width + u0) as usize];
                let s11 = tex.data[(v1 * tex.width + u1) as usize];
                let val = s00 * (1.0 - fu) * (1.0 - fv)
                    + s10 * fu * (1.0 - fv)
                    + s01 * (1.0 - fu) * fv
                    + s11 * fu * fv;
                let color = heatmap_palette(val.clamp(0.0, 1.0));
                self.fb
                    .blend_pixel(px, py, [color[0], color[1], color[2], opacity]);
            }
        }
    }

    fn draw_svg(&mut self, name: &str, rect: Rect) {
        self.draw_svg_with_offset(name, rect, 0.0);
    }

    fn load_svg(&mut self, name: &str, svg_data: &[u8]) {
        // Give id-less animation parents synthetic ids first so the parser
        // and the XML rewriter can target them (see synthesize_animation_ids).
        let text = cvkg_core::svg_animation::synthesize_animation_ids(
            &String::from_utf8_lossy(svg_data),
        );
        match usvg::Tree::from_str(&text, &usvg::Options::default(), &usvg::Resolvers::default()) {
            Ok(tree) => {
                let animations = parse_svg_animations_software(text.as_bytes());
                let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(svg_data);
                let a11y = match (&title, &desc) {
                    (Some(t), Some(d)) => Some(format!("SVG {name}: {t} — {d}")),
                    (Some(t), None) => Some(format!("SVG {name}: {t}")),
                    (None, Some(d)) => Some(format!("SVG {name}: {d}")),
                    (None, None) => None,
                };
                if let Some(msg) = a11y
                    && self.announced_svg_a11y.insert(name.to_string())
                {
                    cvkg_core::Renderer::announce(
                        self,
                        &msg,
                        cvkg_core::AnnouncementPriority::Polite,
                    );
                }
                self.svgs.insert(
                    name.to_string(),
                    SvgAsset {
                        tree,
                        source_xml: text.to_string(),
                        animations,
                        title,
                        desc,
                    },
                );
            }
            Err(e) => {
                tracing::warn!(
                    "[SoftwareRenderer] load_svg('{}') parse failed: {}",
                    name,
                    e
                );
                self.svgs.remove(name);
            }
        }
    }

    fn draw_svg_with_offset(&mut self, name: &str, rect: Rect, animation_time_offset: f32) {
        self.draw_svg_fit(
            name,
            rect,
            cvkg_core::SvgFit::Stretch,
            animation_time_offset,
        );
    }

    fn svg_accessible_name(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        self.svgs
            .get(name)
            .map(|a| (a.title.clone(), a.desc.clone()))
    }
    fn render_scale_factor(&self) -> f32 {
        1.0
    }
    fn set_render_scale_factor(&mut self, _scale: f32) {}
    fn animation_time(&self) -> f32 {
        self.animation_time
    }
    fn advance_fixed_step(&mut self, dt: f32, step: f32) -> f32 {
        let mut clock = cvkg_core::timing::FixedStepClock::new(step);
        let mut elapsed = self.animation_time;
        let alpha = clock.advance(dt, |s| elapsed += s);
        self.animation_time = elapsed;
        alpha
    }

    fn draw_svg_fit(
        &mut self,
        name: &str,
        rect: Rect,
        fit: cvkg_core::SvgFit,
        animation_time_offset: f32,
    ) {
        let target = self.offset_rect(rect);
        self.mark_dirty(target);
        let (asset, _raw_name) = match self.svgs.get(name) {
            Some(cached) => (cached.clone(), false),
            None => {
                let source_xml = cvkg_core::svg_animation::synthesize_animation_ids(name);
                let Ok(parsed) = usvg::Tree::from_str(
                    &source_xml,
                    &usvg::Options::default(),
                    &usvg::Resolvers::default()
                ) else {
                    return;
                };
                let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(name.as_bytes());
                (
                    SvgAsset {
                        tree: parsed,
                        animations: parse_svg_animations_software(source_xml.as_bytes()),
                        source_xml,
                        title,
                        desc,
                    },
                    true,
                )
            }
        };
        let t = if animation_time_offset != 0.0 {
            animation_time_offset
        } else {
            self.animation_time
        };
        let tree = if !asset.animations.is_empty() {
            let xml = cvkg_core::svg_animation::apply_svg_animations_to_xml(
                &asset.source_xml,
                &asset.animations,
                t,
            );
            usvg::Tree::from_str(&xml, &usvg::Options::default(), &usvg::Resolvers::default())
                .unwrap_or_else(|_| asset.tree.clone())
        } else {
            asset.tree.clone()
        };
        let tree_size = tree.size();
        let (vw, vh) = (tree_size.width().max(0.001), tree_size.height().max(0.001));
        let (sx, sy, ox0, oy0) = match fit {
            cvkg_core::SvgFit::Stretch => (target.width / vw, target.height / vh, 0.0, 0.0),
            cvkg_core::SvgFit::Meet => {
                let s = (target.width / vw).min(target.height / vh);
                (
                    s,
                    s,
                    (target.width - vw * s) * 0.5,
                    (target.height - vh * s) * 0.5,
                )
            }
            cvkg_core::SvgFit::Slice => {
                let s = (target.width / vw).max(target.height / vh);
                (
                    s,
                    s,
                    (target.width - vw * s) * 0.5,
                    (target.height - vh * s) * 0.5,
                )
            }
        };
        let width = target.width.round().max(1.0) as u32;
        let height = target.height.round().max(1.0) as u32;
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return;
        }
        let fit_transform = usvg::Transform::from_row(sx, 0.0, 0.0, sy, ox0, oy0);
        let global_alpha: f32 = 1.0;
        let Some(mut pixmap) = tiny_skia::Pixmap::new(width, height) else {
            return;
        };
        for child in tree.root().children() {
            render_usvg_node(child, fit_transform, &mut pixmap);
        }
        let (ox, oy) = (target.x.round() as i32, target.y.round() as i32);
        let pixels = pixmap.pixels();
        for py in 0..height {
            for px in 0..width {
                let premul = pixels[(py * width + px) as usize];
                let alpha = premul.alpha();
                if alpha == 0 {
                    continue;
                }
                let sa = (alpha as f32 / 255.0) * global_alpha;
                let sr = premul.red() as f32 / 255.0;
                let sg = premul.green() as f32 / 255.0;
                let sb = premul.blue() as f32 / 255.0;
                let fx = ox + px as i32;
                let fy = oy + py as i32;
                if fx < 0 || fy < 0 {
                    continue;
                }
                let (fx, fy) = (fx as u32, fy as u32);
                if fx >= self.fb.width() || fy >= self.fb.height() {
                    continue;
                }
                if let Some((x0, y0, x1, y1)) = self.fb.clip
                    && (fx < x0 || fy < y0 || fx >= x1 || fy >= y1)
                {
                    continue;
                }
                let idx = (fy * self.fb.width() + fx) as usize;
                let straight = if sa > 0.001 {
                    [sr / sa, sg / sa, sb / sa, sa]
                } else {
                    [0.0; 4]
                };
                self.fb.overlay_pixel(idx, straight);
            }
        }
    }

    fn set_camera_3d(&mut self, camera: &Camera3D) {
        self.camera_3d = *camera;
    }

    fn push_transform_3d(&mut self, transform: &Transform3D) {
        let parent = self
            .transform_stack_3d
            .last()
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        self.transform_stack_3d.push(parent * transform.to_matrix());
    }

    fn pop_transform_3d(&mut self) {
        self.transform_stack_3d.pop();
    }

    fn draw_mesh(&mut self, mesh: &Mesh, color: [f32; 4], transform: glam::Mat4) {
        let material = Material3D {
            base_color: color,
            opacity: color[3],
            metallic: 0.0,
            roughness: 0.55,
            ..Default::default()
        };
        self.rasterize_mesh(mesh, &material, transform);
    }

    fn draw_mesh_3d(&mut self, mesh: &Mesh, material: &Material3D, transform: &Transform3D) {
        let parent = self
            .transform_stack_3d
            .last()
            .copied()
            .unwrap_or(Mat4::IDENTITY);
        self.rasterize_mesh(mesh, material, parent * transform.to_matrix());
    }

    fn capture_png(&mut self) -> Vec<u8> {
        let w = self.fb.width();
        let h = self.fb.height();
        let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
        for &px in self.fb.pixels() {
            rgba.extend_from_slice(&px.to_le_bytes());
        }
        match cvkg_export_raster::encode_png(&cvkg_export_raster::CapturedFrame {
            width: w,
            height: h,
            rgba,
        }) {
            Ok(bytes) => bytes,
            Err(err) => {
                tracing::warn!("[SoftwareRenderer] capture_png failed: {err}");
                Vec::new()
            }
        }
    }

    fn fill_glass_rect_with_pressure(
        &mut self,
        _rect: Rect,
        _radius: f32,
        _blur_radius: f32,
        _pressure: f32,
    ) {
        // No pressure-based falloff in software -- degrade to standard glass.
        self.fill_glass_rect(_rect, _radius, _blur_radius);
    }

    fn draw_hologram(&mut self, _rect: Rect, hologram_id: &str, _time: f32) {
        tracing::warn!(
            "[SoftwareRenderer] draw_hologram('{}') is not implemented in software. \
             Holograms require GPU compute shaders.",
            hologram_id
        );
    }

    fn memoize(&mut self, id: u64, data_hash: u64, render_fn: &dyn Fn(&mut dyn Renderer)) {
        // Simple cache: skip re-rendering if the data_hash hasn't changed.
        // We track (id, data_hash) pairs; if the same id is rendered with the
        // same hash, we skip the render call entirely.
        if let Some(&(cached_id, cached_hash)) = self.memoize_cache.as_ref()
            && cached_id == id
            && cached_hash == data_hash
        {
            return; // content unchanged, skip
        }
        self.memoize_cache = Some((id, data_hash));
        render_fn(self);
    }
}

// --- Tests ---

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framebuffer_new() {
        let fb = Framebuffer::new(100, 100);
        assert_eq!(fb.width(), 100);
        assert_eq!(fb.height(), 100);
        assert_eq!(fb.pixels().len(), 10000);
    }

    #[test]
    fn framebuffer_with_color() {
        let fb = Framebuffer::with_color(10, 10, [1.0, 0.0, 0.0, 1.0]);
        for &px in fb.pixels() {
            let c = unpack_rgba(px);
            assert!((c[0] - 1.0).abs() < 0.01);
            assert!((c[1]).abs() < 0.01);
            assert!((c[2]).abs() < 0.01);
            assert!((c[3] - 1.0).abs() < 0.01);
        }
    }

    #[test]
    fn software_fill_rect() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.fill_rect(
            Rect {
                x: 10.0,
                y: 10.0,
                width: 20.0,
                height: 20.0,
            },
            [1.0, 0.0, 0.0, 1.0],
        );

        let fb = r.framebuffer();
        // Inside rect should be red
        let idx = (15 * 100 + 15) as usize;
        let c = unpack_rgba(fb.pixels()[idx]);
        assert!((c[0] - 1.0).abs() < 0.01);

        // Outside rect should be transparent
        let idx2 = (5 * 100 + 5) as usize;
        let c2 = unpack_rgba(fb.pixels()[idx2]);
        assert!(c2[3] < 0.01);
    }

    #[test]
    fn software_fill_rounded_rect() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.fill_rounded_rect(
            Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 40.0,
            },
            8.0,
            [0.0, 1.0, 0.0, 1.0],
        );
        let fb = r.framebuffer();
        // Center should be green
        let idx = (30 * 100 + 30) as usize;
        let c = unpack_rgba(fb.pixels()[idx]);
        assert!((c[1] - 1.0).abs() < 0.01);
    }

    #[test]
    fn software_fill_ellipse() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.fill_ellipse(
            Rect {
                x: 20.0,
                y: 20.0,
                width: 60.0,
                height: 60.0,
            },
            [0.0, 0.0, 1.0, 1.0],
        );
        let fb = r.framebuffer();
        // Center should be blue
        let idx = (50 * 100 + 50) as usize;
        let c = unpack_rgba(fb.pixels()[idx]);
        assert!((c[2] - 1.0).abs() < 0.01);
    }

    #[test]
    fn software_glass_degrades_to_solid() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.fill_glass_rect(
            Rect {
                x: 10.0,
                y: 10.0,
                width: 40.0,
                height: 40.0,
            },
            8.0,
            16.0,
        );
        let fb = r.framebuffer();
        // Glass center should be semi-transparent white (degraded)
        let idx = (30 * 100 + 30) as usize;
        let c = unpack_rgba(fb.pixels()[idx]);
        assert!(c[3] > 0.1, "glass should have some opacity");
        assert!(c[3] < 0.9, "glass should not be fully opaque");
    }

    #[test]
    fn software_stroke_rect() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.stroke_rect(
            Rect {
                x: 10.0,
                y: 10.0,
                width: 30.0,
                height: 30.0,
            },
            [1.0, 1.0, 1.0, 1.0],
            2.0,
        );
        let fb = r.framebuffer();
        // Edge pixel should be white
        let idx = (10 * 100 + 10) as usize;
        let c = unpack_rgba(fb.pixels()[idx]);
        assert!(c[0] > 0.5);
    }

    #[test]
    fn software_clear_color() {
        let r = SoftwareRenderer::with_color(10, 10, [0.5, 0.5, 0.5, 1.0]);
        let fb = r.framebuffer();
        // Verify initial color
        let c = unpack_rgba(fb.pixels()[0]);
        assert!((c[0] - 0.5).abs() < 0.02);
    }

    #[test]
    fn software_measure_text() {
        let mut r = SoftwareRenderer::new(100, 100);
        let (w, h) = r.measure_text("Hello", 14.0);
        assert!(w > 0.0);
        assert!(h >= 14.0);
    }

    #[test]
    fn software_elapsed_time() {
        let r = SoftwareRenderer::new(100, 100);
        assert!(r.elapsed_time() >= 0.0);
    }

    #[test]
    fn software_gradient() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.draw_linear_gradient(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 1.0,
            },
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 0.0, 1.0, 1.0],
            0.0,
        );
        let fb = r.framebuffer();
        let left = unpack_rgba(fb.pixels()[0]);
        let right = unpack_rgba(fb.pixels()[99]);
        assert!((left[0] - 1.0).abs() < 0.02); // Red on left
        assert!((right[2] - 1.0).abs() < 0.02); // Blue on right
    }

    // ==========================================
    // P1-8: SoftwareRenderer explicit stub warnings
    // ==========================================
    // Verify that the unimplemented methods at least exist
    // (don't panic at the trait level) and return without
    // modifying the framebuffer. The tracing::warn! calls are
    // not asserted (would require log capture infrastructure),
    // but the tests prove the methods don't crash the renderer.

    #[test]
    fn p1_8_draw_image_does_not_panic() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.draw_image(
            "test.png",
            cvkg_core::Rect {
                x: 0.0,
                y: 0.0,
                width: 50.0,
                height: 50.0,
            },
        );
        // Framebuffer should be unmodified (all transparent).
        let fb = r.framebuffer();
        for pixel in fb.pixels() {
            assert_eq!(*pixel, 0, "draw_image should not modify the framebuffer");
        }
    }

    #[test]
    fn p1_8_draw_svg_does_not_panic() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.draw_svg(
            "icon",
            cvkg_core::Rect {
                x: 0.0,
                y: 0.0,
                width: 50.0,
                height: 50.0,
            },
        );
        // Should not panic.
    }

    #[test]
    fn shaped_text_probe() {
        let mut r = SoftwareRenderer::new(200, 60);
        let style = cvkg_runic_text::TextStyle::new("Inter", 20.0);
        let spans = [cvkg_runic_text::TextSpan::new("Hi", style)];
        let shaped = r
            .shape_rich_text(
                &spans,
                None,
                cvkg_runic_text::TextAlign::Start,
                cvkg_runic_text::TextOverflow::Visible,
            )
            .expect("shaped");
        assert!(!shaped.glyphs.is_empty(), "no glyphs");
        let key = shaped.glyphs[0].cache_key;
        assert!(
            cvkg_runic_text::with_shared_engine(|e| e.rasterize(key)).is_some(),
            "rasterize returned None for {key}"
        );
        let before = r.framebuffer().pixels().to_vec();
        r.draw_shaped_text(&shaped, 10.0, 30.0);
        assert_ne!(
            r.framebuffer().pixels(),
            before.as_slice(),
            "no pixels were drawn"
        );
    }

    #[test]
    fn rounded_rect_fills_the_whole_box_not_just_a_disc() {
        let mut r = SoftwareRenderer::with_color(100, 60, [0.0, 0.0, 0.0, 1.0]);
        r.fill_rounded_rect(Rect::new(0.0, 0.0, 100.0, 60.0), 10.0, [1.0, 1.0, 1.0, 1.0]);
        let pixel = |x: u32, y: u32| {
            let packed = r.framebuffer().pixels()[(y * 100 + x) as usize];
            packed & 0xFF
        };
        // Center, top-edge middle and the inner corner are filled.
        assert_eq!(pixel(50, 30), 255, "center");
        assert_eq!(pixel(50, 1), 255, "top edge");
        assert_eq!(pixel(20, 2), 255, "near the corner arc");
        // The outside corner is not.
        assert_eq!(pixel(0, 0), 0, "outside the corner");
    }

    #[test]
    fn p1_8_draw_texture_does_not_panic() {
        let mut r = SoftwareRenderer::new(100, 100);
        r.draw_texture(
            1,
            cvkg_core::Rect {
                x: 0.0,
                y: 0.0,
                width: 50.0,
                height: 50.0,
            },
        );
        // Should not panic.
    }
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn framebuffer_constructs() {
        let fb = Framebuffer::new(64, 64);
        assert_eq!(fb.width(), 64);
        assert_eq!(fb.height(), 64);
        assert_eq!(fb.pixels().len(), 64 * 64);
    }

    #[test]
    fn software_renderer_constructs() {
        let r = SoftwareRenderer::new(64, 64);
        assert_eq!(r.width(), 64);
        assert_eq!(r.height(), 64);
    }

    #[test]
    fn software_renderer_with_color_constructs() {
        let r = SoftwareRenderer::with_color(32, 32, [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(r.width(), 32);
        assert_eq!(r.height(), 32);
    }

    #[test]
    fn draw_image_bilinear_and_alpha_compositing() {
        use cvkg_core::Renderer;
        use image::{ImageFormat, Rgba, RgbaImage};

        // 2x2 source: left opaque red, right semi-transparent blue.
        let src = RgbaImage::from_fn(2, 2, |x, _| {
            if x == 0 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 128])
            }
        });
        let mut png = std::io::Cursor::new(Vec::new());
        src.write_to(&mut png, ImageFormat::Png)
            .expect("encode png");
        let mut r = SoftwareRenderer::new(4, 1);
        r.load_image("logo", &png.into_inner());
        assert!(r.has_image("logo"));
        r.draw_image("logo", cvkg_core::Rect::new(0.0, 0.0, 4.0, 1.0));
        let px = r.framebuffer().pixels();
        // Horizontal bilinear ramp between red (x=0) and translucent blue (x=3),
        // composited over transparent black: no flat cell boundaries.
        let c0 = unpack_rgba(px[0]);
        let c1 = unpack_rgba(px[1]);
        let c2 = unpack_rgba(px[2]);
        let c3 = unpack_rgba(px[3]);
        assert!(
            c0[0] > c1[0] && c1[0] > c2[0] && c2[0] > c3[0],
            "red should ramp down: {c0:?} {c1:?} {c2:?} {c3:?}"
        );
        assert!(
            c0[2] < c1[2] && c1[2] < c2[2] && c2[2] < c3[2],
            "blue should ramp up"
        );
        assert!(
            c3[3] < 0.6,
            "alpha should respect source transparency: {:?}",
            c3[3]
        );
    }

    #[test]
    fn load_svg_draws_named_asset() {
        use cvkg_core::{Rect, Renderer};
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16" fill="#ff0000"/></svg>"##;
        let mut r = SoftwareRenderer::new(16, 16);
        r.load_svg("icon", svg);
        r.draw_svg("icon", Rect::new(0.0, 0.0, 16.0, 16.0));
        let px = unpack_rgba(r.framebuffer().pixels()[8 * 16 + 8]);
        assert!(px[0] > 0.9 && px[3] > 0.9, "expected red SVG fill: {px:?}");
        assert!(
            !r.dirty_regions_mut().regions().is_empty(),
            "SVG draw must mark dirty"
        );
    }

    #[test]
    fn register_texture_and_draw_texture_bilinear() {
        use cvkg_core::{Rect, Renderer};
        let mut r = SoftwareRenderer::new(4, 1);
        let id = r
            .register_rgba(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255])
            .expect("register rgba");
        assert!(r.has_texture(id));
        assert_eq!(r.register_rgba(2, 1, &[0; 3]), None);
        r.draw_texture(id, Rect::new(0.0, 0.0, 4.0, 1.0));
        let px = r.framebuffer().pixels();
        let c0 = unpack_rgba(px[0]);
        let c1 = unpack_rgba(px[1]);
        let c3 = unpack_rgba(px[3]);
        assert!(
            c0[0] > c1[0] && c1[0] > c3[0],
            "red ramp: {c0:?} {c1:?} {c3:?}"
        );
        assert!(c0[2] < c1[2] && c1[2] < c3[2], "blue ramp");
    }

    #[test]
    fn upload_data_texture_and_draw_heatmap() {
        use cvkg_core::{Rect, Renderer};
        let mut r = SoftwareRenderer::new(8, 1);
        r.upload_data_texture("heat", &[0.0, 1.0], 2, 1);
        r.draw_heatmap("heat", Rect::new(0.0, 0.0, 8.0, 1.0), "default");
        let px = r.framebuffer().pixels();
        let low = unpack_rgba(px[0]);
        let high = unpack_rgba(px[7]);
        assert!(low[2] > low[0], "low end should be navy: {low:?}");
        assert!(high[0] > low[0], "high end should be warmer: {high:?}");
        assert_ne!(unpack_rgba(px[3]), low);
    }

    #[test]
    fn downscale_uses_area_averaging_not_nearest() {
        use cvkg_core::{Rect, Renderer};
        // 2x1 source (red, blue) drawn at 1x1 must average to purple,
        // not pick one texel.
        let mut r = SoftwareRenderer::new(1, 1);
        r.register_rgba(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255])
            .expect("register");
        r.draw_texture(0, Rect::new(0.0, 0.0, 1.0, 1.0));
        let px = unpack_rgba(r.framebuffer().pixels()[0]);
        assert!(
            px[0] > 0.4 && px[0] < 0.6 && px[2] > 0.4 && px[2] < 0.6,
            "expected averaged purple: {px:?}"
        );
    }

    #[test]
    fn svg_gradient_fill_renders_in_software() {
        use cvkg_core::{Rect, Renderer};
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><linearGradient id="g" x1="0" y1="0" x2="16" y2="0"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff"/></linearGradient></defs><rect width="16" height="16" fill="url(#g)"/></svg>"##;
        let mut r = SoftwareRenderer::new(16, 16);
        r.load_svg("grad", svg);
        r.draw_svg("grad", Rect::new(0.0, 0.0, 16.0, 16.0));
        let px = r.framebuffer().pixels();
        let left = unpack_rgba(px[8 * 16 + 1]);
        let mid = unpack_rgba(px[8 * 16 + 8]);
        let right = unpack_rgba(px[8 * 16 + 14]);
        assert!(
            left[0] > 0.8 && left[2] < 0.2,
            "left should be red: {left:?}"
        );
        assert!(
            right[2] > 0.8 && right[0] < 0.2,
            "right should be blue: {right:?}"
        );
        assert!(mid[0] > 0.3 && mid[2] > 0.3, "middle should blend: {mid:?}");
    }

    #[test]
    fn svg_dashed_stroke_renders_gaps() {
        use cvkg_core::{Rect, Renderer};
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="4"><line x1="0" y1="2" x2="20" y2="2" stroke="#ffffff" stroke-width="2" stroke-dasharray="2 2"/></svg>"##;
        let mut r = SoftwareRenderer::new(20, 4);
        r.load_svg("dash", svg);
        r.draw_svg("dash", Rect::new(0.0, 0.0, 20.0, 4.0));
        let px = r.framebuffer().pixels();
        let a_at = |x: usize| unpack_rgba(px[2 * 20 + x])[3];
        assert!(a_at(1) > 0.5, "dash should be painted at x=1");
        assert!(a_at(3) < 0.1, "gap should be transparent at x=3");
    }
}
