//! Per-element isolated backdrop blur pass.
//! Copies a scissored region from the scene texture into a
//! blur target the glass pass can sample, then runs a Kawase
//! downsample chain on the copied region.

use crate::kvasir::node::{ExecutionContext, KvasirNode};
use crate::kvasir::nodes::PassId;
use crate::kvasir::resource::ResourceId;
use crate::renderer::GpuRenderer;

/// Copies a rectangular region from the scene texture into a
/// blur target resource, then runs a Kawase downsample chain.
pub struct BackdropRegionNode {
    pub inputs: Vec<ResourceId>,
    pub outputs: Vec<ResourceId>,
    /// Region in logical pixels.
    pub region: cvkg_core::Rect,
    /// Output resource ID (allocated by the graph builder).
    pub output_id: ResourceId,
}

impl BackdropRegionNode {
    pub fn new(region: cvkg_core::Rect, output_id: ResourceId) -> Self {
        Self {
            inputs: vec![crate::kvasir::nodes::RES_SCENE],
            outputs: vec![output_id],
            region,
            output_id,
        }
    }
}

impl KvasirNode for BackdropRegionNode {
    fn label(&self) -> &'static str {
        "Backdrop Region"
    }
    fn inputs(&self) -> &[ResourceId] {
        &self.inputs
    }
    fn outputs(&self) -> &[ResourceId] {
        &self.outputs
    }
    fn pass_id(&self) -> PassId {
        PassId::BackdropRegion
    }
    fn execute(&self, ctx: &mut ExecutionContext) {
        let scene_tex = match ctx.registry.get_texture(crate::kvasir::nodes::RES_SCENE) {
            Some(v) => v,
            None => {
                tracing::error!("[BackdropRegion] Missing scene texture");
                return;
            }
        };
        let scene_w = scene_tex.width();
        let scene_h = scene_tex.height();

        let scale = ctx.scale_factor;
        // Clamp the logical query rect to the physical scene bounds before
        // issuing the texture copy (out-of-bounds copy extents are invalid).
        let x0 = (self.region.x * scale).floor().max(0.0);
        let y0 = (self.region.y * scale).floor().max(0.0);
        let x1 = ((self.region.x + self.region.width) * scale)
            .ceil()
            .min(scene_w as f32);
        let y1 = ((self.region.y + self.region.height) * scale)
            .ceil()
            .min(scene_h as f32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let rx = x0 as u32;
        let ry = y0 as u32;
        let rw = (x1 - x0) as u32;
        let rh = (y1 - y0) as u32;

        // The portal blur texture is scene-sized so the glass shader can sample
        // it with ordinary normalized screen UVs; only the requested region is
        // copied/blurred, and the glass scissor limits sampling to that region.
        let needs_new = match ctx.registry.get_texture(self.output_id) {
            Some(tex) => {
                tex.width() != scene_w
                    || tex.height() != scene_h
                    || tex.format() != wgpu::TextureFormat::Rgba16Float
            }
            None => true,
        };
        if needs_new {
            ctx.registry.remove_image(self.output_id);
            // Cached mip views and bind groups still reference the old
            // texture/view; drop any belonging to this portal resource.
            {
                let mut cache = GpuRenderer::lock_or_clear_cache(&ctx.renderer.texture_view_cache);
                cache.retain(|(_, id, _), _| *id != self.output_id);
            }
            {
                let mut cache = GpuRenderer::lock_or_clear_cache(&ctx.renderer.bind_group_cache);
                cache.retain(|(_, id, _, _), _| *id != self.output_id);
            }
            let max_dim = scene_w.max(scene_h);
            let mip_level_count = if max_dim <= 1 {
                1
            } else {
                (max_dim.trailing_zeros() + 1).clamp(2, 8)
            };
            let desc = crate::kvasir::resource::ResourceDescriptor {
                label: Some(format!("Portal Backdrop Blur {}", self.output_id.0)),
                kind: crate::kvasir::resource::ResourceKind::Image {
                    format: wgpu::TextureFormat::Rgba16Float,
                    width: scene_w,
                    height: scene_h,
                    mip_level_count,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST,
                },
                lifetime: crate::kvasir::resource::ResourceLifetime::Persistent,
            };
            ctx.registry
                .allocate_image_at(self.output_id, ctx.device, &desc);
        }
        let blur_tex = match ctx.registry.get_texture(self.output_id) {
            Some(v) => v,
            None => {
                tracing::error!("[BackdropRegion] Missing blur target texture");
                return;
            }
        };

        // Phase 1: GPU copy of the scissored region from scene to blur target
        // at the same coordinates (pixel-exact copy, no shader needed).
        let dst_extent = wgpu::Extent3d {
            width: rw,
            height: rh,
            depth_or_array_layers: 1,
        };
        ctx.encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &scene_tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x: rx, y: ry, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &blur_tex,
                mip_level: 0,
                origin: wgpu::Origin3d { x: rx, y: ry, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            dst_extent,
        );

        // Phase 2: Generate mips for the blurred backdrop region.
        // This lets the glass shader sample at different blur levels.
        // We do a simple blur via a Kawase-style approach on the copied region.
        let mip_count = blur_tex.mip_level_count().min(4);
        if mip_count >= 2 {
            // Reuse persistent uniform buffer (avoids per-frame GPU allocation)
            let kawase_uniforms = &ctx.renderer.kawase_uniform_buffers;

            for mip in 1..mip_count {
                let src_view = {
                    let mut cache =
                        GpuRenderer::lock_or_clear_cache(&ctx.renderer.texture_view_cache);
                    cache
                        .entry((ctx.renderer.current_window, self.output_id, (mip - 1)))
                        .or_insert_with(|| {
                            blur_tex.create_view(&wgpu::TextureViewDescriptor {
                                label: Some(&format!("blur_region_src_mip_{}", mip - 1)),
                                base_mip_level: mip - 1,
                                mip_level_count: Some(1),
                                ..Default::default()
                            })
                        })
                        .clone()
                };
                let dst_view = {
                    let mut cache =
                        GpuRenderer::lock_or_clear_cache(&ctx.renderer.texture_view_cache);
                    cache
                        .entry((ctx.renderer.current_window, self.output_id, mip))
                        .or_insert_with(|| {
                            blur_tex.create_view(&wgpu::TextureViewDescriptor {
                                label: Some(&format!("blur_region_dst_mip_{}", mip)),
                                base_mip_level: mip,
                                mip_level_count: Some(1),
                                ..Default::default()
                            })
                        })
                        .clone()
                };

                let w = (scene_w >> mip).max(1);
                let h = (scene_h >> mip).max(1);
                let src_w = (scene_w >> (mip - 1)).max(1);
                let src_h = (scene_h >> (mip - 1)).max(1);
                let kernel = mip as f32;

                let uniform_data: [f32; 8] = [
                    src_w as f32,
                    src_h as f32,
                    (mip - 1) as f32,
                    kernel,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                // Distinct uniform buffer per mip pass (backdrop_region downsample uses slots 20..25)
                let kawase_buf =
                    &kawase_uniforms[(20 + (mip as usize - 1)).min(kawase_uniforms.len() - 1)];
                ctx.queue
                    .write_buffer(kawase_buf, 0, bytemuck::cast_slice(&uniform_data));

                let src_bg = ctx.get_or_create_bind_group(
                    (self.output_id, mip, false),
                    &ctx.renderer.kawase_bind_group_layout,
                    &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: kawase_buf,
                                offset: 0,
                                size: wgpu::BufferSize::new(32),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&ctx.renderer.sampler),
                        },
                    ],
                    Some(&format!("blur_region_kawase_bg_{}", mip)),
                );

                let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&format!("Backdrop Region Blur {}", mip)),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &dst_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                pass.set_pipeline(&ctx.renderer.kawase_down_pipeline);
                pass.set_bind_group(0, &src_bg, &[]);
                pass.draw(0..3, 0..1);
            }

            // Upsample chain
            for mip in (1..mip_count).rev() {
                let src_view = {
                    let mut cache =
                        GpuRenderer::lock_or_clear_cache(&ctx.renderer.texture_view_cache);
                    cache
                        .entry((ctx.renderer.current_window, self.output_id, mip))
                        .or_insert_with(|| {
                            blur_tex.create_view(&wgpu::TextureViewDescriptor {
                                label: Some(&format!("blur_region_src_mip_{}", mip)),
                                base_mip_level: mip,
                                mip_level_count: Some(1),
                                ..Default::default()
                            })
                        })
                        .clone()
                };
                let dst_view = {
                    let mut cache =
                        GpuRenderer::lock_or_clear_cache(&ctx.renderer.texture_view_cache);
                    cache
                        .entry((ctx.renderer.current_window, self.output_id, (mip - 1)))
                        .or_insert_with(|| {
                            blur_tex.create_view(&wgpu::TextureViewDescriptor {
                                label: Some(&format!("blur_region_dst_mip_{}", mip - 1)),
                                base_mip_level: mip - 1,
                                mip_level_count: Some(1),
                                ..Default::default()
                            })
                        })
                        .clone()
                };

                let w = (scene_w >> (mip - 1)).max(1);
                let h = (scene_h >> (mip - 1)).max(1);
                let src_w = (scene_w >> mip).max(1);
                let src_h = (scene_h >> mip).max(1);
                let kernel = mip as f32;

                let uniform_data: [f32; 8] = [
                    src_w as f32,
                    src_h as f32,
                    mip as f32,
                    kernel,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                ];
                // Distinct uniform buffer per mip pass (backdrop_region upsample uses slots 25..30)
                let kawase_buf =
                    &kawase_uniforms[(25 + (mip as usize - 1)).min(kawase_uniforms.len() - 1)];
                ctx.queue
                    .write_buffer(kawase_buf, 0, bytemuck::cast_slice(&uniform_data));

                let src_bg = ctx.get_or_create_bind_group(
                    (self.output_id, mip, true),
                    &ctx.renderer.kawase_bind_group_layout,
                    &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: kawase_buf,
                                offset: 0,
                                size: wgpu::BufferSize::new(32),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&src_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&ctx.renderer.sampler),
                        },
                    ],
                    Some(&format!("blur_region_kawase_up_bg_{}", mip)),
                );

                // Clear the destination view on load to prevent additive compounding of light during the upsample chain
                let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(&format!("Backdrop Region Blur Up {}", mip)),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &dst_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                });
                pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
                pass.set_pipeline(&ctx.renderer.kawase_up_pipeline);
                pass.set_bind_group(0, &src_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }
    }
}
