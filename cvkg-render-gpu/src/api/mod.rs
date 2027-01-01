//! Bridging the internal renderer to `cvkg-core` traits.
use crate::renderer::GpuRenderer;

pub mod frame;
pub mod shapes;
pub mod text;

use crate::renderer::material_id;
use crate::types::*;
use crate::vertex::*;
use cvkg_core::LAYOUT_DIRTY;
use cvkg_core::{ColorTheme, Mesh, Rect, RenderStateSnapshot, Renderer};
use lyon::math::point;
use lyon::tessellation::{BuffersBuilder, StrokeOptions, StrokeTessellator, VertexBuffers};
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;

impl cvkg_core::ElapsedTime for GpuRenderer {
    fn delta_time(&self) -> f32 {
        self.current_scene.delta_time
    }

    fn elapsed_time(&self) -> f32 {
        crate::time_util::elapsed_since(&self.start_time)
    }
}

impl cvkg_core::RendererErrorHandler for GpuRenderer {
    fn on_render_error(&mut self, error: &cvkg_core::CvkgError) {
        tracing::error!("[GpuRenderer] {error}");
        self.render_error_count += 1;
    }

    fn on_fatal_error(&mut self, error: &cvkg_core::CvkgError) {
        tracing::error!("[GpuRenderer FATAL] {error}");
        self.has_fatal_error = true;
    }

    fn has_error(&self) -> bool {
        self.has_fatal_error
    }
}

impl cvkg_core::Renderer for GpuRenderer {
    fn is_over_budget(&self) -> bool {
        self.frame_budget.allow_degradation
            && crate::time_util::elapsed_since(&self.last_frame_start) * 1000.0
                > self.frame_budget.target_ms
    }

    fn text_scale_factor(&self) -> f32 {
        self.current_scale_factor()
    }

    fn prewarm_vram(&mut self, assets: Vec<(String, Vec<u8>)>) {
        tracing::info!(
            "[Surtr] Pre-warming Mega-Heim with {} assets...",
            assets.len()
        );
        for (name, data) in assets {
            self.load_image_to_heim(&name, &data);
        }
    }

    fn fill_rect(&mut self, rect: Rect, color: [f32; 4]) {
        self.fill_rect_with_mode(rect, self.apply_opacity(color), 0, None);
    }

    fn fill_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4]) {
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            3,
            None,
            radius,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
    }

    /// Fill a rounded rect with glass material for frosted backdrop effect.
    /// This is the proper way to render glass cards that need macOS Tahoe-style blur.
    /// The blur_radius controls the intensity of the backdrop blur.
    /// The glass_intensity controls overall glass effect strength (0.0 = solid, 1.0 = full glass).
    /// For Tahoe parity, this registers the rect as a portal region for
    /// per-element isolated backdrop blur when z_index != 0.
    fn fill_glass_rect(&mut self, rect: Rect, radius: f32, blur_radius: f32) {
        self.fill_glass_rect_with_intensity(rect, radius, blur_radius, 1.0);
    }

    /// Fill a rounded rect with glass material with explicit intensity control.
    /// `glass_intensity` ranges from 0.0 (solid, no glass effect) to 1.0 (full glass).
    /// This allows per-component control over glass strength.
    fn fill_glass_rect_with_intensity(
        &mut self,
        rect: Rect,
        radius: f32,
        blur_radius: f32,
        glass_intensity: f32,
    ) {
        // Default tint: neutral white with moderate alpha, matching pre-tint behavior
        self.fill_glass_rect_with_tint(
            rect,
            radius,
            blur_radius,
            [1.0, 1.0, 1.0, 0.4],
            glass_intensity,
        );
    }

    /// Fill a rounded rect with glass material with explicit tint color and intensity.
    /// `tint_color` is the glass base color (RGBA). `glass_intensity` controls effect strength.
    fn fill_glass_rect_with_tint(
        &mut self,
        rect: Rect,
        radius: f32,
        blur_radius: f32,
        tint_color: [f32; 4],
        glass_intensity: f32,
    ) {
        let gi = glass_intensity.clamp(0.0, 1.0);
        // Per-instance blur_radius drives the shader's blur_mip level.
        // Scale: 0-100 input maps to 0-4 mip levels for the Kawase blur chain.
        let blur_strength = (blur_radius / 25.0).clamp(0.0, 4.0) * gi;

        // Register for portal-aware per-element backdrop blur (Tahoe feature)
        if self.current_z != 0.0 {
            self.portal_regions.push_back(rect);
        }

        // Temporary Material Override Binding
        let prev_material = self.current_draw_material;
        self.current_draw_material = cvkg_core::DrawMaterial::Glass {
            blur_radius: blur_strength,
            ior_override: 0.0,
            glass_intensity: gi,
        };

        // Tint color alpha is modulated by intensity so intensity=0 gives a near-invisible fill
        let fill_color = [
            tint_color[0],
            tint_color[1],
            tint_color[2],
            tint_color[3] * gi,
        ];

        self.fill_rect_with_full_params(
            rect,
            fill_color,
            7, // Mode 7 = Glass material
            None,
            radius,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );

        self.current_draw_material = prev_material;
    }

    fn fill_glass_rect_with_pressure(
        &mut self,
        rect: Rect,
        radius: f32,
        blur_radius: f32,
        pressure: f32,
    ) {
        // Pressure scales both blur and tint: full pressure = full glass effect
        let p = pressure.clamp(0.0, 1.0);
        self.fill_glass_rect_with_intensity(rect, radius, blur_radius * p, p);
    }

    /// Set the default background color for the canvas.
    /// This color is used when the app does not draw its own background.
    /// Default: `[0.02, 0.02, 0.05, 1.0]` (Deep Void).
    fn set_default_background_color(&mut self, color: [f32; 4]) {
        self.default_background_color = color;
    }

    /// Fill a squircle (superellipse) for Apple-style icon silhouettes.
    /// `n` controls the squareness: 2.0 = rounded rect, 4.0 = classic squircle, higher = more square.
    fn fill_squircle(&mut self, rect: Rect, n: f32, color: [f32; 4]) {
        let prev_material = self.current_draw_material;
        self.current_draw_material = cvkg_core::DrawMaterial::Opaque;
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            0,
            None,
            rect.width.min(rect.height) * 0.22 * (n / 4.0),
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
        self.current_draw_material = prev_material;
    }

    /// Stroke a squircle (superellipse) outline.
    fn stroke_squircle(&mut self, rect: Rect, n: f32, color: [f32; 4], stroke_width: f32) {
        let prev_material = self.current_draw_material;
        self.current_draw_material = cvkg_core::DrawMaterial::Opaque;
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            material_id::SQUIRCLE_STROKE,
            None,
            rect.width.min(rect.height) * 0.22 * (n / 4.0),
            Rect {
                x: stroke_width,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
        );
        self.current_draw_material = prev_material;
    }

    /// Draw a focus ring around a rect (for keyboard navigation accessibility).
    /// `offset` is the gap between the rect and the ring, `width` is the ring thickness.
    fn draw_focus_ring(
        &mut self,
        rect: Rect,
        radius: f32,
        offset: f32,
        width: f32,
        color: [f32; 4],
    ) {
        let ring_rect = Rect {
            x: rect.x - offset,
            y: rect.y - offset,
            width: rect.width + 2.0 * offset,
            height: rect.height + 2.0 * offset,
        };
        self.stroke_squircle(ring_rect, 4.0, color, width);
    }

    fn fill_ellipse(&mut self, rect: Rect, color: [f32; 4]) {
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            4,
            None,
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
    }

    /// Volumetric core parity for the software path. The GPU volumetric
    /// *pass* (`VolumetricNode`) is a hologram-only placeholder shader that
    /// emits transparent black, so immediate-mode callers get a layered
    /// radial glow from concentric ellipses (rim halo → bright core,
    /// alpha scaled by density) instead of the trait no-op.
    fn draw_volumetric_core(
        &mut self,
        center: [f32; 2],
        radius: f32,
        core_color: [f32; 4],
        rim_color: [f32; 4],
        density: f32,
    ) {
        if radius <= 0.0 {
            return;
        }
        let density = density.clamp(0.0, 1.0);
        // Outer halo first so the bright core lands on top.
        for (frac, color) in [
            (1.0, rim_color),
            (0.7, rim_color),
            (0.45, core_color),
            (0.25, core_color),
        ] {
            let r = radius * frac;
            let alpha = (color[3] * (0.25 + 0.75 * density) * (1.0 - frac * 0.6)).clamp(0.0, 1.0);
            self.fill_ellipse(
                Rect::new(center[0] - r, center[1] - r, 2.0 * r, 2.0 * r),
                [color[0], color[1], color[2], alpha],
            );
        }
    }

    /// Volumetric caustic ribbon parity for the software path: a sine-wave
    /// polyline down the rect's vertical center, drawn as a wide faint
    /// glow pass followed by a narrow bright core pass.
    #[allow(clippy::too_many_arguments)]
    fn draw_volumetric_ribbon(
        &mut self,
        rect: [f32; 4],
        amplitude: f32,
        frequency: f32,
        phase: f32,
        core_color: [f32; 3],
        glow_color: [f32; 3],
        intensity: f32,
    ) {
        let (x, y, w, h) = (rect[0], rect[1], rect[2], rect[3]);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let intensity = intensity.clamp(0.0, 1.0);
        let mut path = |width: f32, color: [f32; 4]| {
            let mut prev: Option<(f32, f32)> = None;
            for i in 0..=24usize {
                let t = i as f32 / 24.0;
                let px = x + t * w;
                let py = y
                    + h * 0.5
                    + amplitude
                        * (2.0 * std::f32::consts::PI * frequency * t + phase).sin();
                if let Some((ax, ay)) = prev {
                    self.draw_line(ax, ay, px, py, color, width);
                }
                prev = Some((px, py));
            }
        };
        path(6.0, [glow_color[0], glow_color[1], glow_color[2], 0.35 * intensity]);
        path(2.0, [core_color[0], core_color[1], core_color[2], 0.9 * intensity]);
    }

    fn draw_3d_cube(&mut self, rect: Rect, color: [f32; 4], rotation: [f32; 3]) {
        self.fill_rect_with_full_params_and_slice(
            rect,
            self.apply_opacity(color),
            material_id::MESH_3D,
            None,
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            [rotation[0], rotation[1], rotation[2], 0.0],
            [0.0, 0.0],
        );
    }

    fn bifrost(&mut self, rect: Rect, blur: f32, _saturation: f32, opacity: f32) {
        // Calculate screen-space UVs for high-fidelity global refraction
        let logical_w = self.current_width() as f32 / self.current_scale_factor();
        let logical_h = self.current_height() as f32 / self.current_scale_factor();
        let screen_uv = Rect {
            x: rect.x / logical_w,
            y: rect.y / logical_h,
            width: rect.width / logical_w,
            height: rect.height / logical_h,
        };
        // Use mode 7 for high-fidelity background blur sampling
        // Use the blur parameter as corner radius for the glass panel
        self.fill_rect_with_full_params(rect, [1.0, 1.0, 1.0, opacity], 7, None, blur, screen_uv);
    }

    fn gungnir(&mut self, rect: Rect, color: [f32; 4], radius: f32, intensity: f32) {
        // Single draw call via SDF glow material instead of 4 additive rects
        let margin = radius;
        let glow_rect = Rect {
            x: rect.x - margin,
            y: rect.y - margin,
            width: rect.width + 2.0 * margin,
            height: rect.height + 2.0 * margin,
        };
        let glow_color = [color[0], color[1], color[2], intensity * 0.3];
        self.fill_rect_with_full_params(
            glow_rect,
            self.apply_opacity(glow_color),
            material_id::DROP_SHADOW,
            None,
            8.0,
            Rect {
                x: margin,
                y: radius,
                width: 0.0,
                height: 0.0,
            },
        );
    }

    /// Soft glow variant -- half the intensity of gungnir().
    /// Use for hover highlights, non-critical indicators.
    fn gungnir_soft(&mut self, rect: Rect, color: [f32; 4], radius: f32, intensity: f32) {
        self.gungnir(rect, color, radius, intensity * 0.5);
    }

    /// Renders a dynamic glowing hover boundary field around a hit target.
    ///
    /// # Contract
    /// Expands the bounding box of the visual target by `radius` to establish
    /// a continuous proximity glow. Uses the drop shadow/glow SDF material
    /// to rasterize the glow with specialized radius-to-margin uv coordinate mappings.
    fn mani_glow(&mut self, rect: Rect, color: [f32; 4], radius: f32) {
        let margin = radius;
        let glow_rect = Rect {
            x: rect.x - margin,
            y: rect.y - margin,
            width: rect.width + 2.0 * margin,
            height: rect.height + 2.0 * margin,
        };
        let uv_rect = Rect {
            x: margin,
            y: radius,
            width: 0.0,
            height: 0.0,
        };
        self.fill_rect_with_full_params(
            glow_rect,
            self.apply_opacity(color),
            material_id::DROP_SHADOW,
            None,
            8.0,
            uv_rect,
        );
    }

    fn stroke_rect(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        let c = self.apply_opacity(color);
        // Single draw call via SDF stroke material instead of 4 edge bars
        self.fill_rect_with_full_params(
            rect,
            c,
            material_id::SQUIRCLE_STROKE,
            None,
            0.0, // radius = 0 for sharp rect corners
            Rect {
                x: stroke_width,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
        );
    }

    fn stroke_rounded_rect(&mut self, rect: Rect, radius: f32, color: [f32; 4], stroke_width: f32) {
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            material_id::SQUIRCLE_STROKE,
            None,
            radius,
            Rect {
                x: stroke_width,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
        );
    }

    fn stroke_ellipse(&mut self, rect: Rect, color: [f32; 4], stroke_width: f32) {
        // Tessellate an ellipse stroke using Lyon's StrokeTessellator.
        let cx = rect.x + rect.width / 2.0;
        let cy = rect.y + rect.height / 2.0;
        let rx = rect.width / 2.0;
        let ry = rect.height / 2.0;

        // Build an ellipse path using Lyon
        let mut builder = lyon::path::Path::builder();
        if rx > 0.0 && ry > 0.0 {
            // Approximate ellipse with 64 segments
            let segments = 64;
            for i in 0..segments {
                let angle = 2.0 * std::f32::consts::PI * (i as f32) / (segments as f32);
                let x = cx + rx * angle.cos();
                let y = cy + ry * angle.sin();
                if i == 0 {
                    builder.begin(lyon::math::point(x, y));
                } else {
                    builder.line_to(lyon::math::point(x, y));
                }
            }
            builder.close();
        }
        let path = builder.build();
        self.stroke_path(&path, color, stroke_width);
    }

    fn draw_linear_gradient(
        &mut self,
        rect: Rect,
        start_color: [f32; 4],
        end_color: [f32; 4],
        angle: f32,
    ) {
        self.fill_rect_with_full_params_and_slice(
            rect,
            self.apply_opacity(start_color),
            15,
            None,
            0.0,
            Rect {
                x: angle,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            end_color,
            [0.0, 0.0],
        );
    }

    fn draw_radial_gradient(&mut self, rect: Rect, inner_color: [f32; 4], outer_color: [f32; 4]) {
        self.fill_rect_with_full_params_and_slice(
            rect,
            self.apply_opacity(inner_color),
            material_id::RADIAL_GRADIENT,
            None,
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            outer_color,
            [0.0, 0.0],
        );
    }

    fn draw_linear_gradient_multi(&mut self, rect: Rect, stops: &[[f32; 4]], angle: f32) {
        self.draw_gradient_multi(rect, stops, angle, false);
    }

    fn draw_radial_gradient_multi(&mut self, rect: Rect, stops: &[[f32; 4]]) {
        self.draw_gradient_multi(rect, stops, 0.0, true);
    }

    fn draw_drop_shadow(
        &mut self,
        rect: Rect,
        radius: f32,
        color: [f32; 4],
        blur: f32,
        spread: f32,
    ) {
        let margin = blur + spread;
        let inflated = Rect {
            x: rect.x - margin,
            y: rect.y - margin,
            width: rect.width + margin * 2.0,
            height: rect.height + margin * 2.0,
        };
        // uv.x = total margin (for SDF offset), uv.y = blur width (for falloff)
        self.fill_rect_with_full_params_and_slice(
            inflated,
            self.apply_opacity(color),
            material_id::DROP_SHADOW,
            None,
            radius,
            Rect {
                x: margin,
                y: blur,
                width: 0.0,
                height: 0.0,
            },
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.0],
        );
    }

    fn stroke_dashed_rounded_rect(
        &mut self,
        rect: Rect,
        radius: f32,
        color: [f32; 4],
        width: f32,
        dash: f32,
        gap: f32,
    ) {
        self.fill_rect_with_full_params(
            rect,
            self.apply_opacity(color),
            material_id::DASHED_STROKE,
            None,
            radius,
            Rect {
                x: width,
                y: dash,
                width: gap,
                height: 0.0,
            },
        );
    }

    fn draw_9slice(
        &mut self,
        image_name: &str,
        rect: Rect,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    ) {
        let c = self.apply_opacity([1.0, 1.0, 1.0, 1.0]);
        let tid = self.get_texture_id(image_name);
        self.fill_rect_with_full_params(
            rect,
            c,
            20,
            tid,
            bottom,
            Rect {
                x: left,
                y: top,
                width: right,
                height: 0.0,
            },
        );
    }

    fn draw_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: [f32; 4],
        stroke_width: f32,
    ) {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len_sq = dx * dx + dy * dy;
        if len_sq < 0.000001 {
            return;
        }
        let len = len_sq.sqrt();
        let half_w = stroke_width * 0.5;
        // Perpendicular unit vector
        let nx = -dy / len * half_w;
        let ny = dx / len * half_w;
        // Build 4 corner points of the line quad
        let points = [
            [x1 + nx, y1 + ny],
            [x2 + nx, y2 + ny],
            [x2 - nx, y2 - ny],
            [x1 - nx, y1 - ny],
        ];
        self.push_oriented_quad(
            points,
            color,
            1,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
    }

    fn draw_image(&mut self, image_name: &str, rect: Rect) {
        // Guard: skip if image not loaded -- avoids rendering garbage from uninitialized atlas regions
        if !self.image_uv_registry.contains(image_name) {
            tracing::warn!("[Surtr] draw_image: '{}' not loaded, skipping", image_name);
            return;
        }
        let tid = self
            .get_texture_id(image_name)
            .or_else(|| self.get_texture_id("__mega_heim"));
        let uv_rect = self
            .image_uv_registry
            .get(image_name)
            .copied()
            .unwrap_or(Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            });
        self.fill_rect_with_full_params(rect, [1.0, 1.0, 1.0, 1.0], 2, tid, 0.0, uv_rect);
    }

    fn shape_rich_text(
        &mut self,
        spans: &[cvkg_runic_text::TextSpan],
        max_width: Option<f32>,
        align: cvkg_runic_text::TextAlign,
        overflow: cvkg_runic_text::TextOverflow,
    ) -> Option<cvkg_runic_text::ShapedText> {
        self.shape_rich_text_impl(spans, max_width, align, overflow)
    }

    fn draw_shaped_text(&mut self, shaped: &cvkg_runic_text::ShapedText, x: f32, y: f32) {
        self.draw_shaped_text_impl(shaped, x, y);
    }

    fn draw_texture(&mut self, texture_id: u32, rect: Rect) {
        self.fill_rect_with_full_params_and_slice(
            rect,
            [1.0, 1.0, 1.0, 1.0],
            2,
            Some(texture_id),
            0.0,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.0],
        );
    }

    /// load_image -- Proactively pushes a raw asset into the Mega-Heim.
    /// load_image -- Proactively pushes a raw asset into the Texture Array.
    fn load_image(&mut self, name: &str, data: &[u8]) {
        self.load_image_with_color_space(name, data, cvkg_core::color_space::ColorSpace::Srgb);
    }

    /// Load an image with explicit color-space discipline (`Srgb` for color/albedo,
    /// `Linear` for normal/roughness/data textures).
    fn load_image_with_color_space(
        &mut self,
        name: &str,
        data: &[u8],
        color_space: cvkg_core::color_space::ColorSpace,
    ) {
        if self.image_uv_registry.contains(name) {
            return;
        }
        let img_result = image::load_from_memory(data);
        let img = match img_result {
            Ok(img) => img.to_rgba8(),
            Err(e) => {
                tracing::error!("Failed to load image {}: {}", name, e);
                // Transparent placeholder: a white block would falsely look like
                // a valid (blank) image when the source failed to decode.
                image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 0, 0, 0]))
            }
        };
        let (width, height) = img.dimensions();

        let mip_levels = mip_level_count(width, height);
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("Texture Array Layer: {}", name)),
            size,
            mip_level_count: mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match color_space {
                cvkg_core::color_space::ColorSpace::Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
                cvkg_core::color_space::ColorSpace::Linear => wgpu::TextureFormat::Rgba8Unorm,
            },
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
            &img,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );

        // Full mip chain: avoids aliasing when a large PNG is drawn at a
        // smaller rect (single-mip linear sampling skips most source texels).
        let mut current = img;
        for level in 1..mip_levels {
            let nw = (current.width() / 2).max(1);
            let nh = (current.height() / 2).max(1);
            current =
                image::imageops::resize(&current, nw, nh, image::imageops::FilterType::Triangle);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &current,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * nw),
                    rows_per_image: Some(nh),
                },
                wgpu::Extent3d {
                    width: nw,
                    height: nh,
                    depth_or_array_layers: 1,
                },
            );
        }

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Slot allocation (Skip index 0 which is the dummy/atlas)
        // texture_views is a fixed 32-element Vec; indices 1..=31 are usable.
        let index = if self.texture_registry.len() < 31 {
            (self.texture_registry.len() + 1) as u32
        } else {
            // Evict the least recently used texture and reuse its slot.
            // The bind group cache is invalidated below by rebuilding.
            if let Some((old_name, old_index)) = self.texture_registry.pop_lru() {
                self.image_uv_registry.pop(&old_name);
                old_index
            } else {
                tracing::warn!("[GPU] texture registry full and no LRU entry to evict");
                return;
            }
        };

        // Bounds guard: index must be in 1..32 (index 0 is the atlas).
        if index == 0 || index as usize >= self.texture_views.len() {
            tracing::error!(
                "[GPU] load_image: invalid texture index {} (registry has {} entries)",
                index,
                self.texture_registry.len()
            );
            return;
        }

        self.texture_views[index as usize] = view;
        self.image_uv_registry.put(
            name.to_string(),
            Rect {
                x: 0.0,
                y: 0.0,
                width: 1.0,
                height: 1.0,
            },
        );
        self.texture_registry.put(name.to_string(), index);
        self.rebuild_texture_array_bind_group();
    }

    fn push_clip_rect(&mut self, rect: Rect) {
        // Match SoftwareRenderer::push_clip_rect: clip rects arrive in the
        // caller's local coordinate space, so translate + transform them into
        // world space and intersect with the parent clip and viewport. The
        // previous raw push left local clips unscaled/untranslated, clipping
        // text and icons at fixed widths under a pushed VNode translation.
        let scale = self.current_scale_factor().max(0.001);
        let screen = Rect {
            x: 0.0,
            y: 0.0,
            width: self.current_width() as f32 / scale,
            height: self.current_height() as f32 / scale,
        };
        let m = self
            .transform_stack
            .last()
            .copied()
            .unwrap_or(glam::Mat3::IDENTITY);
        let translation = self.current_translation();
        let previous = self.clip_stack.last().copied().unwrap_or(screen);
        self.clip_stack
            .push(world_clip_rect(rect, m, translation, previous, screen));
    }

    fn pop_clip_rect(&mut self) {
        self.clip_stack.pop();
    }

    fn current_clip_rect(&self) -> Rect {
        self.clip_stack.last().copied().unwrap_or_else(|| {
            let scale = self.current_scale_factor().max(0.001);
            Rect::new(
                0.0,
                0.0,
                self.current_width() as f32 / scale,
                self.current_height() as f32 / scale,
            )
        })
    }

    fn memoize(&mut self, id: u64, data_hash: u64, render_fn: &dyn Fn(&mut dyn Renderer)) {
        // P0-4 fix: actually cache and replay GPU draw commands.
        //
        // The previous implementation only cached `(data_hash, frame_generation)`
        // and emitted ZERO draw calls on the skip path. Any content using
        // `memoize` rendered once and then vanished on every subsequent frame.
        //
        // The fix: on first call (or when hash changes), record the vertex/
        // index/instance buffers and DrawCall list produced by `render_fn`,
        // with offsets remapped relative to the captured slice. On replay,
        // append the cached buffers to the current buffer state and shift
        // the cached DrawCall offsets by the current buffer length so the
        // replayed commands reference the freshly-appended data.
        use crate::types::{DrawCall, MemoEntry};

        let should_skip = self
            .memo_cache
            .get(&id)
            .is_some_and(|entry| entry.hash == data_hash);

        if should_skip {
            // Replay path: append cached buffers and remap cached DrawCall offsets.
            if let Some(entry) = self.memo_cache.get(&id) {
                let i_offset = self.indices.len() as u32;
                let inst_offset = self.instance_data.len() as u32;

                self.vertices.extend_from_slice(&entry.vertices);
                self.indices.extend_from_slice(&entry.indices);
                self.instance_data.extend_from_slice(&entry.instance_data);

                for dc in &entry.draw_calls {
                    let mut replayed = dc.clone();
                    // Offsets stored relative to the captured slice start;
                    // shift them by the current buffer lengths so they
                    // reference the freshly-appended data.
                    replayed.index_start += i_offset;
                    replayed.instance_start += inst_offset;
                    self.draw_calls.push(replayed);
                }
            }
        } else {
            // Capture path: snapshot lengths, render, then record deltas.
            let v_start = self.vertices.len();
            let i_start = self.indices.len();
            let inst_start = self.instance_data.len();
            let dc_start = self.draw_calls.len();

            render_fn(self);

            // Remap DrawCall offsets to be relative to the captured slice.
            let draw_calls: Vec<DrawCall> = self.draw_calls[dc_start..]
                .iter()
                .map(|dc| {
                    let mut remapped = dc.clone();
                    // saturating_sub guards against underflow if a draw call
                    // somehow already had an offset below the slice start
                    // (should not happen, but defensive).
                    remapped.index_start = remapped.index_start.saturating_sub(i_start as u32);
                    remapped.instance_start =
                        remapped.instance_start.saturating_sub(inst_start as u32);
                    remapped
                })
                .collect();

            let entry = MemoEntry {
                hash: data_hash,
                frame_gen: self.frame_generation,
                vertices: self.vertices[v_start..].to_vec(),
                indices: self.indices[i_start..].to_vec(),
                instance_data: self.instance_data[inst_start..].to_vec(),
                draw_calls,
            };

            self.memo_cache.insert(id, entry);
        }
    }

    fn snapshot_render_state(&self) -> RenderStateSnapshot {
        RenderStateSnapshot {
            clip_depth: self.clip_stack.len() as u32,
            opacity_depth: self.opacity_stack.len() as u32,
            slice_depth: self.slice_stack.len() as u32,
            shadow_depth: self.shadow_stack.len() as u32,
            transform_depth: self.transform_stack.len() as u32,
            // GpuRenderer no longer tracks vnode depth directly; cvkg-vdom
            // owns node hierarchy. Field kept for snapshot-struct compat.
            vnode_depth: 0,
        }
    }

    fn restore_render_state(&mut self, snap: RenderStateSnapshot) {
        // Idempotent: pop only items pushed beyond the snapshot point.
        while self.clip_stack.len() as u32 > snap.clip_depth {
            self.clip_stack.pop();
        }
        while self.opacity_stack.len() as u32 > snap.opacity_depth {
            self.opacity_stack.pop();
        }
        while self.slice_stack.len() as u32 > snap.slice_depth {
            self.slice_stack.pop();
        }
        while self.shadow_stack.len() as u32 > snap.shadow_depth {
            self.shadow_stack.pop();
        }
        while self.transform_stack.len() as u32 > snap.transform_depth {
            self.transform_stack.pop();
        }
        // vnode_depth is always 0 now; nothing to restore here.
    }

    fn push_opacity(&mut self, opacity: f32) {
        let current = self.opacity_stack.last().copied().unwrap_or(1.0);
        self.opacity_stack.push(current * opacity);
    }

    fn pop_opacity(&mut self) {
        self.opacity_stack.pop();
    }

    fn push_shadow(&mut self, radius: f32, color: [f32; 4], offset: [f32; 2]) {
        self.shadow_stack.push(ShadowState {
            radius,
            color,
            _offset: offset,
        });
    }

    fn pop_shadow(&mut self) {
        self.shadow_stack.pop();
    }

    fn push_transform(&mut self, translation: [f32; 2], scale: [f32; 2], rotation: f32) {
        let c = rotation.cos();
        let sn = rotation.sin();
        let affine = glam::Mat3::from_cols(
            glam::Vec3::new(c * scale[0], sn * scale[0], 0.0),
            glam::Vec3::new(-sn * scale[1], c * scale[1], 0.0),
            glam::Vec3::new(translation[0], translation[1], 1.0),
        );

        let parent = self
            .transform_stack
            .last()
            .copied()
            .unwrap_or(glam::Mat3::IDENTITY);
        self.transform_stack.push(parent * affine);
    }

    fn push_affine(&mut self, transform: [f32; 6]) {
        let affine = glam::Mat3::from_cols(
            glam::Vec3::new(transform[0], transform[1], 0.0),
            glam::Vec3::new(transform[2], transform[3], 0.0),
            glam::Vec3::new(transform[4], transform[5], 1.0),
        );
        let parent = self
            .transform_stack
            .last()
            .copied()
            .unwrap_or(glam::Mat3::IDENTITY);
        self.transform_stack.push(parent * affine);
    }

    fn pop_transform(&mut self) {
        self.transform_stack.pop();
    }

    fn set_theme(&mut self, theme: ColorTheme) {
        self.current_theme = theme;
        self.queue
            .write_buffer(&self.theme_buffer, 0, bytemuck::bytes_of(&theme));
    }

    fn push_theme(&mut self, theme: ColorTheme) {
        let prev = self.current_theme;
        self.current_theme = theme;
        self.theme_stack.push(prev);
        self.queue
            .write_buffer(&self.theme_buffer, 0, bytemuck::bytes_of(&theme));
        cvkg_core::set_theme_context(cvkg_core::ThemeContext::from_color_theme(&theme));
    }

    fn pop_theme(&mut self) {
        if let Some(parent_theme) = self.theme_stack.pop() {
            self.current_theme = parent_theme;
            self.queue
                .write_buffer(&self.theme_buffer, 0, bytemuck::bytes_of(&parent_theme));
            cvkg_core::set_theme_context(cvkg_core::ThemeContext::from_color_theme(&parent_theme));
        }
    }

    fn current_theme(&self) -> ColorTheme {
        self.current_theme
    }

    fn set_rage(&mut self, rage: f32) {
        self.current_scene.berzerker_rage = rage;
        // scene_buffer is updated every frame in begin_frame, so no need to write here
    }

    fn set_fireball_pos(&mut self, pos: [f32; 2]) {
        self.current_scene.fireball_pos = pos;
    }

    fn trigger_shatter_event(&mut self, origin: [f32; 2], force: f32) {
        self.current_scene.shatter_origin = origin;
        self.current_scene.shatter_time = self.current_scene.time;
        self.current_scene.shatter_force = force;
    }

    fn set_scene_preset(&mut self, preset: u32) {
        self.current_scene.scene_type = preset;
    }

    /// push_mjolnir_slice -- Pushes a geometric clipping plane onto the stack.
    /// All subsequent draw calls will be sliced by this plane until it is popped.
    fn push_mjolnir_slice(&mut self, angle: f32, offset: f32) {
        self.slice_stack.push((angle, offset));
    }

    /// pop_mjolnir_slice -- Removes the top-most geometric clipping plane from the stack.
    fn pop_mjolnir_slice(&mut self) {
        self.slice_stack.pop();
    }

    fn mjolnir_shatter(&mut self, rect: Rect, pieces: u32, force: f32, color: [f32; 4]) {
        self.shatter_internal(rect, pieces, force, color, 8);
    }

    fn mjolnir_fluid_shatter(&mut self, rect: Rect, pieces: u32, force: f32, color: [f32; 4]) {
        self.shatter_internal(rect, pieces, force, color, 11);
    }

    fn draw_mjolnir_bolt(&mut self, from: [f32; 2], to: [f32; 2], color: [f32; 4]) {
        self.recursive_bolt(from, to, 4, color);
    }

    fn dispatch_particles(
        &mut self,
        origin: [f32; 2],
        count: u32,
        effect_type: &str,
        color: [f32; 4],
    ) {
        use crate::types::GpuParticle;

        let dt = self.current_scene.delta_time;
        let now = crate::time_util::now();

        // Determine spawn parameters based on effect type
        let (speed_range, life_range, spread_angle) = match effect_type {
            "firework" => (100.0..300.0, 1.0..2.5, std::f32::consts::TAU),
            "spark" => (50.0..150.0, 0.5..1.5, std::f32::consts::PI),
            "rain" => (20.0..80.0, 1.0..3.0, std::f32::consts::FRAC_PI_4),
            "data_stream" => (80.0..200.0, 0.8..2.0, std::f32::consts::FRAC_PI_6),
            "bubble" => (10.0..40.0, 2.0..4.0, std::f32::consts::TAU),
            _ => (30.0..120.0, 1.0..2.0, std::f32::consts::TAU),
        };

        let count =
            count.min((self.capability_tier.max_particles - self.particles.count as usize) as u32);
        if count == 0 {
            return;
        }

        let mut rng_state = crate::time_util::elapsed_nanos(&now)
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let mut rand_f32 = |range: std::ops::Range<f32>| -> f32 {
            rng_state = rng_state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let t = (rng_state >> 33) as f32 / (1u64 << 31) as f32;
            range.start + t * (range.end - range.start)
        };

        for _ in 0..count {
            let angle = rand_f32(0.0..spread_angle);
            let speed = rand_f32(speed_range.clone());
            let life = rand_f32(life_range.clone());
            let vx = angle.cos() * speed;
            let vy = angle.sin() * speed;

            let particle = GpuParticle {
                pos_vel: [origin[0], origin[1], vx, vy],
                color_life: [color[0], color[1], color[2], life],
            };
            self.particles.staging.push(particle);
        }

        tracing::debug!(
            "[Surtr] dispatch_particles: {} {} particles at {:?} (staged, {} total pending)",
            count,
            effect_type,
            origin,
            self.particles.staging.len()
        );
    }

    fn draw_hologram(&mut self, rect: Rect, hologram_id: &str, time: f32) {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        hologram_id.hash(&mut hasher);
        let id_hash = hasher.finish() as u32;

        tracing::debug!(
            "[Surtr] draw_hologram: {} at {:?} t={} (hologram pipeline)",
            hologram_id,
            rect,
            time
        );

        self.hologram_instances
            .push(crate::renderer::HologramInstance {
                rect,
                id_hash,
                time,
            });
        self.volumetric_enabled = true;
    }

    fn upload_data_texture(&mut self, id: &str, data: &[f32], width: u32, height: u32) {
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(id),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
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
            bytemuck::cast_slice(data),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            size,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Reuse the renderer's pre-created linear sampler (ClampToEdge + Linear)
        // instead of allocating a new sampler on every upload.
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            layout: &self.texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.texture_binding(&vec![
                        &view;
                        self.capability_tier.texture_array_count
                            as usize
                    ]),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.linear_sampler),
                },
            ],
            label: Some(id),
        });
        self.texture_bind_groups.push(bind_group);
        let tid = (self.texture_bind_groups.len() - 1) as u32;
        self.texture_registry.put(id.to_string(), tid);
    }

    fn draw_heatmap(&mut self, texture_id: &str, rect: Rect, _palette: &str) {
        let tid = self.get_texture_id(texture_id);
        self.fill_rect_with_mode(rect, [1.0, 1.0, 1.0, 1.0], 12, tid);
    }

    fn draw_mesh(&mut self, mesh: &Mesh, color: [f32; 4], transform: glam::Mat4) {
        let base_idx = self.vertices.len() as u32;

        for i in 0..mesh.vertices.len() {
            let pos = transform.transform_point3(glam::Vec3::from(mesh.vertices[i]));
            let norm = transform.transform_vector3(glam::Vec3::from(mesh.normals[i]));

            self.vertices.push(Vertex {
                position: pos.to_array(),
                normal: norm.to_array(),
                uv: [0.0, 0.0],
                color,
                material_id: 13, // Material 13: 3D Surface
                radius: 0.0,
                slice: [0.0, 0.0, 0.0, 1.0],
                logical: [0.0, 0.0],
                size: [0.0, 0.0],
                clip: [-f32::INFINITY, -f32::INFINITY, f32::INFINITY, f32::INFINITY],
                tex_index: 0,
            });
        }

        for idx in &mesh.indices {
            self.indices.push(base_idx + idx);
        }

        let (translation, scale_transform, rotation, _, _) = self.current_transform();
        // Phase 3b/3c: overlay parent Renderer's translation so mesh
        // emission respects local-rect component nesting.
        let renderer_translation = cvkg_core::current_renderer_translation();
        let translation = [
            translation[0] + renderer_translation.x,
            translation[1] + renderer_translation.y,
        ];

        if self.draw_calls.is_empty() || self.current_texture_id.is_some() {
            self.current_texture_id = None;

            self.instance_data.push(InstanceData {
                translation,
                scale: scale_transform,
                rotation,
                blur_radius: 0.0,
                ior_override: 0.0,
                glass_intensity: 1.0,
            });
            self.draw_calls.push(DrawCall {
                target_id: None,
                panel_id: self.current_panel_id,
                texture_id: None,
                scissor_rect: self.clip_stack.last().copied(),
                index_start: (self.indices.len() as u32) - (mesh.indices.len() as u32),
                index_count: mesh.indices.len() as u32,
                instance_count: 1,
                material: cvkg_core::DrawMaterial::Opaque,
                instance_start: (self.instance_data.len() - 1) as u32,
                draw_order: 0,
            });
        } else if let Some(last) = self.draw_calls.last_mut() {
            last.index_count += mesh.indices.len() as u32;
        }
    }

    fn draw_mesh_3d(
        &mut self,
        mesh: &Mesh,
        material: &cvkg_core::Material3D,
        transform: &cvkg_core::Transform3D,
    ) {
        let base_idx = self.vertices.len() as u32;
        let model_matrix = transform.to_matrix();

        // Capacity guard: silently skip the entire submit if either buffer is
        // full instead of writing past `instance_buffer_3d` or `vertices`.
        if self.instance_data_3d.len() >= self.capability_tier.max_vertices / 4
            || self.vertices.len() >= self.capability_tier.max_vertices
        {
            return;
        }

        // Calculate view_depth for transparent sorting
        let view_depth =
            (glam::Vec3::from(self.current_scene.camera_pos) - transform.position).length();

        for i in 0..mesh.vertices.len() {
            let pos = glam::Vec3::from(mesh.vertices[i]);
            let norm = glam::Vec3::from(mesh.normals[i]);
            // Sample UV: apply scale/offset, defaulting to 0 if tex_coords is empty.
            let raw_uv = mesh.tex_coords.get(i).copied().unwrap_or([0.0, 0.0]);
            let uv = [
                raw_uv[0] * material.uv_scale[0] + material.uv_offset[0],
                raw_uv[1] * material.uv_scale[1] + material.uv_offset[1],
            ];

            self.vertices.push(Vertex {
                position: [pos.x, pos.y, pos.z],
                normal: [norm.x, norm.y, norm.z],
                uv,
                color: material.base_color,
                material_id: 13, // Material 13: 3D Surface
                radius: 0.0,
                slice: [material.metallic, material.roughness, material.opacity, 1.0],
                logical: [0.0, 0.0],
                size: [0.0, 0.0],
                clip: mesh
                    .tangents
                    .get(i)
                    .copied()
                    .unwrap_or([0.0, 0.0, 1.0, 1.0]),
                tex_index: 0,
            });
        }

        for idx in &mesh.indices {
            self.indices.push(base_idx + idx);
        }

        self.instance_data.push(InstanceData {
            translation: [0.0, 0.0],
            scale: [1.0, 1.0],
            rotation: 0.0,
            blur_radius: 0.0,
            ior_override: 0.0,
            glass_intensity: 1.0,
        });

        // Record 3D instance data for instanced rendering
        let row0 = model_matrix.row(0);
        let row1 = model_matrix.row(1);
        let row2 = model_matrix.row(2);
        let instance_index = self.instance_data_3d.len() as u32;
        self.instance_data_3d.push(InstanceData3D {
            model_row0: [row0.x, row0.y, row0.z, row0.w],
            model_row1: [row1.x, row1.y, row1.z, row1.w],
            model_row2: [row2.x, row2.y, row2.z, row2.w],
            material_overrides: [material.metallic, material.roughness, 0.0, material.opacity],
            uv_scale: material.uv_scale,
            uv_offset: material.uv_offset,
        });

        // Also add to pending_mesh_instances_3d or pending_transparent_instances_3d for the render graph
        let gpu_mesh = crate::passes::shadow::GpuMesh3d {
            vertex_buffer: self.geometry_buffers.vertex_buffer.clone(),
            index_buffer: self.geometry_buffers.index_buffer.clone(),
            index_count: mesh.indices.len() as u32,
            transform: model_matrix,
            view_depth,
            instance_index,
            skinned_buffer: None,
        };

        if material.opacity < 1.0 {
            self.pending_transparent_instances_3d.push(gpu_mesh);
        } else {
            self.pending_mesh_instances_3d.push(gpu_mesh);
        }

        self.draw_calls.push(DrawCall {
            target_id: None,
            panel_id: self.current_panel_id,
            texture_id: None,
            scissor_rect: self.clip_stack.last().copied(),
            index_start: (self.indices.len() as u32) - (mesh.indices.len() as u32),
            index_count: mesh.indices.len() as u32,
            instance_count: 1,
            material: cvkg_core::DrawMaterial::Opaque,
            instance_start: (self.instance_data.len() - 1) as u32,
            draw_order: 0,
        });
    }

    fn set_camera_3d(&mut self, camera: &cvkg_core::Camera3D) {
        self.active_camera_3d = Some(*camera);
        self.current_scene.proj = camera.projection_matrix();
        self.current_scene.view = camera.view_matrix();
        self.current_scene.camera_pos = camera.position.into();
    }

    fn push_transform_3d(&mut self, transform: &cvkg_core::Transform3D) {
        let model_matrix = transform.to_matrix();
        let parent = self
            .transform_stack_3d
            .last()
            .copied()
            .unwrap_or(glam::Mat4::IDENTITY);
        self.transform_stack_3d.push(parent * model_matrix);
    }

    fn pop_transform_3d(&mut self) {
        self.transform_stack_3d.pop();
    }

    /// Render a 3D scene graph node using the GPU backend.
    ///
    /// # Contract
    /// PBR lighting and opacity are computed using base color, metallic (0.0), and roughness (0.5)
    /// to support standard matte opaque 3D meshes.
    ///
    /// Uses the proper 3D instanced rendering path via `submit_mesh_3d` which creates
    /// dedicated per-mesh vertex buffers for GPU skinning, rather than CPU-baked transforms.
    fn render_scene_node_3d(
        &mut self,
        position: [f32; 3],
        rotation: [f32; 4],
        scale: [f32; 3],
        color: [f32; 4],
        meshes: &[Mesh],
    ) {
        let transform = cvkg_core::Transform3D {
            position: glam::Vec3::from(position),
            rotation: glam::Quat::from_xyzw(rotation[0], rotation[1], rotation[2], rotation[3]),
            scale: glam::Vec3::from(scale),
        };
        // Use provided mesh or generate a default unit cube
        if meshes.is_empty() {
            // Generate a unit cube mesh on the stack
            let h = 0.5f32;
            let cube = Mesh {
                vertices: vec![
                    [-h, -h, -h],
                    [h, -h, -h],
                    [h, h, -h],
                    [-h, h, -h],
                    [-h, -h, h],
                    [h, -h, h],
                    [h, h, h],
                    [-h, h, h],
                ],
                normals: vec![
                    [0.0, 0.0, -1.0],
                    [0.0, 0.0, -1.0],
                    [0.0, 0.0, -1.0],
                    [0.0, 0.0, -1.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0],
                    [0.0, 0.0, 1.0],
                    [0.0, -1.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [0.0, -1.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [1.0, 0.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [0.0, 1.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                    [-1.0, 0.0, 0.0],
                ],
                indices: vec![
                    0, 1, 2, 0, 2, 3, // front
                    5, 4, 7, 5, 7, 6, // back
                    4, 0, 3, 4, 3, 7, // left
                    1, 5, 6, 1, 6, 2, // right
                    3, 2, 6, 3, 6, 7, // top
                    4, 5, 1, 4, 1, 0, // bottom
                ],
                tex_coords: vec![[0.0, 0.0]; 8],
                tangents: Vec::new(),
                joint_indices: Vec::new(),
                joint_weights: Vec::new(),
            };
            let mut cube = cube;
            cube.tangents = cube.compute_tangents();
            let material = cvkg_core::Material3D {
                base_color: color,
                base_color_texture: None,
                normal_map_texture: None,
                metallic_roughness_texture: None,
                metallic: 0.0,
                roughness: 0.5,
                emissive: [0.0, 0.0, 0.0],
                opacity: color[3],
                iridescence: 0.0,
                uv_scale: [1.0, 1.0],
                uv_offset: [0.0, 0.0],
            };
            self.submit_mesh_3d(&cube, &material, &transform);
        } else {
            let material = cvkg_core::Material3D {
                base_color: color,
                base_color_texture: None,
                normal_map_texture: None,
                metallic_roughness_texture: None,
                metallic: 0.0,
                roughness: 0.5,
                emissive: [0.0, 0.0, 0.0],
                opacity: color[3],
                iridescence: 0.0,
                uv_scale: [1.0, 1.0],
                uv_offset: [0.0, 0.0],
            };
            self.submit_mesh_3d(&meshes[0], &material, &transform);
        }
    }

    fn register_shared_element(&mut self, id: &str, rect: Rect) {
        self.shared_elements.put(id.to_string(), rect);
    }

    fn set_z_index(&mut self, z: f32) {
        self.current_z = z;
    }

    // P2-2: own the cumulative translation for local-coordinate components.
    // The native renderer delegates here, so native and direct-GPU rendering
    // share one implementation of the push_vnode/push_translation contract.
    fn push_vnode(&mut self, rect: Rect, _name: &'static str) {
        let top = self
            .translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO)
            + glam::Vec2::new(rect.x, rect.y);
        self.translation_stack.push(top);
        cvkg_core::set_renderer_translation(top);
    }

    fn push_vnode_with_companions_untranslated(
        &mut self,
        _rect: Rect,
        _name: &'static str,
        _companions: Vec<Box<dyn cvkg_core::Companion>>,
    ) {
        let top = self
            .translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO);
        self.translation_stack.push(top);
        cvkg_core::set_renderer_translation(top);
    }

    fn pop_vnode(&mut self) {
        self.translation_stack.pop();
        let top = self
            .translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO);
        cvkg_core::set_renderer_translation(top);
    }

    fn push_translation(&mut self, translation: glam::Vec2) {
        let top = self
            .translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO)
            + translation;
        self.translation_stack.push(top);
        cvkg_core::set_renderer_translation(top);
    }

    fn pop_translation(&mut self) {
        self.translation_stack.pop();
        let top = self
            .translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO);
        cvkg_core::set_renderer_translation(top);
    }

    fn current_translation(&self) -> glam::Vec2 {
        self.translation_stack
            .last()
            .copied()
            .unwrap_or(glam::Vec2::ZERO)
    }

    fn set_material(&mut self, material: cvkg_core::DrawMaterial) {
        self.current_draw_material = material;
    }

    fn current_material(&self) -> cvkg_core::DrawMaterial {
        self.current_draw_material
    }

    fn get_z_index(&self) -> f32 {
        self.current_z
    }

    fn request_redraw(&mut self) {
        self.redraw_requested = true;
    }

    // -- Portal / PhaseGate rendering -----------------------------------------

    /// Begin rendering into the portal root layer instead of the inline tree.
    /// All draw calls between `enter_portal` and `exit_portal` are collected
    /// into a separate buffer that is composited AFTER the main tree.
    ///
    /// WHY separate buffer: The main tree may have clipping, transforms, or
    /// opacity that should NOT affect overlays. The portal layer renders on top
    /// of everything, ignoring the local coordinate system.
    ///
    /// `z_index` controls the layer ordering for portal content.
    fn enter_portal(&mut self, z_index: i32) {
        // Save the current theme so the portal composites with the caller's theme.
        // Portal content may have been rendered with a pushed theme (via push_theme),
        // but the compositing pass uses the saved theme from before enter_portal.
        self.portal_theme_stack.push(self.current_theme);
        self.current_z = z_index as f32;
    }

    /// Exit the portal layer and return to inline rendering.
    /// The portal content collected since `enter_portal` is now sealed --
    /// no more draw calls will be appended to it.
    fn exit_portal(&mut self) {
        self.current_z = 0.0;
        // Restore the theme that was active before enter_portal.
        if let Some(restored_theme) = self.portal_theme_stack.pop() {
            self.current_theme = restored_theme;
            self.queue
                .write_buffer(&self.theme_buffer, 0, bytemuck::bytes_of(&restored_theme));
            cvkg_core::set_theme_context(cvkg_core::ThemeContext::from_color_theme(
                &restored_theme,
            ));
        }
    }

    // ---- VDOM vnode/event overrides intentionally deleted ----
    // Translation-only push_vnode/pop_vnode overrides remain above;
    // they are the single owner of the renderer thread-local offset.
    //
    // `push_vnode`, `pop_vnode`, and `register_handler` previously wrote
    // into GpuRenderer's flat maps (`vnode_stack`, `event_handlers`),
    // which had no node identity, no hit-testing, and caused every
    // component to self-gate by event coordinates.
    //
    // The Renderer trait defines default no-op impls for all three
    // (`cvkg-core/src/renderer_trait.rs:599,613,616`), so removing the
    // overrides here:
    //   1. Forces all callers to route event registration through the
    //      proper owner: `cvkg_vdom::VDom` (via `VNodeRenderer`).
    //   2. Removes the parallel/competing event registry that this
    //      crate's own README disclaims ownership of.
    //   3. Stops re-allocating the same N handler closures every frame
    //      (they were cleared in `begin_frame` and pushed again).
    //
    // See `docs/nodal-coordinate-migration.md` Phase 0. Event registration
    // is owned by `cvkg_vdom::VDom`, which overrides `register_handler` and
    // keys handlers by node identity. Native rendering drives that path by
    // building/diffing a `VDom` and dispatching events through it; the
    // `GpuRenderer` itself intentionally keeps the trait no-op.

    fn load_svg(&mut self, name: &str, svg_data: &[u8]) {
        GpuRenderer::load_svg(self, name, svg_data);
    }

    fn draw_svg(&mut self, name: &str, rect: Rect) {
        GpuRenderer::draw_svg(self, name, rect, None, 0);
    }
    fn draw_svg_with_offset(&mut self, name: &str, rect: Rect, animation_time_offset: f32) {
        GpuRenderer::draw_svg_with_offset(self, name, rect, None, 0, animation_time_offset);
    }
    fn draw_svg_fit(
        &mut self,
        name: &str,
        rect: Rect,
        fit: cvkg_core::SvgFit,
        animation_time_offset: f32,
    ) {
        GpuRenderer::draw_svg_fit(self, name, rect, None, 0, animation_time_offset, 0, fit);
    }

    /// Draw SVG content with explicit draw_order for z-sorting within the same pass.
    /// Use draw_order=200 for SVG content that should render above UI chrome (draw_order=0).
    fn draw_svg_with_order(&mut self, name: &str, rect: Rect, draw_order: i32) {
        GpuRenderer::draw_svg_with_order(self, name, rect, None, 0, 0.0, draw_order);
    }

    fn announce(&mut self, message: &str, priority: cvkg_core::AnnouncementPriority) {
        self.svg.announcements.push((message.to_string(), priority));
    }
    fn render_scale_factor(&self) -> f32 {
        GpuRenderer::current_scale_factor(self)
    }
    fn set_render_scale_factor(&mut self, scale: f32) {
        self.dpr_override = Some(scale.clamp(0.5, 4.0));
    }
    fn current_camera_3d(&self) -> Option<cvkg_core::Camera3D> {
        self.active_camera_3d
    }
    fn animation_time(&self) -> f32 {
        self.current_scene.time
    }
    fn advance_fixed_step(&mut self, dt: f32, step: f32) -> f32 {
        let mut clock = cvkg_core::timing::FixedStepClock::new(step);
        let mut time = self.current_scene.time;
        let alpha = clock.advance(dt, |s| time += s);
        self.current_scene.time = time;
        alpha
    }

    fn svg_accessible_name(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        if let Some(model) = self.svg.model_cache.peek(name)
            && let Some(src) = &model.source_xml
        {
            let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(src.as_bytes());
            if title.is_some() || desc.is_some() {
                return Some((title, desc));
            }
        }
        let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(name.as_bytes());
        if title.is_some() || desc.is_some() {
            Some((title, desc))
        } else {
            None
        }
    }

    fn serialize_svg(&mut self, name: &str) -> Result<String, String> {
        let tree = self
            .svg
            .tree_cache
            .get(name)
            .ok_or_else(|| format!("SVG '{}' not found", name))?;
        let config = cvkg_svg_serialize::SerializerConfig::default();
        let mut serializer = cvkg_svg_serialize::SvgSerializer::with_config(config);
        serializer
            .serialize(tree)
            .map_err(|e| format!("SVG serialization failed: {}", e))
    }

    fn apply_svg_filter(
        &mut self,
        name: &str,
        filter_id: &str,
        _region: Rect,
    ) -> Result<String, String> {
        let tree = self
            .svg
            .tree_cache
            .get(name)
            .ok_or_else(|| format!("SVG '{}' not found", name))?;
        let _filter = Self::find_filter(tree, filter_id)
            .ok_or_else(|| format!("Filter '{}' not found in SVG '{}'", filter_id, name))?;
        let config = cvkg_svg_serialize::SerializerConfig::default();
        let mut serializer = cvkg_svg_serialize::SvgSerializer::with_config(config);
        serializer
            .serialize(tree)
            .map_err(|e| format!("SVG filter serialization failed: {}", e))
    }

    fn measure_text(&mut self, text: &str, size: f32) -> (f32, f32) {
        self.measure_text_impl(text, size)
    }

    /// Real glyph-run layout via the shaping engine (rustybuzz +
    /// unicode-bidi), replacing the measurement-based core fallback.
    fn layout_text(&mut self, text: &str, size: f32) -> cvkg_core::TextLayout {
        self.layout_text_impl(text, size)
    }

    fn draw_text(
        &mut self,
        text: &str,
        rect: &Rect,
        size: f32,
        color: [f32; 4],
        h_align: cvkg_core::TextHAlign,
        v_align: cvkg_core::TextVAlign,
    ) {
        self.draw_text_impl(text, rect, size, color, h_align, v_align);
    }
}

// ── Inherent methods on GpuRenderer (not part of the Renderer trait) ──

/// Number of mip levels for a power-of-two-downscaled texture (`floor(log2(max)) + 1`).
fn mip_level_count(width: u32, height: u32) -> u32 {
    let max = width.max(height).max(1);
    (32 - max.leading_zeros()).max(1)
}

impl GpuRenderer {
    /// Phase 2.1: clear the text shaping cache at the start of each frame.
    pub fn clear_text_cache(&mut self) {
        self.clear_text_cache_impl();
    }

    // `clear_event_handlers` and `get_handlers` were deleted along with
    // the flat `event_handlers` map. Use `cvkg_vdom::VDom::dispatch_event`
    // / `VDom::event_handlers` instead. See docs/nodal-coordinate-migration.md
    // Phase 0.

    /// Compute per-vertex transform values from the current matrix.
    /// Extracts translation, scale, rotation, and skew from the affine matrix
    /// so the existing vertex shader fields still work correctly.
    pub(crate) fn current_transform(&self) -> ([f32; 2], [f32; 2], f32, f32, f32) {
        // Returns (translation, scale, rotation,
        // skew_x, skew_y)
        let m = self
            .transform_stack
            .last()
            .copied()
            .unwrap_or(glam::Mat3::IDENTITY);
        let t = [m.z_axis.x, m.z_axis.y];
        // Extract scale and rotation from the 2x2 submatrix
        let a = m.x_axis.x;
        let b = m.x_axis.y;
        let c = m.y_axis.x;
        let d = m.y_axis.y;
        let sx = (a * a + b * b).sqrt();
        let sy = (c * c + d * d).sqrt();
        let rotation = b.atan2(a);
        // Skew: the angle between the basis vectors minus 90 degrees
        let skew_x = (a * c + b * d) / (sx * sy); // sin(skew)
        (t, [sx, sy], rotation, skew_x, 0.0)
    }

    /// Returns the current 3D model matrix from the 3D transform stack.
    pub(crate) fn current_transform_3d(&self) -> glam::Mat4 {
        self.transform_stack_3d
            .last()
            .copied()
            .unwrap_or(glam::Mat4::IDENTITY)
    }

    pub fn stroke_path(&mut self, path: &lyon::path::Path, color: [f32; 4], stroke_width: f32) {
        self.stroke_path_impl(path, color, stroke_width);
    }
}

/// Transform a local clip rectangle into world space via the active affine +
/// translation, then intersect it with the parent clip and viewport.
fn world_clip_rect(
    rect: Rect,
    transform: glam::Mat3,
    translation: glam::Vec2,
    previous: Rect,
    screen: Rect,
) -> Rect {
    let transform_point = |x: f32, y: f32| {
        let p = transform * glam::Vec3::new(x + translation.x, y + translation.y, 1.0);
        (p.x, p.y)
    };
    let (x0, y0) = transform_point(rect.x, rect.y);
    let (x1, y1) = transform_point(rect.x + rect.width, rect.y + rect.height);
    let world = Rect {
        x: x0.min(x1),
        y: y0.min(y1),
        width: (x1 - x0).abs(),
        height: (y1 - y0).abs(),
    };
    let cx0 = previous.x.max(world.x).max(screen.x).max(0.0);
    let cy0 = previous.y.max(world.y).max(screen.y).max(0.0);
    let cx1 = (previous.x + previous.width)
        .min(world.x + world.width)
        .min(screen.x + screen.width);
    let cy1 = (previous.y + previous.height)
        .min(world.y + world.height)
        .min(screen.y + screen.height);
    Rect {
        x: cx0,
        y: cy0,
        width: (cx1 - cx0).max(0.0),
        height: (cy1 - cy0).max(0.0),
    }
}

#[cfg(test)]
mod transform_3d_tests {
    use cvkg_core::Transform3D;
    use glam::{Mat4, Quat, Vec3};

    #[test]
    fn test_transform3d_to_matrix_translation() {
        let transform = Transform3D {
            position: Vec3::new(10.0, 20.0, 30.0),
            ..Default::default()
        };
        let m = transform.to_matrix();
        assert!((m.w_axis.x - 10.0).abs() < 0.001);
        assert!((m.w_axis.y - 20.0).abs() < 0.001);
        assert!((m.w_axis.z - 30.0).abs() < 0.001);
    }

    #[test]
    fn test_transform3d_to_matrix_scale() {
        let transform = Transform3D {
            scale: Vec3::new(2.0, 3.0, 4.0),
            ..Default::default()
        };
        let m = transform.to_matrix();
        assert!((m.x_axis.x - 2.0).abs() < 0.001);
        assert!((m.y_axis.y - 3.0).abs() < 0.001);
        assert!((m.z_axis.z - 4.0).abs() < 0.001);
    }

    #[test]
    fn test_transform3d_hierarchical_multiplication() {
        let parent = Transform3D {
            position: Vec3::new(10.0, 0.0, 0.0),
            ..Default::default()
        };
        let child = Transform3D {
            position: Vec3::new(5.0, 0.0, 0.0),
            ..Default::default()
        };
        let parent_m = parent.to_matrix();
        let child_m = child.to_matrix();
        let combined = parent_m * child_m;
        assert!((combined.w_axis.x - 15.0).abs() < 0.001);
    }

    #[test]
    fn test_transform3d_rotation() {
        let transform = Transform3D {
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            ..Default::default()
        };
        let m = transform.to_matrix();
        // cos(PI/2) = 0, sin(PI/2) = 1
        assert!((m.x_axis.x).abs() < 0.001);
        assert!((m.x_axis.y - 1.0).abs() < 0.001);
        assert!((m.y_axis.x + 1.0).abs() < 0.001);
        assert!((m.y_axis.y).abs() < 0.001);
    }
}

#[cfg(test)]
mod clip_rect_tests {
    use super::world_clip_rect;
    use cvkg_core::Rect;

    fn screen() -> Rect {
        Rect::new(0.0, 0.0, 1280.0, 720.0)
    }

    #[test]
    fn translates_local_clip_into_world_space() {
        let r = world_clip_rect(
            Rect::new(0.0, 0.0, 200.0, 100.0),
            glam::Mat3::IDENTITY,
            glam::Vec2::new(320.0, 120.0),
            screen(),
            screen(),
        );
        assert_eq!(r, Rect::new(320.0, 120.0, 200.0, 100.0));
    }

    #[test]
    fn intersects_nested_and_viewport_clips() {
        let parent = Rect::new(10.0, 10.0, 500.0, 400.0);
        let r = world_clip_rect(
            Rect::new(0.0, 0.0, 200.0, 100.0),
            glam::Mat3::IDENTITY,
            glam::Vec2::new(100.0, 50.0),
            parent,
            screen(),
        );
        assert_eq!(r, Rect::new(100.0, 50.0, 200.0, 100.0));

        // Partially offscreen clip is clamped to the viewport instead of
        // producing an invalid negative/overflowing scissor rect.
        let edge = world_clip_rect(
            Rect::new(0.0, 0.0, 400.0, 400.0),
            glam::Mat3::IDENTITY,
            glam::Vec2::new(1100.0, 600.0),
            screen(),
            screen(),
        );
        assert_eq!(edge, Rect::new(1100.0, 600.0, 180.0, 120.0));
    }

    #[test]
    fn fully_offscreen_clip_collapses_to_zero() {
        let r = world_clip_rect(
            Rect::new(0.0, 0.0, 50.0, 50.0),
            glam::Mat3::IDENTITY,
            glam::Vec2::new(3000.0, 1000.0),
            screen(),
            screen(),
        );
        assert_eq!(r.width, 0.0);
        assert_eq!(r.height, 0.0);
    }
}

#[cfg(test)]
mod mip_tests {
    use super::mip_level_count;

    #[test]
    fn mip_chain_levels() {
        assert_eq!(mip_level_count(1, 1), 1);
        assert_eq!(mip_level_count(2, 2), 2);
        assert_eq!(mip_level_count(64, 32), 7);
        assert_eq!(mip_level_count(2000, 2000), 11);
    }
}
