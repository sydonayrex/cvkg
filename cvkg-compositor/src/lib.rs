//! # CVKG Compositor
//!
//! Retained-mode layer orchestration engine for the CVKG UI framework.
//!
//! The compositor sits between `cvkg-vdom` and `cvkg-render-gpu`, providing:
//! - **Material Routing**: Organizes draw calls into GPU pass buckets (scene, glass, overlay).
//! - **Damage Tracking**: Tracks which layers changed to avoid re-recording static content.
//! - **Layer Orchestration**: Maintains a retained `LayerTree` with Z-sorting and hierarchy.
//!
//! ## Architecture
//!
//! ```text
//! VDom → LayerTreeBuilder → CompositorEngine → GpuRenderer
//!                                    │
//!                          ┌─────────┼─────────┐
//!                          ▼         ▼         ▼
//!                     scene_cmds  glass_cmds  overlay_cmds
//!                          │         │         │
//!                          ▼         ▼         ▼
//!                     ┌─────────────────────────────┐
//!                     │  Backdrop Capture Pipeline  │
//!                     │  (Scene→Blur→Composite→UI)  │
//!                     └─────────────────────────────┘
//! ```

pub mod engine;
pub mod layer;
pub mod template;

// Re-export primary types for convenience.
pub use engine::{CommandBuckets, CompositorEngine, DamageInfo, RenderCommand, RoutedDrawCommand};
pub use layer::{DrawCommand, Layer, LayerId, LayerTree, Material};
pub use template::{RenderTemplate, TemplateError};

/// Current version of the cvkg-compositor crate.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod smoke_tests {
    use super::*;

    #[test]
    fn compositor_engine_constructs() {
        let engine = CompositorEngine::new();
        let _ = engine; // just verify it constructs without panicking
    }

    #[test]
    fn command_buckets_default_is_empty() {
        let buckets = CommandBuckets::default();
        assert!(buckets.is_empty());
        assert_eq!(buckets.total_count(), 0);
    }

    #[test]
    fn needs_reflatten_static_after_frame() {
        // Regression C1: needs_reflatten must be false after a full
        // flatten+end_frame for UNCHANGED static content. The old logic compared
        // the tree generation (which advances every end_frame) against the last
        // flatten generation, so it returned true every frame — forcing a full
        // re-flatten of static UI.
        let mut engine = CompositorEngine::new();

        let layer = Layer {
            id: LayerId(1),
            ..Default::default()
        };
        engine.create_layer(layer);
        engine.set_roots(vec![LayerId(1)]);

        // First flatten flags work; after end_frame nothing is dirty.
        assert!(engine.needs_reflatten());
        let _buckets = engine.flatten_and_route();
        engine.end_frame();

        // Static content: no more re-flatten until something changes.
        assert!(
            !engine.needs_reflatten(),
            "static content should not require re-flatten after a frame"
        );

        // A real content change (mark_dirty) must re-arm it.
        engine.mark_dirty(LayerId(1));
        assert!(engine.needs_reflatten());
        let _buckets = engine.flatten_and_route();
        engine.end_frame();
        assert!(!engine.needs_reflatten());
    }

    fn layer_with_one_draw(id: LayerId, material: Material) -> Layer {
        Layer {
            id,
            material,
            draw_list: vec![DrawCommand {
                texture_id: None,
                scissor_rect: None,
                index_start: 0,
                index_count: 3,
                instance_id: 0,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn damage_info_reports_and_clears_dirty_layers() {
        let mut engine = CompositorEngine::new();

        // Creating a layer is a structural change: it is reported as dirty
        // and forces a full rebuild.
        engine.create_layer(Layer {
            id: LayerId(7),
            ..Default::default()
        });
        assert_eq!(engine.damage_info().dirty_layers, vec![LayerId(7)]);
        assert!(engine.damage_info().full_rebuild_needed);

        // Flattening consumes the damage for the frame.
        let _ = engine.flatten_and_route();
        assert!(engine.damage_info().dirty_layers.is_empty());
        assert!(!engine.damage_info().full_rebuild_needed);

        // A content change marks the layer dirty but is NOT structural, so it
        // must not force a full rebuild.
        engine.mark_dirty(LayerId(7));
        assert_eq!(engine.damage_info().dirty_layers, vec![LayerId(7)]);
        assert!(!engine.damage_info().full_rebuild_needed);

        let _ = engine.flatten_and_route();
        assert!(engine.damage_info().dirty_layers.is_empty());
    }

    #[test]
    fn mark_dirty_unknown_layer_is_ignored() {
        let mut engine = CompositorEngine::new();
        engine.mark_dirty(LayerId(999));
        assert!(engine.damage_info().dirty_layers.is_empty());
        assert!(!engine.damage_info().full_rebuild_needed);
    }

    #[test]
    fn flatten_routes_draw_commands_by_material() {
        let mut engine = CompositorEngine::new();
        engine.create_layer(layer_with_one_draw(LayerId(1), Material::Opaque));
        engine.create_layer(layer_with_one_draw(
            LayerId(2),
            Material::Glass {
                blur_radius: 8.0,
                depth_index: 0,
            },
        ));
        engine.create_layer(layer_with_one_draw(LayerId(3), Material::Overlay));
        engine.set_roots(vec![LayerId(1), LayerId(2), LayerId(3)]);

        let buckets = engine.flatten_and_route();

        let source_of = |commands: &[RenderCommand]| -> Option<LayerId> {
            match commands {
                [RenderCommand::Draw(routed)] => Some(routed.source_layer),
                _ => None,
            }
        };
        assert_eq!(source_of(&buckets.scene_commands), Some(LayerId(1)));
        assert_eq!(source_of(&buckets.glass_commands), Some(LayerId(2)));
        assert_eq!(source_of(&buckets.overlay_commands), Some(LayerId(3)));
    }

    fn draw_layer(id: LayerId, material: Material) -> Layer {
        layer_with_one_draw(id, material)
    }

    #[test]
    fn children_flatten_in_painter_order() {
        let mut engine = CompositorEngine::new();
        engine.create_layer(draw_layer(LayerId(1), Material::Opaque));
        engine.create_layer(draw_layer(LayerId(2), Material::Opaque));
        engine.create_layer(draw_layer(LayerId(3), Material::Opaque));
        if let Some(l) = engine.layer_tree_mut().get_layer_mut(LayerId(1)) {
            l.children = vec![LayerId(2), LayerId(3)];
        }
        engine.set_roots(vec![LayerId(1)]);

        let buckets = engine.flatten_and_route();
        let order: Vec<LayerId> = buckets
            .scene_commands
            .iter()
            .filter_map(|c| match c {
                RenderCommand::Draw(d) => Some(d.source_layer),
                _ => None,
            })
            .collect();
        assert_eq!(order, vec![LayerId(1), LayerId(2), LayerId(3)]);
    }

    #[test]
    fn empty_tree_flatten_clears_damage_and_missing_remove_is_silent() {
        let mut engine = CompositorEngine::new();
        engine.create_layer(draw_layer(LayerId(5), Material::Opaque));
        engine.remove_layer(LayerId(5));
        assert!(engine.damage_info().dirty_layers.contains(&LayerId(5)));
        let _ = engine.flatten_and_route();
        assert!(engine.damage_info().dirty_layers.is_empty());
        assert!(!engine.damage_info().full_rebuild_needed);

        engine.remove_layer(LayerId(999));
        assert!(engine.damage_info().dirty_layers.is_empty());
    }

    #[test]
    fn template_roundtrip_preserves_isolated_and_shader_effect() {
        let mut tree = LayerTree::new();
        let mut a = Layer {
            id: LayerId(10),
            material: Material::Isolated,
            ..Default::default()
        };
        a.children = vec![LayerId(11)];
        tree.insert_layer(a);
        tree.insert_layer(Layer {
            id: LayerId(11),
            material: Material::ShaderEffect {
                effect_name: "HeatShimmer".into(),
                params_json: "{\"strength\":0.5}".into(),
            },
            ..Default::default()
        });
        tree.set_roots(vec![LayerId(10)]);

        let template = RenderTemplate::capture(&tree);
        let json = serde_json::to_string(&template).unwrap_or_else(|e| panic!("serialize: {e}"));
        let decoded: RenderTemplate =
            serde_json::from_str(&json).unwrap_or_else(|e| panic!("deserialize: {e}"));
        let replayed = decoded.replay();
        assert_eq!(
            replayed.get_layer(LayerId(10)).map(|l| l.material.clone()),
            Some(Material::Isolated)
        );
        assert_eq!(
            replayed.get_layer(LayerId(11)).map(|l| l.material.clone()),
            Some(Material::ShaderEffect {
                effect_name: "HeatShimmer".into(),
                params_json: "{\"strength\":0.5}".into(),
            })
        );
    }

    #[test]
    fn layer_tree_dirty_generation_and_id_allocation() {
        let mut tree = LayerTree::new();
        tree.insert_layer(Layer {
            id: LayerId(50),
            ..Default::default()
        });
        assert!(tree.is_dirty(LayerId(50), tree.generation()));
        tree.mark_dirty(LayerId(50));
        assert!(tree.is_dirty(LayerId(50), tree.generation()));
        tree.advance_generation();
        assert_eq!(tree.allocate_id(), LayerId(51));
    }
}
