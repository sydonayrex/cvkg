//! Per-pixel SDF UI panel descriptor shared by GPU and headless renderers.
//!
//! Mirrors the `UiPanelInstance` struct from
//! `plans/rust_wgpu_cyberpunk_ide_architecture_guide.md` so both backends
//! evaluate the same signed-distance geometry, material shading, and bloom
//! contribution.

/// Material mode for an [`SdfPanel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SdfMaterial {
    /// Flat matte panel with a crisp acentric rim (code editor, diff rows).
    Flat,
    /// Dark smoked glass with inner bevel, vertical sheen and rim glow.
    SmokedGlass,
    /// Vitreous liquid-ceramic glaze: heightfield normal, specular, Fresnel.
    LiquidCeramic,
}

/// Per-corner radii in logical pixels: top-left, top-right, bottom-right, bottom-left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerRadii {
    pub tl: f32,
    pub tr: f32,
    pub br: f32,
    pub bl: f32,
}

impl CornerRadii {
    pub const fn uniform(r: f32) -> Self {
        Self {
            tl: r,
            tr: r,
            br: r,
            bl: r,
        }
    }
}

/// One instanced SDF UI panel with physical glaze parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct SdfPanel {
    /// Panel rect in logical pixels.
    pub rect: crate::Rect,
    /// Per-corner radii.
    pub radii: CornerRadii,
    /// Base fill color in linear RGBA.
    pub fill_color: [f32; 4],
    /// Emissive border color (alpha may exceed 1.0 to drive bloom).
    pub border_color: [f32; 4],
    /// Material mode.
    pub material: SdfMaterial,
    /// Border thickness in logical pixels.
    pub border_width: f32,
    /// Soft drop-shadow / outer glow blur radius.
    pub shadow_blur: f32,
    /// Overall opacity in `[0, 1]`.
    pub opacity: f32,
    /// Heightfield wave amplitude for liquid-ceramic glaze.
    pub wave_amplitude: f32,
    /// Wave frequency in radians per logical pixel.
    pub wave_frequency: f32,
    /// Specular exponent for the vitreous glaze lobe.
    pub specular_power: f32,
    /// Hue rotation in radians applied to the shaded surface.
    pub hue_shift: f32,
    /// Brightness multiplier.
    pub brightness: f32,
    /// Contrast multiplier.
    pub contrast: f32,
}

impl SdfPanel {
    /// Smoked-glass panel with soft shadow and emissive rim.
    pub fn smoked(rect: crate::Rect) -> Self {
        Self {
            rect,
            radii: CornerRadii::uniform(10.0),
            fill_color: [0.020, 0.045, 0.062, 0.94],
            border_color: [0.18, 0.78, 0.92, 0.85],
            material: SdfMaterial::SmokedGlass,
            border_width: 1.4,
            shadow_blur: 12.0,
            opacity: 1.0,
            wave_amplitude: 0.0,
            wave_frequency: 0.02,
            specular_power: 48.0,
            hue_shift: 0.0,
            brightness: 1.0,
            contrast: 1.0,
        }
    }

    /// Liquid-ceramic glaze panel with flowing caustic waves.
    pub fn ceramic(rect: crate::Rect) -> Self {
        Self {
            material: SdfMaterial::LiquidCeramic,
            wave_amplitude: 1.0,
            wave_frequency: 0.018,
            specular_power: 64.0,
            ..Self::smoked(rect)
        }
    }
}
