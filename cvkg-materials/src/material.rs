//! Next-gen design materials: physics-based liquids and tactile 3D solids.
//!
//! The fourteen canonical materials are split into two families:
//! - [`LiquidMaterial`]: dynamic viscosity, pointer-reactive wave deformation,
//!   and volumetric optics (glass, metal, ceramic, porcelain, resin).
//! - [`SolidMaterial`]: tactile micro-textures and physical depth with **no**
//!   viscosity or pointer physics (solid glass, ceramic, porcelain, stained
//!   glass, leather, machined metal, clay, prismatic metal, solid resin).
//!
//! [`MaterialSpec`] carries both the sheet's exact physical constants and
//! common tunable color controls (hue offset, brightness, contrast, tint).
//! [`LiquidRippleState`] is a backend-independent pure-data simulation of
//! pointer-driven ripples consumed by `cvkg-components::material_presets`.

/// Physics-based dynamic-viscosity liquid materials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LiquidMaterial {
    /// 01 — Refractive caustic glass (1850 mPa·s).
    LiquidGlass,
    /// 02 — Fluid mercury chrome (920 mPa·s).
    LiquidMetal,
    /// 03 — Viscous opaque ceramic slip (4200 mPa·s).
    LiquidCeramic,
    /// 04 — Heavy translucent porcelain glaze (6800 mPa·s).
    LiquidPorcelain,
    /// 05 — Self-healing sparkling amber resin (3100 mPa·s).
    LiquidResin,
}

/// Tactile 3D solid materials with micro-textures and physical depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SolidMaterial {
    /// 06 — Monolithic solid glass with internal refraction and beveled chamfers.
    SolidGlass,
    /// 07 — Fired terracotta with force sky texture and low specular.
    SolidCeramic,
    /// 08 — Vitreous fired porcelain with translucent glaze and soft surface.
    SolidPorcelain,
    /// 09 — Leaded stained glass with jeweled translucency and hammered texture.
    StainedGlass,
    /// 10 — Full-grain saddle leather with stitched seams.
    Leather,
    /// 11 — CNC brushed anodized titanium.
    MachinedMetal,
    /// 12 — Matte porous clay stoneware.
    Clay,
    /// 13 — Dichroic holographic faceted metal.
    PrismaticMetal,
    /// 14 — Polished cast amber resin: Beer-Lambert depth absorption, warm
    /// subsurface scatter, and trapped micro-inclusions; no viscosity.
    SolidResin,
}

/// Two-family material taxonomy used by presets and surface renderers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MaterialKind {
    /// Physics-based, dynamic-viscosity, pointer-reactive liquid.
    Liquid(LiquidMaterial),
    /// Tactile 3D solid with micro-texture and physical depth.
    Solid(SolidMaterial),
}

/// One ripple emitted by a pointer interaction on a liquid surface.
///
/// Coordinates are normalized `[0, 1]` fractions of the surface rect so the
/// same state can drive hero panels and compact controls of different sizes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LiquidRipple {
    /// Horizontal origin of the ripple in `[0, 1]`.
    pub x: f32,
    /// Vertical origin of the ripple in `[0, 1]`.
    pub y: f32,
    /// Elapsed time since emission in seconds.
    pub age: f32,
    /// Initial impulse strength in `[0, 1]`, scaled by `pointer_force`.
    pub strength: f32,
}

/// Pure-data ripple simulation for pointer-reactive liquid materials.
///
/// # Contract
/// - `step(dt, reduce_motion)` ages and expires ripples; when `reduce_motion`
///   is true (reduced-motion preference or `NO_ANIMATIONS`), all ripples are
///   cleared immediately so surfaces remain static.
/// - `push_pointer(x, y, force, viscosity_enabled)` is a no-op when viscosity
///   is disabled or the surface is a solid, and caps the ripple count.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LiquidRippleState {
    /// Currently active ripples, oldest first.
    pub ripples: Vec<LiquidRipple>,
    /// Maximum number of simultaneous ripples.
    pub max_ripples: usize,
    /// Ripple lifetime in seconds before full fade-out.
    pub lifetime: f32,
}

impl Default for LiquidRippleState {
    fn default() -> Self {
        Self::new()
    }
}

impl LiquidRippleState {
    /// Create an empty ripple state (8 ripple cap, 1.2 s lifetime).
    #[must_use]
    pub fn new() -> Self {
        Self {
            ripples: Vec::new(),
            max_ripples: 8,
            lifetime: 1.2,
        }
    }

    /// Age all active ripples by `dt` seconds and drop expired ones.
    ///
    /// When `reduce_motion` is true, the state is cleared so no animated
    /// rings are drawn.
    pub fn step(&mut self, dt: f32, reduce_motion: bool) {
        if reduce_motion {
            self.ripples.clear();
            return;
        }
        if !dt.is_finite() || dt <= 0.0 {
            // A bogus delta would poison ages; skip advancement but keep state.
            self.ripples
                .retain(|r| r.age.is_finite() && r.age < self.lifetime);
            return;
        }
        for ripple in &mut self.ripples {
            ripple.age += dt;
        }
        self.ripples
            .retain(|r| r.age.is_finite() && r.age < self.lifetime);
    }

    /// Emit a ripple at normalized `(x, y)` with `force` in `[0, 1]`.
    ///
    /// No-op when `viscosity_enabled` is false (solids or viscosity disabled).
    pub fn push_pointer(&mut self, x: f32, y: f32, force: f32, viscosity_enabled: bool) {
        if !viscosity_enabled || self.max_ripples == 0 || self.lifetime <= 0.0 {
            return;
        }
        if !x.is_finite() || !y.is_finite() || !force.is_finite() {
            return;
        }
        let strength = force.clamp(0.0, 1.0);
        if strength <= 0.0 {
            return;
        }
        self.ripples
            .retain(|r| r.age.is_finite() && r.age < self.lifetime);
        if self.ripples.len() >= self.max_ripples {
            self.ripples.remove(0);
        }
        self.ripples.push(LiquidRipple {
            x: x.clamp(0.0, 1.0),
            y: y.clamp(0.0, 1.0),
            age: 0.0,
            strength,
        });
    }

    /// True when no ripples are active.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ripples.is_empty()
    }
}

/// Full physical and tunable color specification for one of the fourteen materials.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialSpec {
    /// Material family and variant.
    pub kind: MaterialKind,
    /// Dynamic viscosity in mPa·s; `None` for solids (which have no viscosity).
    pub viscosity_mpas: Option<f32>,
    /// Enables viscosity and pointer-driven ripple physics; `false` for solids.
    pub viscosity_enabled: bool,
    /// Pointer force factor in `[0, 1]`; `None` for solids.
    pub pointer_force: Option<f32>,
    /// Nominal design hue in degrees; `None` for multi-spectrum materials.
    pub base_hue: Option<f32>,
    /// User-adjustable hue rotation in degrees, applied on top of `base_hue`.
    pub hue_offset: f32,
    /// Nominal / tunable brightness in `[0, 1]`.
    pub brightness: f32,
    /// Nominal / tunable contrast in `[0, 1]`.
    pub contrast: f32,
    /// Optional user tint applied over theme-derived colors (linear RGBA).
    pub tint: Option<[f32; 4]>,
    /// Optical index of refraction (glass 1.54, internal resin 1.49).
    pub refraction: f32,
    /// Liquid surface tension in N/m (liquid metal 0.94).
    pub surface_tension: f32,
    /// Shear-thinning coefficient (liquid ceramic 0.65).
    pub shear_thinning: f32,
    /// Flow rate in mm/s (liquid porcelain 12).
    pub flow_rate_mm_s: f32,
    /// Volumetric caustics enabled (liquid glass).
    pub caustics: bool,
    /// Subsurface scattering strength (liquid ceramic 0.35, porcelain 0.45, resin 0.65).
    pub sss: f32,
    /// Self-healing volume and winter sparkle (liquid resin).
    pub self_healing: bool,
    /// Surface roughness in `[0, 1]` (solids; liquids use near-zero values).
    pub roughness: f32,
    /// Specular reflectance in `[0, 1]`.
    pub specular: f32,
    /// Leather grain scale in mm, or brush grain pitch for machined metal.
    pub grain_scale_mm: f32,
    /// Leather stitch depth in mm.
    pub stitch_depth_mm: f32,
    /// Machined-metal chamfer depth in mm.
    pub chamfer_depth_mm: f32,
    /// Clay porosity in `[0, 1]`.
    pub porosity: f32,
    /// Physical surface depth in mm (clay 2.2).
    pub depth_mm: f32,
    /// Dichroic facet depth in mm (prismatic metal 3.0).
    pub facet_depth_mm: f32,
    /// Spectral iridescence strength in `[0, 1]` (prismatic metal 1.0).
    pub iridescence: f32,
    /// Caustic depth as a fraction of `[0, 1]` (solid glass 0.18).
    pub caustic_depth: f32,
    /// Matte finish as a fraction of `[0, 1]` (solid ceramic 0.92).
    pub matte_finish: f32,
    /// Translucency as a fraction of `[0, 1]` (solid porcelain 0.32).
    pub translucency: f32,
    /// Vitreous glaze gloss (solid porcelain 0.42).
    pub glaze_gloss: f32,
    /// Lead came bevel width in mm (stained glass 1.4).
    pub lead_bevel_mm: f32,
    /// Hammered glass micro-texture enabled (stained glass).
    pub hammered_texture: bool,
    /// Optical depth scale for Beer-Lambert absorption (solid resin 2.2);
    /// the local `thickness_sample` in `[0, 1]` multiplies this.
    pub thickness: f32,
    /// Density of trapped micro-inclusions (air specks / dust) in `[0, 1]`
    /// for cast resin; `0.0` means a pure solid cast.
    pub inclusion_density: f32,
}

impl MaterialSpec {
    /// Resolve the exact sheet parameters for `kind`.
    ///
    /// Solids always have `viscosity_mpas == None`, `pointer_force == None`,
    /// and `viscosity_enabled == false`; liquids always carry a positive
    /// viscosity and `viscosity_enabled == true`.
    #[must_use]
    pub fn preset(kind: MaterialKind) -> MaterialSpec {
        // Baseline shared by every preset; family-specific fields override it.
        let base = MaterialSpec {
            kind,
            viscosity_mpas: None,
            viscosity_enabled: false,
            pointer_force: None,
            base_hue: None,
            hue_offset: 0.0,
            brightness: 0.85,
            contrast: 0.85,
            tint: None,
            refraction: 0.0,
            surface_tension: 0.0,
            shear_thinning: 0.0,
            flow_rate_mm_s: 0.0,
            caustics: false,
            sss: 0.0,
            self_healing: false,
            roughness: 0.0,
            specular: 0.0,
            grain_scale_mm: 0.0,
            stitch_depth_mm: 0.0,
            chamfer_depth_mm: 0.0,
            porosity: 0.0,
            depth_mm: 0.0,
            facet_depth_mm: 0.0,
            iridescence: 0.0,
            caustic_depth: 0.0,
            matte_finish: 0.0,
            translucency: 0.0,
            glaze_gloss: 0.0,
            lead_bevel_mm: 0.0,
            hammered_texture: false,
            thickness: 0.0,
            inclusion_density: 0.0,
        };

        match kind {
            // ── PART I: LIQUID MATERIALS ──────────────────────────────────
            MaterialKind::Liquid(LiquidMaterial::LiquidGlass) => MaterialSpec {
                viscosity_mpas: Some(1850.0),
                viscosity_enabled: true,
                pointer_force: Some(0.72),
                base_hue: Some(194.0),
                brightness: 0.85,
                contrast: 0.92,
                refraction: 1.54,
                caustics: true,
                specular: 0.95,
                ..base
            },
            MaterialKind::Liquid(LiquidMaterial::LiquidMetal) => MaterialSpec {
                viscosity_mpas: Some(920.0),
                viscosity_enabled: true,
                pointer_force: Some(0.86),
                base_hue: Some(0.0),
                brightness: 1.0,
                contrast: 0.88,
                surface_tension: 0.94,
                specular: 1.0,
                ..base
            },
            MaterialKind::Liquid(LiquidMaterial::LiquidCeramic) => MaterialSpec {
                viscosity_mpas: Some(4200.0),
                viscosity_enabled: true,
                pointer_force: Some(0.48),
                base_hue: Some(24.0),
                brightness: 0.78,
                contrast: 0.82,
                shear_thinning: 0.65,
                sss: 0.35,
                ..base
            },
            MaterialKind::Liquid(LiquidMaterial::LiquidPorcelain) => MaterialSpec {
                viscosity_mpas: Some(6800.0),
                viscosity_enabled: true,
                pointer_force: Some(0.36),
                base_hue: Some(38.0),
                brightness: 0.84,
                contrast: 0.76,
                flow_rate_mm_s: 12.0,
                sss: 0.45,
                ..base
            },
            MaterialKind::Liquid(LiquidMaterial::LiquidResin) => MaterialSpec {
                viscosity_mpas: Some(3100.0),
                viscosity_enabled: true,
                pointer_force: Some(0.60),
                base_hue: Some(42.0),
                brightness: 0.86,
                contrast: 0.85,
                refraction: 1.49,
                sss: 0.65,
                self_healing: true,
                ..base
            },

            // ── PART II: SOLID MATERIALS ──────────────────────────────────
            MaterialKind::Solid(SolidMaterial::SolidGlass) => MaterialSpec {
                base_hue: Some(188.0),
                brightness: 0.86,
                contrast: 0.90,
                refraction: 1.52,
                caustics: true,
                caustic_depth: 0.18,
                chamfer_depth_mm: 1.4,
                depth_mm: 1.4,
                specular: 0.92,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::SolidCeramic) => MaterialSpec {
                base_hue: Some(22.0),
                brightness: 0.76,
                contrast: 0.78,
                roughness: 0.92,
                matte_finish: 0.92,
                porosity: 0.55,
                depth_mm: 1.2,
                specular: 0.08,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::SolidPorcelain) => MaterialSpec {
                base_hue: Some(40.0),
                brightness: 0.95,
                contrast: 0.80,
                roughness: 0.22,
                translucency: 0.32,
                glaze_gloss: 0.42,
                sss: 0.32,
                specular: 0.58,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::StainedGlass) => MaterialSpec {
                base_hue: None, // Multi-Color
                brightness: 0.85,
                contrast: 0.94,
                refraction: 1.52,
                caustics: true,
                caustic_depth: 0.18,
                translucency: 0.72,
                lead_bevel_mm: 1.4,
                depth_mm: 1.4,
                hammered_texture: true,
                specular: 0.88,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::Leather) => MaterialSpec {
                base_hue: Some(28.0),
                brightness: 0.62,
                contrast: 0.78,
                roughness: 0.72,
                grain_scale_mm: 0.35,
                stitch_depth_mm: 1.2,
                depth_mm: 1.2,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::MachinedMetal) => MaterialSpec {
                base_hue: Some(210.0),
                brightness: 0.50,
                contrast: 0.85,
                roughness: 0.24,
                grain_scale_mm: 0.18,
                chamfer_depth_mm: 1.5,
                depth_mm: 1.5,
                specular: 0.82,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::Clay) => MaterialSpec {
                base_hue: Some(18.0),
                brightness: 0.70,
                contrast: 0.65,
                roughness: 0.94,
                porosity: 0.68,
                depth_mm: 2.2,
                specular: 0.0,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::PrismaticMetal) => MaterialSpec {
                base_hue: None, // Multi-Spectrum
                brightness: 0.92,
                contrast: 0.96,
                roughness: 0.12,
                facet_depth_mm: 3.0,
                depth_mm: 3.0,
                iridescence: 1.0,
                specular: 0.98,
                ..base
            },
            MaterialKind::Solid(SolidMaterial::SolidResin) => MaterialSpec {
                // Polished cast amber resin: warm base hue 42, cured-epoxy
                // IOR 1.54, low roughness for crisp GGX highlights, and
                // strong warm subsurface scatter through a thick optical
                // path. No viscosity, pointer force, or self-healing.
                base_hue: Some(42.0),
                brightness: 0.86,
                contrast: 0.88,
                refraction: 1.54,
                roughness: 0.10,
                sss: 0.55,
                thickness: 2.2,
                inclusion_density: 0.12,
                depth_mm: 2.2,
                translucency: 0.45,
                specular: 0.92,
                ..base
            },
        }
    }

    /// Set the user-adjustable hue rotation (degrees) stored in `hue_offset`.
    #[must_use]
    pub fn with_hue(mut self, degrees: f32) -> Self {
        self.hue_offset = degrees;
        self
    }

    /// Override the nominal brightness in `[0, 1]` (non-finite values fall back to `0.0`).
    #[must_use]
    pub fn with_brightness(mut self, brightness: f32) -> Self {
        self.brightness = if brightness.is_finite() {
            brightness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Override the nominal contrast in `[0, 1]` (non-finite values fall back to `0.0`).
    #[must_use]
    pub fn with_contrast(mut self, contrast: f32) -> Self {
        self.contrast = if contrast.is_finite() {
            contrast.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Apply an optional linear RGBA tint over the theme-derived palette.
    #[must_use]
    pub fn with_tint(mut self, tint: Option<[f32; 4]>) -> Self {
        self.tint = tint;
        self
    }

    /// Toggle viscosity (and therefore pointer ripple physics) on a liquid.
    ///
    /// Solids ignore this flag and always remain non-viscous.
    pub fn with_viscosity_enabled(mut self, enabled: bool) -> Self {
        if matches!(self.kind, MaterialKind::Liquid(_)) {
            self.viscosity_enabled = enabled;
        }
        self
    }

    /// Set the Beer-Lambert optical-depth scale (clamped to `[0.0, 3.5]`;
    /// non-finite values fall back to `0.0`). The pipeline scales the local
    /// `thickness_sample` depth by `thickness / 2.2`, so `0.0` disables the
    /// thickness term and preserves the legacy depth path.
    #[must_use]
    pub fn with_thickness(mut self, thickness: f32) -> Self {
        self.thickness = if thickness.is_finite() {
            thickness.clamp(0.0, 3.5)
        } else {
            0.0
        };
        self
    }

    /// Set the trapped micro-inclusion density in `[0, 1]` (non-finite
    /// values fall back to `0.0`). `0.0` means a pure solid cast with no
    /// inclusions; the pipeline's inclusion gate never passes at `0.0`.
    #[must_use]
    pub fn with_inclusion_density(mut self, density: f32) -> Self {
        self.inclusion_density = if density.is_finite() {
            density.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// True for the five physics-based liquid materials.
    #[must_use]
    pub fn is_liquid(&self) -> bool {
        matches!(self.kind, MaterialKind::Liquid(_))
    }

    /// Semantic theme roles consumed when rendering this material.
    pub fn accent_roles(&self) -> &'static [&'static str] {
        match self.kind {
            MaterialKind::Liquid(LiquidMaterial::LiquidGlass) => &[
                "background",
                "surface",
                "text",
                "text_dim",
                "accent",
                "success",
            ],
            MaterialKind::Liquid(LiquidMaterial::LiquidMetal) => {
                &["background", "surface", "text", "text_dim", "primary"]
            }
            MaterialKind::Liquid(LiquidMaterial::LiquidCeramic) => {
                &["background", "surface", "text", "warning", "error"]
            }
            MaterialKind::Liquid(LiquidMaterial::LiquidPorcelain) => {
                &["background", "surface", "text", "text_dim", "warning"]
            }
            MaterialKind::Liquid(LiquidMaterial::LiquidResin) => &[
                "background",
                "surface",
                "text",
                "warning",
                "primary",
                "success",
            ],
            MaterialKind::Solid(SolidMaterial::SolidGlass) => &[
                "background",
                "surface",
                "text",
                "text_dim",
                "accent",
                "success",
            ],
            MaterialKind::Solid(SolidMaterial::SolidCeramic) => {
                &["background", "surface", "text", "warning", "text_dim"]
            }
            MaterialKind::Solid(SolidMaterial::SolidPorcelain) => {
                &["background", "surface", "text", "text_dim", "warning"]
            }
            MaterialKind::Solid(SolidMaterial::StainedGlass) => &[
                "background",
                "surface",
                "primary",
                "secondary",
                "accent",
                "success",
                "warning",
                "text",
            ],
            MaterialKind::Solid(SolidMaterial::Leather) => {
                &["background", "surface", "text", "warning", "text_dim"]
            }
            MaterialKind::Solid(SolidMaterial::MachinedMetal) => {
                &["background", "surface", "text", "text_dim", "success"]
            }
            MaterialKind::Solid(SolidMaterial::Clay) => {
                &["background", "surface", "text", "warning", "text_dim"]
            }
            MaterialKind::Solid(SolidMaterial::PrismaticMetal) => &[
                "background",
                "surface",
                "primary",
                "secondary",
                "accent",
                "success",
                "warning",
                "text",
            ],
            MaterialKind::Solid(SolidMaterial::SolidResin) => &[
                "background",
                "surface",
                "text",
                "warning",
                "primary",
                "success",
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIQUIDS: [LiquidMaterial; 5] = [
        LiquidMaterial::LiquidGlass,
        LiquidMaterial::LiquidMetal,
        LiquidMaterial::LiquidCeramic,
        LiquidMaterial::LiquidPorcelain,
        LiquidMaterial::LiquidResin,
    ];
    const SOLIDS: [SolidMaterial; 9] = [
        SolidMaterial::SolidGlass,
        SolidMaterial::SolidCeramic,
        SolidMaterial::SolidPorcelain,
        SolidMaterial::StainedGlass,
        SolidMaterial::Leather,
        SolidMaterial::MachinedMetal,
        SolidMaterial::Clay,
        SolidMaterial::PrismaticMetal,
        SolidMaterial::SolidResin,
    ];

    fn approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn all_fourteen_variants_exist_and_are_distinct() {
        let all: Vec<MaterialKind> = LIQUIDS
            .iter()
            .copied()
            .map(MaterialKind::Liquid)
            .chain(SOLIDS.iter().copied().map(MaterialKind::Solid))
            .collect();
        assert_eq!(all.len(), 14);
        for (i, kind) in all.iter().enumerate() {
            assert!(
                !all[..i].contains(kind),
                "duplicate material variant {kind:?}"
            );
            let spec = MaterialSpec::preset(*kind);
            assert_eq!(spec.kind, *kind);
            assert_eq!(
                MaterialSpec::preset(*kind),
                spec,
                "preset must be deterministic"
            );
            assert!(!spec.accent_roles().is_empty());
        }
        assert_eq!(LIQUIDS.len(), 5);
        assert_eq!(SOLIDS.len(), 9);
    }

    #[test]
    fn liquid_glass_contract() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidGlass));
        approx(s.viscosity_mpas.unwrap(), 1850.0);
        approx(s.refraction, 1.54);
        assert!(s.caustics);
        approx(s.pointer_force.unwrap(), 0.72);
        approx(s.base_hue.unwrap(), 194.0);
        approx(s.brightness, 0.85);
        approx(s.contrast, 0.92);
        assert!(s.viscosity_enabled && s.is_liquid());
    }

    #[test]
    fn liquid_metal_contract() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidMetal));
        approx(s.viscosity_mpas.unwrap(), 920.0);
        approx(s.surface_tension, 0.94);
        approx(s.base_hue.unwrap(), 0.0);
        approx(s.brightness, 1.0);
        approx(s.contrast, 0.88);
        approx(s.specular, 1.0);
    }

    #[test]
    fn liquid_ceramic_contract() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidCeramic));
        approx(s.viscosity_mpas.unwrap(), 4200.0);
        approx(s.shear_thinning, 0.65);
        assert!(s.sss > 0.0);
        approx(s.base_hue.unwrap(), 24.0);
        approx(s.brightness, 0.78);
        approx(s.contrast, 0.82);
    }

    #[test]
    fn liquid_porcelain_contract() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidPorcelain));
        approx(s.viscosity_mpas.unwrap(), 6800.0);
        approx(s.flow_rate_mm_s, 12.0);
        approx(s.sss, 0.45);
        approx(s.base_hue.unwrap(), 38.0);
        approx(s.brightness, 0.84);
        approx(s.contrast, 0.76);
    }

    #[test]
    fn liquid_resin_contract() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidResin));
        approx(s.viscosity_mpas.unwrap(), 3100.0);
        approx(s.refraction, 1.49);
        assert!(s.self_healing);
        approx(s.sss, 0.65);
        approx(s.base_hue.unwrap(), 42.0);
        approx(s.brightness, 0.86);
        approx(s.contrast, 0.85);
    }

    #[test]
    fn solid_glass_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::SolidGlass));
        approx(s.refraction, 1.52);
        approx(s.caustic_depth, 0.18);
        approx(s.base_hue.unwrap(), 188.0);
        approx(s.brightness, 0.86);
        approx(s.contrast, 0.90);
        assert!(!s.is_liquid());
        assert!(!s.accent_roles().is_empty());
    }

    #[test]
    fn solid_ceramic_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::SolidCeramic));
        approx(s.matte_finish, 0.92);
        approx(s.base_hue.unwrap(), 22.0);
        approx(s.brightness, 0.76);
        approx(s.contrast, 0.78);
        assert!(!s.is_liquid());
        assert!(!s.accent_roles().is_empty());
    }

    #[test]
    fn solid_porcelain_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::SolidPorcelain));
        approx(s.translucency, 0.32);
        approx(s.glaze_gloss, 0.42);
        approx(s.base_hue.unwrap(), 40.0);
        approx(s.brightness, 0.95);
        approx(s.contrast, 0.80);
        assert!(!s.is_liquid());
        assert!(!s.accent_roles().is_empty());
    }

    #[test]
    fn stained_glass_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::StainedGlass));
        approx(s.lead_bevel_mm, 1.4);
        assert!(s.hammered_texture);
        assert_eq!(s.base_hue, None); // Multi-Color
        approx(s.brightness, 0.85);
        approx(s.contrast, 0.94);
        assert!(!s.is_liquid());
        assert!(!s.accent_roles().is_empty());
    }

    #[test]
    fn solid_leather_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::Leather));
        approx(s.roughness, 0.72);
        approx(s.grain_scale_mm, 0.35);
        approx(s.stitch_depth_mm, 1.2);
        approx(s.base_hue.unwrap(), 28.0);
        approx(s.brightness, 0.62);
        approx(s.contrast, 0.78);
        assert!(!s.is_liquid());
    }

    #[test]
    fn solid_machined_metal_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::MachinedMetal));
        approx(s.roughness, 0.24);
        approx(s.chamfer_depth_mm, 1.5);
        approx(s.base_hue.unwrap(), 210.0);
        approx(s.brightness, 0.50);
        approx(s.contrast, 0.85);
    }

    #[test]
    fn solid_clay_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::Clay));
        approx(s.roughness, 0.94);
        approx(s.porosity, 0.68);
        approx(s.depth_mm, 2.2);
        approx(s.specular, 0.0);
        approx(s.base_hue.unwrap(), 18.0);
        approx(s.brightness, 0.70);
        approx(s.contrast, 0.65);
    }

    #[test]
    fn solid_prismatic_metal_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::PrismaticMetal));
        approx(s.roughness, 0.12);
        approx(s.facet_depth_mm, 3.0);
        approx(s.iridescence, 1.0);
        assert_eq!(s.base_hue, None); // Multi-Spectrum
        approx(s.brightness, 0.92);
        approx(s.contrast, 0.96);
    }

    #[test]
    fn solid_resin_contract() {
        let s = MaterialSpec::preset(MaterialKind::Solid(SolidMaterial::SolidResin));
        approx(s.refraction, 1.54);
        approx(s.roughness, 0.10);
        approx(s.sss, 0.55);
        approx(s.thickness, 2.2);
        approx(s.inclusion_density, 0.12);
        approx(s.translucency, 0.45);
        approx(s.specular, 0.92);
        approx(s.base_hue.unwrap(), 42.0);
        approx(s.brightness, 0.86);
        approx(s.contrast, 0.88);
        assert!(!s.is_liquid());
        assert_eq!(s.viscosity_mpas, None);
        assert!(!s.self_healing, "solid cast must not self-heal");
        assert!(!s.accent_roles().is_empty());
        // Builders clamp to the reference ranges and fall back on NaN.
        approx(s.with_thickness(4.4).thickness, 3.5);
        approx(s.with_thickness(f32::NAN).thickness, 0.0);
        approx(s.with_inclusion_density(1.7).inclusion_density, 1.0);
        approx(s.with_inclusion_density(-0.2).inclusion_density, 0.0);
    }

    #[test]
    fn thickness_and_inclusions_default_off_outside_solid_resin() {
        // Only the SolidResin preset carries an optical-depth scale and
        // inclusion density; every other preset keeps the legacy `0.0`.
        for kind in LIQUIDS
            .iter()
            .copied()
            .map(MaterialKind::Liquid)
            .chain(SOLIDS.iter().copied().map(MaterialKind::Solid))
        {
            if kind == MaterialKind::Solid(SolidMaterial::SolidResin) {
                continue;
            }
            let s = MaterialSpec::preset(kind);
            approx(s.thickness, 0.0);
            approx(s.inclusion_density, 0.0);
        }
    }

    #[test]
    fn solids_have_no_viscosity_or_pointer_physics() {
        for solid in SOLIDS {
            let s = MaterialSpec::preset(MaterialKind::Solid(solid));
            assert_eq!(s.viscosity_mpas, None, "{solid:?} must have no viscosity");
            assert_eq!(
                s.pointer_force, None,
                "{solid:?} must have no pointer force"
            );
            assert!(!s.viscosity_enabled, "{solid:?} must not enable viscosity");
            let toggled = s.with_viscosity_enabled(true);
            assert!(
                !toggled.viscosity_enabled,
                "solids ignore viscosity toggles"
            );
        }
    }

    #[test]
    fn liquids_carry_viscosity_and_respond_to_toggles() {
        for liquid in LIQUIDS {
            let s = MaterialSpec::preset(MaterialKind::Liquid(liquid));
            assert!(s.viscosity_mpas.unwrap() > 0.0);
            assert!(s.pointer_force.unwrap() > 0.0);
            assert!(s.viscosity_enabled);
            assert!(!s.with_viscosity_enabled(false).viscosity_enabled);
        }
    }

    #[test]
    fn common_tunable_builders_apply_to_every_material() {
        let all: Vec<MaterialKind> = LIQUIDS
            .iter()
            .copied()
            .map(MaterialKind::Liquid)
            .chain(SOLIDS.iter().copied().map(MaterialKind::Solid))
            .collect();
        assert_eq!(all.len(), 14);
        for kind in all {
            let s = MaterialSpec::preset(kind)
                .with_hue(30.0)
                .with_brightness(0.42)
                .with_contrast(0.73)
                .with_tint(Some([0.2, 0.4, 0.6, 1.0]));
            approx(s.hue_offset, 30.0);
            approx(s.brightness, 0.42);
            approx(s.contrast, 0.73);
            assert_eq!(s.tint, Some([0.2, 0.4, 0.6, 1.0]));
        }
    }

    #[test]
    fn ripple_state_decays_caps_and_respects_reduced_motion() {
        let mut state = LiquidRippleState::new();
        state.push_pointer(0.5, 0.5, 0.72, true);
        assert_eq!(state.ripples.len(), 1);
        assert_eq!(state.ripples[0].x, 0.5);
        approx(state.ripples[0].strength, 0.72);

        // Disabled viscosity and solids never emit ripples.
        state.push_pointer(0.2, 0.2, 1.0, false);
        assert_eq!(state.ripples.len(), 1);

        for _ in 0..12 {
            state.push_pointer(0.1, 0.1, 0.5, true);
        }
        assert_eq!(state.ripples.len(), state.max_ripples);

        state.step(0.4, false);
        assert!(state.ripples.iter().all(|r| (r.age - 0.4).abs() < 1e-6));
        state.step(1.0, false);
        assert!(state.is_empty(), "ripples must expire after lifetime");

        state.push_pointer(0.3, 0.3, 0.8, true);
        state.step(0.016, true);
        assert!(state.is_empty(), "reduced motion clears ripple state");
    }
    #[test]
    fn ripple_state_respects_reduced_motion_and_caps() {
        let mut s = LiquidRippleState::new();
        s.push_pointer(0.5, 0.5, 1.0, true);
        assert_eq!(s.ripples.len(), 1);
        s.step(0.1, true);
        assert!(s.is_empty(), "reduced motion must clear ripples");
        for i in 0..16 {
            s.push_pointer(i as f32 / 16.0, 0.5, 0.5, true);
        }
        assert!(s.ripples.len() <= s.max_ripples);
        s.step(10.0, false);
        assert!(s.is_empty(), "expired ripples must be dropped");
    }

    #[test]
    fn ripple_state_ignores_non_finite_and_invalid_inputs() {
        let mut s = LiquidRippleState::new();
        s.push_pointer(0.5, 0.5, 1.0, true);
        assert_eq!(s.ripples.len(), 1);
        s.step(f32::NAN, false);
        assert_eq!(s.ripples.len(), 1, "NaN dt must not advance/poison");
        s.step(f32::INFINITY, false);
        assert_eq!(s.ripples.len(), 1, "infinite dt must not advance/poison");
        s.push_pointer(f32::NAN, 0.5, 1.0, true);
        s.push_pointer(0.5, f32::NAN, 1.0, true);
        s.push_pointer(0.5, 0.5, f32::NAN, true);
        assert_eq!(
            s.ripples.len(),
            1,
            "non-finite pointer inputs must be ignored"
        );

        let mut disabled = LiquidRippleState::new();
        disabled.max_ripples = 0;
        disabled.push_pointer(0.5, 0.5, 1.0, true);
        assert!(disabled.is_empty());

        let mut bad_life = LiquidRippleState::new();
        bad_life.lifetime = 0.0;
        bad_life.push_pointer(0.5, 0.5, 1.0, true);
        assert!(bad_life.is_empty());
    }

    #[test]
    fn material_spec_clamps_brightness_and_contrast() {
        let s = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidGlass))
            .with_brightness(2.0)
            .with_contrast(-1.0);
        approx(s.brightness, 1.0);
        approx(s.contrast, 0.0);
        let nan = MaterialSpec::preset(MaterialKind::Liquid(LiquidMaterial::LiquidGlass))
            .with_brightness(f32::NAN)
            .with_contrast(f32::NAN);
        approx(nan.brightness, 0.0);
        approx(nan.contrast, 0.0);
    }
}
