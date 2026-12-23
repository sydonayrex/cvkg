//! Headless WASI demo: builds the Niflheim showcase view and renders it into a
//! recording renderer, so the view tree and its draw calls are exercised
//! without a window or GPU.

use cvkg_components::niflheim_demo;
use cvkg_core::testing::MockRenderer;
use cvkg_core::{Rect, View};

/// The demo viewport.
pub const VIEWPORT: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 1024.0,
    height: 768.0,
};

/// Render the demo into a fresh recording renderer and return its draw calls.
pub fn render_demo() -> Vec<cvkg_core::testing::DrawCall> {
    let demo = niflheim_demo();
    let mut renderer = MockRenderer::new();
    demo.render(&mut renderer, VIEWPORT);
    renderer.calls
}

#[unsafe(no_mangle)]
pub extern "C" fn cvkg_init() {
    // Initialize logging if available via WASI
    // log::info!("Niflheim WASI Demo Initialized");
}

#[unsafe(no_mangle)]
pub extern "C" fn cvkg_update() {
    // Update logic could go here
}

#[unsafe(no_mangle)]
pub extern "C" fn cvkg_render() {
    // A command-recording renderer verifies the View tree without a GPU in the
    // WASI guest.
    let calls = render_demo();
    let _ = calls.len();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_view_records_draw_calls() {
        let calls = render_demo();
        assert!(!calls.is_empty(), "the demo view drew nothing");
    }
}
