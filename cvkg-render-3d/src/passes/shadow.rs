//! Shadow pass Kvasir node — renders depth-only shadow map from light's perspective.

use cvkg_render_gpu::kvasir::nodes::PassId;
use cvkg_render_gpu::kvasir::{ExecutionContext, KvasirNode, ResourceId};
use cvkg_render_gpu::passes::shadow::{DirectionalLight, GpuMesh3d};

/// Shadow pass node — renders depth-only shadow map from light's perspective.
pub struct ShadowNode {
    pub light: DirectionalLight,
    pub shadow_map: ResourceId,
    /// GPU-ready mesh instances to render into the shadow map.
    pub mesh_instances: Vec<GpuMesh3d>,
    /// Bounds of the scene - used for light VP computation.
    pub scene_radius: f32,
}

impl KvasirNode for ShadowNode {
    fn label(&self) -> &'static str {
        "ShadowPass"
    }

    fn inputs(&self) -> &[ResourceId] {
        &[]
    }

    fn outputs(&self) -> &[ResourceId] {
        std::slice::from_ref(&self.shadow_map)
    }

    fn pass_id(&self) -> PassId {
        PassId::Shadow
    }

    fn execute(&self, ctx: &mut ExecutionContext) {
        let light_dir = self.light.direction.normalize();
        let scene_center = glam::Vec3::ZERO;
        let light_pos = scene_center + light_dir * self.scene_radius * 2.0;
        let light_view =
            glam::camera::lh::view::look_at_mat4(light_pos, scene_center, glam::Vec3::Y);

        let r = self.scene_radius;
        let light_proj = glam::camera::lh::proj::directx::orthographic(
            -r,
            r,
            -r,
            r,
            0.0,
            self.scene_radius * 4.0,
        );
        let light_vp = light_proj * light_view;

        tracing::info!(
            "ShadowNode::execute — light_vp computed, instances={}, shadow_map={:?}, light_dir=({:.2},{:.2},{:.2})",
            self.mesh_instances.len(),
            self.shadow_map,
            light_dir.x,
            light_dir.y,
            light_dir.z,
        );

        let shadow_view = match ctx.registry.get_texture_view(self.shadow_map) {
            Some(v) => v,
            None => {
                tracing::error!(
                    "ShadowNode: missing shadow map texture view for {:?}",
                    self.shadow_map
                );
                return;
            }
        };

        // Upload light VP to the renderer's scene uniforms at the field's real
        // offset (the previous hardcoded 144 corrupted an unrelated field).
        let light_vp_offset = std::mem::offset_of!(cvkg_core::SceneUniforms, light_vp) as u64;
        ctx.queue.write_buffer(
            ctx.renderer.scene_buffer(),
            light_vp_offset,
            bytemuck::bytes_of(&light_vp),
        );

        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Shadow Pass (Depth-Only)"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &shadow_view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        // Bind the shadow pipeline and the scene uniform group (group 2).
        pass.set_pipeline(ctx.renderer.shadow_pipeline());
        pass.set_bind_group(2, ctx.renderer.berserker_bind_group(), &[]);
        if let Some(inst_buffer) = ctx.renderer.instance_buffer_3d() {
            pass.set_vertex_buffer(1, inst_buffer.slice(..));
        } else {
            tracing::warn!("ShadowNode: renderer has no 3D instance buffer");
            return;
        }

        for mesh in self.mesh_instances.iter() {
            if let Some(skinned) = &mesh.skinned_buffer {
                pass.set_vertex_buffer(0, skinned.slice(..));
            } else {
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            }
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            let inst = mesh.instance_index;
            pass.draw_indexed(0..mesh.index_count, 0, inst..(inst + 1));
        }
    }
}
