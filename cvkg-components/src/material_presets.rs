//! Themed liquid and solid material presets with pointer-reactive ripples.
//!
//! [`MaterialPreset`] pairs one of the fourteen [`MaterialKind`] variants with
//! its physical/tunable [`MaterialSpec`] and a [`cvkg_core::SemanticColors`]
//! palette. Surface rendering is delegated to the composable physically
//! grounded shader pipeline in [`crate::material_pipeline`], rasterized through
//! `Renderer` primitives with every color finalized via
//! [`crate::theme::with_alpha`]. [`MaterialSurface`] wires pointer events into
//! [`LiquidRippleState`] via CVKG system state.

use cvkg_core::{Color, Rect, Renderer, View};
pub use cvkg_materials::{LiquidMaterial as LiquidKind, MaterialKind, SolidMaterial as SolidKind};
use cvkg_materials::{LiquidRippleState, MaterialSpec};

/// Composable physically-grounded shader pipeline backing every material.
#[path = "material_pipeline.rs"]
pub mod material_pipeline;

/// Canonical 3D GPU `MaterialGraph` builder and compiler integration.
#[path = "material_graph.rs"]
pub mod material_graph;

use material_pipeline::{LightRig, MaterialPipeline, rasterize};

/// A material model bound to a semantic theme palette.
#[derive(Debug, Clone)]
pub struct MaterialPreset {
    /// Visual material family and variant.
    pub kind: MaterialKind,
    /// Physical constants and common tunable color controls.
    pub spec: MaterialSpec,
    /// Semantic colors supplying surface luminance and accents.
    pub palette: cvkg_core::SemanticColors,
}

impl Default for MaterialPreset {
    /// Default preset: Liquid Glass using the active theme's semantic tokens.
    fn default() -> Self {
        Self::for_kind(MaterialKind::Liquid(LiquidKind::LiquidGlass))
    }
}

impl MaterialPreset {
    /// Build a preset for `kind` from the currently active theme context.
    pub fn for_kind(kind: MaterialKind) -> Self {
        fn token(key: &str) -> Color {
            let c = crate::theme::color(key);
            Color::new(c[0], c[1], c[2], c[3])
        }
        let palette = cvkg_core::SemanticColors {
            primary: token("primary"),
            secondary: token("secondary"),
            accent: token("accent"),
            background: token("background"),
            surface: token("surface"),
            error: token("error"),
            warning: token("warning"),
            success: token("success"),
            text: token("text"),
            text_dim: token("text_dim"),
        };
        Self {
            kind,
            spec: MaterialSpec::preset(kind),
            palette,
        }
    }

    /// Rebind this preset to a different semantic palette.
    pub fn with_palette(mut self, palette: cvkg_core::SemanticColors) -> Self {
        self.palette = palette;
        self
    }

    /// Apply a tunable spec (hue, brightness, contrast, tint) to this preset.
    pub fn with_spec(mut self, spec: MaterialSpec) -> Self {
        self.spec = spec;
        self
    }
}

/// Interactive View wrapper that owns pointer-driven ripple state in system state.
///
/// Pointer events are ignored for solids and when viscosity is disabled. When
/// reduced motion or `NO_ANIMATIONS` is active, ripples are cleared instead of
/// animated.
#[derive(Debug, Clone)]
pub struct MaterialSurface {
    /// The material rendered by this surface.
    pub preset: MaterialPreset,
    /// Stable system-state key for this surface's ripple simulation.
    pub state_id: u64,
}

impl MaterialSurface {
    /// Create a surface for `kind` with a stable default state key.
    pub fn new(kind: MaterialKind) -> Self {
        Self {
            preset: MaterialPreset::for_kind(kind),
            state_id: cvkg_core::use_state_hash(&format!("material_surface_{kind:?}")),
        }
    }

    /// Use a custom semantic palette.
    pub fn with_palette(mut self, palette: cvkg_core::SemanticColors) -> Self {
        self.preset = self.preset.with_palette(palette);
        self
    }

    /// Use a custom physical/tunable spec.
    pub fn with_spec(mut self, spec: MaterialSpec) -> Self {
        self.preset = self.preset.with_spec(spec);
        self
    }

    /// Use an explicit system-state key (unique per instance).
    pub fn with_state_id(mut self, state_id: u64) -> Self {
        self.state_id = state_id;
        self
    }
}

impl View for MaterialSurface {
    type Body = Self;

    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "MaterialSurface");
        let world_origin = renderer.current_translation();
        let reduce = reduce_motion();
        let (get_state, set_state) = cvkg_core::use_state(self.state_id, LiquidRippleState::new());
        let mut ripples = get_state();
        ripples.step(renderer.delta_time(), reduce);
        set_state(ripples.clone());

        draw_material_surface(renderer, rect, &self.preset, Some(&ripples));

        let state_id = self.state_id;
        let enabled = self.preset.spec.viscosity_enabled && self.preset.spec.is_liquid();
        let force = self.preset.spec.pointer_force.unwrap_or(0.0);
        let surface = rect.offset(world_origin.x, world_origin.y);

        renderer.register_handler(
            "pointermove",
            std::sync::Arc::new(move |event| {
                if reduce || !enabled {
                    return;
                }
                if let cvkg_core::Event::PointerMove { x, y, .. } = event {
                    let (get, set) = cvkg_core::use_state(state_id, LiquidRippleState::new());
                    let mut state = get();
                    let nx = if surface.width > 0.0 {
                        (x - surface.x) / surface.width
                    } else {
                        0.0
                    };
                    let ny = if surface.height > 0.0 {
                        (y - surface.y) / surface.height
                    } else {
                        0.0
                    };
                    state.push_pointer(nx, ny, force * 0.55, enabled);
                    set(state);
                }
            }),
        );
        renderer.register_handler(
            "pointerdown",
            std::sync::Arc::new(move |event| {
                if reduce || !enabled {
                    return;
                }
                if let cvkg_core::Event::PointerDown { x, y, .. } = event {
                    let (get, set) = cvkg_core::use_state(state_id, LiquidRippleState::new());
                    let mut state = get();
                    let nx = if surface.width > 0.0 {
                        (x - surface.x) / surface.width
                    } else {
                        0.0
                    };
                    let ny = if surface.height > 0.0 {
                        (y - surface.y) / surface.height
                    } else {
                        0.0
                    };
                    state.push_pointer(nx, ny, force, enabled);
                    set(state);
                }
            }),
        );

        renderer.pop_vnode();
    }
}

// ── Reduced motion ─────────────────────────────────────────────────────────

pub(crate) fn reduce_motion() -> bool {
    cvkg_core::is_reduced_motion()
        || matches!(
            std::env::var("NO_ANIMATIONS").as_deref(),
            Ok("1" | "true" | "TRUE" | "True")
        )
}

/// Nominal brightness / contrast for every canonical material (sheet values).
fn nominal_brightness_contrast(kind: MaterialKind) -> (f32, f32) {
    match kind {
        MaterialKind::Liquid(LiquidKind::LiquidGlass) => (0.85, 0.92),
        MaterialKind::Liquid(LiquidKind::LiquidMetal) => (1.00, 0.88),
        MaterialKind::Liquid(LiquidKind::LiquidCeramic) => (0.78, 0.82),
        MaterialKind::Liquid(LiquidKind::LiquidPorcelain) => (0.84, 0.76),
        MaterialKind::Liquid(LiquidKind::LiquidResin) => (0.86, 0.85),
        MaterialKind::Solid(SolidKind::SolidGlass) => (0.86, 0.90),
        MaterialKind::Solid(SolidKind::SolidCeramic) => (0.76, 0.78),
        MaterialKind::Solid(SolidKind::SolidPorcelain) => (0.95, 0.80),
        MaterialKind::Solid(SolidKind::StainedGlass) => (0.85, 0.94),
        MaterialKind::Solid(SolidKind::Leather) => (0.62, 0.78),
        MaterialKind::Solid(SolidKind::MachinedMetal) => (0.50, 0.85),
        MaterialKind::Solid(SolidKind::Clay) => (0.70, 0.65),
        MaterialKind::Solid(SolidKind::PrismaticMetal) => (0.92, 0.96),
    }
}

/// Draw a themed physically-lit surface for `preset` inside `rect`.
///
/// Executes [`MaterialPipeline::for_kind`] against a [`LightRig`] derived from
/// `preset.palette`, with `ripples` feeding the height field only on viscous
/// liquids. Solids ignore `ripples` entirely, as do reduced-motion / animated
/// disabled contexts. Every final color passes through
/// [`crate::theme::with_alpha`].
pub fn draw_material_surface(
    renderer: &mut dyn Renderer,
    rect: Rect,
    preset: &MaterialPreset,
    ripples: Option<&LiquidRippleState>,
) {
    let pipeline = MaterialPipeline::for_kind(preset.kind);
    let rig = LightRig::for_palette(&preset.palette);
    // Normalize the spec's tunable controls relative to the material's nominal
    // sheet values so the shared lighting model honors user brightness/contrast.
    let (nom_b, nom_c) = nominal_brightness_contrast(preset.kind);
    let mut spec = preset.spec;
    spec.brightness = (spec.brightness / nom_b).clamp(0.15, 1.5);
    spec.contrast = (spec.contrast / nom_c).clamp(0.15, 1.5);
    let reduce = reduce_motion();
    rasterize(
        renderer,
        rect,
        &spec,
        &preset.palette,
        &rig,
        &pipeline,
        ripples,
        reduce,
    );
}
