//! Canonical 3D GPU material graph construction for the 13 CVKG materials.
//!
//! This is the **primary architecture**: each material is a composable DAG of
//! [`MaterialOp`] nodes compiled to WGSL by
//! [`cvkg_render_gpu::MaterialCompiler`]. Physical constants from
//! [`MaterialSpec`] and semantic colors from [`SemanticColors`] parameterize
//! the nodes; variants differ by which stages are composed and their numeric
//! parameters, never by separate hardcoded bitmap routines.
//!
//! The software `Renderer` path in [`crate::material_presets::material_pipeline`]
//! is a faithful headless projection of the same physical parameters for
//! environments without a GPU.

use cvkg_core::SemanticColors;
use cvkg_materials::{MaterialKind, MaterialSpec};
use cvkg_render_gpu::{
    BlendMode, CompiledMaterial, MaterialCompiler, MaterialError, MaterialGraph, MaterialOp,
    MaterialSocket,
};

use super::material_pipeline::{Stage, base_albedo, effective_roughness, metalness};

/// Build a theme/spec-parameterized albedo color node for the graph.
fn albedo_node(graph: &mut MaterialGraph, spec: &MaterialSpec, colors: &SemanticColors) -> u32 {
    let a = base_albedo(spec, colors);
    graph.add_node(MaterialOp::ConstantColor {
        r: a[0],
        g: a[1],
        b: a[2],
        a: a[3],
    })
}

/// Scaled semantic role color for gradient stops and constants.
fn role_color(c: &cvkg_core::Color, scale: f32) -> [f32; 4] {
    [
        (c.r * scale).min(1.0),
        (c.g * scale).min(1.0),
        (c.b * scale).min(1.0),
        1.0,
    ]
}

/// Add a constant-color node with the given RGBA.
fn color_node(graph: &mut MaterialGraph, c: [f32; 4]) -> u32 {
    graph.add_node(MaterialOp::ConstantColor {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    })
}

/// Compose a [`MaterialGraph`] from ordered shading stages.
///
/// The graph chains stage nodes so every node is reachable from the output,
/// satisfying `MaterialGraph::validate` and compiling to a single WGSL
/// fragment function.
pub fn build_graph(
    stages: &[Stage],
    spec: &MaterialSpec,
    colors: &SemanticColors,
) -> MaterialGraph {
    use cvkg_materials::SolidMaterial as S;
    let mut g = MaterialGraph::new();
    let mut chain = g.add_node(MaterialOp::InputColor);

    for &stage in stages {
        match stage {
            Stage::BaseAlbedo => {
                let albedo = albedo_node(&mut g, spec, colors);
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Multiply,
                });
                g.connect(chain, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(albedo, MaterialSocket::Color, blend, MaterialSocket::Color);
                chain = blend;
            }
            Stage::HeightField => {
                // Analytic SDF chamfer mask drives crevice AO and edge relief.
                let sdf = g.add_node(MaterialOp::SDFRoundRect);
                g.connect(chain, MaterialSocket::Color, sdf, MaterialSocket::Color);
                // Directional bevel shading from key/fill/rim color temperatures.
                let lit = role_color(&colors.text, 0.35 + 0.35 * spec.brightness);
                let dark = role_color(&colors.background, 1.0);
                let angle = -0.62 + spec.hue_offset.to_radians() * 0.05;
                let bevel = g.add_node(MaterialOp::LinearGradientMulti {
                    stops: vec![
                        [lit[0], lit[1], lit[2], 0.0],
                        [dark[0], dark[1], dark[2], 1.0],
                    ],
                    angle,
                });
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Overlay,
                });
                g.connect(sdf, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(bevel, MaterialSocket::Color, blend, MaterialSocket::Color);
                chain = blend;
            }
            Stage::Diffuse | Stage::Specular | Stage::FresnelRim => {
                // Unified metallic-roughness PBR core (F0 = lerp(0.04, albedo,
                // metallic), GGX-style specular broadened by roughness, Schlick
                // Fresnel rim + studio environment irradiance).
                let pbr = g.add_node(MaterialOp::PBRLighting);
                g.connect(chain, MaterialSocket::Color, pbr, MaterialSocket::Color);
                // Clearcoat Fresnel lobe for glass, porcelain, stained glass,
                // and prismatic metal.
                let coat = if matches!(
                    spec.kind,
                    MaterialKind::Liquid(_)
                        | MaterialKind::Solid(S::SolidGlass)
                        | MaterialKind::Solid(S::SolidPorcelain)
                        | MaterialKind::Solid(S::StainedGlass)
                        | MaterialKind::Solid(S::PrismaticMetal)
                ) {
                    let f0 = ((spec.refraction.max(1.0) - 1.0) / (spec.refraction.max(1.0) + 1.0))
                        .powi(2);
                    let tint = color_node(&mut g, role_color(&colors.text, f0 * 3.0 + 0.06));
                    let op = color_node(&mut g, [0.12 + spec.specular * 0.35; 4]);
                    let blend = g.add_node(MaterialOp::LayerBlend {
                        mode: BlendMode::Screen,
                    });
                    g.connect(pbr, MaterialSocket::Color, blend, MaterialSocket::Color);
                    g.connect(tint, MaterialSocket::Color, blend, MaterialSocket::Color);
                    g.connect(op, MaterialSocket::Float, blend, MaterialSocket::Float);
                    blend
                } else {
                    pbr
                };
                chain = coat;
            }
            Stage::Absorption => {
                // IOR-driven transmission + Beer-Lambert attenuation and
                // caustic refraction via the studio environment texture.
                let glass = g.add_node(MaterialOp::GlassBlur);
                g.connect(chain, MaterialSocket::Color, glass, MaterialSocket::Color);
                let density =
                    (spec.caustic_depth * 1.4 + spec.translucency * 0.6).clamp(0.08, 0.75);
                let tinted = color_node(&mut g, role_color(&colors.primary, density));
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Multiply,
                });
                g.connect(glass, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(tinted, MaterialSocket::Color, blend, MaterialSocket::Color);
                chain = blend;
            }
            Stage::Subsurface => {
                // Grazing sheen + wrap-lit subsurface driven by sss,
                // glaze_gloss, translucency, and matte_finish.
                let strength = (spec.sss * 0.7
                    + spec.translucency * 0.4
                    + spec.glaze_gloss * 0.35
                    + (1.0 - spec.matte_finish) * 0.08)
                    .clamp(0.05, 0.65);
                let warm = role_color(&colors.warning, strength);
                let base_tint = role_color(&colors.text, 0.08);
                let sheen = g.add_node(MaterialOp::RadialGradient {
                    start: [warm[0], warm[1], warm[2], 1.0],
                    end: [base_tint[0], base_tint[1], base_tint[2], 1.0],
                });
                let op = color_node(&mut g, [strength; 4]);
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Add,
                });
                g.connect(chain, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(sheen, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(op, MaterialSocket::Float, blend, MaterialSocket::Float);
                chain = blend;
            }
            Stage::MicroTexture => {
                // Grain, brush, porosity, stitch, hammered came micro-structure
                // encoded as directional linear/radial map layers.
                let grain = role_color(&colors.text_dim, 0.25 + spec.porosity * 0.35);
                let pore = role_color(&colors.background, 0.65);
                let map = if spec.hammered_texture || spec.lead_bevel_mm > 0.0 {
                    MaterialOp::RadialGradientMulti {
                        stops: vec![
                            [pore[0], pore[1], pore[2], 0.0],
                            [grain[0], grain[1], grain[2], 0.5],
                            [pore[0], pore[1], pore[2], 1.0],
                        ],
                        center: [0.5, 0.5],
                    }
                } else {
                    MaterialOp::LinearGradient {
                        start: [grain[0], grain[1], grain[2], 1.0],
                        end: [pore[0], pore[1], pore[2], 1.0],
                    }
                };
                let tex = g.add_node(map);
                let op = color_node(
                    &mut g,
                    [0.12 + (spec.grain_scale_mm * 0.12).clamp(0.0, 0.25); 4],
                );
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Multiply,
                });
                g.connect(chain, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(tex, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(op, MaterialSocket::Float, blend, MaterialSocket::Float);
                chain = blend;
            }
            Stage::Dispersion => {
                // Thin-film iridescence / jeweled chromatic split sourced from
                // semantic palette roles.
                let roles = [
                    &colors.accent,
                    &colors.primary,
                    &colors.success,
                    &colors.secondary,
                    &colors.warning,
                ];
                let spectrum: Vec<[f32; 4]> = roles
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        [
                            c.r.min(1.0),
                            c.g.min(1.0),
                            c.b.min(1.0),
                            i as f32 / (roles.len() - 1) as f32,
                        ]
                    })
                    .collect();
                let disperse = g.add_node(MaterialOp::LinearGradientMulti {
                    stops: spectrum,
                    angle: 0.35 + spec.iridescence,
                });
                let op = color_node(
                    &mut g,
                    [0.14 + spec.iridescence * 0.32 + (spec.lead_bevel_mm * 0.08); 4],
                );
                let blend = g.add_node(MaterialOp::LayerBlend {
                    mode: BlendMode::Add,
                });
                g.connect(chain, MaterialSocket::Color, blend, MaterialSocket::Color);
                g.connect(
                    disperse,
                    MaterialSocket::Color,
                    blend,
                    MaterialSocket::Color,
                );
                g.connect(op, MaterialSocket::Float, blend, MaterialSocket::Float);
                chain = blend;
            }
            Stage::Emissive => {
                let radius = 0.18 + spec.caustic_depth * 0.8;
                let intensity = if spec.caustics { 0.28 } else { 0.12 }
                    + if spec.self_healing { 0.16 } else { 0.0 }
                    + spec.iridescence * 0.10;
                let glow = g.add_node(MaterialOp::NeonGlow { radius, intensity });
                g.connect(chain, MaterialSocket::Color, glow, MaterialSocket::Color);
                chain = glow;
            }
        }
    }

    // Contact/crevice AO from physical surface depth on solids.
    if spec.depth_mm > 0.0 && !spec.is_liquid() {
        let shadow = g.add_node(MaterialOp::DropShadow);
        g.connect(chain, MaterialSocket::Color, shadow, MaterialSocket::Color);
        let ao_op = color_node(&mut g, [(spec.depth_mm * 0.06).clamp(0.05, 0.24); 4]);
        let blend = g.add_node(MaterialOp::LayerBlend {
            mode: BlendMode::Multiply,
        });
        g.connect(chain, MaterialSocket::Color, blend, MaterialSocket::Color);
        g.connect(shadow, MaterialSocket::Color, blend, MaterialSocket::Color);
        g.connect(ao_op, MaterialSocket::Float, blend, MaterialSocket::Float);
        chain = blend;
    }

    g.set_output(chain);
    g
}

/// Compile an ordered stage list into a WGSL [`CompiledMaterial`].
pub fn compile_graph(
    stages: &[Stage],
    spec: &MaterialSpec,
    colors: &SemanticColors,
) -> Result<CompiledMaterial, MaterialError> {
    let graph = build_graph(stages, spec, colors);
    MaterialCompiler::compile(&graph)
}

/// Physical parameter summary exposed for graph diagnostics and tests.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraphPhysicalParams {
    /// Metallic factor used by `PBRLighting` (`in.slice.x`).
    pub metallic: f32,
    /// Roughness factor used by `PBRLighting` (`in.slice.y`).
    pub roughness: f32,
    /// Opacity / transmission factor used by `PBRLighting` (`in.slice.z`).
    pub opacity: f32,
    /// Fresnel F0 from IOR or metallic albedo.
    pub f0: f32,
}

/// Derive the canonical metallic-roughness PBR parameters for a `MaterialSpec`.
pub fn physical_params(spec: &MaterialSpec, colors: &SemanticColors) -> GraphPhysicalParams {
    let metallic = metalness(spec);
    let albedo = base_albedo(spec, colors);
    let ior_f0 = if spec.refraction > 1.0 {
        let r = (spec.refraction - 1.0) / (spec.refraction + 1.0);
        r * r
    } else {
        0.04
    };
    let f0 = 0.04 * (1.0 - metallic) + ((albedo[0] + albedo[1] + albedo[2]) / 3.0) * metallic;
    GraphPhysicalParams {
        metallic,
        roughness: effective_roughness(spec),
        opacity: if spec.is_liquid() || spec.refraction > 1.0 {
            0.72 + spec.translucency * 0.2
        } else {
            1.0
        },
        f0: f0.max(ior_f0 * (1.0 - metallic)),
    }
}

/// Derive a 3D PBR [`cvkg_core::Material3D`] from the same physical constants
/// used by the composable GPU graph and the headless fallback projection.
///
/// This bridges the material system to `SoftwareRenderer::draw_mesh_3d`'s
/// Cook-Torrance metallic-roughness rasterizer: base color and emissive come
/// from the theme-derived albedo, metallic from the conductor family, roughness
/// from `MaterialSpec`, and opacity from transmission/translucency.
pub fn material_3d(spec: &MaterialSpec, colors: &SemanticColors) -> cvkg_core::Material3D {
    let params = physical_params(spec, colors);
    let albedo = base_albedo(spec, colors);
    let emissive_scale = if spec.caustics { 0.10 } else { 0.0 }
        + if spec.self_healing { 0.08 } else { 0.0 }
        + spec.iridescence * 0.06;
    let accent = [colors.accent.r, colors.accent.g, colors.accent.b];
    cvkg_core::Material3D {
        base_color: albedo,
        base_color_texture: None,
        normal_map_texture: None,
        metallic_roughness_texture: None,
        metallic: params.metallic,
        roughness: params.roughness,
        emissive: [
            accent[0] * emissive_scale,
            accent[1] * emissive_scale,
            accent[2] * emissive_scale,
        ],
        opacity: params.opacity,
        iridescence: spec.iridescence.clamp(0.0, 1.0),
        uv_scale: [1.0, 1.0],
        uv_offset: [0.0, 0.0],
    }
}
