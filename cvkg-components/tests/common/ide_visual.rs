//! Shared headless visual validation harness for IDE components.
//!
//! Every visual component renders through `SoftwareRenderer` into a packed RGBA8
//! framebuffer, encodes a PNG via `cvkg-export-raster`, and is checked for
//! distinct pixels, WCAG 2.1 contrast against the known opaque IDE background,
//! and region-level decorations. Keeping this helper in `tests/common/` lets each
//! test crate include it with `#[path = "common/ide_visual.rs"] mod ide_visual;`
//! without publishing test utilities as library API.
#![allow(dead_code)] // Shared by multiple test binaries; each uses a subset of helpers.

use cvkg_core::{Rect, View};
use cvkg_export_raster::{CapturedFrame, encode_png};
use cvkg_render_software::SoftwareRenderer;

/// Opaque dark IDE surface used as the background for every headless render.
///
/// Contrast is measured against this known color so a transparent framebuffer
/// cannot produce a degenerate "all glyphs share one luminance" pass.
pub const IDE_BACKGROUND: [f32; 4] = [0.05, 0.07, 0.10, 1.0];

/// RGBA bytes of [`IDE_BACKGROUND`] using `pack_rgba`'s truncating conversion.
///
/// Single source of truth for every consumer that compares rendered pixels to
/// the background; deriving it separately in each test would silently diverge
/// if `IDE_BACKGROUND` changes.
pub fn ide_background_rgba() -> [u8; 4] {
    [
        (IDE_BACKGROUND[0].clamp(0.0, 1.0) * 255.0) as u8,
        (IDE_BACKGROUND[1].clamp(0.0, 1.0) * 255.0) as u8,
        (IDE_BACKGROUND[2].clamp(0.0, 1.0) * 255.0) as u8,
        (IDE_BACKGROUND[3].clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

/// Per-channel RGB difference above which a pixel counts as changed.
pub const PIXEL_DIFF_THRESHOLD: u8 = 12;

/// Render `view` headlessly at `width` x `height` and return PNG bytes.
///
/// `SoftwareRenderer::with_color` fills the framebuffer with `IDE_BACKGROUND`
/// before `view.render` blends draw calls onto it. Framebuffer u32 words are
/// packed by `pack_rgba` as `r | g << 8 | b << 16 | a << 24`, so the RGBA byte
/// stream unpacks low-byte-first to match `CapturedFrame` and the `image` crate.
pub fn render_frame(view: &impl View, width: u32, height: u32) -> Vec<u8> {
    let mut renderer = SoftwareRenderer::with_color(width, height, IDE_BACKGROUND);
    view.render(
        &mut renderer,
        Rect::new(0.0, 0.0, width as f32, height as f32),
    );
    let rgba: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|&p| [p as u8, (p >> 8) as u8, (p >> 16) as u8, (p >> 24) as u8])
        .collect();
    let captured = CapturedFrame {
        width,
        height,
        rgba,
    };
    encode_png(&captured).expect("valid frame")
}

/// Convert a linear channel value to WCAG 2.1 linearized sRGB luminance component.
pub fn linearize(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.1 relative luminance for an RGB triple.
pub fn relative_luminance(rgb: [u8; 3]) -> f32 {
    0.2126 * linearize(rgb[0]) + 0.7152 * linearize(rgb[1]) + 0.0722 * linearize(rgb[2])
}

/// WCAG 2.1 contrast ratio between two relative luminances.
pub fn contrast_ratio(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Background RGB derived from [`ide_background_rgba`].
fn background_rgb() -> [u8; 3] {
    let rgba = ide_background_rgba();
    [rgba[0], rgba[1], rgba[2]]
}

fn decode_rgba(png: &[u8]) -> image::RgbaImage {
    image::load_from_memory(png)
        .expect("valid PNG bytes")
        .to_rgba8()
}

/// True when an opaque pixel's RGB differs from `background` in any channel.
///
/// Alpha is ignored in the comparison but required to be opaque so transparent
/// no-op draws cannot be mistaken for visible content.
fn differs_from(px: [u8; 4], background: [u8; 4]) -> bool {
    px[3] >= 200
        && px[..3]
            .iter()
            .zip(background[..3].iter())
            .any(|(a, b)| a.abs_diff(*b) > PIXEL_DIFF_THRESHOLD)
}

/// Assert that a rendered PNG has enough distinct pixels and enough opaque
/// foreground pixels meeting WCAG contrast `min_contrast_ratio` against the
/// known opaque `IDE_BACKGROUND`.
///
/// `min_distinct_pixels` catches blank/single-color frames; the high-contrast
/// threshold requires at least 25 pixels or 0.5% of the frame, whichever is
/// larger, so small glyphs still count while noise cannot pass a real layout.
pub fn assert_legible(png: &[u8], min_distinct_pixels: usize, min_contrast_ratio: f32) {
    let img = decode_rgba(png);
    let total = img.width() as usize * img.height() as usize;
    let mut distinct = std::collections::HashSet::new();
    let bg = background_rgb();
    let l_bg = relative_luminance(bg);
    let required_contrast = 25.max((total * 5).div_ceil(1000));
    let mut high_contrast = 0usize;

    for pixel in img.pixels() {
        let px = pixel.0;
        distinct.insert([px[0], px[1], px[2]]);
        if px[3] < 200 {
            continue;
        }
        let rgb = [px[0], px[1], px[2]];
        if rgb
            .iter()
            .zip(bg.iter())
            .any(|(a, b)| a.abs_diff(*b) > PIXEL_DIFF_THRESHOLD)
            && contrast_ratio(relative_luminance(rgb), l_bg) >= min_contrast_ratio
        {
            high_contrast += 1;
        }
    }

    assert!(
        distinct.len() >= min_distinct_pixels,
        "frame has {} distinct RGBA values, expected at least {min_distinct_pixels}",
        distinct.len()
    );
    assert!(
        high_contrast >= required_contrast,
        "frame has {high_contrast} pixels with contrast >= {min_contrast_ratio}, expected at least {required_contrast}"
    );
}

/// Assert that foreground pixels inside `region` meet WCAG contrast against
/// that region's own dominant (median luminance) background color.
///
/// This catches dark-on-dark interior panels whose bright outer frame would
/// otherwise satisfy `assert_legible` against `IDE_BACKGROUND`. At least
/// `min_fraction` of the region's non-background pixels must clear
/// `min_contrast_ratio`.
pub fn assert_region_contrast(
    png: &[u8],
    region: Rect,
    min_contrast_ratio: f32,
    min_fraction: f32,
) {
    let img = decode_rgba(png);
    let w = img.width() as f32;
    let h = img.height() as f32;
    let x0 = region.x.max(0.0).min(w) as u32;
    let y0 = region.y.max(0.0).min(h) as u32;
    let x1 = (region.x + region.width).max(0.0).min(w) as u32;
    let y1 = (region.y + region.height).max(0.0).min(h) as u32;
    assert!(x1 > x0 && y1 > y0, "region {region:?} is outside the frame");
    let mut pixels = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = img.get_pixel(x, y).0;
            if p[3] >= 200 {
                pixels.push([p[0], p[1], p[2]]);
            }
        }
    }
    let mut lum: Vec<f32> = pixels.iter().map(|rgb| relative_luminance(*rgb)).collect();
    lum.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    // Dominant surface luminance is the lower quartile (most UI panels are dark
    // with sparse bright foreground text/graphics).
    let bg_lum = lum.get(lum.len() / 4).copied().unwrap_or(0.0);
    let fg = pixels
        .iter()
        .filter(|rgb| contrast_ratio(relative_luminance(**rgb), bg_lum) >= min_contrast_ratio)
        .count();
    let denom = pixels.len().max(1);
    let fraction = fg as f32 / denom as f32;
    assert!(
        fraction >= min_fraction,
        "region {region:?}: only {} of {} pixels ({:.3}) clear {:.1}:1 against regional background luminance {:.3}, expected >= {:.3}",
        fg,
        denom,
        fraction,
        min_contrast_ratio,
        bg_lum,
        min_fraction
    );
}

/// Assert that at least `min_changed` pixels inside `region` differ from
/// `background` by more than 12 in any channel.
///
/// Used to prove gutter numbers, dividers, badges, and other decorations
/// actually rasterized inside their expected bounds.
pub fn assert_region_not_background(
    png: &[u8],
    region: Rect,
    background: [u8; 4],
    min_changed: usize,
) {
    let img = decode_rgba(png);
    let w = img.width() as f32;
    let h = img.height() as f32;
    let x0 = region.x.max(0.0).min(w) as u32;
    let y0 = region.y.max(0.0).min(h) as u32;
    let x1 = (region.x + region.width).max(0.0).min(w) as u32;
    let y1 = (region.y + region.height).max(0.0).min(h) as u32;
    assert!(
        x1 > x0 && y1 > y0,
        "region {region:?} does not intersect the {}x{} frame",
        img.width(),
        img.height()
    );
    let mut changed = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let px = img.get_pixel(x, y).0;
            if differs_from(px, background) {
                changed += 1;
            }
        }
    }
    assert!(
        changed >= min_changed,
        "region {region:?} has {changed} pixels differing from {background:?}, expected at least {min_changed}"
    );
}

/// Save a rendered PNG to `<temp_dir>/opencode/ide-review/<name>.png` for visual inspection.
///
/// Creating the review directory on demand keeps the harness usable on a clean
/// CI runner and makes the generated evidence easy to locate across tasks.
pub fn save_review_png(name: &str, png: &[u8]) {
    assert!(
        !name.is_empty()
            && !name.starts_with('.')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
        "review name must be a plain filename component (letters, digits, '_' or '-'), got {name:?}"
    );
    let dir = std::env::temp_dir().join("opencode/ide-review");
    std::fs::create_dir_all(&dir).expect("create IDE review directory");
    let path = dir.join(format!("{name}.png"));
    std::fs::write(&path, png).expect("write review PNG");
}
