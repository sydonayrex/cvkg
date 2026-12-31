//! Color-space markers for texture/render-path discipline.
//!
//! CVKG currently treats most authored UI colors as sRGB-like values and
//! interpolates in that space. This module makes the intent explicit so
//! texture/material pipelines can opt into linear workflows without breaking
//! existing behavior.

/// Declares how color/texture bytes should be interpreted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorSpace {
    /// sRGB encoded values (default for UI/content textures).
    #[default]
    Srgb,
    /// Linear-light values (normal maps, data textures, lighting math).
    Linear,
}

/// Convert an sRGB channel (0..1) to linear-light.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert a linear-light channel (0..1) to sRGB.
#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Convert a 4-channel sRGB color to linear-light RGB (alpha unchanged).
#[inline]
pub fn srgb_rgba_to_linear(c: [f32; 4]) -> [f32; 4] {
    [
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
        c[3],
    ]
}

/// Convert a 4-channel linear-light color to sRGB RGB (alpha unchanged).
#[inline]
pub fn linear_rgba_to_srgb(c: [f32; 4]) -> [f32; 4] {
    [
        linear_to_srgb(c[0]),
        linear_to_srgb(c[1]),
        linear_to_srgb(c[2]),
        c[3],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_and_endpoints() {
        assert!((srgb_to_linear(0.0) - 0.0).abs() < 1e-6);
        assert!((srgb_to_linear(1.0) - 1.0).abs() < 1e-6);
        for c in [0.05f32, 0.25, 0.5, 0.8] {
            assert!((linear_to_srgb(srgb_to_linear(c)) - c).abs() < 1e-4);
        }
        let lin = srgb_rgba_to_linear([0.5, 0.25, 1.0, 0.7]);
        assert!((lin[3] - 0.7).abs() < 1e-6);
    }
}

/// Policy for choosing a texture format for authored byte data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TextureColorPolicy {
    /// Color/albedo textures: sRGB-encoded bytes -> sRGB texture format.
    #[default]
    SrgbColor,
    /// Normal/roughness/metalness/data textures: linear bytes -> linear texture format.
    LinearData,
}

impl TextureColorPolicy {
    /// Whether this policy corresponds to sRGB encoding.
    pub fn is_srgb(self) -> bool {
        matches!(self, Self::SrgbColor)
    }
    /// Convert a byte pixel to floating point according to the policy.
    pub fn decode_byte(self, byte: u8) -> f32 {
        let v = byte as f32 / 255.0;
        match self {
            Self::SrgbColor => srgb_to_linear(v),
            Self::LinearData => v,
        }
    }
}
