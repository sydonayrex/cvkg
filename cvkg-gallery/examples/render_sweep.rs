//! Render every gallery-registered component headlessly and write a montage.
//!
//! This is the sweep used to verify what actually draws: each registry entry
//! renders into the software backend, identical frames are grouped, and the
//! distinct frames are scaled into one labelled PNG that a human or a vision
//! model can review in one pass.
//!
//! ```bash
//! cargo run -p cvkg-gallery --example render_sweep -- /tmp/cvkg_sweep.png
//! ```

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};

use cvkg_core::{Rect, Renderer, View};
use cvkg_export_raster::{CapturedFrame, encode_png};
use cvkg_gallery::state::{ComponentMeta, GalleryState, Registry};
use cvkg_render_software::SoftwareRenderer;

const WIDTH: u32 = 900;
const HEIGHT: u32 = 600;
const CELL_W: u32 = 225;
const CELL_H: u32 = 150;
const LABEL_H: u32 = 16;
const COLUMNS: u32 = 5;

fn rgba_of(renderer: &SoftwareRenderer) -> Vec<u8> {
    renderer
        .framebuffer()
        .pixels()
        .iter()
        .flat_map(|pixel| {
            [
                (pixel & 0xFF) as u8,
                ((pixel >> 8) & 0xFF) as u8,
                ((pixel >> 16) & 0xFF) as u8,
                ((pixel >> 24) & 0xFF) as u8,
            ]
        })
        .collect()
}

fn hash_of(rgba: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    rgba.hash(&mut hasher);
    hasher.finish()
}

/// Fraction of pixels equal to the most common color.
fn uniformity(renderer: &SoftwareRenderer) -> f32 {
    let mut counts: HashMap<u32, usize> = HashMap::new();
    for pixel in renderer.framebuffer().pixels() {
        *counts.entry(*pixel).or_default() += 1;
    }
    let top = counts.values().copied().max().unwrap_or(0);
    top as f32 / renderer.framebuffer().pixels().len() as f32
}

fn render_one(meta: &ComponentMeta) -> Result<(Vec<u8>, f32), String> {
    // The gallery installs a theme context before rendering; do the same so
    // component colors match what a user sees. CVKG_SWEEP_THEME=dark renders
    // every showcase against the dark palette.
    let theme = match std::env::var("CVKG_SWEEP_THEME").as_deref() {
        Ok("dark") => cvkg_core::ThemeContext::dark(),
        _ => cvkg_core::ThemeContext::light(),
    };
    cvkg_core::set_theme_context(theme);
    let state = GalleryState {
        selected_component: Some(meta.name.to_string()),
        ..GalleryState::default()
    };
    let view = (meta.factory)(&state);
    let mut renderer = SoftwareRenderer::new(WIDTH, HEIGHT);
    view.render(
        &mut renderer,
        Rect::new(0.0, 0.0, WIDTH as f32, HEIGHT as f32),
    );
    Ok((rgba_of(&renderer), uniformity(&renderer)))
}

fn main() {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/tmp/cvkg_sweep.png".to_string());
    let out_dir = std::path::Path::new("/tmp/cvkg_sweep");
    std::fs::create_dir_all(out_dir).ok();

    let entries: Vec<ComponentMeta> = Registry::all()
        .into_iter()
        .filter(|meta| meta.live)
        .collect();
    let mut groups: BTreeMap<u64, (String, Vec<u8>, f32, Vec<String>)> = BTreeMap::new();
    let mut panicked: Vec<String> = Vec::new();
    let mut blank: Vec<String> = Vec::new();

    for meta in &entries {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render_one(meta)));
        match result {
            Err(_) => panicked.push(meta.name.to_string()),
            Ok(Err(error)) => panicked.push(format!("{}: {error}", meta.name)),
            Ok(Ok((rgba, uniform))) => {
                if uniform >= 0.999 {
                    blank.push(meta.name.to_string());
                }
                let hash = hash_of(&rgba);
                groups
                    .entry(hash)
                    .and_modify(|group| group.3.push(meta.name.to_string()))
                    .or_insert((
                        meta.name.to_string(),
                        rgba,
                        uniform,
                        vec![meta.name.to_string()],
                    ));
            }
        }
    }

    println!(
        "swept {} components: {} distinct renders, {} uniform, {} panicked",
        entries.len(),
        groups.len(),
        blank.len(),
        panicked.len()
    );
    if !panicked.is_empty() {
        println!("panicked: {panicked:?}");
    }
    if !blank.is_empty() {
        println!("uniform frames: {blank:?}");
    }

    // Write each distinct frame plus a montage of all of them.
    let distinct: Vec<&(String, Vec<u8>, f32, Vec<String>)> = groups.values().collect();
    let mut coverage: Vec<(String, f32)> = distinct
        .iter()
        .map(|(name, _, uniform, _)| (name.clone(), 1.0 - uniform))
        .collect();
    coverage.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    for (name, drawn) in &coverage {
        println!("  {name}: {:.2}% of pixels drawn", drawn * 100.0);
    }
    for (name, rgba, _, _) in &distinct {
        let frame = CapturedFrame {
            width: WIDTH,
            height: HEIGHT,
            rgba: rgba.clone(),
        };
        if let Ok(png) = encode_png(&frame) {
            std::fs::write(out_dir.join(format!("{name}.png")), png).ok();
        }
    }

    let rows = (distinct.len() as u32).div_ceil(COLUMNS);
    let montage_w = COLUMNS * CELL_W;
    let montage_h = rows * (CELL_H + LABEL_H);
    let mut montage = SoftwareRenderer::with_color(montage_w, montage_h, [0.06, 0.06, 0.08, 1.0]);

    for (index, (name, rgba, _, aliases)) in distinct.iter().enumerate() {
        let col = index as u32 % COLUMNS;
        let row = index as u32 / COLUMNS;
        let origin_x = col * CELL_W;
        let origin_y = row * (CELL_H + LABEL_H) + LABEL_H;

        // Nearest-neighbor downscale of the 900x600 frame into the cell.
        for dy in 0..CELL_H {
            let sy = dy * HEIGHT / CELL_H;
            for dx in 0..CELL_W {
                let sx = dx * WIDTH / CELL_W;
                let src = ((sy * WIDTH + sx) * 4) as usize;
                let color = [
                    rgba[src] as f32 / 255.0,
                    rgba[src + 1] as f32 / 255.0,
                    rgba[src + 2] as f32 / 255.0,
                    rgba[src + 3] as f32 / 255.0,
                ];
                let dest_index = ((origin_y + dy) * montage_w + (origin_x + dx)) as usize;
                if let Some(pixel) = montage.framebuffer_mut().pixels_mut().get_mut(dest_index) {
                    *pixel = (color[0].clamp(0.0, 1.0) * 255.0) as u32
                        | (((color[1].clamp(0.0, 1.0) * 255.0) as u32) << 8)
                        | (((color[2].clamp(0.0, 1.0) * 255.0) as u32) << 16)
                        | (((color[3].clamp(0.0, 1.0) * 255.0) as u32) << 24);
                }
            }
        }

        let label = if aliases.len() > 1 {
            format!("{name} (+{})", aliases.len() - 1)
        } else {
            name.clone()
        };
        montage.draw_text_raw(
            &label,
            origin_x as f32 + 2.0,
            (origin_y - LABEL_H) as f32 + 2.0,
            11.0,
            [0.85, 0.88, 0.95, 1.0],
        );
    }

    let montage_frame = CapturedFrame {
        width: montage_w,
        height: montage_h,
        rgba: rgba_of(&montage),
    };
    let png = encode_png(&montage_frame).expect("encode montage");
    std::fs::write(&output, &png).expect("write montage");
    println!(
        "wrote {output} ({montage_w}x{montage_h}, {} distinct frames)",
        distinct.len()
    );
}
