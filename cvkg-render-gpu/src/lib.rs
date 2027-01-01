#![recursion_limit = "256"]
//! wgpu renderer for CVKG.
//!
//! Owns GPU pipelines/resources and renders CVKG scene/SVG/material output across
//! native and WebGPU backends.
//!
//! # CVKG Agentic Development Guidelines (v1.2)
//!
//! All AI agents contributing to this crate MUST follow ALL seven rules:
//!
//! ── Karpathy Guidelines (1–4) ────────────────────────────────────────────
//! 1. THINK FIRST     -- State assumptions. Surface ambiguity. Push back on complexity.
//! 2. STAY SIMPLE     -- Minimum code. No speculative features. No unasked-for abstractions.
//! 3. BE SURGICAL     -- Touch only what's required. Own your orphans. Don't improve neighbors.
//! 4. VERIFY GOALS    -- Turn tasks into checkable criteria. Loop until they pass. Never commit broken.
//!
//! ── CVKG Extended Protocols (5–7) ────────────────────────────────────────
//! 5. TRIPLE-PASS     -- Read the target, its surrounding context, and its full call graph
//!                      at least THREE TIMES before making any edit or revision.
//! 6. COMMENT ALL     -- Every major pub fn, unsafe block, and non-trivial algorithm in
//!                      every .rs/.ts/.h/.wgsl file MUST have a descriptive doc comment.
//!                      Comments describe WHY and WHAT CONTRACT, not HOW mechanically.
//! 7. MONITOR LOOPS   -- Check every tool call / command for progress every 30 seconds.
//!                      After 3 consecutive identical failures, stop, write BLOCKED.md,
//!                      and move to unblocked work. Never silently accept a broken state.
//!
//! Sources:
//!   Karpathy: https://github.com/multica-ai/andrej-karpathy-skills
//!   CVKG Extended: Section 2 of the CVKG Design Specification
#![allow(
    clippy::type_complexity,
    clippy::unwrap_or_default,
    dead_code,
    unused_variables,
    unused_imports,
    unused_mut,
    unused_parens
)]

pub mod error;
#[cfg(feature = "hot-patching")]
pub mod hot_patch;
pub mod kvasir;
mod material;
// P0-3: single source of truth for composed WGSL programs (runtime + tests).
pub(crate) mod shader_composition;
// P1-4: wasm-safe clock used by renderer timestamps.
pub(crate) mod time_util;

// Re-export material types for downstream users
pub use material::builtins;
pub use material::{
    BlendMode, CompiledMaterial, MaterialCompiler, MaterialError, MaterialGraph, MaterialOp,
    MaterialSocket,
};

pub mod accessibility;
pub mod ai;
mod api;
pub mod draw;
pub mod filter;
pub mod passes;
pub mod pyramid;
pub mod renderer;
mod surtr_util;
pub mod types;
pub mod vertex;

pub mod heim;
pub use heim::SkylinePacker;

// P1-1 (phase 6): subsystems module. Each subsystem (config,
// geometry, text, svg, particles) is a self-contained module
// that can be tested, reviewed, and modified in isolation.
pub mod subsystems;
pub use subsystems::RendererConfig;

#[cfg(test)]
mod tests {
    use super::*;

    use super::heim::SkylinePacker;

    #[test]
    fn test_shelf_packer_basic() {
        let mut packer = SkylinePacker::new(100, 100);
        assert_eq!(packer.pack(10, 10), Some((0, 0)));
        assert_eq!(packer.pack(20, 15), Some((10 + SkylinePacker::PADDING, 0)));
    }

    #[test]
    fn test_shelf_packer_wrap() {
        let mut packer = SkylinePacker::new(100, 100);
        packer.pack(60, 10);
        assert_eq!(packer.pack(50, 20), Some((0, 10 + SkylinePacker::PADDING)));
    }

    #[test]
    fn test_parse_svg_animations() {
        let svg = r##"
            <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
                <g id="spinner">
                    <animateTransform attributeName="transform" type="rotate" from="0" to="360" dur="2s" />
                </g>
                <circle id="pulse">
                    <animate attributeName="opacity" from="0.5" to="1.0" dur="0.5s" />
                </circle>
                <!-- Edge cases: xlink:href, ms suffix, values list -->
                <rect>
                    <animate xlink:href="#myRect" attributeName="x" values="10; 20; 30" dur="500ms" />
                </rect>
            </svg>
        "##;
        let anims = draw::parse_svg_animations(svg.as_bytes());
        assert_eq!(anims.len(), 3);

        assert_eq!(anims[0].target_id, "spinner");
        assert_eq!(anims[0].keyframe_values, vec![0.0, 360.0]);

        assert_eq!(anims[1].target_id, "pulse");
        assert_eq!(anims[1].attribute_name, "opacity");
        assert_eq!(anims[1].duration, 0.5);
        assert_eq!(anims[1].keyframe_values, vec![0.5, 1.0]);

        assert_eq!(anims[2].target_id, "myRect");
        assert_eq!(anims[2].attribute_name, "x");
        assert_eq!(anims[2].duration, 0.5); // 500ms parsed as 0.5
        assert_eq!(anims[2].keyframe_values, vec![10.0, 20.0, 30.0]);
    }

    #[test]
    fn test_shelf_packer_full() {
        let mut packer = SkylinePacker::new(10, 10);
        assert_eq!(packer.pack(11, 5), None);
        assert_eq!(packer.pack(5, 11), None);
    }
}

// P1-12 fix: on wasm32/WebGL2, texture binding arrays are not supported.
// The bind group layout uses count: None (single texture) on WASM, so the
// WGSL must declare t_diffuse as a single texture, not a binding_array.
// We swap the three affected WGSL files (common, material_opaque, bloom)
// to WASM-specific variants on wasm32 targets. All other shader files
// (shapes, material_glass, bifrost, color_blind, tonemap, particles) are
// the same on both targets.
#[cfg(target_arch = "wasm32")]
pub(crate) const WGSL_COMMON: &str = include_str!("shaders/common_wasm.wgsl");
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WGSL_COMMON: &str = include_str!("shaders/common.wgsl");

pub(crate) const WGSL_SHAPES: &str = include_str!("shaders/shapes.wgsl");

#[cfg(target_arch = "wasm32")]
pub(crate) const WGSL_MATERIAL_OPAQUE: &str = include_str!("shaders/material_opaque_wasm.wgsl");
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WGSL_MATERIAL_OPAQUE: &str = include_str!("shaders/material_opaque.wgsl");

pub(crate) const WGSL_MATERIAL_GLASS: &str = include_str!("shaders/material_glass.wgsl");
pub(crate) const WGSL_MATERIAL_PBR: &str = include_str!("shaders/material_pbr.wgsl");
pub(crate) const WGSL_MATERIAL_SHADOW: &str = include_str!("shaders/material_shadow.wgsl");
pub(crate) const WGSL_UI_PANEL: &str = include_str!("shaders/ui_panel.wgsl");
pub(crate) const WGSL_BIFROST: &str = include_str!("shaders/bifrost.wgsl");

#[cfg(target_arch = "wasm32")]
pub(crate) const WGSL_BLOOM: &str = include_str!("shaders/bloom_wasm.wgsl");
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WGSL_BLOOM: &str = include_str!("shaders/bloom.wgsl");

pub(crate) const WGSL_COLOR_BLIND: &str = include_str!("shaders/color_blind.wgsl");
pub(crate) const WGSL_TONEMAP: &str = include_str!("shaders/tonemap.wgsl");
pub(crate) const WGSL_PARTICLES: &str = include_str!("shaders/particles.wgsl");
pub(crate) const WGSL_SKINNING: &str = include_str!("shaders/skinning.wgsl");

/// Select the texture binding resource for the active device capabilities.
///
/// WebGPU on wasm (and native adapters without `TEXTURE_BINDING_ARRAY`, such
/// as CI/llvmpipe) has no binding-array support: the bind group layout declares
/// a *single* texture and must be given one `TextureView`. Devices with the
/// feature use the array form. Keeping the choice in one helper prevents
/// `create_bind_group` from panicking when the feature is unavailable.
pub(crate) fn texture_binding<'a>(
    use_binding_arrays: bool,
    views: &'a [&'a wgpu::TextureView],
) -> wgpu::BindingResource<'a> {
    if use_binding_arrays {
        wgpu::BindingResource::TextureViewArray(views)
    } else {
        wgpu::BindingResource::TextureView(views[0])
    }
}

pub mod color_blindness;

// Re-export ColorBlindMode for downstream users
pub use color_blindness::ColorBlindMode;

// ShieldWall -- re-export AccessKit types so callers can build tree updates
// without depending on accesskit directly.
pub use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node, NodeId, Role, Tree,
    TreeId, TreeUpdate,
};
pub use accesskit_winit::Adapter as ShieldWallAdapter;

// Re-export ColorTheme and SceneUniforms for cvkg-render-gpu users
pub use cvkg_core::{ColorTheme, SceneUniforms};

pub use renderer::GpuRenderer;

/// Probe for a usable wgpu adapter with a hard timeout.
///
/// GPU-dependent tests call this before `GpuRenderer::forge_headless`: on hosts
/// without an adapter, adapter requests can block forever. This function moves
/// the request to a worker thread and reports `false` after `timeout`, so test
/// binaries can skip instead of hanging.
pub fn gpu_adapter_available(timeout: std::time::Duration) -> bool {
    use std::sync::mpsc;

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            flags: wgpu::InstanceFlags::default(),
            backend_options: wgpu::BackendOptions::default(),
            display: None,
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        });
        let adapter =
            futures::executor::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
                        apply_limit_buckets: false,
}))
            .ok()
            .or_else(|| {
                futures::executor::block_on(instance.request_adapter(
                    &wgpu::RequestAdapterOptions {
                        power_preference: wgpu::PowerPreference::LowPower,
                        compatible_surface: None,
                        force_fallback_adapter: false,
                                        apply_limit_buckets: false,
},
                ))
                .ok()
            });
        let ok = adapter
            .map(|a| {
                let info = a.get_info();
                // Software/CPU adapters (lavapipe, llvmpipe, SwiftShader) may report
                // "available" but are too limited/unstable for the advanced GPU
                // integration tests on CI runners.
                !matches!(info.device_type, wgpu::DeviceType::Cpu)
                    && !info.name.to_lowercase().contains("llvmpipe")
                    && !info.name.to_lowercase().contains("lavapipe")
                    && !info.name.to_lowercase().contains("swiftshader")
                    && !info.name.to_lowercase().contains("software")
            })
            .unwrap_or(false);
        let _ = tx.send(ok);
    });
    rx.recv_timeout(timeout).unwrap_or(false)
}

// P1-35: SVG filter graph integration (moved to filter/ module)
pub use types::{SdfPanelInstance, SvgAnimation, SvgModel, UiPanelGlobals};
pub use vertex::{InstanceData, InstanceData3D, Vertex};

/// Re-export PassNode for convenience.
pub use cvkg_core::PassNode;

/// Frame manifest for cvkg-render-gpu.
/// Contributes: Render + Composite phases.
pub const MANIFEST: cvkg_core::FrameManifest = cvkg_core::FrameManifest {
    phase_contributions: &[
        cvkg_core::FramePhase::Render,
        cvkg_core::FramePhase::Composite,
    ],
    pass_nodes: &[
        cvkg_core::PassNodeDescriptor {
            id: "geometry",
            label: "Geometry Pass (Opaque)",
            inputs: &[],
            outputs: &["scene_color", "scene_depth"],
            after: &[],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::geometry::GeometryNode::new())
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "shadow",
            label: "Shadow Pass (Depth-Only)",
            inputs: &[],
            outputs: &["shadow_map"],
            after: &[],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::shadow::ShadowNode {
                    light: crate::passes::shadow::DirectionalLight::default(),
                    shadow_map: crate::kvasir::ResourceId(0),
                    mesh_instances: Vec::new(),
                    cascade_splits: [8.0, 25.0, 70.0, 200.0],
                    camera_view_proj: glam::Mat4::IDENTITY,
                })
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "opaque3d",
            label: "Opaque 3D Pass (PBR + Shadows)",
            inputs: &["shadow_map"],
            outputs: &["scene_color"],
            after: &["shadow"],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::opaque3d::Opaque3dNode {
                    mesh_instances: Vec::new(),
                    light: crate::passes::shadow::DirectionalLight::default(),
                    shadow_map: crate::kvasir::ResourceId(0),
                })
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "ui",
            label: "UI Compositing",
            inputs: &["scene_color", "scene_depth"],
            outputs: &["ui_output"],
            after: &["geometry"],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::ui::UINode::new())
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "bloom_extract",
            label: "Bloom Extract",
            inputs: &["ui_output"],
            outputs: &["bloom_src"],
            after: &["ui"],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::bloom::BloomExtractNode::new())
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "volumetric",
            label: "Volumetric Raymarching",
            inputs: &["scene_color"],
            outputs: &["scene_color"],
            after: &["geometry"],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::volumetric::VolumetricNode::new())
            },
        },
        cvkg_core::PassNodeDescriptor {
            id: "accessibility",
            label: "Accessibility Transform",
            inputs: &["scene_color"],
            outputs: &["scene_color"],
            after: &["bloom_extract"],
            constructor: || -> Box<dyn cvkg_core::PassNode> {
                Box::new(crate::passes::accessibility::AccessibilityNode::new())
            },
        },
    ],
    time_budget_requests: &[
        cvkg_core::TimeBudgetRequest {
            phase: cvkg_core::FramePhase::Render,
            time_slice_us: 8000,
            skippable: false,
            name: "render_gpu",
        },
        cvkg_core::TimeBudgetRequest {
            phase: cvkg_core::FramePhase::Composite,
            time_slice_us: 4000,
            skippable: false,
            name: "composite_gpu",
        },
    ],
};

#[cfg(test)]
mod ui_panel_shader_tests {
    use super::*;

    #[test]
    fn ui_panel_wgsl_validates_with_naga() {
        let mut frontend = naga::front::wgsl::Frontend::new();
        let module = frontend
            .parse(WGSL_UI_PANEL)
            .expect("ui_panel.wgsl parses cleanly");
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("ui_panel.wgsl validates");
        assert!(WGSL_UI_PANEL.contains("sd_rounded_box"));
        assert!(WGSL_UI_PANEL.contains("fwidth(dist)"));
        assert!(WGSL_UI_PANEL.contains("glaze_height"));
        assert!(WGSL_UI_PANEL.contains("apply_grade"));
    }

    #[test]
    fn sdf_panel_instance_maps_material_ids() {
        let p = cvkg_core::SdfPanel::smoked(cvkg_core::Rect::new(10.0, 20.0, 300.0, 80.0));
        assert_eq!(SdfPanelInstance::from_core(&p).params[2], 1.0);
        assert_eq!(
            SdfPanelInstance::from_core(&cvkg_core::SdfPanel::ceramic(p.rect)).params[2],
            2.0
        );
        assert_eq!(SdfPanelInstance::desc().array_stride, 96);
        assert_eq!(SdfPanelInstance::desc().attributes.len(), 6);
        assert_eq!(std::mem::size_of::<UiPanelGlobals>(), 48);
        // WGSL Globals layout: vec2 @0, vec2 @8, vec2 @16, f32 @24, f32 @28,
        // vec4 (16-byte aligned) @32; total 48. Verified field-by-field.
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, screen_size), 0);
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, pointer_pos), 8);
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, pointer_vel), 16);
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, exposure), 24);
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, ceramic_viscosity), 28);
        assert_eq!(std::mem::offset_of!(UiPanelGlobals, color_grade), 32);
    }
}

#[cfg(test)]
mod shader_validation_tests {
    fn assert_valid_wgsl(name: &str, source: &str) {
        let mut frontend = naga::front::wgsl::Frontend::new();
        let module = frontend
            .parse(source)
            .unwrap_or_else(|e| panic!("[{name}] parse failed:\n{}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("[{name}] validation failed: {e:?}"));
    }

    #[test]
    fn standalone_pipeline_shaders_validate_with_naga() {
        for (name, source) in [
            ("effects.wgsl", include_str!("shaders/effects.wgsl")),
            ("particles.wgsl", include_str!("shaders/particles.wgsl")),
            ("skinning.wgsl", include_str!("shaders/skinning.wgsl")),
            ("ssao.wgsl", include_str!("shaders/ssao.wgsl")),
            (
                "deferred_lighting.wgsl",
                include_str!("shaders/deferred_lighting.wgsl"),
            ),
            ("tonemap.wgsl", include_str!("shaders/tonemap.wgsl")),
            (
                "blur_pyramid.wgsl",
                include_str!("shaders/blur_pyramid.wgsl"),
            ),
            ("volumetric.wgsl", include_str!("shaders/volumetric.wgsl")),
            ("common.wgsl", include_str!("shaders/common.wgsl")),
            ("common_wasm.wgsl", include_str!("shaders/common_wasm.wgsl")),
        ] {
            assert_valid_wgsl(name, source);
        }
    }

    #[test]
    fn tonemap_fullscreen_vertex_covers_screen() {
        // Regression: vertex 2 used to collapse onto vertex 0, producing a
        // zero-area triangle and an empty tone-mapped frame.
        let source = include_str!("shaders/tonemap.wgsl");
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("tonemap.wgsl parse failed: {e:?}"));
        let vs = module
            .entry_points
            .iter()
            .find(|e| e.name == "vs_fullscreen")
            .unwrap_or_else(|| panic!("tonemap vs_fullscreen entry"));
        assert_eq!(vs.stage, naga::ShaderStage::Vertex);
        assert!(source.contains("f32(i32(vid) / 2) * 4.0 - 1.0"));
        assert!(source.contains("f32(i32(vid) % 2) * 4.0 - 1.0"));
    }
}
