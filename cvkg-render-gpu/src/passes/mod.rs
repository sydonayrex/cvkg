pub mod accessibility;
pub mod backdrop_region;
pub mod bloom;
pub mod composite;
pub mod effects;
pub mod geometry;
pub mod glass;
pub mod opaque3d;
pub mod pre_world_panel;
pub mod pyramid;
pub mod shadow;
pub mod svg_filter;
pub mod tonemap;
pub mod ui;
pub mod volumetric;
// BackdropRegionNode is defined and wired into the build_render_graph for per-element blur.
pub mod transparent;

pub mod deferred_lighting;
pub mod gbuffer;
pub mod gi;
pub mod skinning;
pub mod ssao;
pub mod taa;

/// Convert a logical clip rectangle into a clamped physical scissor rectangle.
///
/// WHY: wgpu validates that `x + width <= target_width` and `y + height <= target_height`.
/// A clip that starts inside the viewport but extends past its edge previously produced
/// an out-of-bounds scissor and a validation error, dropping the draw. Clamping both
/// corners to the render target keeps partially offscreen UI visible and matches the
/// software renderer's clipping contract.
pub(crate) fn physical_scissor(
    rect: cvkg_core::Rect,
    scale: f32,
    rt_w: i32,
    rt_h: i32,
) -> (u32, u32, u32, u32) {
    if rt_w <= 0 || rt_h <= 0 {
        return (0, 0, 0, 0);
    }
    let max_w = rt_w as f32;
    let max_h = rt_h as f32;
    let x1 = (rect.x * scale).round().clamp(0.0, max_w) as i32;
    let y1 = (rect.y * scale).round().clamp(0.0, max_h) as i32;
    let x2 = ((rect.x + rect.width) * scale).round().clamp(0.0, max_w) as i32;
    let y2 = ((rect.y + rect.height) * scale).round().clamp(0.0, max_h) as i32;
    let w = (x2 - x1).max(0);
    let h = (y2 - y1).max(0);
    if w > 0 && h > 0 {
        (x1 as u32, y1 as u32, w as u32, h as u32)
    } else {
        (0, 0, 0, 0)
    }
}

#[cfg(test)]
mod scissor_tests {
    use super::physical_scissor;
    use cvkg_core::Rect;

    #[test]
    fn clamps_partially_offscreen_clip_to_target_bounds() {
        let (x, y, w, h) = physical_scissor(Rect::new(100.0, 20.0, 500.0, 100.0), 2.0, 800, 600);
        assert_eq!((x, y, w, h), (200, 40, 600, 200));
    }

    #[test]
    fn clamps_negative_origin_to_zero() {
        let (x, y, w, h) = physical_scissor(Rect::new(-50.0, -10.0, 100.0, 40.0), 2.0, 800, 600);
        assert_eq!((x, y, w, h), (0, 0, 100, 60));
    }

    #[test]
    fn empty_clip_returns_zero_area() {
        assert_eq!(
            physical_scissor(Rect::new(900.0, 0.0, 50.0, 50.0), 1.0, 800, 600),
            (0, 0, 0, 0)
        );
        assert_eq!(
            physical_scissor(Rect::new(0.0, 0.0, 10.0, 10.0), 1.0, 0, 0),
            (0, 0, 0, 0)
        );
    }
}
