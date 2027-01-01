use crate::renderer::GpuRenderer;
use crate::vertex::{InstanceData, Vertex};
use cvkg_core::Rect;
use std::sync::Arc;

impl GpuRenderer {
    /// Inherent method: clear the text shaping cache.
    pub fn clear_text_cache_impl(&mut self) {
        self.text.shaped_cache.clear();
    }

    /// Measure text using the shaped text cache.
    ///
    /// Shaping happens at physical pixel size (font_size * scale_factor),
    /// so the returned width/height are converted back to logical units —
    /// layout code calling this expects logical measurements.
    pub(crate) fn measure_text_impl(&mut self, text: &str, size: f32) -> (f32, f32) {
        let sf = self.current_scale_factor();
        let cache_key = (text.to_string(), (size * 100.0 * sf) as u32);
        if let Some(shaped) = self.text.shaped_cache.get(&cache_key) {
            return (shaped.width / sf, shaped.height / sf);
        }
        let style =
            cvkg_runic_text::TextStyle::new(&cvkg_runic_text::effective_default_family(), size);
        let spans = [cvkg_runic_text::TextSpan::new(text, style)];
        if let Some(shaped) = self.shape_rich_text_impl(
            &spans,
            None,
            cvkg_runic_text::TextAlign::Start,
            cvkg_runic_text::TextOverflow::Visible,
        ) {
            let shaped = std::sync::Arc::new(shaped);
            let result = (shaped.width / sf, shaped.height / sf);
            self.text.shaped_cache.put(cache_key, shaped);
            result
        } else {
            (0.0, 0.0)
        }
    }

    /// Layout text into a core `TextLayout` using real shaping
    /// (rustybuzz + unicode-bidi via cvkg-runic-text).
    ///
    /// Glyph positions and cluster byte offsets come from the shaping
    /// engine, so hit-testing and caret placement reflect real glyph runs
    /// (including bidi visual order) instead of prefix-measurement
    /// estimates. Falls back to prefix measurement when the engine fails,
    /// matching the core default's behaviour.
    pub(crate) fn layout_text_impl(&mut self, text: &str, size: f32) -> cvkg_core::TextLayout {
        let style =
            cvkg_runic_text::TextStyle::new(&cvkg_runic_text::effective_default_family(), size);
        let spans = [cvkg_runic_text::TextSpan::new(text, style)];
        if let Some(shaped) = self.shape_rich_text_impl(
            &spans,
            None,
            cvkg_runic_text::TextAlign::Start,
            cvkg_runic_text::TextOverflow::Visible,
        ) {
            return shaped_to_text_layout(text, &shaped);
        }
        // Measurement fallback (core default behaviour).
        let (w, h) = self.measure_text_impl(text, size);
        let mut glyphs = Vec::new();
        let mut prev_w = 0.0f32;
        let mut byte_idx = 0usize;
        for ch in text.chars() {
            let mut prefix = text[..byte_idx].to_string();
            prefix.push(ch);
            let next_w = self.measure_text_impl(&prefix, size).0;
            glyphs.push(cvkg_core::ShapedGlyph {
                cluster: byte_idx,
                x_advance: (next_w - prev_w).max(0.0),
                x_offset: prev_w,
                y_offset: 0.0,
            });
            prev_w = next_w;
            byte_idx += ch.len_utf8();
        }
        cvkg_core::TextLayout {
            runs: vec![cvkg_core::GlyphRun {
                text: text.to_string(),
                glyphs,
                width: w,
                height: h,
                rtl: false,
            }],
            width: w,
            height: h,
        }
    }

    /// Shape rich text with support for scale factor and fallbacks.
    pub(crate) fn shape_rich_text_impl(
        &mut self,
        spans: &[cvkg_runic_text::TextSpan],
        max_width: Option<f32>,
        align: cvkg_runic_text::TextAlign,
        overflow: cvkg_runic_text::TextOverflow,
    ) -> Option<cvkg_runic_text::ShapedText> {
        let sf = self.current_scale_factor();
        let mut scaled_spans = spans.to_vec();
        for span in &mut scaled_spans {
            span.style.font_size *= sf;
            if span.style.fallback_families.is_empty() {
                span.style.fallback_families = vec![
                    "SF Pro".to_string(),
                    "Inter".to_string(),
                    "Helvetica Neue".to_string(),
                    "Helvetica".to_string(),
                    "Arial".to_string(),
                    "sans-serif".to_string(),
                ];
            }
        }
        let scaled_max_width = max_width.map(|w| w * sf);
        cvkg_runic_text::with_shared_engine(|engine| {
            engine
                .shape_layout(&scaled_spans, scaled_max_width, align, overflow)
                .ok()
        })
    }

    /// Draw shaped text to the renderer buffers.
    pub(crate) fn draw_shaped_text_impl(
        &mut self,
        shaped: &cvkg_runic_text::ShapedText,
        x: f32,
        y: f32,
    ) {
        for glyph in &shaped.glyphs {
            let byte_idx = shaped
                .grapheme_boundaries
                .get(glyph.cluster as usize)
                .copied()
                .unwrap_or(0);
            let mut span_color = [1.0, 1.0, 1.0, 1.0];
            for span in &shaped.spans {
                if byte_idx >= span.byte_offset && byte_idx < span.byte_offset + span.text.len() {
                    span_color = [
                        span.style.color[0] as f32 / 255.0,
                        span.style.color[1] as f32 / 255.0,
                        span.style.color[2] as f32 / 255.0,
                        span.style.color[3] as f32 / 255.0,
                    ];
                    break;
                }
            }
            let c = self.apply_opacity(span_color);

            let cache_key = glyph.cache_key;
            let (uv_rect, w, h, x_off, y_off) = if let Some(info) =
                self.text.glyph_cache.get(&cache_key)
            {
                *info
            } else {
                let rasterized =
                    cvkg_runic_text::with_shared_engine(|engine| engine.rasterize(cache_key));
                if let Some(image) = rasterized {
                    let glyph_id = image.glyph_id;
                    let data_len = image.data.len();
                    let gw = image.width;
                    let gh = image.height;
                    let x_offset = image.x_offset;
                    let y_offset = image.y_offset;
                    let (rgba_data, gw, gh) = glyph_image_to_rgba(image);
                    if gw == 0 || gh == 0 {
                        let info = (Rect::zero(), 0.0, 0.0, 0.0, 0.0);
                        self.text.glyph_cache.put(cache_key, info);
                        continue;
                    }
                    if rgba_data.is_empty() {
                        tracing::warn!(
                            "Glyph rasterizer returned unsupported pixel format for glyph {} ({} bytes, {}x{}), skipping",
                            glyph_id,
                            data_len,
                            gw,
                            gh
                        );
                        continue;
                    }

                    let pack_res = self.heim_packer.pack(gw, gh);
                    let (nx, ny) = if let Some(pos) = pack_res {
                        pos
                    } else {
                        self.reclaim_vram();
                        match self.heim_packer.pack(gw, gh) {
                            Some(pos) => pos,
                            None => {
                                tracing::error!(
                                    "Glyph heim critically full after reclaim: cannot pack {}x{} glyph, skipping",
                                    gw,
                                    gh
                                );
                                continue;
                            }
                        }
                    };

                    self.queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.mega_heim_tex,
                            mip_level: 0,
                            origin: wgpu::Origin3d { x: nx, y: ny, z: 0 },
                            aspect: wgpu::TextureAspect::All,
                        },
                        &rgba_data,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(gw * 4),
                            rows_per_image: Some(gh),
                        },
                        wgpu::Extent3d {
                            width: gw,
                            height: gh,
                            depth_or_array_layers: 1,
                        },
                    );

                    let tex_w = self.mega_heim_tex.width() as f32;
                    let tex_h = self.mega_heim_tex.height() as f32;
                    let info = (
                        Rect {
                            x: nx as f32 / tex_w,
                            y: ny as f32 / tex_h,
                            width: gw as f32 / tex_w,
                            height: gh as f32 / tex_h,
                        },
                        gw as f32,
                        gh as f32,
                        x_offset,
                        y_offset,
                    );
                    self.text.glyph_cache.put(cache_key, info);
                    info
                } else {
                    (Rect::zero(), 0.0, 0.0, 0.0, 0.0)
                }
            };

            if w > 0.0 {
                let sf = self.current_scale_factor();
                let glyph_rect = Rect {
                    x: x + (glyph.x + x_off) / sf,
                    y: y + (glyph.y - y_off) / sf,
                    width: w / sf,
                    height: h / sf,
                };
                let tid = self.get_texture_id("__mega_heim");
                let slice = self
                    .slice_stack
                    .last()
                    .copied()
                    .map(|(a, o)| [a, o, 1.0, 1.0])
                    .unwrap_or([0.0, 0.0, 0.0, 1.0]);
                self.fill_rect_with_full_params_and_slice(
                    glyph_rect,
                    c,
                    6,
                    tid,
                    0.0,
                    uv_rect,
                    slice,
                    [glyph.glyph_index as f32, glyph.time_offset],
                );
            }
        }
    }

    /// Draw text using shaped text cache lookups.
    pub(crate) fn draw_text_impl(
        &mut self,
        text: &str,
        rect: &cvkg_core::Rect,
        size: f32,
        color: [f32; 4],
        h_align: cvkg_core::TextHAlign,
        v_align: cvkg_core::TextVAlign,
    ) {
        // The shaped cache stores physical-pixel glyph positions (shaping is
        // done at font_size * scale_factor), so the key must include the
        // scale factor or a DPI change serves glyphs rasterized for the old
        // scale — visibly soft text after fullscreen / monitor moves.
        let cache_key = (
            text.to_string(),
            (size * 100.0 * self.current_scale_factor()) as u32,
        );
        let r = (color[0] * 255.0).clamp(0.0, 255.0) as u8;
        let g = (color[1] * 255.0).clamp(0.0, 255.0) as u8;
        let b = (color[2] * 255.0).clamp(0.0, 255.0) as u8;
        let a = (color[3] * 255.0).clamp(0.0, 255.0) as u8;
        let cached = self.text.shaped_cache.get(&cache_key).cloned();
        if let Some(shaped) = cached {
            // The cache key covers text/size/scale only, but the cached
            // shape also bakes in the wrap width of the first caller.
            // Reuse it unless its widest line no longer fits this rect
            // (the first caller had a wider box, so lines would clip
            // here); a wider rect is fine — the cached wrap still fits
            // and alignment is recomputed from `shaped.width`.
            if shaped.width / self.current_scale_factor() <= rect.width + 0.5 {
                let color_matches = shaped
                    .spans
                    .first()
                    .map(|s| s.style.color == [r, g, b, a])
                    .unwrap_or(false);
                if color_matches {
                    self.draw_shaped_text_aligned(&shaped, rect, size, h_align, v_align);
                    return;
                }
                let mut shaped = (*shaped).clone();
                for span in &mut shaped.spans {
                    span.style.color = [r, g, b, a];
                }
                self.draw_shaped_text_aligned(&shaped, rect, size, h_align, v_align);
                return;
            }
        }
        let mut style =
            cvkg_runic_text::TextStyle::new(&cvkg_runic_text::effective_default_family(), size);
        style.color = [r, g, b, a];
        let spans = [cvkg_runic_text::TextSpan::new(text, style)];
        let h_text_align = match h_align {
            cvkg_core::TextHAlign::Left => cvkg_runic_text::TextAlign::Start,
            cvkg_core::TextHAlign::Center => cvkg_runic_text::TextAlign::Center,
            cvkg_core::TextHAlign::Right => cvkg_runic_text::TextAlign::End,
        };
        if let Some(shaped) = self.shape_rich_text_impl(
            &spans,
            // Wrap to the destination rect (in logical units; the impl
            // scales it by the scale factor). Shaping without a max width
            // let long labels overflow their rect and clip at the edge.
            Some(rect.width),
            h_text_align,
            cvkg_runic_text::TextOverflow::WordWrap,
        ) {
            let shaped = std::sync::Arc::new(shaped);
            self.draw_shaped_text_aligned(&shaped, rect, size, h_align, v_align);
            self.text.shaped_cache.put(cache_key, shaped);
        }
    }

    /// Compute baseline x,y from rect + alignment, then draw.
    fn draw_shaped_text_aligned(
        &mut self,
        shaped: &cvkg_runic_text::ShapedText,
        rect: &cvkg_core::Rect,
        size: f32,
        h_align: cvkg_core::TextHAlign,
        v_align: cvkg_core::TextVAlign,
    ) {
        // Shaping is done at physical pixel size (font_size * scale_factor),
        // so `shaped` metrics (ascent/descent/width) are in physical units.
        // The destination rect is in logical units. Convert the shaped
        // metrics to logical units before aligning; mixing the two used to
        // push centered/right-aligned text off-center by (sf - 1) * text_w
        // and to vertically misplace text whenever the scale factor != 1.
        let sf = self.current_scale_factor();
        let text_w = shaped.width / sf;
        let text_h = shaped.height / sf;

        // X position based on horizontal alignment (logical units).
        let x = match h_align {
            cvkg_core::TextHAlign::Left => rect.x,
            cvkg_core::TextHAlign::Center => rect.x + (rect.width - text_w) / 2.0,
            cvkg_core::TextHAlign::Right => rect.x + rect.width - text_w,
        };

        // Y position: `y` is the layout-box top in logical units.
        // draw_shaped_text_impl adds `glyph.y / sf` on top of it, and
        // glyph.y is the first line's baseline offset (half-leading +
        // ascent, in physical units) — so adding an ascent here would
        // double-count it and push the text down by a full ascent.
        // `text_h` is the full multi-line layout height, so multi-line
        // text centers on its block rather than on the first line alone.
        let y = match v_align {
            cvkg_core::TextVAlign::Top => rect.y,
            cvkg_core::TextVAlign::Middle => rect.y + (rect.height - text_h) / 2.0,
            cvkg_core::TextVAlign::Bottom => rect.y + rect.height - text_h,
        };

        self.draw_shaped_text_impl(shaped, x, y);
    }
}

fn glyph_image_to_rgba(image: cvkg_runic_text::GlyphImage) -> (Vec<u8>, u32, u32) {
    let width = image.width;
    let height = image.height;
    let pixels = width.saturating_mul(height) as usize;

    if pixels == 0 || image.data.is_empty() {
        return (Vec::new(), width, height);
    }

    let (bytes_per_pixel, remainder) = (image.data.len() / pixels, image.data.len() % pixels);
    if remainder != 0 {
        tracing::warn!(
            "Glyph rasterizer returned {} bytes for {}x{} glyph; expected whole pixels ({} bytes per pixel)",
            image.data.len(),
            width,
            height,
            bytes_per_pixel
        );
        return (Vec::new(), width, height);
    }

    let rgba_data = match bytes_per_pixel {
        1 => {
            let mut data = Vec::with_capacity(pixels * 4);
            for alpha in &image.data {
                data.push(255);
                data.push(255);
                data.push(255);
                data.push(*alpha);
            }
            data
        }
        3 => {
            let mut data = Vec::with_capacity(pixels * 4);
            for rgb in image.data.as_chunks::<3>().0 {
                let alpha = rgb.iter().copied().max().unwrap_or(0);
                data.push(255);
                data.push(255);
                data.push(255);
                data.push(alpha);
            }
            data
        }
        4 => {
            let mut data = image.data;
            for chunk in data.as_chunks_mut::<4>().0 {
                // Swash's LCD subpixel mask stores three horizontally-shifted
                // coverage values in RGB with alpha = 0. Collapse them into a
                // single white coverage texel, matching the software renderer;
                // keeping the RGB mask makes material 6 tint each channel with
                // a shifted copy of the glyph (visible colour fringing/doubling).
                if chunk[3] == 0 && (chunk[0] > 0 || chunk[1] > 0 || chunk[2] > 0) {
                    let coverage = chunk[0].max(chunk[1]).max(chunk[2]);
                    chunk[0] = 255;
                    chunk[1] = 255;
                    chunk[2] = 255;
                    chunk[3] = coverage;
                }
            }
            data
        }
        _ => {
            tracing::warn!(
                "Glyph rasterizer returned unsupported {} bytes per pixel for {}x{} glyph ({} bytes total)",
                bytes_per_pixel,
                width,
                height,
                image.data.len()
            );
            Vec::new()
        }
    };

    (rgba_data, width, height)
}

#[cfg(test)]
mod tests {
    use super::glyph_image_to_rgba;

    #[test]
    fn glyph_image_to_rgba_keeps_rgba_color_data() {
        let image = cvkg_runic_text::GlyphImage {
            glyph_id: 1,
            width: 2,
            height: 1,
            data: vec![1, 2, 3, 4, 5, 6, 7, 8],
            x_offset: 0.0,
            y_offset: 0.0,
            cache_key: 42,
        };

        assert_eq!(
            glyph_image_to_rgba(image),
            (vec![1, 2, 3, 4, 5, 6, 7, 8], 2, 1)
        );
    }

    #[test]
    fn glyph_image_to_rgba_expands_grayscale_alpha() {
        let image = cvkg_runic_text::GlyphImage {
            glyph_id: 1,
            width: 3,
            height: 1,
            data: vec![0, 128, 255],
            x_offset: 0.0,
            y_offset: 0.0,
            cache_key: 42,
        };

        assert_eq!(
            glyph_image_to_rgba(image),
            (
                vec![255, 255, 255, 0, 255, 255, 255, 128, 255, 255, 255, 255],
                3,
                1
            )
        );
    }

    #[test]
    fn glyph_image_to_rgba_collapses_4byte_subpixel_mask_to_white_coverage() {
        let image = cvkg_runic_text::GlyphImage {
            glyph_id: 1,
            width: 2,
            height: 1,
            // Swash SubpixelMask layout: RGB = shifted coverages, A = 0.
            data: vec![10, 20, 30, 0, 40, 50, 60, 0],
            x_offset: 0.0,
            y_offset: 0.0,
            cache_key: 42,
        };

        assert_eq!(
            glyph_image_to_rgba(image),
            (vec![255, 255, 255, 30, 255, 255, 255, 60], 2, 1)
        );
    }

    #[test]
    fn glyph_image_to_rgba_collapses_subpixel_rgb_to_alpha() {
        let image = cvkg_runic_text::GlyphImage {
            glyph_id: 1,
            width: 2,
            height: 1,
            data: vec![0, 128, 255, 255, 0, 64],
            x_offset: 0.0,
            y_offset: 0.0,
            cache_key: 42,
        };

        assert_eq!(
            glyph_image_to_rgba(image),
            (vec![255, 255, 255, 255, 255, 255, 255, 255], 2, 1)
        );
    }
}

/// Convert a shaped paragraph into a core `TextLayout` (glyph-run model).
///
/// Pure function over engine output: glyph positions (`x`), advances, and
/// cluster byte offsets are preserved as-is, so downstream hit-testing
/// (`TextLayout::hit_test_x`) and caret placement (`x_for_byte`) operate on
/// real shaped positions.
pub fn shaped_to_text_layout(
    text: &str,
    shaped: &cvkg_runic_text::ShapedText,
) -> cvkg_core::TextLayout {
    let glyphs: Vec<cvkg_core::ShapedGlyph> = shaped
        .glyphs
        .iter()
        .map(|g| cvkg_core::ShapedGlyph {
            cluster: g.cluster as usize,
            x_advance: g.advance_width,
            x_offset: g.x,
            y_offset: 0.0,
        })
        .collect();
    cvkg_core::TextLayout {
        runs: vec![cvkg_core::GlyphRun {
            text: text.to_string(),
            glyphs,
            width: shaped.width,
            height: shaped.height,
            rtl: shaped.has_rtl,
        }],
        width: shaped.width,
        height: shaped.height,
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    fn fake_shaped(text: &str, advances: &[f32], rtl: bool) -> cvkg_runic_text::ShapedText {
        // Build glyphs at cumulative x from advances; cluster = byte offset.
        let mut glyphs = Vec::new();
        let mut x = 0.0;
        let mut byte = 0usize;
        for (i, &adv) in advances.iter().enumerate() {
            glyphs.push(cvkg_runic_text::GlyphInstance {
                glyph_id: i as u16,
                x,
                y: 0.0,
                angle: 0.0,
                advance_width: adv,
                advance_height: 0.0,
                cluster: byte as u32,
                is_rtl: rtl,
                cache_key: 0,
                glyph_index: i,
                time_offset: 0.0,
            });
            x += adv;
            byte += text[text
                .char_indices()
                .nth(i)
                .map(|(b, _)| b)
                .unwrap_or(text.len())..]
                .chars()
                .next()
                .map(|c| c.len_utf8())
                .unwrap_or(0);
        }
        cvkg_runic_text::ShapedText {
            glyphs,
            lines: vec![],
            width: x,
            height: 12.0,
            text: text.to_string(),
            spans: vec![],
            has_rtl: rtl,
            ascent: 10.0,
            descent: 2.0,
            line_gap: 0.0,
            grapheme_boundaries: vec![],
        }
    }

    #[test]
    fn conversion_preserves_positions_for_hit_testing() {
        // "hi": two glyphs, advances 5 and 7 -> total 12.
        let shaped = fake_shaped("hi", &[5.0, 7.0], false);
        let layout = shaped_to_text_layout("hi", &shaped);
        assert_eq!(layout.runs.len(), 1);
        assert_eq!(layout.width, 12.0);
        // x=7 falls inside glyph 1 ([5,12)) -> byte 1.
        assert_eq!(layout.hit_test_x(7.0), 1);
        // x=2 falls inside glyph 0 ([0,5)) -> byte 0.
        assert_eq!(layout.hit_test_x(2.0), 0);
        // Caret for byte 1 sits at the glyph's shaped x.
        assert_eq!(layout.x_for_byte(1), 5.0);
    }

    #[test]
    fn conversion_flags_rtl_runs() {
        let shaped = fake_shaped("مرحبا", &[4.0, 4.0], true);
        let layout = shaped_to_text_layout("مرحبا", &shaped);
        assert!(layout.runs[0].rtl);
        assert_eq!(layout.width, 8.0);
    }

    #[test]
    fn empty_text_layouts_to_empty() {
        let shaped = cvkg_runic_text::ShapedText {
            glyphs: vec![],
            lines: vec![],
            width: 0.0,
            height: 0.0,
            text: String::new(),
            spans: vec![],
            has_rtl: false,
            ascent: 0.0,
            descent: 0.0,
            line_gap: 0.0,
            grapheme_boundaries: vec![],
        };
        let layout = shaped_to_text_layout("", &shaped);
        assert_eq!(layout.width, 0.0);
        assert!(layout.runs.iter().all(|r| r.glyphs.is_empty()));
    }
}
