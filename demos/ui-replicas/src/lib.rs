//! Desktop and CLI/TUI UI replicas built with CVKG views and rendered
//! headlessly through the software renderer. Used as a practical quality bar
//! for the framework: if these are hard to express, the framework gets fixed.

pub mod agent_components_scene;
pub mod agent_liquid_scene;
pub mod cli_scenes;
pub mod cvkg_issues;
pub mod ide_agentic_showcase;
pub mod scenes;
pub mod ui;

use std::path::{Path, PathBuf};

use cvkg::core::{Rect, View};
use cvkg_render_software::SoftwareRenderer;

pub fn render_to_png<V: View>(
    view: &V,
    width: u32,
    height: u32,
    path: &Path,
) -> anyhow::Result<()> {
    let mut renderer = SoftwareRenderer::new(width, height);
    view.render(
        &mut renderer,
        Rect::new(0.0, 0.0, width as f32, height as f32),
    );
    let rgba: Vec<u8> = renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|pixel| pixel.to_le_bytes())
        .collect();
    let frame = cvkg_export_raster::CapturedFrame {
        width,
        height,
        rgba,
    };
    let png = cvkg_export_raster::encode_png(&frame)
        .map_err(|error| anyhow::anyhow!("encode PNG failed: {error}"))?;
    std::fs::write(path, png)?;
    Ok(())
}

/// Render all replicas into `out_dir` and return the written paths.
pub fn render_all(out_dir: &Path) -> anyhow::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(out_dir)?;
    let mut written = Vec::new();
    for spec in scenes::build_scenes() {
        let path = out_dir.join(format!("{}.png", spec.name));
        let mut renderer = SoftwareRenderer::new(spec.width, spec.height);
        (spec.render)(
            &mut renderer,
            Rect::new(0.0, 0.0, spec.width as f32, spec.height as f32),
        );
        let rgba: Vec<u8> = renderer
            .framebuffer()
            .pixels()
            .iter()
            .flat_map(|pixel| pixel.to_le_bytes())
            .collect();
        let frame = cvkg_export_raster::CapturedFrame {
            width: spec.width,
            height: spec.height,
            rgba,
        };
        let png = cvkg_export_raster::encode_png(&frame)
            .map_err(|error| anyhow::anyhow!("encode PNG failed: {error}"))?;
        std::fs::write(&path, png)?;
        written.push(path);
    }
    Ok(written)
}
