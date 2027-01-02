use super::GpuRenderer;
use super::context_helpers::create_surface_context;
use crate::types::DrawCall;
use crate::vertex::{InstanceData, InstanceData3D, Vertex, Vertex3D};
use cvkg_core::{Rect, Renderer};
use std::sync::Arc;

fn non_empty_buffer_size(bytes_len: u64, kind: &str) -> wgpu::BufferSize {
    wgpu::BufferSize::new(bytes_len)
        .unwrap_or_else(|| panic!("invariant: non-empty {kind} upload has non-zero byte length"))
}

impl GpuRenderer {
    /// begin_frame_headless -- Strike the flaming sword to begin a new GPU frame for headless rendering.
    pub fn begin_frame_headless(&mut self) -> wgpu::CommandEncoder {
        self.current_window = None;
        self.compositor_index_cursor = self.indices.len() as u32;
        self.reset_frame_state();

        // Recall staging belt buffers so they can be reused for vertex upload
        self.staging_belt.recall();

        let ctx = self
            .headless_context
            .as_ref()
            .expect("Headless context not initialized");
        let time = crate::time_util::elapsed_since(&self.start_time);
        let logical_w = ctx.width as f32 / ctx.scale_factor;
        let logical_h = ctx.height as f32 / ctx.scale_factor;
        let dt = time - self.current_scene.time;
        self.current_scene.time = time;
        self.current_scene.delta_time = dt;
        self.current_scene.resolution = [logical_w, logical_h];
        self.current_scene.scale_factor = ctx.scale_factor;
        self.current_scene.proj = glam::camera::lh::proj::directx::orthographic(
            0.0, logical_w, logical_h, 0.0, -1000.0, 1000.0,
        );

        self.queue.write_buffer(
            &self.scene_buffer,
            0,
            bytemuck::bytes_of(&self.current_scene),
        );

        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Surtr Headless Command Encoder"),
            })
    }

    /// Reset per-frame state shared by both `begin_frame` and `begin_frame_headless`.
    /// Factored out to avoid the copy-paste duplication hazard identified in the audit.
    fn reset_frame_state(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.instance_data.clear();
        self.instance_data_3d.clear();
        self.draw_calls.clear();
        self.svg.clear_filter_batches();
        self.shared_elements.clear();
        self.current_texture_id = None;
        self.current_panel_id = None;
        self.current_draw_material = cvkg_core::DrawMaterial::Opaque;
        self.current_draw_order = 0;
        self.shadow_stack.clear();
        self.panel_stack.clear();
        self.world_space_panels.clear();
        self.opacity_stack.clear();
        self.opacity_stack.push(1.0);
        self.clip_stack.clear();
        self.slice_stack.clear();
        self.transform_stack.clear();
        self.transform_stack_3d.clear();
        self.portal_regions.clear();
        self.hologram_instances.clear();
        self.pending_directional_light = None;
        self.pending_mesh_instances_3d.clear();
        self.pending_transparent_instances_3d.clear();
        self.pending_scene_radius = 100.0;
        self.current_z = 0.0;
        // The translation stack lives on the persistent GpuRenderer (the old
        // one lived on the per-frame NativeRenderer). Clear it every frame so
        // an unbalanced push cannot bias all primitives in the next frame.
        self.translation_stack.clear();
        cvkg_core::set_renderer_translation(glam::Vec2::ZERO);
        // P2-13: Always update the volumetric time uniform, even if the
        // volumetric pass is skipped by the frame budget system. This prevents
        // a visible time pop when the pass resumes after being skipped.
        let current_time = self.current_time();
        let resolution = [self.current_width() as f32, self.current_height() as f32];
        let time_uniform: [f32; 4] = [
            current_time,
            resolution[0],
            resolution[1],
            0.0, // _pad
        ];
        self.queue.write_buffer(
            &self.volumetric_uniform_buffer,
            0,
            bytemuck::cast_slice(&time_uniform),
        );

        // Clear 3D per-frame state to prevent unbounded memory growth across
        // frames and avoid state leaking from prior frames (e.g. transparent
        // meshes queued in cached-graph paths since they are only consumed
        // when the graph rebuilds via std::mem::take inside draw.rs).
        self.pending_mesh_instances_3d.clear();
        self.pending_transparent_instances_3d.clear();

        // Clear per-frame state but NOT memo_cache -- use generation counter instead
        self.frame_generation += 1;
        // Evict memo cache entries that are too old to prevent unbounded growth.
        const MAX_MEMO_AGE: u64 = 1000;
        if self.frame_generation > MAX_MEMO_AGE {
            let cutoff = self.frame_generation - MAX_MEMO_AGE;
            self.memo_cache.retain(|_, entry| entry.frame_gen >= cutoff);
        }
        self.last_frame_start = crate::time_util::now();
        self.telemetry.draw_calls = 0;
        self.telemetry.vertices = 0;
    }

    /// begin_frame -- Strike the flaming sword to begin a new GPU frame for a specific window.
    pub fn begin_frame(&mut self, window_id: winit::window::WindowId) -> wgpu::CommandEncoder {
        self.begin_frame_internal(window_id, true)
    }

    /// Begin a frame without resetting per-frame state.
    /// Used when reusing the previous frame's draw calls (view unchanged).
    pub fn begin_frame_reuse(
        &mut self,
        window_id: winit::window::WindowId,
    ) -> wgpu::CommandEncoder {
        self.begin_frame_internal(window_id, false)
    }

    fn begin_frame_internal(
        &mut self,
        window_id: winit::window::WindowId,
        reset_state: bool,
    ) -> wgpu::CommandEncoder {
        // Drain AI material channel
        if let Some(rx) = &self.ai_material_rx {
            while let Ok(res) = rx.try_recv() {
                match res {
                    Ok(_) => tracing::info!("[Surtr] Received AI generated material"),
                    Err(e) => tracing::warn!("[Surtr] AI material generation error: {:?}", e),
                }
            }
        }

        // Skuld timestamp query removed — was causing GPU sync stalls (10ms/frame)
        // and buffer mapping errors. GPU time can be profiled externally if needed.

        self.staging_belt.recall();
        self.current_window = Some(window_id);
        if reset_state {
            self.reset_frame_state();
        }

        let ctx = self
            .surfaces
            .get(&window_id)
            .expect("Window not registered");
        let time = crate::time_util::elapsed_since(&self.start_time);
        let logical_w = ctx.config.width as f32 / ctx.scale_factor;
        let logical_h = ctx.config.height as f32 / ctx.scale_factor;
        let dt = time - self.current_scene.time;
        self.current_scene.time = time;
        self.current_scene.delta_time = dt;
        self.current_scene.resolution = [logical_w, logical_h];
        self.current_scene.scale_factor = ctx.scale_factor;
        self.current_scene.proj = glam::camera::lh::proj::directx::orthographic(
            0.0, logical_w, logical_h, 0.0, -1000.0, 1000.0,
        );

        self.queue.write_buffer(
            &self.scene_buffer,
            0,
            bytemuck::bytes_of(&self.current_scene),
        );

        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Surtr Command Encoder"),
            })
    }

    /// register_window -- Attaches a new OS window to the shared GPU context.
    pub fn register_window(&mut self, window: Arc<winit::window::Window>) {
        let size = window.inner_size();
        let surface = self
            .instance
            .create_surface(window.clone())
            .expect("Failed to create surface");
        let caps = surface.get_capabilities(&self.adapter);
        // HDR (Rgba16Float) swapchain is opt-in via self.config.prefer_hdr.
        // Default false: an HDR float surface needs OS-level HDR configuration,
        // and wgpu presents with no validation error but wrong colors otherwise.
        let format = Self::select_best_surface_format(&caps.formats, self.config.prefer_hdr);

        // Uncapped-first present mode selection (Immediate > Mailbox > Fifo);
        // see `select_present_mode` in init.rs. Immediate/Mailbox are often
        // unavailable on Wayland, so this degrades to Fifo only when needed.
        let present_mode = Self::select_present_mode(&caps.present_modes);
        tracing::debug!("[GPU] Selected present mode: {present_mode:?}");

        let alpha_mode = if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PostMultiplied)
        {
            wgpu::CompositeAlphaMode::PostMultiplied
        } else if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else {
            caps.alpha_modes[0]
        };

        tracing::info!(
            "[GPU] Configuring surface: {}x{} | {:?} | {:?}",
            size.width,
            size.height,
            present_mode,
            alpha_mode
        );

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width,
            height: size.height,
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&self.device, &config);

        let ctx = create_surface_context(
            &self.device,
            surface,
            config,
            &self.env_bind_group_layout,
            &self.texture_bind_group_layout,
            window.scale_factor() as f32,
            self.quality_level.msaa_sample_count(),
            self.capability_tier.texture_array_count,
            self.use_texture_binding_arrays,
            &mut self.registry,
        );

        self.surfaces.insert(window.id(), ctx);
    }

    pub(crate) fn shatter_internal(
        &mut self,
        rect: Rect,
        pieces: u32,
        force: f32,
        color: [f32; 4],
        material_id: u32,
    ) {
        // High-Fidelity Variable Particle Density
        let count = (pieces as f32).sqrt().ceil() as u32;
        let dw = rect.width / count as f32;
        let dh = rect.height / count as f32;

        let c = self.apply_opacity(color);

        let cx = rect.x + rect.width * 0.5;
        let cy = rect.y + rect.height * 0.5;

        for y in 0..count {
            for x in 0..count {
                let init_x = rect.x + x as f32 * dw;
                let init_y = rect.y + y as f32 * dh;

                // Center of the shard relative to the card center
                let dx = (init_x + dw * 0.5) - cx;
                let dy = (init_y + dh * 0.5) - cy;
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);

                // Normal direction outwards
                let nx = dx / dist;
                let ny = dy / dist;

                // Hash-based pseudo-random variations for dispersion
                let hash =
                    ((x as f32 * 12.9898 + y as f32 * 78.233).sin().fract() * 43_758.547).fract();
                let hash2 =
                    ((x as f32 * 37.11 + y as f32 * 149.87).sin().fract() * 23_412.19).fract();

                let speed_var = 0.5 + hash * 1.5;
                let angle = ny.atan2(nx) + (hash2 - 0.5) * 0.6;
                let disp_x = angle.cos() * force * 50.0 * speed_var;
                let disp_y = angle.sin() * force * 50.0 * speed_var;

                // Downward gravity-like drift over time/force
                let gravity = force * force * 20.0;

                // Shrink shard size as it scatters away
                // Assuming max force in demo is ~6.0
                let scale_factor = (1.0 - (force / 6.0).min(1.0)).max(0.0);
                let shard_w = dw * scale_factor;
                let shard_h = dh * scale_factor;

                let displaced_x = init_x + disp_x + (dw - shard_w) * 0.5;
                let displaced_y = init_y + disp_y + gravity + (dh - shard_h) * 0.5;

                let shard_rect = Rect {
                    x: displaced_x,
                    y: displaced_y,
                    width: shard_w,
                    height: shard_h,
                };

                let uv = Rect {
                    x: x as f32 / count as f32,
                    y: y as f32 / count as f32,
                    width: 1.0 / count as f32,
                    height: 1.0 / count as f32,
                };

                self.fill_rect_with_full_params(shard_rect, c, material_id, None, force, uv);
            }
        }
    }

    pub(crate) fn recursive_bolt(
        &mut self,
        from: [f32; 2],
        to: [f32; 2],
        depth: u32,
        color: [f32; 4],
    ) {
        if depth == 0 {
            self.draw_lightning_segment(from, to, color);
            return;
        }

        let mid_x = (from[0] + to[0]) * 0.5;
        let mid_y = (from[1] + to[1]) * 0.5;

        let dx = to[0] - from[0];
        let dy = to[1] - from[1];
        let len = (dx * dx + dy * dy).sqrt();

        if len < 1e-4 {
            return;
        }

        // Perpendicular offset for jaggedness
        let offset_scale = len * 0.15;
        let seed = (from[0] * 12.9898 + from[1] * 78.233 + (depth as f32) * 37.11)
            .sin()
            .fract();
        let offset_x = -dy / len * (seed - 0.5) * offset_scale;
        let offset_y = dx / len * (seed - 0.5) * offset_scale;

        let mid = [mid_x + offset_x, mid_y + offset_y];

        self.recursive_bolt(from, mid, depth - 1, color);
        self.recursive_bolt(mid, to, depth - 1, color);

        // 20% chance of a secondary branch
        if depth > 2 && seed > 0.8 {
            let branch_to = [
                mid[0] + offset_x * 2.0 + (seed * 100.0).sin() * 50.0,
                mid[1] + offset_y * 2.0 + (seed * 100.0).cos() * 50.0,
            ];
            self.recursive_bolt(mid, branch_to, depth - 2, color);
        }
    }

    pub(crate) fn draw_lightning_segment(&mut self, from: [f32; 2], to: [f32; 2], color: [f32; 4]) {
        let dx = to[0] - from[0];
        let dy = to[1] - from[1];
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return;
        }

        let glow_width = 32.0;
        let core_width = 4.0;
        let c = self.apply_opacity(color);

        // 1. Render Volumetric Glow (Cyan)
        let gnx = -dy / len * glow_width * 0.5;
        let gny = dx / len * glow_width * 0.5;
        let gp1 = [from[0] + gnx, from[1] + gny];
        let gp2 = [to[0] + gnx, to[1] + gny];
        let gp3 = [to[0] - gnx, to[1] - gny];
        let gp4 = [from[0] - gnx, from[1] - gny];
        self.push_oriented_quad(
            [gp1, gp2, gp3, gp4],
            c,
            9,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );

        // 2. Render Blinding Core (White)
        let cnx = -dy / len * core_width * 0.5;
        let cny = dx / len * core_width * 0.5;
        let cp1 = [from[0] + cnx, from[1] + cny];
        let cp2 = [to[0] + cnx, to[1] + cny];
        let cp3 = [to[0] - cnx, to[1] - cny];
        let cp4 = [from[0] - cnx, from[1] - cny];
        self.push_oriented_quad(
            [cp1, cp2, cp3, cp4],
            [1.0, 1.0, 1.0, c[3]],
            0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
    }

    pub(crate) fn push_oriented_quad(
        &mut self,
        points: [[f32; 2]; 4],
        color: [f32; 4],
        material_id: u32,
        uv_rect: Rect,
    ) {
        let scissor = self.clip_stack.last().copied();
        let texture_id = None; // Oriented quads like lightning don't use textures yet

        let (translation, scale_transform, rotation, _, _) = self.current_transform();
        // Phase 3b/3c: components adopting local-rect semantics push
        // their node-local offset. Compose with the transform-stack
        // translation so primitives render at the parent frame.
        let renderer_translation = cvkg_core::current_renderer_translation();
        let translation = [
            translation[0] + renderer_translation.x,
            translation[1] + renderer_translation.y,
        ];
        let current_instance_data = InstanceData {
            translation,
            scale: scale_transform,
            rotation,
            blur_radius: 0.0,
            ior_override: 0.0,
            glass_intensity: 1.0,
        };

        // CRITICAL FIX: Only break batch on material/scissor/texture state changes.
        // Transform (translation/scale/rotation) is per-instance data.
        let material =
            Self::resolve_material_with_context(material_id, &self.current_draw_material);
        let final_material_id = match material {
            cvkg_core::DrawMaterial::Opaque => material_id,
            cvkg_core::DrawMaterial::TopUI => material_id,
            cvkg_core::DrawMaterial::Glass { .. } => crate::renderer::material_id::GLASS,
            cvkg_core::DrawMaterial::Blend { mode } => 7 + mode,
        };

        let last_call = self.draw_calls.last();
        // P0-1: `is_empty()` short-circuits, so `last_call` is only dereferenced
        // when present. `is_none_or` makes that invariant explicit instead of
        // relying on 22 separate `unwrap()` calls.
        let needs_new_call = self.draw_calls.is_empty()
            || self.current_texture_id != texture_id
            || last_call.is_none_or(|c| {
                c.scissor_rect != scissor
                    || c.panel_id != self.current_panel_id
                    || c.material != material
                    || {
                        let last_material = c.material;
                        matches!((material, last_material),
                            (cvkg_core::DrawMaterial::Glass { blur_radius: a, ior_override: b, glass_intensity: c },
                             cvkg_core::DrawMaterial::Glass { blur_radius: d, ior_override: e, glass_intensity: f })
                            if a != d || b != e || c != f)
                    }
            })
            || self
                .instance_data
                .last()
                .is_some_and(|prev| *prev != current_instance_data);

        if needs_new_call {
            self.current_texture_id = texture_id;
            self.instance_data.push(current_instance_data);
            self.draw_calls.push(DrawCall {
                target_id: None,
                panel_id: self.current_panel_id,
                texture_id,
                scissor_rect: scissor,
                index_start: self.indices.len() as u32,
                index_count: 0,
                instance_count: 1,
                material,
                instance_start: (self.instance_data.len() - 1) as u32,
                draw_order: 0,
            });
        }
        // Same batch: transforms are identical (split above), and the call
        // already owns one instance for the shared transform. Do not add more
        // instances here; doing so replays every quad once per primitive.

        let uvs = [
            [uv_rect.x, uv_rect.y],
            [uv_rect.x + uv_rect.width, uv_rect.y],
            [uv_rect.x + uv_rect.width, uv_rect.y + uv_rect.height],
            [uv_rect.x, uv_rect.y + uv_rect.height],
        ];

        let rect = Rect {
            x: points[0][0],
            y: points[0][1],
            width: 1.0,
            height: 1.0,
        };

        for i in 0..4 {
            let px = points[i][0];
            let py = points[i][1];

            self.vertices.push(Vertex {
                position: [px, py, 0.0],
                normal: [0.0, 0.0, 1.0],
                uv: uvs[i],
                color,
                material_id: final_material_id,
                radius: 0.0,
                slice: [0.0, 0.0, 0.0, 1.0],
                logical: [px - rect.x, py - rect.y],
                size: [rect.width, rect.height],
                clip: [-f32::INFINITY, -f32::INFINITY, f32::INFINITY, f32::INFINITY],
                tex_index: 0,
            });
        }

        // Push indices for the quad (two triangles: 0-1-2 and 0-2-3)
        let base = self.vertices.len() as u32 - 4;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);

        if let Some(call) = self.draw_calls.last_mut() {
            call.index_count += 6;
        }
    }

    pub(crate) fn get_texture_id(&mut self, name: &str) -> Option<u32> {
        self.texture_registry.get(name).copied()
    }

    /// fill_rect_with_mode -- Specialized rectangle drawing with mode-specific shader logic.
    pub fn fill_rect_with_mode(
        &mut self,
        rect: Rect,
        color: [f32; 4],
        material_id: u32,
        texture_id: Option<u32>,
    ) {
        self.fill_rect_with_full_params(
            rect,
            color,
            material_id,
            texture_id,
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
    }

    pub(crate) fn fill_rect_with_full_params(
        &mut self,
        rect: Rect,
        color: [f32; 4],
        material_id: u32,
        texture_id: Option<u32>,
        radius: f32,
        uv_rect: Rect,
    ) {
        // If a shadow is active, draw it first, offset by shadow._offset
        if let Some(shadow) = self.shadow_stack.last().copied()
            && shadow.color[3] > 0.001
        {
            let shadow_rect = Rect {
                x: rect.x + shadow._offset[0],
                y: rect.y + shadow._offset[1],
                width: rect.width,
                height: rect.height,
            };
            Renderer::draw_drop_shadow(
                self,
                shadow_rect,
                radius,
                shadow.color,
                shadow.radius,
                0.0, // Spread
            );
        }

        let slice = self
            .slice_stack
            .last()
            .copied()
            .map(|(a, o)| [a, o, 1.0, 1.0])
            .unwrap_or([0.0, 0.0, 0.0, 1.0]);
        self.fill_rect_with_full_params_and_slice(
            rect,
            color,
            material_id,
            texture_id,
            radius,
            uv_rect,
            slice,
            [0.0, 0.0],
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn fill_rect_with_full_params_and_slice(
        &mut self,
        rect: Rect,
        color: [f32; 4],
        material_id: u32,
        texture_id: Option<u32>,
        radius: f32,
        uv_rect: Rect,
        slice: [f32; 4],
        _glyph_time: [f32; 2],
    ) {
        // Pixel snapping happens exactly once, at the edge computation below:
        // x1/y1/x2/y2 are snapped independently and width/height are derived
        // from the snapped edges. Snapping x/y and width/height separately
        // (then snapping the edges again) shifted quads by up to one physical
        // pixel and, for glyph quads, misaligned the atlas cell against the
        // quad — the visible text blur on high-DPI displays.

        let scissor = self.clip_stack.last().copied();

        let material =
            Self::resolve_material_with_context(material_id, &self.current_draw_material);
        let final_material_id = match material {
            cvkg_core::DrawMaterial::Opaque => material_id,
            cvkg_core::DrawMaterial::TopUI => material_id,
            cvkg_core::DrawMaterial::Glass { .. } => crate::renderer::material_id::GLASS,
            cvkg_core::DrawMaterial::Blend { mode } => 7 + mode,
        };

        let (translation, scale_transform, rotation, _, _) = self.current_transform();
        // Phase 3b/3c: compose with the parent Renderer's translation
        // (auto-pushed by NativeRenderer::push_vnode(rect, _)).
        let renderer_translation = cvkg_core::current_renderer_translation();
        let translation = [
            translation[0] + renderer_translation.x,
            translation[1] + renderer_translation.y,
        ];
        let (blur_radius, ior_override, glass_intensity) = if let cvkg_core::DrawMaterial::Glass {
            blur_radius,
            ior_override,
            glass_intensity,
        } = material
        {
            (blur_radius, ior_override, glass_intensity)
        } else {
            (0.0, 0.0, 1.0)
        };

        let current_instance_data = InstanceData {
            translation,
            scale: scale_transform,
            rotation,
            blur_radius,
            ior_override,
            glass_intensity,
        };

        // Batching: check if we need to start a new DrawCall
        // With Texture Array, we no longer need to break batches when the texture changes,
        // as long as they are all part of the same array bind group (Group 0).
        // Each batch shares one instance transform because the draw call
        // replays the whole index range for every instance in the range. A
        // transform change must start a new batch, otherwise every quad in the
        // batch is redrawn under each transform (visible text/shape doubling).
        let last_call = self.draw_calls.last();
        // P0-1: see the sibling batching check above for the invariant.
        let needs_new_call = self.draw_calls.is_empty()
            || last_call.is_none_or(|c| {
                c.scissor_rect != scissor
                    || c.material != material
                    || c.texture_id != self.current_texture_id
                    || c.panel_id != self.current_panel_id
                    || {
                        // Check if glass/blur state changed (pipeline change)
                        let last_material = c.material;
                        matches!((material, last_material),
                            (cvkg_core::DrawMaterial::Glass { blur_radius: a, ior_override: b, glass_intensity: c },
                             cvkg_core::DrawMaterial::Glass { blur_radius: d, ior_override: e, glass_intensity: f })
                            if a != d || b != e || c != f)
                    }
            })
            || self
                .instance_data
                .last()
                .is_some_and(|prev| *prev != current_instance_data);

        if needs_new_call {
            self.current_texture_id = Some(0); // All textures are now in the binding array at Group 0
            self.instance_data.push(current_instance_data);
            self.draw_calls.push(DrawCall {
                target_id: None,
                panel_id: self.current_panel_id,
                texture_id: self.current_texture_id,
                scissor_rect: scissor,
                index_start: self.indices.len() as u32,
                index_count: 0,
                instance_count: 1,
                material,
                instance_start: (self.instance_data.len() - 1) as u32,
                draw_order: 0,
            });
        }
        // Same batch shares the call's single transform instance; each quad
        // already owns its vertices and indices and is drawn exactly once.

        let scale = self.current_scale_factor();
        let snap = |v: f32| (v * scale).round() / scale;

        let base_idx = self.vertices.len() as u32;
        let x1 = snap(rect.x);
        let y1 = snap(rect.y);
        let x2 = snap(rect.x + rect.width);
        let y2 = snap(rect.y + rect.height);
        // Derive logical extent from the snapped edges so `logical`/`size`
        // (used by the shader for rounded corners and material effects)
        // match the quad that is actually drawn.
        let width = x2 - x1;
        let height = y2 - y1;
        // Negate z-index: higher z-index should be closer (win under GreaterEqual depth test)
        let z = -self.current_z;
        let normal = [0.0, 0.0, 1.0];
        let clip_rect = self.clip_stack.last().copied().unwrap_or(cvkg_core::Rect {
            x: -10000.0,
            y: -10000.0,
            width: 20000.0,
            height: 20000.0,
        });
        let clip = [clip_rect.x, clip_rect.y, clip_rect.width, clip_rect.height];

        let tex_index = texture_id.unwrap_or(0);

        self.vertices.push(Vertex {
            position: [x1, y1, z],
            normal,
            uv: [uv_rect.x, uv_rect.y],
            color,
            material_id: final_material_id,
            radius,
            slice,
            logical: [0.0, 0.0],
            size: [width, height],
            clip,
            tex_index,
        });
        self.vertices.push(Vertex {
            position: [x2, y1, z],
            normal,
            uv: [uv_rect.x + uv_rect.width, uv_rect.y],
            color,
            material_id: final_material_id,
            radius,
            slice,
            logical: [width, 0.0],
            size: [width, height],
            clip,
            tex_index,
        });
        self.vertices.push(Vertex {
            position: [x2, y2, z],
            normal,
            uv: [uv_rect.x + uv_rect.width, uv_rect.y + uv_rect.height],
            color,
            material_id: final_material_id,
            radius,
            slice,
            logical: [width, height],
            size: [width, height],
            clip,
            tex_index,
        });
        self.vertices.push(Vertex {
            position: [x1, y2, z],
            normal,
            uv: [uv_rect.x, uv_rect.y + uv_rect.height],
            color,
            material_id: final_material_id,
            radius,
            slice,
            logical: [0.0, height],
            size: [width, height],
            clip,
            tex_index,
        });

        self.indices.extend_from_slice(&[
            base_idx,
            base_idx + 1,
            base_idx + 2,
            base_idx,
            base_idx + 2,
            base_idx + 3,
        ]);

        if let Some(call) = self.draw_calls.last_mut() {
            call.index_count += 6;
        }
    }

    /// Pass 1: Clear scene+depth, draw atmosphere, draw opaque geometry.
    /// end_frame -- Quench the blade by submitting the full Muspelheim multi-pass effect.
    ///
    /// Since the Renderer 3.0 migration, the pass sequence is driven by a Kvasir
    /// dependency graph rather than hardcoded ordering. The graph is built each
    /// frame (cheap -- just node/edge allocation), validated (cycle detection,
    /// input satisfiability), then executed. Conditional passes (glass, bloom,
    /// accessibility) are automatically eliminated when not needed.
    pub fn end_frame(&mut self, mut encoder: wgpu::CommandEncoder) {
        struct ActiveFrameResources {
            surface_texture: Option<wgpu::SurfaceTexture>,
            target_view: wgpu::TextureView,
            scene_texture: wgpu::TextureView,
            scene_msaa_texture: wgpu::TextureView,
            depth_texture_view: wgpu::TextureView,
            blur_env_bind_group_a: wgpu::BindGroup,
            blur_env_bind_group_b: wgpu::BindGroup,
            bloom_env_bind_group_a: wgpu::BindGroup,
            bloom_env_bind_group_b: wgpu::BindGroup,
        }

        let res = if let Some(window_id) = self.current_window {
            let Some(ctx) = self.surfaces.get(&window_id) else {
                tracing::error!("[GPU] Missing surface context for end_frame");
                return;
            };
            let frame = match ctx.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(t) => t,
                wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                    ctx.surface.configure(&self.device, &ctx.config);
                    t
                }
                other => {
                    tracing::warn!(
                        "[GPU] Surface texture acquisition failed ({:?}), reconfiguring surface",
                        other
                    );
                    ctx.surface.configure(&self.device, &ctx.config);
                    // Retry once after reconfiguration; if it fails again, skip the frame.
                    match ctx.surface.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(t) => t,
                        wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                            ctx.surface.configure(&self.device, &ctx.config);
                            t
                        }
                        retry_failed => {
                            tracing::error!(
                                "[GPU] Surface texture retry also failed ({:?}), skipping frame",
                                retry_failed
                            );
                            self.queue.submit(std::iter::once(encoder.finish()));
                            return;
                        }
                    }
                }
            };
            let view = frame
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());

            ActiveFrameResources {
                surface_texture: Some(frame),
                target_view: view,
                scene_texture: ctx.scene_texture.clone(),
                scene_msaa_texture: ctx.scene_msaa_texture.clone(),
                depth_texture_view: ctx.depth_texture_view.clone(),
                blur_env_bind_group_a: ctx.blur_env_bind_group_a.clone(),
                blur_env_bind_group_b: ctx.blur_env_bind_group_b.clone(),
                bloom_env_bind_group_a: ctx.bloom_env_bind_group_a.clone(),
                bloom_env_bind_group_b: ctx.bloom_env_bind_group_b.clone(),
            }
        } else {
            let Some(ctx) = self.headless_context.as_ref() else {
                tracing::error!("[GPU] No headless context for end_frame");
                return;
            };

            ActiveFrameResources {
                surface_texture: None,
                target_view: ctx.output_view.clone(),
                scene_texture: ctx.scene_texture.clone(),
                scene_msaa_texture: ctx.scene_msaa_texture.clone(),
                depth_texture_view: ctx.depth_texture_view.clone(),
                blur_env_bind_group_a: ctx.blur_env_bind_group_a.clone(),
                blur_env_bind_group_b: ctx.blur_env_bind_group_b.clone(),
                bloom_env_bind_group_a: ctx.bloom_env_bind_group_a.clone(),
                bloom_env_bind_group_b: ctx.bloom_env_bind_group_b.clone(),
            }
        };

        // Auto-flush staging belt if render_frame() was not called but geometry was queued.
        // This ensures apps that forget render_frame() still see their draw calls rendered.
        if !self.frame_rendered && (!self.vertices.is_empty() || !self.indices.is_empty()) {
            tracing::debug!(
                "[GPU] Auto-flushing staging belt in end_frame (render_frame was not called)"
            );
            let mut staging_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Surtr Auto-Flush Staging Encoder"),
                    });
            if !self.vertices.is_empty() {
                let v_bytes = bytemuck::cast_slice(&self.vertices);
                self.staging_belt
                    .write_buffer(
                        &mut staging_encoder,
                        &self.geometry_buffers.vertex_buffer,
                        0,
                        non_empty_buffer_size(v_bytes.len() as u64, "vertex"),
                    )
                    .copy_from_slice(v_bytes);
            }
            if !self.indices.is_empty() {
                let i_bytes = bytemuck::cast_slice(&self.indices);
                self.staging_belt
                    .write_buffer(
                        &mut staging_encoder,
                        &self.geometry_buffers.index_buffer,
                        0,
                        non_empty_buffer_size(i_bytes.len() as u64, "index"),
                    )
                    .copy_from_slice(i_bytes);
            }
            if !self.instance_data.is_empty() {
                let inst_bytes = bytemuck::cast_slice(&self.instance_data);
                self.staging_belt
                    .write_buffer(
                        &mut staging_encoder,
                        &self.geometry_buffers.instance_buffer,
                        0,
                        non_empty_buffer_size(inst_bytes.len() as u64, "instance"),
                    )
                    .copy_from_slice(inst_bytes);
            }
            self.staging_belt.finish();
            self.staging_command_buffers.push(staging_encoder.finish());
        }

        // ── Build and execute the Kvasir frame graph ─────────────────────────────
        let has_glass = self
            .draw_calls
            .iter()
            .any(|c| matches!(c.material, cvkg_core::DrawMaterial::Glass { .. }));
        let has_bloom = self.bloom_enabled;
        // Color-blindness is applied inside the composite shader (using the
        // color_blind uniform bound in berserker_bind_group), so the graph no
        // longer needs a separate Accessibility pass that would be overwritten
        // by the final composite.
        let has_accessibility = false;
        let has_deferred = self.deferred_enabled;

        // Keep the color-blind uniform buffer initialized and current every
        // frame, even in Normal mode (identity matrix + zero intensity).
        let color_blind_uniforms = crate::color_blindness::ColorBlindUniforms::new(
            self.color_blind_mode,
            self.color_blind_intensity,
        );
        self.queue.write_buffer(
            &self.color_blind_uniform_buffer,
            0,
            bytemuck::bytes_of(&color_blind_uniforms),
        );

        // Build the frame graph using the Kvasir helper for correct pass ordering.
        // Conditional passes (glass, bloom, accessibility) are included/excluded based on frame state.
        // This replaces the hardcoded if/else pass dispatch with a data-driven approach:
        // the graph declares which passes exist and their ordering, and we execute only enabled ones.
        //
        // NOTE: Geometry is uploaded by render_frame() via StagingBelt into staging_command_buffers.
        // Those staging commands must be submitted before the render pass encoders below, which is
        // guaranteed by inserting the render encoders after the existing staging entries (see submit block).

        let (blur_id, bloom_id) = if let Some(window_id) = self.current_window {
            let ctx = self
                .surfaces
                .get(&window_id)
                .expect("invariant: current window is registered before frame graph build");
            (ctx.blur_tex_a, ctx.bloom_tex_a)
        } else {
            let ctx = self
                .headless_context
                .as_ref()
                .expect("invariant: headless context exists for headless frame graph build");
            (ctx.blur_tex_a, ctx.bloom_tex_a)
        };
        self.registry
            .alias(crate::kvasir::nodes::RES_BLUR_A, blur_id);
        self.registry
            .alias(crate::kvasir::nodes::RES_BLOOM_A, bloom_id);
        self.registry
            .alias_view(crate::kvasir::nodes::RES_SCENE, res.scene_texture.clone());
        self.registry.alias_view(
            crate::kvasir::nodes::RES_SCENE_MSAA,
            res.scene_msaa_texture.clone(),
        );

        // G-Buffer and SSAO resource aliases for deferred rendering
        let (gbuffer_albedo, gbuffer_normal, gbuffer_motion, gbuffer_depth, ssao_tex) =
            if let Some(window_id) = self.current_window {
                let ctx = self
                    .surfaces
                    .get(&window_id)
                    .expect("invariant: current window is registered before frame graph build");
                (
                    ctx.gbuffer_albedo,
                    ctx.gbuffer_normal,
                    ctx.gbuffer_motion,
                    ctx.gbuffer_depth,
                    ctx.ssao_tex,
                )
            } else {
                let ctx = self
                    .headless_context
                    .as_ref()
                    .expect("invariant: headless context exists for headless frame graph build");
                (
                    ctx.gbuffer_albedo,
                    ctx.gbuffer_normal,
                    ctx.gbuffer_motion,
                    ctx.gbuffer_depth,
                    ctx.ssao_tex,
                )
            };
        self.registry
            .alias(crate::kvasir::nodes::RES_GBUFFER_ALBEDO, gbuffer_albedo);
        self.registry
            .alias(crate::kvasir::nodes::RES_GBUFFER_NORMAL, gbuffer_normal);
        self.registry
            .alias(crate::kvasir::nodes::RES_GBUFFER_MOTION, gbuffer_motion);
        self.registry
            .alias(crate::kvasir::nodes::RES_GBUFFER_DEPTH, gbuffer_depth);
        self.registry
            .alias(crate::kvasir::nodes::RES_SSAO_OUT, ssao_tex);

        let scale = self.current_scale_factor();
        let scale_bits = scale.to_bits();
        let active_offscreens_count = self.active_offscreens.len();
        let portal_regions_count = self.portal_regions.len();
        let width = self.current_width();
        let height = self.current_height();
        let has_volumetric = self.volumetric_enabled;

        // Compute content hashes for cache key (must match construction site)
        let mut offscreen_hash: u64 = 0;
        for offscreen in &self.active_offscreens {
            offscreen_hash = offscreen_hash.wrapping_add(
                offscreen.target_id.wrapping_mul(31)
                    ^ (offscreen.blend_mode as u64).wrapping_mul(17),
            );
        }
        let mut portal_hash: u64 = 0;
        for region in &self.portal_regions {
            portal_hash = portal_hash.wrapping_add(
                (region.x.to_bits() as u64)
                    .wrapping_mul(7)
                    .wrapping_add((region.y.to_bits() as u64).wrapping_mul(13))
                    .wrapping_add((region.width.to_bits() as u64).wrapping_mul(19))
                    .wrapping_add((region.height.to_bits() as u64).wrapping_mul(23)),
            );
        }

        let use_cache = if let Some(ref cached) = self.cached_graph_plan {
            cached.matches(
                has_glass,
                has_bloom,
                has_accessibility,
                has_volumetric,
                has_deferred,
                active_offscreens_count,
                offscreen_hash,
                portal_regions_count,
                portal_hash,
                width,
                height,
                scale_bits,
                self.material_compilation_hash,
            )
        } else {
            false
        };

        for (id, panel) in &self.world_space_panels {
            let width = (panel.world_size.0 * panel.pixels_per_unit).max(1.0) as u32;
            let height = (panel.world_size.1 * panel.pixels_per_unit).max(1.0) as u32;
            self.registry
                .allocate_offscreen(&self.device, *id, [width, height]);
        }

        self.current_scene.ibl_enabled = if has_glass { 1 } else { 0 };
        self.queue.write_buffer(
            &self.scene_buffer,
            0,
            bytemuck::bytes_of(&self.current_scene),
        );

        if !use_cache {
            let render_graph = crate::kvasir::nodes::build_render_graph(
                &crate::kvasir::nodes::RenderGraphConfig {
                    has_glass,
                    has_bloom,
                    has_accessibility,
                    has_ibl: has_glass,
                    has_volumetric,
                    has_deferred,
                    active_offscreens: &self.active_offscreens,
                    portal_regions: &self.portal_regions.iter().cloned().collect::<Vec<_>>(),
                    world_space_panels: &self.world_space_panels,
                    width,
                    height,
                    scale,
                    directional_light: self.pending_directional_light,
                    mesh_instances_3d: std::mem::take(&mut self.pending_mesh_instances_3d),
                    transparent_meshes_3d: std::mem::take(
                        &mut self.pending_transparent_instances_3d,
                    ),
                    cascade_splits: [8.0, 25.0, 70.0, 200.0],
                    camera_view_proj: self.current_scene.proj * self.current_scene.view,
                    camera_pos: glam::Vec3::from(self.current_scene.camera_pos),
                    frame_index: self.frame_counter,
                },
            );

            // Debug: log when graph is rebuilt
            tracing::trace!(
                "Building new render graph, has_volumetric={}",
                has_volumetric
            );

            let planner = crate::kvasir::planner::ExecutionPlanner::new(&render_graph);
            let compiled_plan = match planner.compile() {
                Ok(plan) => plan,
                Err(e) => {
                    tracing::error!(
                        "[Kvasir] Render graph compilation failed ({}), skipping render passes",
                        e
                    );
                    // Present the frame with whatever was rendered (stale scene or blank).
                    if let Some(surface_texture) = res.surface_texture {
                        self.queue.present(surface_texture);
                        tracing::debug!("[Surtr] Frame presented (graph compilation fallback)");
                    }
                    return;
                }
            };

            // Reuse the already-computed hashes (computed above for cache matching)
            self.cached_graph_plan = Some(crate::kvasir::graph_cache::CachedGraphPlan {
                has_glass,
                has_bloom,
                has_accessibility,
                has_volumetric,
                has_deferred,
                active_offscreens_count,
                offscreen_content_hash: offscreen_hash,
                portal_regions_count,
                portal_content_hash: portal_hash,
                width,
                height,
                scale_bits,
                material_compilation_hash: self.material_compilation_hash,
                graph: render_graph,
                plan: compiled_plan,
            });
        }

        let cached = self
            .cached_graph_plan
            .as_ref()
            .expect("invariant: frame graph plan was initialized above");
        let frame_start = self.last_frame_start;
        let budget_ms = self.frame_budget.target_ms;
        let allow_degradation = self.frame_budget.allow_degradation;

        for &node_key in &cached.plan {
            // Frame budget enforcement: if we're already over budget and degradation
            // is allowed, skip expensive COSMETIC passes (bloom, volumetric).
            //
            // P0-2 fix: BackdropBlur, BackdropRegion, and Accessibility are FUNCTIONAL
            // passes, not cosmetic effects:
            //   * BackdropBlur/BackdropRegion implement glassmorphism (frosted glass
            //     panels, modals, sidebars). Skipping them makes glass elements
            //     render as opaque solid rectangles, breaking the visual contract
            //     for any app using glass materials.
            //   * Accessibility is required for screen readers and other AT;
            //     skipping it makes the UI unusable for visually-impaired users.
            // Only BloomExtract/BloomBlur (post-processing glow) and Volumetric
            // (raymarched lighting) are true cosmetics and safe to degrade.
            if allow_degradation && budget_ms > 0.0 {
                let elapsed_ms = crate::time_util::elapsed_since(&frame_start) * 1000.0;
                if elapsed_ms > budget_ms
                    && let Some(node) = cached.graph.node(node_key)
                {
                    match node.pass_id() {
                        crate::kvasir::nodes::PassId::BloomExtract
                        | crate::kvasir::nodes::PassId::BloomBlur
                        | crate::kvasir::nodes::PassId::Volumetric => {
                            tracing::trace!(
                                "[Kvasir] Skipping {} (over budget: {:.1}ms > {:.1}ms)",
                                node.label(),
                                elapsed_ms,
                                budget_ms
                            );
                            continue;
                        }
                        _ => {} // Always run: Glass, BackdropBlur, BackdropRegion,
                                // Accessibility, Geometry, UI, Composite, Present, ...
                    }
                }
            }
            if let Some(node) = cached.graph.node(node_key) {
                tracing::trace!(
                    "Executing node: {} (allow_degradation={})",
                    node.label(),
                    allow_degradation
                );
                // SAFETY: ctx.registry borrows registry mutably while ctx.renderer
                // borrows the rest of self immutably. We split-field borrow
                // via dedicated local bindings so the borrow checker does not
                // treat the entire self as accessed simultaneously.
                let self_ref = &*self;
                let mut ctx = crate::kvasir::node::ExecutionContext {
                    device: &self_ref.device,
                    queue: &self_ref.queue,
                    encoder: &mut encoder,
                    registry: &self.registry,
                    renderer: self_ref,
                    target_view: &res.target_view,
                    depth_view: &res.depth_texture_view,
                    blur_env_bind_group_a: &res.blur_env_bind_group_a,
                    blur_env_bind_group_b: &res.blur_env_bind_group_b,
                    bloom_env_bind_group_a: &res.bloom_env_bind_group_a,
                    bloom_env_bind_group_b: &res.bloom_env_bind_group_b,
                    scale_factor: scale,
                };
                node.execute(&mut ctx);
            }
        }

        // Clear skinning buffer pairs after all nodes have executed
        // (SkinningNode dispatched compute for each pair during execution)
        self.skinning_buffer_pairs.clear();

        // ── Particle Compute Pass ──────────────────────────────────────────
        // Flush staged particles to GPU, then run compute integration.
        // Must run BEFORE the submit so particle positions are up-to-date.
        if !self.particles.staging.is_empty() || self.particles.count > 0 {
            // 1. Flush staged particles into the ring buffer
            if !self.particles.staging.is_empty() {
                let write_start = self.particles.write_head as usize;
                let write_count = self.particles.staging.len();
                let max = self.capability_tier.max_particles;

                // P1-6 fix: cap the write to max particles to prevent
                // wrap-around overlap. If write_count > max, only the
                // LAST `max` particles are kept (the most recent ones
                // are most relevant for particle effects, and the
                // earlier ones are dropped). Without this cap, if
                // write_count > max - write_start, the second chunk
                // would write past offset 0 and overlap the first
                // chunk, corrupting the buffer.
                let effective_count = write_count.min(max);
                let drop_count = write_count - effective_count;

                // Write particles in ring-buffer fashion
                let first_chunk = (max - write_start).min(effective_count);
                let bytes = bytemuck::cast_slice(
                    &self.particles.staging[drop_count..drop_count + first_chunk],
                );
                self.queue.write_buffer(
                    &self.particle_buffer,
                    (write_start * std::mem::size_of::<crate::types::GpuParticle>()) as u64,
                    bytes,
                );
                if first_chunk < effective_count {
                    let remaining = effective_count - first_chunk;
                    let bytes2 = bytemuck::cast_slice(
                        &self.particles.staging
                            [drop_count + first_chunk..drop_count + first_chunk + remaining],
                    );
                    self.queue.write_buffer(&self.particle_buffer, 0, bytes2);
                    self.particles.write_head = remaining as u32;
                } else {
                    self.particles.write_head = ((write_start + effective_count) % max) as u32;
                }
                self.particles.count =
                    (self.particles.count as usize + effective_count).min(max) as u32;
                self.particles.staging.clear();

                // Invalidate render bind group so it's recreated with new data
                self.particle_render_bind_group = None;
            }

            // 2. Run compute pass to integrate particle physics
            let dt = self.current_scene.delta_time;
            let uniforms = crate::types::ParticleUniforms { dt, _pad: [0.0; 7] };
            self.queue.write_buffer(
                &self.particle_uniform_buffer,
                0,
                bytemuck::bytes_of(&uniforms),
            );

            let compute_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Particle Compute BG"),
                layout: &self.particle_compute_bgl,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.particle_buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.particle_uniform_buffer.as_entire_binding(),
                    },
                ],
            });

            let mut compute_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Particle Compute Encoder"),
                    });
            {
                let mut cpass = compute_encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Particle Integration"),
                    ..Default::default()
                });
                cpass.set_pipeline(&self.particle_compute_pipeline);
                cpass.set_bind_group(0, &compute_bind_group, &[]);
                let workgroups = self.particles.count.div_ceil(64).max(1);
                cpass.dispatch_workgroups(workgroups, 1, 1);
            }
            self.staging_command_buffers.push(compute_encoder.finish());
        }

        // 3. Compact dead particles periodically (every 2 seconds)
        if self.particles.count > 0
            && crate::time_util::elapsed_since(&self.particles.last_compact) > 2.0
        {
            self.particles.last_compact = crate::time_util::now();
            // Read back particle data to compact dead particles
            let read_size = (self.particles.count as usize
                * std::mem::size_of::<crate::types::GpuParticle>())
                as u64;
            let staging_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Particle Compact Staging"),
                size: read_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut compact_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Particle Compact Copy"),
                    });
            compact_encoder.copy_buffer_to_buffer(
                &self.particle_buffer,
                0,
                &staging_buf,
                0,
                read_size,
            );
            self.staging_command_buffers.push(compact_encoder.finish());
            // Note: full GPU readback is expensive; in production we'd use a
            // compute compaction pass. For now, dead particles are simply
            // overwritten by new ones in the ring buffer (lifetime <= 0 causes
            // the vertex shader to output degenerate points behind the camera).
        }

        // ── Particle Render Pass ────────────────────────────────────────────
        // Render live particles as colored points to the swapchain target,
        // composited on top of the scene with additive blending.
        if self.particles.count > 0 {
            // Lazily (re)create the render bind group when staging changed
            if self.particle_render_bind_group.is_none() {
                self.particle_render_bind_group =
                    Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Particle Render BG"),
                        layout: &self.particle_render_bgl,
                        entries: &[wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.particle_buffer.as_entire_binding(),
                        }],
                    }));
            }
            if let Some(bg) = &self.particle_render_bind_group {
                let mut render_encoder =
                    self.device
                        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("Particle Render Encoder"),
                        });
                {
                    let mut rpass = render_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("Particle Render"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &res.target_view,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                            depth_slice: None,
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    rpass.set_pipeline(&self.particle_render_pipeline);
                    rpass.set_bind_group(0, bg, &[]);
                    rpass.draw(0..self.particles.count, 0..1);
                }
                self.staging_command_buffers.push(render_encoder.finish());
            }
        }

        // ── Submit ─────────────────────────────────────────────────────────────
        // staging_command_buffers already contains the geometry upload encoder from
        // render_frame() (StagingBelt). The render pass encoders must come AFTER it
        // so the GPU sees vertex/index data before the draw calls that reference it.
        self.staging_command_buffers.push(encoder.finish());

        // Skuld: Resolve timestamps (preserved from original)
        if let (Some(q), Some(b), Some(rb)) = (
            &self.skuld_queries,
            &self.skuld_buffer,
            &self.skuld_read_buffer,
        ) {
            let mut resolve_encoder =
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Skuld Resolve Encoder"),
                    });
            resolve_encoder.resolve_query_set(q, 0..2, b, 0);
            resolve_encoder.copy_buffer_to_buffer(b, 0, rb, 0, 16);
            self.staging_command_buffers.push(resolve_encoder.finish());
        }

        let cmds = std::mem::take(&mut self.staging_command_buffers);
        self.queue.submit(cmds);
        self.telemetry.frame_time_ms =
            crate::time_util::elapsed_since(&self.last_frame_start) * 1000.0;
        self.update_vram_telemetry();

        // Evict transient frame resources (portal regions, offscreen effects) back into
        // the texture pool instead of leaking GPU memory when panels are closed.
        self.registry.evict_frame_resources();

        if let Some(f) = res.surface_texture {
            self.queue.present(f);
            tracing::debug!("[Surtr] Frame presented");
        }

        self.frame_counter = self.frame_counter.wrapping_add(1);
    }

    /// Submit pre-routed draw command buckets from the cvkg-compositor.
    ///
    /// Accepts `CommandBuckets` produced by `CompositorEngine::flatten_and_route()`
    /// and submits draw calls in the correct pass order for the Backdrop Capture
    /// Architecture:
    /// 1. Scene commands (opaque) → Scene Capture pass
    /// 2. Glass commands → Material Composite pass (samples blur pyramid)
    /// 3. Overlay commands → Top-Level Foreground pass
    pub fn submit_buckets(&mut self, buckets: &cvkg_compositor::CommandBuckets) {
        // Scene pass -- opaque draw calls, sorted by (z_index, draw_order)
        let mut active_offscreens = Vec::new();
        let mut current_target_id = None;

        // Collect and sort scene commands by (z_index, draw_order) for correct painter's order.
        let mut sorted_scene: Vec<_> = buckets.scene_commands.iter().collect();
        sorted_scene.sort_by_key(|cmd| match cmd {
            cvkg_compositor::engine::RenderCommand::Draw(routed) => {
                (routed.z_index as i64, routed.draw_order as i64)
            }
            _ => (0, 0),
        });

        for cmd in sorted_scene {
            match cmd {
                cvkg_compositor::engine::RenderCommand::Draw(routed) => {
                    self.set_material(cvkg_core::DrawMaterial::Opaque);
                    self.submit_routed(routed, current_target_id);
                }
                cvkg_compositor::engine::RenderCommand::PushOffscreen {
                    source_layer,
                    material,
                    bounds,
                } => {
                    current_target_id = Some(source_layer.0);

                    // Pre-allocate the texture
                    let width = (bounds.width).max(1.0) as u32;
                    let height = (bounds.height).max(1.0) as u32;
                    self.registry
                        .allocate_offscreen(&self.device, source_layer.0, [width, height]);

                    if let cvkg_compositor::Material::ShaderEffect { effect_name, .. } = material {
                        active_offscreens.push(crate::types::OffscreenEffectConfig {
                            target_id: source_layer.0,
                            effect: effect_name.clone(),
                            blend_mode: 0,          // Default blend
                            effect_args: [0.0; 16], // Need to parse params_json
                        });
                    }
                }
                cvkg_compositor::engine::RenderCommand::PopOffscreen => {
                    current_target_id = None;
                }
            }
        }
        self.active_offscreens = active_offscreens;

        // Glass pass -- glassmorphism draw calls sampling blur pyramid
        let mut sorted_glass: Vec<_> = buckets.glass_commands.iter().collect();
        sorted_glass.sort_by_key(|cmd| match cmd {
            cvkg_compositor::engine::RenderCommand::Draw(routed) => {
                (routed.z_index as i64, routed.draw_order as i64)
            }
            _ => (0, 0),
        });
        for cmd in sorted_glass {
            if let cvkg_compositor::engine::RenderCommand::Draw(routed) = cmd {
                self.set_material(Self::convert_compositor_material(&routed.material));
                self.submit_routed(routed, None);
            }
        }

        // Overlay pass -- foreground UI (crisp text, icons, edge lighting)
        let mut sorted_overlay: Vec<_> = buckets.overlay_commands.iter().collect();
        sorted_overlay.sort_by_key(|cmd| match cmd {
            cvkg_compositor::engine::RenderCommand::Draw(routed) => {
                (routed.z_index as i64, routed.draw_order as i64)
            }
            _ => (0, 0),
        });
        for cmd in sorted_overlay {
            if let cvkg_compositor::engine::RenderCommand::Draw(routed) = cmd {
                self.set_material(cvkg_core::DrawMaterial::TopUI);
                self.submit_routed(routed, None);
            }
        }
    }

    /// Submit a single routed draw command through the internal pipeline.
    pub(crate) fn submit_routed(
        &mut self,
        routed: &cvkg_compositor::RoutedDrawCommand,
        target_id: Option<u64>,
    ) {
        let cmd = &routed.command;
        if cmd.index_count == 0 {
            return;
        }
        let material = Self::convert_compositor_material(&routed.material);
        self.draw_calls.push(DrawCall {
            texture_id: cmd.texture_id,
            scissor_rect: cmd.scissor_rect,
            index_start: cmd.index_start,
            index_count: cmd.index_count,
            instance_count: 1,
            material,
            target_id,
            panel_id: self.current_panel_id,
            instance_start: cmd.instance_id,
            draw_order: 0,
        });
    }

    /// Returns the current effective opacity (product of all stacked values).
    pub(crate) fn apply_opacity(&self, mut color: [f32; 4]) -> [f32; 4] {
        if let Some(&alpha) = self.opacity_stack.last() {
            color[3] *= alpha;
        }
        color
    }

    /// Resolve a material_id to DrawMaterial with default parameters.
    /// Used by draw_svg which doesn't have a current_draw_material context.
    pub(crate) fn resolve_material(material_id: u32) -> cvkg_core::DrawMaterial {
        Self::resolve_material_with_context(material_id, &cvkg_core::DrawMaterial::Opaque)
    }

    /// Resolve a material_id to DrawMaterial, using current_draw_material as context
    /// for glass parameters. Centralizes the material routing logic used by both
    /// fill_rect_with_full_params_and_slice and emit_draw_call.
    pub(crate) fn resolve_material_with_context(
        material_id: u32,
        current: &cvkg_core::DrawMaterial,
    ) -> cvkg_core::DrawMaterial {
        use crate::renderer::material_id::*;

        // If current context is TopUI, route all non-glass elements to the overlay pass.
        // This ensures dropdowns, popovers, and menus render crisp text/shapes on top of other content.
        if matches!(current, cvkg_core::DrawMaterial::TopUI) && material_id != GLASS {
            return cvkg_core::DrawMaterial::TopUI;
        }

        // If current context has an active Blend mode, route standard opaque quads to that Blend mode.
        if let cvkg_core::DrawMaterial::Blend { mode } = current
            && material_id == 0
        {
            return cvkg_core::DrawMaterial::Blend { mode: *mode };
        }

        // Raw material_id 6 is the glyph/text shader path, not an implicit
        // TopUI request. TopUI routing is only entered from an explicit
        // DrawMaterial::TopUI context above; mapping 6 to TopUI here forced
        // all text into the overlay pass and reordered it over geometry.
        match material_id {
            GLASS => {
                if let cvkg_core::DrawMaterial::Glass {
                    blur_radius,
                    ior_override,
                    glass_intensity,
                } = current
                {
                    cvkg_core::DrawMaterial::Glass {
                        blur_radius: *blur_radius,
                        ior_override: *ior_override,
                        glass_intensity: *glass_intensity,
                    }
                } else {
                    cvkg_core::DrawMaterial::Glass {
                        blur_radius: 20.0,
                        ior_override: 0.0,
                        glass_intensity: 1.0,
                    }
                }
            }
            BLEND_START..=BLEND_END => cvkg_core::DrawMaterial::Blend {
                mode: (material_id - 7),
            },
            _ => cvkg_core::DrawMaterial::Opaque,
        }
    }

    /// Convert a compositor Material to a core DrawMaterial.
    /// Centralizes the mapping used by submit_buckets and submit_routed.
    pub(crate) fn convert_compositor_material(
        mat: &cvkg_compositor::Material,
    ) -> cvkg_core::DrawMaterial {
        match mat {
            cvkg_compositor::Material::Glass { blur_radius, .. } => {
                cvkg_core::DrawMaterial::Glass {
                    blur_radius: *blur_radius,
                    ior_override: 0.0,
                    glass_intensity: 1.0,
                }
            }
            cvkg_compositor::Material::Overlay => cvkg_core::DrawMaterial::TopUI,
            cvkg_compositor::Material::Multiply => cvkg_core::DrawMaterial::Blend { mode: 1 },
            cvkg_compositor::Material::Screen => cvkg_core::DrawMaterial::Blend { mode: 2 },
            cvkg_compositor::Material::BlendOverlay => cvkg_core::DrawMaterial::Blend { mode: 3 },
            cvkg_compositor::Material::Darken => cvkg_core::DrawMaterial::Blend { mode: 4 },
            cvkg_compositor::Material::Lighten => cvkg_core::DrawMaterial::Blend { mode: 5 },
            cvkg_compositor::Material::ColorDodge => cvkg_core::DrawMaterial::Blend { mode: 6 },
            cvkg_compositor::Material::ColorBurn => cvkg_core::DrawMaterial::Blend { mode: 7 },
            cvkg_compositor::Material::HardLight => cvkg_core::DrawMaterial::Blend { mode: 8 },
            cvkg_compositor::Material::SoftLight => cvkg_core::DrawMaterial::Blend { mode: 9 },
            cvkg_compositor::Material::Difference => cvkg_core::DrawMaterial::Blend { mode: 10 },
            cvkg_compositor::Material::Exclusion => cvkg_core::DrawMaterial::Blend { mode: 11 },
            cvkg_compositor::Material::Hue => cvkg_core::DrawMaterial::Blend { mode: 12 },
            cvkg_compositor::Material::Saturation => cvkg_core::DrawMaterial::Blend { mode: 13 },
            cvkg_compositor::Material::Color => cvkg_core::DrawMaterial::Blend { mode: 14 },
            cvkg_compositor::Material::Luminosity => cvkg_core::DrawMaterial::Blend { mode: 15 },
            cvkg_compositor::Material::Opaque => cvkg_core::DrawMaterial::Opaque,
            cvkg_compositor::Material::Isolated => {
                tracing::warn!(
                    "Isolated material reached convert_compositor_material (should be handled by PushOffscreen/PopOffscreen)"
                );
                cvkg_core::DrawMaterial::Opaque
            }
            cvkg_compositor::Material::ShaderEffect { effect_name, .. } => {
                tracing::warn!(
                    "ShaderEffect '{}' reached convert_compositor_material without params parsing",
                    effect_name
                );
                cvkg_core::DrawMaterial::Opaque
            }
        }
    }

    /// Helper: position vertices from SVG view_box into output rect.
    pub(crate) fn position_vertices(
        vertices: &mut [Vertex],
        view_box: Rect,
        rect: Rect,
        material_id: u32,
        clip: [f32; 4],
        snap: impl Fn(f32) -> f32,
    ) {
        for v in vertices.iter_mut() {
            let orig = v.position[0];
            let rel_x = (v.position[0] - view_box.x) / view_box.width;
            let rel_y = (v.position[1] - view_box.y) / view_box.height;
            v.position[0] = snap(rect.x + rel_x * rect.width);
            v.position[1] = snap(rect.y + rel_y * rect.height);
            v.position[2] = 0.0; // z will be set by transform stack
            v.logical = [v.position[0], v.position[1]];
            v.clip = clip;
            v.material_id = material_id;
        }
    }

    /// Helper: emit a draw call for a batch of vertices.
    pub(crate) fn emit_draw_call(
        renderer: &mut GpuRenderer,
        material: cvkg_core::DrawMaterial,
        texture_id: Option<u32>,
        scissor_rect: Rect,
        index_count: u32,
        base_vertex: u32,
    ) {
        let draw_order = renderer.current_draw_order;
        let (translation, scale_transform, rotation, _, _) = renderer.current_transform();
        // Phase 3b/3c: compose with the parent Renderer's translation
        // (auto-pushed by NativeRenderer::push_vnode(rect, _)).
        let renderer_translation = cvkg_core::current_renderer_translation();
        let translation = [
            translation[0] + renderer_translation.x,
            translation[1] + renderer_translation.y,
        ];
        let current_instance_data = InstanceData {
            translation,
            scale: scale_transform,
            rotation,
            blur_radius: 0.0,
            ior_override: 0.0,
            glass_intensity: 1.0,
        };
        // A batch shares one instance transform; changing transform must split
        // the batch or every quad is replayed under each transform.
        let last_call = renderer.draw_calls.last();
        // P0-1: see the sibling batching check above for the invariant.
        let needs_new_call = renderer.draw_calls.is_empty()
            || renderer.current_texture_id != texture_id
            || last_call.is_none_or(|c| {
                c.scissor_rect != renderer.clip_stack.last().copied()
                    || c.panel_id != renderer.current_panel_id
                    || c.material != material
                    || {
                        let last_material = c.material;
                        matches!((material, last_material),
                            (cvkg_core::DrawMaterial::Glass { blur_radius: a, ior_override: b, glass_intensity: c },
                             cvkg_core::DrawMaterial::Glass { blur_radius: d, ior_override: e, glass_intensity: f })
                            if a != d || b != e || c != f)
                    }
            })
            || renderer
                .instance_data
                .last()
                .is_some_and(|prev| *prev != current_instance_data);

        if needs_new_call {
            renderer.current_texture_id = texture_id;
            renderer.instance_data.push(current_instance_data);
            renderer.draw_calls.push(DrawCall {
                target_id: None,
                panel_id: renderer.current_panel_id,
                texture_id,
                scissor_rect: renderer.clip_stack.last().copied(),
                index_start: (renderer.indices.len() - index_count as usize) as u32,
                index_count,
                instance_count: 1,
                material,
                instance_start: (renderer.instance_data.len() - 1) as u32,
                draw_order: 0,
            });
        } else if let Some(call) = renderer.draw_calls.last_mut() {
            // Same batch shares the call's single transform instance and the
            // newly appended indices are part of the same index range.
            call.index_count += index_count;
        }
    }

    /// capture_frame -- Read back the rendered frame as a byte buffer (RGBA8).
    pub async fn capture_frame(&self) -> Result<Vec<u8>, String> {
        let ctx = self
            .headless_context
            .as_ref()
            .ok_or("Headless context required for capture")?;

        let u32_size = std::mem::size_of::<u32>() as u32;
        let width = ctx.width;
        let height = ctx.height;
        let bytes_per_row = width * u32_size;
        let padding = (256 - (bytes_per_row % 256)) % 256;
        let padded_bytes_per_row = bytes_per_row + padding;

        let output_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Capture Buffer"),
            size: (padded_bytes_per_row as u64 * height as u64),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Capture Encoder"),
            });

        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &ctx.output_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &output_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        self.queue.submit(Some(encoder.finish()));

        let buffer_slice = output_buffer.slice(..);
        let (sender, receiver) = futures::channel::oneshot::channel();
        buffer_slice.map_async(wgpu::MapMode::Read, move |v| {
            let _ = sender.send(v);
        });

        let _ = self.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        });

        if let Ok(Ok(_)) = receiver.await {
            let data = buffer_slice
                .get_mapped_range()
                .expect("capture_frame: mapped range must be readable");
            let mut result = Vec::with_capacity((width * height * 4) as usize);

            for y in 0..height {
                let start = (y * padded_bytes_per_row) as usize;
                let end = start + bytes_per_row as usize;
                result.extend_from_slice(&data[start..end]);
            }

            tracing::trace!(
                "[GPU] capture_frame: data len={}, first 4 bytes={:?}",
                data.len(),
                &data[0..4.min(data.len())]
            );

            drop(data);
            output_buffer.unmap();
            Ok(result)
        } else {
            Err("Failed to capture frame".to_string())
        }
    }

    /// Hash a set of gradient stops for cache lookup.
    /// Uses the position and color of each stop to produce a stable hash.
    fn hash_gradient_stops(stops: &[[f32; 4]]) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for stop in stops {
            for v in stop {
                v.to_bits().hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    /// Upload gradient stops as a 32x1 RGBA8 texture.
    /// RGB = stop color (linear-ish sRGB from the component), A = stop position (0-255 mapped to 0-1).
    /// The texture is cached by hash; stops are only re-uploaded when the hash changes.
    pub(crate) fn upload_gradient_stops(&mut self, stops: &[[f32; 4]]) {
        if stops.is_empty() {
            return;
        }

        let hash = Self::hash_gradient_stops(stops);

        // Check if the texture is already cached with this hash
        if hash == self.gradient_stops_hash
            && let Some((_, _, bg)) = self.gradient_texture_cache.get(&hash)
        {
            self.gradient_bind_group = bg.clone();
            return;
        }

        // Check if we have a cached texture for this hash (from a previous frame)
        if let Some((_, view, bg)) = self.gradient_texture_cache.get(&hash) {
            self.gradient_stop_texture = view.texture().clone();
            self.gradient_stop_texture_view = view.clone();
            self.gradient_bind_group = bg.clone();
            self.gradient_stops_hash = hash;
            return;
        }

        // Upload stops into a 32x1 RGBA8 texture
        let max_stops = 32u32;
        let num_stops = stops.len().min(max_stops as usize) as u32;

        // Build RGBA8 data: pack position into alpha as u8
        let mut data = vec![0u8; (max_stops as usize) * 4];
        for (i, stop) in stops.iter().enumerate().take(max_stops as usize) {
            // Convert linear-ish float color to sRGB u8
            let r = (stop[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (stop[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (stop[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            let a = (stop[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            // Store position in the alpha channel (4th byte)
            // The color goes in RGB (bytes 0-2), position in byte 3
            data[i * 4] = r;
            data[i * 4 + 1] = g;
            data[i * 4 + 2] = b;
            data[i * 4 + 3] = a;
        }

        // Create or reuse texture
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Gradient Stops Texture"),
            size: wgpu::Extent3d {
                width: max_stops,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(max_stops * 4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: max_stops,
                height: 1,
                depth_or_array_layers: 1,
            },
        );

        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.gradient_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.dummy_sampler),
                },
                // Folded GI entries — common.wgsl declares gi uniform at
                // @group(3) binding 2 and gi_probes storage at @group(3)
                // binding 3. gradient_bind_group_layout carries these for
                // the same reason as the init-time gradient_bind_group;
                // every device.create_bind_group against this layout must
                // supply a resource for every layout entry.
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.gi_header_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.gi_probe_buffer.as_entire_binding(),
                },
            ],
            label: Some("Gradient Bind Group"),
        });

        // Cache the texture
        self.gradient_stops_hash = hash;
        self.gradient_stop_texture = texture.clone();
        self.gradient_stop_texture_view = texture_view.clone();
        self.gradient_bind_group = bind_group.clone();
        self.gradient_texture_cache
            .insert(hash, (texture, texture_view, bind_group));
    }

    /// Draw a multi-stop gradient quad using the GPU shader.
    /// rect: bounding rectangle in logical pixels
    /// stops: array of [R, G, B, A] where A is the position (0.0-1.0)
    /// angle: gradient angle in radians (for linear gradients)
    /// is_radial: true for radial gradient, false for linear
    pub fn draw_gradient_multi(
        &mut self,
        rect: Rect,
        stops: &[[f32; 4]],
        angle: f32,
        is_radial: bool,
    ) {
        if stops.is_empty() {
            return;
        }

        // Upload gradient stops (cached by hash)
        self.upload_gradient_stops(stops);

        let num_stops = stops.len().min(32) as f32;
        let material_id = if is_radial { 31u32 } else { 30u32 };

        // Use a white base color; the shader reads stops from the texture
        let white = [1.0f32, 1.0, 1.0, 1.0];

        // slice.x = angle (for linear), slice.y = num_stops
        let slice = [angle, num_stops, 0.0, 1.0];

        self.fill_rect_with_full_params_and_slice(
            rect,
            white,
            material_id,
            None,
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            slice,
            [0.0, 0.0],
        );
    }

    /// Submit a 3D mesh instance to the GPU-ready staging buffer.
    ///
    /// Creates GPU vertex and index buffers for the mesh and stores the
    /// instance in `pending_mesh_instances_3d`. The instance will be consumed
    /// by the frame graph during `end_frame` to construct the Shadow and Opaque3d
    /// pass nodes.
    ///
    /// WHY: This enables the Kvasir render graph to render true 3D meshes with
    /// instanced rendering, separate from the CPU-baked 2D vertex buffer path.
    pub fn submit_mesh_3d(
        &mut self,
        mesh: &cvkg_core::Mesh,
        material: &cvkg_core::Material3D,
        transform: &cvkg_core::Transform3D,
    ) {
        // Capacity guard: silently skip if instance buffer is full instead of
        // writing past `instance_buffer_3d`'s `tier.max_vertices / 4` bound.
        if self.instance_data_3d.len() >= self.capability_tier.max_vertices / 4 {
            return;
        }
        let model_matrix = transform.to_matrix();

        // Use Vertex3D which matches the WGSL VertexInput3D layout (locations 0-4, 9)
        // This provides position, normal, uv, color, and tangent fields directly.
        let mut mesh_vertices: Vec<Vertex3D> = Vec::with_capacity(mesh.vertices.len());
        for (i, pos) in mesh.vertices.iter().enumerate() {
            let raw_uv = mesh.tex_coords.get(i).copied().unwrap_or([0.0, 0.0]);
            let uv = [
                raw_uv[0] * material.uv_scale[0] + material.uv_offset[0],
                raw_uv[1] * material.uv_scale[1] + material.uv_offset[1],
            ];
            mesh_vertices.push(Vertex3D {
                position: *pos,
                normal: mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                uv,
                color: material.base_color,
                tangent: mesh
                    .tangents
                    .get(i)
                    .copied()
                    .unwrap_or([0.0, 0.0, 1.0, 1.0]),
            });
        }

        let vertex_bytes: Vec<u8> = bytemuck::cast_slice(&mesh_vertices).to_vec();
        let vertex_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh3D Vertex Buffer"),
            size: (mesh_vertices.len() * std::mem::size_of::<Vertex3D>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let index_bytes: Vec<u8> = bytemuck::cast_slice(&mesh.indices).to_vec();
        let index_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh3D Index Buffer"),
            size: (mesh.indices.len() * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.queue.write_buffer(&vertex_buffer, 0, &vertex_bytes);
        self.queue.write_buffer(&index_buffer, 0, &index_bytes);

        let (center, half_extents) = mesh.aabb();
        let mesh_radius = half_extents.length().max(1.0);
        if mesh_radius > self.pending_scene_radius {
            self.pending_scene_radius = mesh_radius;
        }

        // Compute average view_depth from raw vertices in world space
        let view_depth = (0..mesh.vertices.len())
            .map(|i| {
                let world_pos = model_matrix.transform_point3(glam::Vec3::from(mesh.vertices[i]));
                (glam::Vec3::from(self.current_scene.camera_pos) - world_pos).length()
            })
            .sum::<f32>()
            / mesh.vertices.len().max(1) as f32;

        let row0 = model_matrix.row(0);
        let row1 = model_matrix.row(1);
        let row2 = model_matrix.row(2);
        let instance_index = self.instance_data_3d.len() as u32;
        self.instance_data_3d.push(InstanceData3D {
            model_row0: [row0.x, row0.y, row0.z, row0.w],
            model_row1: [row1.x, row1.y, row1.z, row1.w],
            model_row2: [row2.x, row2.y, row2.z, row2.w],
            // material_overrides: [metallic, roughness, reserved, opacity]
            // The third element is reserved for future use (e.g., AO or emissive).
            material_overrides: [
                material.metallic,
                material.roughness,
                0.0, /* reserved */
                material.opacity,
            ],
            uv_scale: material.uv_scale,
            uv_offset: material.uv_offset,
        });

        // 1. Allocate compute skinning buffers if skeletal joint data is present
        let skinned_buffer = if !mesh.joint_indices.is_empty() && !mesh.joint_weights.is_empty() {
            let mut skinned_vertices = Vec::with_capacity(mesh.vertices.len());
            for i in 0..mesh.vertices.len() {
                let joints = mesh.joint_indices.get(i).copied().unwrap_or([0, 0, 0, 0]);
                let weights = mesh
                    .joint_weights
                    .get(i)
                    .copied()
                    .unwrap_or([0.0, 0.0, 0.0, 0.0]);
                let raw_uv = mesh.tex_coords.get(i).copied().unwrap_or([0.0, 0.0]);
                let uv = [
                    raw_uv[0] * material.uv_scale[0] + material.uv_offset[0],
                    raw_uv[1] * material.uv_scale[1] + material.uv_offset[1],
                ];
                skinned_vertices.push(crate::vertex::SkinnedVertex {
                    position: mesh.vertices[i],
                    _pad0: 0.0,
                    normal: mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                    _pad1: 0.0,
                    joint_indices: joints,
                    joint_weights: weights,
                    uv,
                    _pad2: [0.0; 2],
                    color: material.base_color,
                    tangent: mesh
                        .tangents
                        .get(i)
                        .copied()
                        .unwrap_or([0.0, 0.0, 1.0, 1.0]),
                });
            }

            let src_bytes: Vec<u8> = bytemuck::cast_slice(&skinned_vertices).to_vec();
            let src_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Skinned Mesh Source Buffer"),
                size: src_bytes.len() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&src_buffer, 0, &src_bytes);

            let dst_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Skinned Mesh Destination Buffer"),
                size: (mesh.vertices.len() * std::mem::size_of::<crate::vertex::SkinnedOutput>())
                    as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });

            // Push this mesh's buffer pair for SkinningNode to dispatch
            self.skinning_buffer_pairs
                .push((src_buffer, dst_buffer.clone()));

            Some(dst_buffer)
        } else {
            None
        };

        let gpu_mesh = crate::passes::shadow::GpuMesh3d {
            vertex_buffer,
            index_buffer,
            index_count: mesh.indices.len() as u32,
            transform: model_matrix,
            view_depth,
            instance_index,
            skinned_buffer,
        };

        if material.opacity < 1.0 {
            self.pending_transparent_instances_3d.push(gpu_mesh);
        } else {
            self.pending_mesh_instances_3d.push(gpu_mesh);
        }

        if self.pending_directional_light.is_none() {
            self.pending_directional_light = Some(crate::passes::shadow::DirectionalLight {
                direction: glam::Vec3::new(0.5, 0.8, 0.6),
                color: glam::Vec3::new(1.0, 0.95, 0.9),
                intensity: 1.0,
            });
        }
    }

    /// Submit a 3D mesh for GPU rendering with an explicit Mat4 transform.
    ///
    /// Accepts a pre-computed world-space transformation matrix directly,
    /// avoiding the Transform3D → Mat4 conversion.
    ///
    /// Used by `SceneFlattener` output and any code that already has a
    /// computed model matrix.
    pub fn submit_mesh_3d_matrix(
        &mut self,
        mesh: &cvkg_core::Mesh,
        material: &cvkg_core::Material3D,
        model_matrix: &glam::Mat4,
    ) {
        let mut mesh_vertices: Vec<Vertex3D> = Vec::with_capacity(mesh.vertices.len());
        for (i, pos) in mesh.vertices.iter().enumerate() {
            let raw_uv = mesh.tex_coords.get(i).copied().unwrap_or([0.0, 0.0]);
            let uv = [
                raw_uv[0] * material.uv_scale[0] + material.uv_offset[0],
                raw_uv[1] * material.uv_scale[1] + material.uv_offset[1],
            ];
            mesh_vertices.push(Vertex3D {
                position: *pos,
                normal: mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                uv,
                color: material.base_color,
                tangent: mesh
                    .tangents
                    .get(i)
                    .copied()
                    .unwrap_or([0.0, 0.0, 1.0, 1.0]),
            });
        }

        let vertex_bytes: Vec<u8> = bytemuck::cast_slice(&mesh_vertices).to_vec();
        let vertex_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh3D Matrix Vertex Buffer"),
            size: (mesh_vertices.len() * std::mem::size_of::<Vertex3D>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let index_bytes: Vec<u8> = bytemuck::cast_slice(&mesh.indices).to_vec();
        let index_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Mesh3D Matrix Index Buffer"),
            size: (mesh.indices.len() * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        self.queue.write_buffer(&vertex_buffer, 0, &vertex_bytes);
        self.queue.write_buffer(&index_buffer, 0, &index_bytes);

        let (_center, half_extents) = mesh.aabb();
        let mesh_radius = half_extents.length().max(1.0);
        if mesh_radius > self.pending_scene_radius {
            self.pending_scene_radius = mesh_radius;
        }

        let view_depth = (0..mesh.vertices.len())
            .map(|i| {
                let world_pos = model_matrix.transform_point3(glam::Vec3::from(mesh.vertices[i]));
                (glam::Vec3::from(self.current_scene.camera_pos) - world_pos).length()
            })
            .sum::<f32>()
            / mesh.vertices.len().max(1) as f32;

        let row0 = model_matrix.row(0);
        let row1 = model_matrix.row(1);
        let row2 = model_matrix.row(2);
        let instance_index = self.instance_data_3d.len() as u32;
        self.instance_data_3d.push(InstanceData3D {
            model_row0: [row0.x, row0.y, row0.z, row0.w],
            model_row1: [row1.x, row1.y, row1.z, row1.w],
            model_row2: [row2.x, row2.y, row2.z, row2.w],
            // material_overrides: [metallic, roughness, reserved, opacity]
            // The third element is reserved for future use (e.g., AO or emissive).
            material_overrides: [
                material.metallic,
                material.roughness,
                0.0, /* reserved */
                material.opacity,
            ],
            uv_scale: material.uv_scale,
            uv_offset: material.uv_offset,
        });

        let skinned_buffer = if !mesh.joint_indices.is_empty() && !mesh.joint_weights.is_empty() {
            let mut skinned_vertices = Vec::with_capacity(mesh.vertices.len());
            for i in 0..mesh.vertices.len() {
                let joints = mesh.joint_indices.get(i).copied().unwrap_or([0, 0, 0, 0]);
                let weights = mesh
                    .joint_weights
                    .get(i)
                    .copied()
                    .unwrap_or([0.0, 0.0, 0.0, 0.0]);
                let raw_uv = mesh.tex_coords.get(i).copied().unwrap_or([0.0, 0.0]);
                let uv = [
                    raw_uv[0] * material.uv_scale[0] + material.uv_offset[0],
                    raw_uv[1] * material.uv_scale[1] + material.uv_offset[1],
                ];
                skinned_vertices.push(crate::vertex::SkinnedVertex {
                    position: mesh.vertices[i],
                    _pad0: 0.0,
                    normal: mesh.normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                    _pad1: 0.0,
                    joint_indices: joints,
                    joint_weights: weights,
                    uv,
                    _pad2: [0.0; 2],
                    color: material.base_color,
                    tangent: mesh
                        .tangents
                        .get(i)
                        .copied()
                        .unwrap_or([0.0, 0.0, 1.0, 1.0]),
                });
            }

            let src_bytes: Vec<u8> = bytemuck::cast_slice(&skinned_vertices).to_vec();
            let src_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Skinned Mesh Source Buffer"),
                size: src_bytes.len() as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.queue.write_buffer(&src_buffer, 0, &src_bytes);

            let dst_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Skinned Mesh Destination Buffer"),
                size: (mesh.vertices.len() * std::mem::size_of::<crate::vertex::SkinnedOutput>())
                    as u64,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            });

            self.skinning_buffer_pairs
                .push((src_buffer, dst_buffer.clone()));

            Some(dst_buffer)
        } else {
            None
        };

        let gpu_mesh = crate::passes::shadow::GpuMesh3d {
            vertex_buffer,
            index_buffer,
            index_count: mesh.indices.len() as u32,
            transform: *model_matrix,
            view_depth,
            instance_index,
            skinned_buffer,
        };

        if material.opacity < 1.0 {
            self.pending_transparent_instances_3d.push(gpu_mesh);
        } else {
            self.pending_mesh_instances_3d.push(gpu_mesh);
        }

        if self.pending_directional_light.is_none() {
            self.pending_directional_light = Some(crate::passes::shadow::DirectionalLight {
                direction: glam::Vec3::new(0.5, 0.8, 0.6),
                color: glam::Vec3::new(1.0, 0.95, 0.9),
                intensity: 1.0,
            });
        }
    }

    /// Upload pre-computed joint matrices to the GPU skinning buffer.
    ///
    /// # Contract
    /// Called by the AnimationPlayer before each frame's `submit_mesh_3d` calls.
    /// Matrices must be in column-major order (glam::Mat4 layout). The buffer
    /// supports up to 256 joints — silently truncates if exceeded.
    pub fn upload_joint_matrices(&mut self, matrices: &[glam::Mat4]) {
        if matrices.is_empty() {
            return;
        }
        let max_joints = 256;
        if matrices.len() > max_joints {
            tracing::warn!(
                "upload_joint_matrices: {} joints exceeds maximum of 256, truncating",
                matrices.len()
            );
        }
        let count = matrices.len().min(max_joints);
        let bytes = bytemuck::cast_slice(&matrices[..count]);
        self.queue
            .write_buffer(&self.skinning_joint_matrices, 0, bytes);
    }
}

impl GpuRenderer {
    /// Render a batch of instanced SDF UI panels using `ui_panel.wgsl`.
    ///
    /// Panels are drawn in order with 4x MSAA, analytic SDF edge AA, soft
    /// shadows, and liquid-ceramic/smoked-glass shading, matching the headless
    /// `SoftwareRenderer` preview and `cvkg_core::SdfPanel` specification.
    pub fn draw_sdf_panels(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        globals: &crate::UiPanelGlobals,
        panels: &[crate::SdfPanelInstance],
    ) {
        if panels.is_empty() {
            return;
        }
        self.queue.write_buffer(
            &self.ui_panel_globals_buffer,
            0,
            bytemuck::bytes_of(globals),
        );
        let instance_data: Vec<u8> = panels
            .iter()
            .flat_map(|p| bytemuck::bytes_of(p).iter().copied())
            .collect();
        let instance_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("CVKG SDF UI Panel Instances"),
            size: instance_data.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&instance_buffer, 0, &instance_data);
        let globals_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("CVKG UI Panel Globals Bind Group"),
            layout: &self.ui_panel_globals_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: self.ui_panel_globals_buffer.as_entire_binding(),
            }],
        });
        let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("CVKG UI Panel SDF Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
            multiview_mask: None,
        });
        rpass.set_pipeline(&self.ui_panel_pipeline);
        rpass.set_bind_group(0, &globals_bind_group, &[]);
        rpass.set_vertex_buffer(0, instance_buffer.slice(..));
        rpass.draw(0..6, 0..panels.len() as u32);
    }
}

#[cfg(test)]
mod material_routing_tests {
    use super::GpuRenderer;
    use cvkg_core::DrawMaterial;

    #[test]
    fn glyph_material_id_is_not_treated_as_top_ui() {
        // Material id 6 is the glyph/text shader path. It must stay in the
        // opaque geometry pass unless the caller explicitly set TopUI.
        assert_eq!(
            GpuRenderer::resolve_material_with_context(6, &DrawMaterial::Opaque),
            DrawMaterial::Opaque
        );
    }

    #[test]
    fn explicit_top_ui_context_routes_non_glass_draws_to_overlay() {
        assert_eq!(
            GpuRenderer::resolve_material_with_context(0, &DrawMaterial::TopUI),
            DrawMaterial::TopUI
        );
        assert_eq!(
            GpuRenderer::resolve_material_with_context(6, &DrawMaterial::TopUI),
            DrawMaterial::TopUI
        );
    }
}
