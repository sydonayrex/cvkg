//! WASM showcase of the CVKG component suite.
//!
//! Renders the Niflheim demo view with the software renderer and blits the
//! RGBA framebuffer into a 2D canvas. The software path keeps the demo working
//! in browsers without WebGPU and mirrors the approach in `demos/adele-web`.

#![cfg(target_arch = "wasm32")]

use cvkg_components::niflheim_demo;
use cvkg_core::{Rect, Renderer, View};
use cvkg_render_software::SoftwareRenderer;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

/// Browser entry point: mount the demo into `#canvas`.
#[wasm_bindgen(start)]
pub async fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    console_log::init_with_level(log::Level::Info).ok();

    let window = web_sys::window().ok_or("no browser window")?;
    let document = window.document().ok_or("no browser document")?;
    let canvas = document
        .get_element_by_id("canvas")
        .ok_or("canvas #canvas not found")?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| "element is not a canvas")?;

    let width = window.inner_width()?.as_f64().unwrap_or(800.0) as u32;
    let height = window.inner_height()?.as_f64().unwrap_or(600.0) as u32;
    canvas.set_width(width);
    canvas.set_height(height);

    let context = canvas
        .get_context("2d")
        .map_err(|e| format!("2d context failed: {e:?}"))?
        .ok_or("no 2d context")?
        .dyn_into::<web_sys::CanvasRenderingContext2d>()
        .map_err(|_| "wrong 2d context type")?;

    cvkg_core::set_theme_context(cvkg_core::ThemeContext::dark());
    let mut renderer = SoftwareRenderer::with_color(width, height, [0.05, 0.06, 0.09, 1.0]);
    let demo = niflheim_demo();
    demo.render(
        &mut renderer,
        Rect::new(0.0, 0.0, width as f32, height as f32),
    );

    let packed = renderer.framebuffer().pixels();
    let mut rgba = Vec::with_capacity(packed.len() * 4);
    for pixel in packed {
        // The framebuffer stores R in the low byte (little-endian RGBA8).
        rgba.extend_from_slice(&pixel.to_le_bytes());
    }
    let image = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
        wasm_bindgen::Clamped(rgba.as_slice()),
        width,
        height,
    )
    .map_err(|e| format!("ImageData creation failed: {e:?}"))?;
    context
        .put_image_data(&image, 0.0, 0.0)
        .map_err(|e| format!("putImageData failed: {e:?}"))?;

    Ok(())
}
