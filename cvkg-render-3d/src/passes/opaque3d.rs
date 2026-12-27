//! Opaque 3D render pass Kvasir node — renders 3D meshes with PBR shading and shadow sampling.

use cvkg_render_gpu::kvasir::nodes::PassId;
use cvkg_render_gpu::kvasir::{ExecutionContext, KvasirNode, ResourceId};
use cvkg_render_gpu::passes::shadow::{DirectionalLight, GpuMesh3d};

/// Opaque 3D render pass node — renders 3D meshes with PBR shading and PCF shadow sampling.
pub struct Opaque3dNode {
    /// GPU-ready mesh instances to render.
    pub mesh_instances: Vec<GpuMesh3d>,
    /// Active directional light for shading.
    pub light: DirectionalLight,
    /// Shadow map resource to sample for shadow attenuation.
    pub shadow_map: ResourceId,
}

impl KvasirNode for Opaque3dNode {
    fn label(&self) -> &'static str {
        "Opaque3d"
    }

    fn inputs(&self) -> &[ResourceId] {
        &[]
    }

    fn outputs(&self) -> &[ResourceId] {
        &[]
    }

    fn pass_id(&self) -> PassId {
        PassId::Opaque3d
    }

    fn execute(&self, ctx: &mut ExecutionContext) {
        // Delegate to the audited GPU renderer implementation: it creates the
        // PBR material bind group/sample bindings and uses the single-sample
        // depth buffer and skinned vertex buffers correctly.
        let node = cvkg_render_gpu::passes::opaque3d::Opaque3dNode {
            mesh_instances: self.mesh_instances.clone(),
            light: self.light,
            shadow_map: self.shadow_map,
        };
        node.execute(ctx);
    }
}
