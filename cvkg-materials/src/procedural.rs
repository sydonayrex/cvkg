//! Procedural PBR material presets (additive reference module).
//!
//! This module captures the Gemini-provided procedural material guide as typed
//! Rust data: base/secondary color, PBR terms, and procedural-pattern parameters
//! (`pattern_id`, scale, normal/ripple/iridescence controls) intended for shader
//! consumers. It is additive and does not replace [`crate::MaterialSpec`].

use serde::{Deserialize, Serialize};

/// Procedural material families covered by the guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProceduralMaterial {
    // Liquids (5)
    LiquidResin,
    LiquidPlastic,
    LiquidPorcelain,
    LiquidMetal,
    LiquidWater,
    // Solids (14)
    Clay,
    Rust,
    Mud,
    Dirt,
    BrushedMetal,
    MachinedMetal,
    Titanium,
    CastIron,
    PrismaticMetal,
    Wood,
    CowLeather,
    PebbledBisonLeather,
    PatentLeather,
    SolidResin,
}

/// Complete procedural PBR parameters for a material preset.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ProceduralPbrSpec {
    pub kind: ProceduralMaterial,
    pub base_color: [f32; 3],
    pub secondary_color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    pub ior: f32,
    pub clearcoat: f32,
    pub sss: f32,
    /// Texture generator selector (matches shader `pattern_id`).
    pub pattern_id: u32,
    pub pattern_scale: f32,
    pub normal_strength: f32,
    pub anisotropy: f32,
    pub iridescence: f32,
    pub ripple_amp: f32,
    pub ripple_freq: f32,
}

impl ProceduralPbrSpec {
    /// Return the canonical preset for `kind`.
    #[must_use]
    pub const fn preset(kind: ProceduralMaterial) -> Self {
        match kind {
            // ── LIQUIDS ─────────────────────────────────────────────────────
            ProceduralMaterial::LiquidResin => Self {
                kind,
                base_color: [0.85, 0.45, 0.12],
                secondary_color: [1.0, 0.88, 0.62],
                metallic: 0.0,
                roughness: 0.05,
                ior: 1.54,
                clearcoat: 1.0,
                sss: 0.65,
                pattern_id: 1, // slow viscous swirls + micro-bubbles
                pattern_scale: 3.0,
                normal_strength: 0.12,
                anisotropy: 0.0,
                iridescence: 0.05,
                ripple_amp: 0.02,
                ripple_freq: 6.0,
            },
            ProceduralMaterial::LiquidPlastic => Self {
                kind,
                base_color: [0.16, 0.52, 0.92],
                secondary_color: [0.72, 0.90, 1.0],
                metallic: 0.0,
                roughness: 0.10,
                ior: 1.49,
                clearcoat: 0.85,
                sss: 0.25,
                pattern_id: 2, // smooth flow bands
                pattern_scale: 2.2,
                normal_strength: 0.10,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.03,
                ripple_freq: 8.0,
            },
            ProceduralMaterial::LiquidPorcelain => Self {
                kind,
                base_color: [0.94, 0.92, 0.88],
                secondary_color: [0.78, 0.74, 0.68],
                metallic: 0.0,
                roughness: 0.16,
                ior: 1.52,
                clearcoat: 0.45,
                sss: 0.55,
                pattern_id: 2, // thick slip marbling
                pattern_scale: 1.8,
                normal_strength: 0.15,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.015,
                ripple_freq: 5.0,
            },
            ProceduralMaterial::LiquidMetal => Self {
                kind,
                base_color: [0.78, 0.80, 0.83],
                secondary_color: [0.42, 0.45, 0.50],
                metallic: 1.0,
                roughness: 0.04,
                ior: 2.5,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 3, // capillary mercury folds
                pattern_scale: 5.0,
                normal_strength: 0.35,
                anisotropy: 0.2,
                iridescence: 0.0,
                ripple_amp: 0.06,
                ripple_freq: 14.0,
            },
            ProceduralMaterial::LiquidWater => Self {
                kind,
                base_color: [0.08, 0.36, 0.48],
                secondary_color: [0.55, 0.88, 0.95],
                metallic: 0.0,
                roughness: 0.02,
                ior: 1.333,
                clearcoat: 0.2,
                sss: 0.35,
                pattern_id: 4, // multi-octave capillary waves + caustics
                pattern_scale: 6.0,
                normal_strength: 0.45,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.09,
                ripple_freq: 18.0,
            },

            // ── SOLIDS ──────────────────────────────────────────────────────
            ProceduralMaterial::Clay => Self {
                kind,
                base_color: [0.58, 0.31, 0.20],
                secondary_color: [0.40, 0.20, 0.14],
                metallic: 0.0,
                roughness: 0.90,
                ior: 1.5,
                clearcoat: 0.0,
                sss: 0.10,
                pattern_id: 5, // porous fine grain + throwing ridges
                pattern_scale: 18.0,
                normal_strength: 0.55,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::Rust => Self {
                kind,
                base_color: [0.48, 0.17, 0.06],
                secondary_color: [0.16, 0.07, 0.04],
                metallic: 0.25,
                roughness: 0.86,
                ior: 1.6,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 6, // pitted oxide clusters
                pattern_scale: 14.0,
                normal_strength: 0.85,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::Mud => Self {
                kind,
                base_color: [0.22, 0.15, 0.10],
                secondary_color: [0.11, 0.08, 0.06],
                metallic: 0.0,
                roughness: 0.38, // damp sheen
                ior: 1.38,
                clearcoat: 0.35,
                sss: 0.05,
                pattern_id: 7, // wet clumped furrows
                pattern_scale: 9.0,
                normal_strength: 0.75,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::Dirt => Self {
                kind,
                base_color: [0.32, 0.23, 0.15],
                secondary_color: [0.16, 0.11, 0.07],
                metallic: 0.0,
                roughness: 0.95,
                ior: 1.45,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 8, // pebble + grit Voronoi scatter
                pattern_scale: 28.0,
                normal_strength: 0.90,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::BrushedMetal => Self {
                kind,
                base_color: [0.76, 0.78, 0.80],
                secondary_color: [0.58, 0.60, 0.63],
                metallic: 1.0,
                roughness: 0.32,
                ior: 2.5,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 9, // directional hairlines
                pattern_scale: 80.0,
                normal_strength: 0.30,
                anisotropy: 0.85,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::MachinedMetal => Self {
                kind,
                base_color: [0.70, 0.73, 0.77],
                secondary_color: [0.46, 0.50, 0.55],
                metallic: 1.0,
                roughness: 0.22,
                ior: 2.6,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 10, // concentric CNC turn marks
                pattern_scale: 45.0,
                normal_strength: 0.38,
                anisotropy: 0.70,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::Titanium => Self {
                kind,
                base_color: [0.56, 0.54, 0.52],
                secondary_color: [0.36, 0.35, 0.38],
                metallic: 1.0,
                roughness: 0.36,
                ior: 2.4,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 9, // fine satin + subtle heat tint
                pattern_scale: 60.0,
                normal_strength: 0.25,
                anisotropy: 0.45,
                iridescence: 0.12,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::CastIron => Self {
                kind,
                base_color: [0.22, 0.22, 0.23],
                secondary_color: [0.12, 0.12, 0.13],
                metallic: 0.92,
                roughness: 0.78,
                ior: 2.7,
                clearcoat: 0.0,
                sss: 0.0,
                pattern_id: 11, // stippled sand-cast dimples
                pattern_scale: 35.0,
                normal_strength: 0.70,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::PrismaticMetal => Self {
                kind,
                base_color: [0.85, 0.87, 0.92],
                secondary_color: [0.30, 0.32, 0.38],
                metallic: 1.0,
                roughness: 0.14,
                ior: 2.2,
                clearcoat: 0.4,
                sss: 0.0,
                pattern_id: 12, // faceted micro-prisms
                pattern_scale: 16.0,
                normal_strength: 0.50,
                anisotropy: 0.35,
                iridescence: 1.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::Wood => Self {
                kind,
                base_color: [0.46, 0.27, 0.13],
                secondary_color: [0.21, 0.11, 0.05],
                metallic: 0.0,
                roughness: 0.58,
                ior: 1.5,
                clearcoat: 0.15,
                sss: 0.08,
                pattern_id: 13, // growth rings + vessel pores
                pattern_scale: 6.0,
                normal_strength: 0.40,
                anisotropy: 0.50,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::CowLeather => Self {
                kind,
                base_color: [0.38, 0.21, 0.11],
                secondary_color: [0.22, 0.11, 0.06],
                metallic: 0.0,
                roughness: 0.62,
                ior: 1.52,
                clearcoat: 0.10,
                sss: 0.06,
                pattern_id: 14, // fine organic grain + subtle hair-cell pores
                pattern_scale: 28.0,
                normal_strength: 0.42,
                anisotropy: 0.15,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::PebbledBisonLeather => Self {
                kind,
                base_color: [0.27, 0.15, 0.08],
                secondary_color: [0.10, 0.05, 0.03],
                metallic: 0.0,
                roughness: 0.54,
                ior: 1.52,
                clearcoat: 0.18,
                sss: 0.05,
                pattern_id: 15, // deep Voronoi pebbles + creased valleys
                pattern_scale: 18.0,
                normal_strength: 0.85,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::PatentLeather => Self {
                kind,
                base_color: [0.06, 0.06, 0.07],
                secondary_color: [0.16, 0.16, 0.18],
                metallic: 0.0,
                roughness: 0.06, // mirror-like lacquer finish
                ior: 1.58,
                clearcoat: 1.0,
                sss: 0.0,
                pattern_id: 16, // faint under-coat grain + glossy crease waves
                pattern_scale: 8.0,
                normal_strength: 0.16,
                anisotropy: 0.0,
                iridescence: 0.04,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
            ProceduralMaterial::SolidResin => Self {
                kind,
                // Warm amber base with a dark cognac/mahogany deep core,
                // matching the Beer-Lambert absorption reference.
                base_color: [0.95, 0.52, 0.06],
                secondary_color: [0.32, 0.08, 0.01],
                metallic: 0.0,
                roughness: 0.10, // polished cast surface
                ior: 1.54,      // cured epoxy/acrylic resin
                clearcoat: 1.0,
                sss: 0.55, // warm internal scatter
                pattern_id: 17, // amber depth gradient + trapped micro-inclusions
                pattern_scale: 4.0,
                normal_strength: 0.10,
                anisotropy: 0.0,
                iridescence: 0.0,
                ripple_amp: 0.0,
                ripple_freq: 0.0,
            },
        }
    }

    /// All procedural material kinds in stable order.
    #[must_use]
    pub const fn all() -> [ProceduralMaterial; 19] {
        [
            ProceduralMaterial::LiquidResin,
            ProceduralMaterial::LiquidPlastic,
            ProceduralMaterial::LiquidPorcelain,
            ProceduralMaterial::LiquidMetal,
            ProceduralMaterial::LiquidWater,
            ProceduralMaterial::Clay,
            ProceduralMaterial::Rust,
            ProceduralMaterial::Mud,
            ProceduralMaterial::Dirt,
            ProceduralMaterial::BrushedMetal,
            ProceduralMaterial::MachinedMetal,
            ProceduralMaterial::Titanium,
            ProceduralMaterial::CastIron,
            ProceduralMaterial::PrismaticMetal,
            ProceduralMaterial::Wood,
            ProceduralMaterial::CowLeather,
            ProceduralMaterial::PebbledBisonLeather,
            ProceduralMaterial::PatentLeather,
            ProceduralMaterial::SolidResin,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_unit(v: f32) -> bool {
        (0.0..=1.0).contains(&v)
    }

    #[test]
    fn presets_cover_all_materials() {
        let all = ProceduralPbrSpec::all();
        assert_eq!(all.len(), 19);
        for (i, kind) in all.iter().copied().enumerate() {
            assert!(!all[..i].contains(&kind));
            let spec = ProceduralPbrSpec::preset(kind);
            assert_eq!(spec.kind, kind);
            assert_eq!(ProceduralPbrSpec::preset(kind), spec);
        }
    }

    #[test]
    fn preset_values_are_sane() {
        for kind in ProceduralPbrSpec::all() {
            let s = ProceduralPbrSpec::preset(kind);
            for c in s.base_color.into_iter().chain(s.secondary_color) {
                assert!(in_unit(c), "{kind:?} color out of range: {c}");
            }
            assert!(in_unit(s.metallic));
            assert!(in_unit(s.roughness));
            assert!(s.ior >= 1.0);
            assert!(in_unit(s.clearcoat));
            assert!(in_unit(s.sss));
            assert!(in_unit(s.anisotropy));
            assert!(s.iridescence >= 0.0);
            assert!(s.pattern_id >= 1 && s.pattern_id <= 17);
            assert!(s.pattern_scale > 0.0);
            assert!(s.normal_strength >= 0.0);
            assert!(s.ripple_amp >= 0.0);
            assert!(s.ripple_freq >= 0.0);
        }
    }

    #[test]
    fn known_preset_contracts() {
        let water = ProceduralPbrSpec::preset(ProceduralMaterial::LiquidWater);
        assert_eq!(water.pattern_id, 4);
        assert!(water.ior > 1.33 && water.ior < 1.34);
        let leather = ProceduralPbrSpec::preset(ProceduralMaterial::PatentLeather);
        assert!(leather.clearcoat >= 1.0);
        assert!(leather.roughness <= 0.1);
        let resin = ProceduralPbrSpec::preset(ProceduralMaterial::SolidResin);
        assert_eq!(resin.pattern_id, 17);
        assert!((resin.ior - 1.54).abs() < 1e-6);
        assert!(resin.roughness >= 0.06 && resin.roughness <= 0.14);
        assert!(resin.sss >= 0.35 && resin.sss <= 0.75);
        // Amber base must be warm (red-dominant, green next) and the deep
        // core strictly darker in every channel.
        assert!(resin.base_color[0] > resin.base_color[1] && resin.base_color[1] > resin.base_color[2]);
        assert!(resin.secondary_color.iter().zip(resin.base_color).all(|(d, b)| *d < b));
    }
}
