//! P1-1 (phase 6): RendererConfig -- the renderer's tunable parameters.
//!
//! Extracted from types.rs to give the configuration its own
//! module. The struct and its impl blocks were previously defined
//! at the top of cvkg-render-gpu/src/renderer.rs.

use std::num::NonZeroUsize;

/// Configurable parameters for the GpuRenderer.
///
/// The 5220-line GpuRenderer monolith hardcoded six LRU cache
/// sizes plus the Mega-Heim atlas dimensions. This struct
/// extracts those tunables so they can be adjusted at runtime via
/// `GpuRenderer::set_config()` (e.g., to use a low_vram preset
/// after detecting a device with limited VRAM).
#[derive(Debug, Clone)]
pub struct RendererConfig {
    /// Capacity of the text glyph cache (keyed by glyph hash).
    pub text_cache_capacity: NonZeroUsize,
    /// Capacity of the SVG tessellated model cache.
    pub svg_cache_capacity: NonZeroUsize,
    /// Capacity of the parsed usvg::Tree cache.
    pub svg_trees_capacity: NonZeroUsize,
    /// Capacity of the shared element (Lottie) cache.
    pub shared_elements_capacity: NonZeroUsize,
    /// Capacity of the image UV registry.
    pub image_uv_capacity: NonZeroUsize,
    /// Capacity of the texture name -> handle registry.
    pub texture_registry_capacity: NonZeroUsize,
    /// Width of the Mega-Heim shared texture atlas.
    pub mega_heim_width: u32,
    /// Height of the Mega-Heim shared texture atlas.
    pub mega_heim_height: u32,
    /// Opt in to an HDR (Rgba16Float) swapchain surface.
    ///
    /// DEFAULTS TO `false`. When `false`, `select_best_surface_format` never
    /// picks `Rgba16Float`: an HDR float swapchain requires OS-level HDR
    /// display configuration, and on a machine without it wgpu presents with
    /// no validation error but the whole window shows wrong/shifted colors.
    /// Only enable this when you have confirmed the target display is HDR-capable.
    pub prefer_hdr: bool,
    /// Custom TrueType/OpenType font bytes to register with the shared font system.
    /// Applied when the config is installed via `GpuRenderer::set_config`.
    pub custom_fonts: Vec<Vec<u8>>,
    /// Default UI font family name to use when a view does not specify one.
    pub default_font_family: Option<String>,
}

impl Default for RendererConfig {
    fn default() -> Self {
        // Defaults match the previously hardcoded values so
        // behavior is preserved.
        Self {
            text_cache_capacity: NonZeroUsize::new(8192).unwrap_or(NonZeroUsize::MIN),
            svg_cache_capacity: NonZeroUsize::new(512).unwrap_or(NonZeroUsize::MIN),
            svg_trees_capacity: NonZeroUsize::new(512).unwrap_or(NonZeroUsize::MIN),
            shared_elements_capacity: NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN),
            image_uv_capacity: NonZeroUsize::new(256).unwrap_or(NonZeroUsize::MIN),
            texture_registry_capacity: NonZeroUsize::new(31).unwrap_or(NonZeroUsize::MIN),
            mega_heim_width: 4096,
            mega_heim_height: 4096,
            prefer_hdr: false,
            custom_fonts: Vec::new(),
            default_font_family: None,
        }
    }
}

impl RendererConfig {
    /// Low-VRAM preset: smaller caches and atlas for mobile GPUs.
    pub fn low_vram() -> Self {
        Self {
            text_cache_capacity: NonZeroUsize::new(2048).unwrap_or(NonZeroUsize::MIN),
            svg_cache_capacity: NonZeroUsize::new(128).unwrap_or(NonZeroUsize::MIN),
            svg_trees_capacity: NonZeroUsize::new(128).unwrap_or(NonZeroUsize::MIN),
            shared_elements_capacity: NonZeroUsize::new(256).unwrap_or(NonZeroUsize::MIN),
            image_uv_capacity: NonZeroUsize::new(64).unwrap_or(NonZeroUsize::MIN),
            texture_registry_capacity: NonZeroUsize::new(15).unwrap_or(NonZeroUsize::MIN),
            mega_heim_width: 2048,
            mega_heim_height: 2048,
            prefer_hdr: false,
            custom_fonts: Vec::new(),
            default_font_family: None,
        }
    }

    /// High-end preset: larger caches and atlas for desktop GPUs.
    pub fn high_end() -> Self {
        Self {
            text_cache_capacity: NonZeroUsize::new(16384).unwrap_or(NonZeroUsize::MIN),
            svg_cache_capacity: NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN),
            svg_trees_capacity: NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN),
            shared_elements_capacity: NonZeroUsize::new(4096).unwrap_or(NonZeroUsize::MIN),
            image_uv_capacity: NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN),
            texture_registry_capacity: NonZeroUsize::new(127).unwrap_or(NonZeroUsize::MIN),
            mega_heim_width: 8192,
            mega_heim_height: 8192,
            prefer_hdr: false,
            custom_fonts: Vec::new(),
            default_font_family: None,
        }
    }

    /// Set whether to opt in to an HDR (Rgba16Float) swapchain surface.
    ///
    /// HDR is opt-in precisely because of the silent wrong-color failure mode
    /// described on the `prefer_hdr` field. Call `.with_hdr(true)` only after
    /// confirming the target display is HDR-capable.
    pub fn with_hdr(mut self, enabled: bool) -> Self {
        self.prefer_hdr = enabled;
        self
    }

    /// Register a custom font from bytes when this config is installed.
    pub fn with_font_bytes(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.custom_fonts.push(bytes.into());
        self
    }

    /// Set the default UI font family for views that do not specify one.
    pub fn with_default_font_family(mut self, family: impl Into<String>) -> Self {
        self.default_font_family = Some(family.into());
        self
    }

    /// Total VRAM cost of the Mega-Heim texture in bytes
    /// (RGBA8 = 4 bytes/pixel).
    pub fn mega_heim_vram_bytes(&self) -> u64 {
        self.mega_heim_width as u64 * self.mega_heim_height as u64 * 4
    }
}
