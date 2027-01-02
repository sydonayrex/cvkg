use crate::draw::{parse_svg_animations, usvg_to_lyon};
use crate::renderer::GpuRenderer;
use crate::types::{SvgAnimation, SvgModel, SvgPath};
use crate::vertex::{CustomStrokeVertexConstructor, SceneVertexConstructor, Vertex};
use cvkg_core::{Rect, Renderer};
use lyon::tessellation::{
    BuffersBuilder, FillOptions, FillTessellator, StrokeOptions, StrokeTessellator, VertexBuffers,
};

/// SVG tessellation parameters.
pub(crate) struct TessellateParams<'a> {
    pub(crate) fill_tessellator: &'a mut FillTessellator,
    pub(crate) stroke_tessellator: &'a mut StrokeTessellator,
    pub(crate) vertices: &'a mut Vec<Vertex>,
    pub(crate) indices: &'a mut Vec<u32>,
    pub(crate) parsed_animations: &'a [SvgAnimation],
    pub(crate) finalized_animations: &'a mut Vec<SvgAnimation>,
    pub(crate) paths: &'a mut Vec<crate::types::SvgPath>,
}

/// Build a new Lyon path containing only the "on" segments of `dasharray`.
fn dashed_path(path: &lyon::path::Path, dasharray: &[f32], offset: f32) -> lyon::path::Path {
    if dasharray.len() < 2 || dasharray.len() % 2 != 0 {
        return path.clone();
    }
    let period: f32 = dasharray.iter().sum();
    if !period.is_finite() || period <= 0.0 || dasharray.iter().any(|v| *v < 0.0) {
        return path.clone();
    }
    let total_len = lyon::algorithms::length::approximate_length(path, 0.1);
    let mut state = DashState {
        array: dasharray.to_vec(),
        period,
        offset,
        total_len,
        builder: lyon::path::Path::builder(),
        dash_start: None,
        last_pos: None,
    };
    lyon::algorithms::walk::walk_along_path(path.iter(), 0.0, 0.1, &mut state);
    state.finish()
}

struct DashState {
    array: Vec<f32>,
    period: f32,
    offset: f32,
    total_len: f32,
    builder: lyon::path::Builder,
    dash_start: Option<lyon::math::Point>,
    last_pos: Option<lyon::math::Point>,
}

impl DashState {
    fn phase(&self, distance: f32) -> (bool, f32) {
        let mut p = (distance + self.offset).rem_euclid(self.period);
        for (i, &len) in self.array.iter().enumerate() {
            if p < len {
                return (i % 2 == 0, (len - p).max(0.001));
            }
            p -= len;
        }
        (false, 0.001)
    }

    fn emit_dash(&mut self, end: lyon::math::Point) {
        if let Some(start) = self.dash_start.take() {
            self.builder.begin(start);
            self.builder.line_to(end);
            self.builder.end(false);
        }
    }

    fn finish(mut self) -> lyon::path::Path {
        if let Some(pos) = self.last_pos {
            self.emit_dash(pos);
        }
        self.builder.build()
    }
}

impl lyon::algorithms::walk::Pattern for DashState {
    fn next(&mut self, event: lyon::algorithms::walk::WalkerEvent<'_>) -> Option<f32> {
        let (in_dash, step) = self.phase(event.distance);
        if in_dash {
            if self.dash_start.is_none() {
                self.dash_start = Some(event.position);
            }
        } else {
            self.emit_dash(event.position);
        }
        self.last_pos = Some(event.position);
        Some(step.min((self.total_len - event.distance).max(0.001)))
    }

    fn begin(&mut self, _distance: f32) -> Option<f32> {
        // Do not bridge a dash across separate sub-paths.
        self.dash_start = None;
        Some(0.001)
    }
}

impl GpuRenderer {
    fn build_svg_model(&self, data: &[u8]) -> Option<(SvgModel, usvg::Tree)> {
        let opt = usvg::Options::default();
        let font_resolver = usvg::FontdbResolver::system();
        let resolvers = usvg::Resolvers {
            font: &font_resolver,
            ..Default::default()
        };
        // Give id-less animation parents synthetic ids first so the parser
        // and the XML rewriter can target them (see synthesize_animation_ids).
        let xml = cvkg_core::svg_animation::synthesize_animation_ids(
            &String::from_utf8_lossy(data),
        );
        let tree = usvg::Tree::from_str(&xml, &opt, &resolvers).ok()?;
        let view_box = Rect {
            x: 0.0,
            y: 0.0,
            width: tree.size().width(),
            height: tree.size().height(),
        };
        let parsed_animations = parse_svg_animations(xml.as_bytes());
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut fill_tessellator = FillTessellator::new();
        let mut stroke_tessellator = StrokeTessellator::new();
        let mut finalized_animations = Vec::new();
        let mut paths = Vec::new();
        for child in tree.root().children() {
            let mut tess_params = TessellateParams {
                fill_tessellator: &mut fill_tessellator,
                stroke_tessellator: &mut stroke_tessellator,
                vertices: &mut vertices,
                indices: &mut indices,
                parsed_animations: &parsed_animations,
                finalized_animations: &mut finalized_animations,
                paths: &mut paths,
            };
            self.tessellate_node(child, &mut tess_params);
        }
        Some((
            SvgModel {
                vertices,
                indices,
                view_box,
                paths,
                animations: finalized_animations,
                source_xml: Some(xml),
            },
            tree,
        ))
    }

    /// Return `<title>`/`<desc>` metadata for a loaded SVG model.
    pub fn svg_metadata(&self, name: &str) -> Option<(Option<String>, Option<String>)> {
        let src = self.svg.model_cache.peek(name)?.source_xml.as_deref()?;
        let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(src.as_bytes());
        if title.is_some() || desc.is_some() {
            Some((title, desc))
        } else {
            None
        }
    }

    /// load_svg -- Parses an SVG file and tessellates its paths into GPU triangles.
    pub fn load_svg(&mut self, name: &str, data: &[u8]) {
        if self.svg.model_cache.contains(name) {
            return;
        }
        let Some((model, tree)) = self.build_svg_model(data) else {
            tracing::error!("Failed to parse SVG '{}', skipping load", name);
            return;
        };
        let (title, desc) = cvkg_core::svg_animation::parse_svg_metadata(data);
        if title.is_some() || desc.is_some() {
            let msg = match (&title, &desc) {
                (Some(t), Some(d)) => format!("SVG {name}: {t} — {d}"),
                (Some(t), None) => format!("SVG {name}: {t}"),
                (None, Some(d)) => format!("SVG {name}: {d}"),
                (None, None) => String::new(),
            };
            cvkg_core::Renderer::announce(self, &msg, cvkg_core::AnnouncementPriority::Polite);
        }
        self.svg.model_cache.put(name.to_string(), model);
        self.svg.tree_cache.put(name.to_string(), tree);
    }

    pub(crate) fn tessellate_node(&self, node: &usvg::Node, params: &mut TessellateParams<'_>) {
        let start_idx = params.vertices.len();
        let start_idx_indices = params.indices.len();
        let node_id = match node {
            usvg::Node::Group(g) => g.id().to_string(),
            usvg::Node::Path(p) => p.id().to_string(),
            _ => String::new(),
        };
        let mut node_path_len: f32 = 0.0;

        if let usvg::Node::Group(ref group) = *node {
            for child in group.children() {
                let mut child_params = TessellateParams {
                    fill_tessellator: params.fill_tessellator,
                    stroke_tessellator: params.stroke_tessellator,
                    vertices: params.vertices,
                    indices: params.indices,
                    parsed_animations: params.parsed_animations,
                    finalized_animations: params.finalized_animations,
                    paths: params.paths,
                };
                self.tessellate_node(child, &mut child_params);
            }
        } else if let usvg::Node::Path(ref path) = *node {
            let has_fill = path.fill().is_some();
            let has_stroke = path.stroke().is_some();

            // If neither fill nor stroke, log and skip
            if !has_fill && !has_stroke {
                tracing::debug!("SVG path '{}' has no fill or stroke, skipping", node_id);
                return;
            }

            let lyon_path = usvg_to_lyon(path, node.abs_transform());
            node_path_len = lyon::algorithms::length::approximate_length(&lyon_path, 0.1);
            let clip = [-f32::INFINITY, -f32::INFINITY, f32::INFINITY, f32::INFINITY]; // Default clip

            // Tessellate fill if present
            if has_fill && let Some(fill) = path.fill() {
                let paint = fill.paint();
                let fill_opacity = fill.opacity().get();
                // Convert SVG fill rule to Lyon fill rule
                let fill_rule = match fill.rule() {
                    usvg::FillRule::EvenOdd => lyon::tessellation::FillRule::EvenOdd,
                    usvg::FillRule::NonZero => lyon::tessellation::FillRule::NonZero,
                };

                match paint {
                    usvg::Paint::Color(c) => {
                        let color = [
                            c.red as f32 / 255.0,
                            c.green as f32 / 255.0,
                            c.blue as f32 / 255.0,
                            fill_opacity,
                        ];
                        Self::tessellate_fill_solid(&lyon_path, color, &node_id, params, fill_rule);
                    }
                    usvg::Paint::LinearGradient(g) => {
                        Self::tessellate_fill_gradient(
                            &lyon_path,
                            g,
                            fill_opacity,
                            &node_id,
                            params,
                            fill_rule,
                        );
                    }
                    usvg::Paint::RadialGradient(g) => {
                        Self::tessellate_fill_radial_gradient(
                            &lyon_path,
                            g,
                            fill_opacity,
                            &node_id,
                            params,
                            fill_rule,
                        );
                    }
                    usvg::Paint::Pattern(_) => {
                        tracing::warn!(
                            "SVG path '{}' uses pattern fill which is not supported, using white fallback",
                            node_id
                        );
                        let color = [1.0, 1.0, 1.0, fill_opacity];
                        Self::tessellate_fill_solid(&lyon_path, color, &node_id, params, fill_rule);
                    }
                }
            }

            // Tessellate stroke if present
            if has_stroke && let Some(stroke) = path.stroke() {
                let base_vertex_idx = params.vertices.len() as u32;
                let stroke_width = stroke.width().get(); // Direct float value
                let color = match stroke.paint() {
                    usvg::Paint::Color(c) => [
                        c.red as f32 / 255.0,
                        c.green as f32 / 255.0,
                        c.blue as f32 / 255.0,
                        stroke.opacity().get(),
                    ],
                    usvg::Paint::LinearGradient(_)
                    | usvg::Paint::RadialGradient(_)
                    | usvg::Paint::Pattern(_) => {
                        tracing::warn!(
                            "SVG path '{}' uses gradient/pattern stroke which is not supported, using white fallback",
                            node_id
                        );
                        [1.0, 1.0, 1.0, 1.0]
                    }
                };

                // Build stroke options from SVG stroke properties
                let mut stroke_opts = StrokeOptions::default().with_line_width(stroke_width);

                // Line cap
                stroke_opts = match stroke.linecap() {
                    usvg::LineCap::Butt => {
                        stroke_opts.with_line_cap(lyon::tessellation::LineCap::Butt)
                    }
                    usvg::LineCap::Round => {
                        stroke_opts.with_line_cap(lyon::tessellation::LineCap::Round)
                    }
                    usvg::LineCap::Square => {
                        stroke_opts.with_line_cap(lyon::tessellation::LineCap::Square)
                    }
                };

                // Line join
                stroke_opts = match stroke.linejoin() {
                    usvg::LineJoin::Miter => {
                        stroke_opts.with_line_join(lyon::tessellation::LineJoin::Miter)
                    }
                    usvg::LineJoin::Round => {
                        stroke_opts.with_line_join(lyon::tessellation::LineJoin::Round)
                    }
                    usvg::LineJoin::Bevel => {
                        stroke_opts.with_line_join(lyon::tessellation::LineJoin::Bevel)
                    }
                    _ => stroke_opts,
                };

                // Miter limit
                stroke_opts = stroke_opts.with_miter_limit(stroke.miterlimit().get());

                // Split dashed strokes into dash segments before tessellation;
                // Lyon's StrokeOptions has no native dash support.
                let dashed = stroke
                    .dasharray()
                    .map(|arr| dashed_path(&lyon_path, arr, stroke.dashoffset()));
                let stroke_path = dashed.as_ref().unwrap_or(&lyon_path);

                let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
                let path_length = lyon::algorithms::length::approximate_length(&lyon_path, 0.1);

                if let Err(e) = params.stroke_tessellator.tessellate_path(
                    stroke_path,
                    &stroke_opts,
                    &mut BuffersBuilder::new(
                        &mut buffers,
                        CustomStrokeVertexConstructor {
                            color,
                            clip,
                            path_length,
                        },
                    ),
                ) {
                    tracing::warn!(
                        "SVG stroke tessellation failed for path '{}': {:?}, skipping",
                        node_id,
                        e
                    );
                    return;
                }

                params.vertices.extend(buffers.vertices);
                for idx in buffers.indices {
                    params.indices.push(base_vertex_idx + idx);
                }
            }
        }

        let end_idx = params.vertices.len();
        let end_idx_indices = params.indices.len();
        let _ = end_idx_indices;
        if !node_id.is_empty() && start_idx < end_idx {
            for anim in params.parsed_animations {
                if anim.target_id == node_id {
                    let mut final_anim = anim.clone();
                    final_anim.vertex_range = start_idx..end_idx;
                    params.finalized_animations.push(final_anim);
                }
            }
            // Record this path's range for per-path transforms.
            params.paths.push(crate::types::SvgPath {
                id: node_id,
                vertex_range: start_idx..end_idx,
                index_range: start_idx_indices..params.indices.len(),
                local_transform: Default::default(),
                path_length: node_path_len,
            });
        }
    }

    /// Tessellate a solid-color fill.
    fn tessellate_fill_solid(
        lyon_path: &lyon::path::Path,
        color: [f32; 4],
        node_id: &String,
        params: &mut TessellateParams<'_>,
        fill_rule: lyon::tessellation::FillRule,
    ) {
        let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let base_vertex_idx = params.vertices.len() as u32;
        if let Err(e) = params.fill_tessellator.tessellate_path(
            lyon_path,
            &FillOptions::default().with_fill_rule(fill_rule),
            &mut BuffersBuilder::new(&mut buffers, SceneVertexConstructor { color }),
        ) {
            tracing::warn!(
                "SVG fill tessellation failed for path '{}': {:?}, skipping",
                node_id,
                e
            );
            return;
        }
        params.vertices.extend(buffers.vertices);
        for idx in buffers.indices {
            params.indices.push(base_vertex_idx + idx);
        }
    }

    /// Compute gradient color for a position in SVG space.
    fn gradient_color_at(stops: &[usvg::Stop], pos: f32, fill_opacity: f32) -> [f32; 4] {
        if stops.is_empty() {
            return [1.0, 1.0, 1.0, fill_opacity];
        }
        let pos = pos.clamp(0.0, 1.0);
        let mut start = &stops[0];
        let mut end = &stops[stops.len() - 1];
        for w in stops.windows(2) {
            if pos >= w[0].offset().get() && pos <= w[1].offset().get() {
                start = &w[0];
                end = &w[1];
                break;
            }
        }
        let so = start.offset().get();
        let eo = end.offset().get();
        if pos <= so {
            let c = start.color();
            return [
                c.red as f32 / 255.0,
                c.green as f32 / 255.0,
                c.blue as f32 / 255.0,
                start.opacity().get() * fill_opacity,
            ];
        }
        if pos >= eo {
            let c = end.color();
            return [
                c.red as f32 / 255.0,
                c.green as f32 / 255.0,
                c.blue as f32 / 255.0,
                end.opacity().get() * fill_opacity,
            ];
        }
        let range = eo - so;
        if range < 0.0001 {
            let c = start.color();
            return [
                c.red as f32 / 255.0,
                c.green as f32 / 255.0,
                c.blue as f32 / 255.0,
                start.opacity().get() * fill_opacity,
            ];
        }
        let t = (pos - so) / range;
        let sc = start.color();
        let ec = end.color();
        [
            (sc.red as f32 + (ec.red as f32 - sc.red as f32) * t) / 255.0,
            (sc.green as f32 + (ec.green as f32 - sc.green as f32) * t) / 255.0,
            (sc.blue as f32 + (ec.blue as f32 - sc.blue as f32) * t) / 255.0,
            (start.opacity().get() + (end.opacity().get() - start.opacity().get()) * t)
                * fill_opacity,
        ]
    }

    /// Tessellate a linear gradient fill with per-vertex colors.
    fn tessellate_fill_gradient(
        lyon_path: &lyon::path::Path,
        gradient: &usvg::LinearGradient,
        fill_opacity: f32,
        node_id: &String,
        params: &mut TessellateParams<'_>,
        fill_rule: lyon::tessellation::FillRule,
    ) {
        let x1 = gradient.x1();
        let y1 = gradient.y1();
        let x2 = gradient.x2();
        let y2 = gradient.y2();
        let dx = x2 - x1;
        let dy = y2 - y1;
        let grad_len_sq = dx * dx + dy * dy;

        let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let base_vertex_idx = params.vertices.len() as u32;
        if let Err(e) = params.fill_tessellator.tessellate_path(
            lyon_path,
            &FillOptions::default(),
            &mut BuffersBuilder::new(
                &mut buffers,
                SceneVertexConstructor {
                    color: [1.0, 1.0, 1.0, 1.0],
                },
            ),
        ) {
            tracing::warn!(
                "SVG gradient fill tessellation failed for path '{}': {:?}, skipping",
                node_id,
                e
            );
            return;
        }

        let stops = gradient.stops();
        for mut vertex in buffers.vertices {
            let px = vertex.position[0];
            let py = vertex.position[1];
            let t = if grad_len_sq < 0.0001 {
                0.5
            } else {
                ((px - x1) * dx + (py - y1) * dy) / grad_len_sq
            };
            vertex.color = Self::gradient_color_at(stops, t, fill_opacity);
            params.vertices.push(vertex);
        }
        for idx in buffers.indices {
            params.indices.push(base_vertex_idx + idx);
        }
    }

    /// Tessellate a radial gradient fill with per-vertex colors.
    fn tessellate_fill_radial_gradient(
        lyon_path: &lyon::path::Path,
        gradient: &usvg::RadialGradient,
        fill_opacity: f32,
        node_id: &String,
        params: &mut TessellateParams<'_>,
        fill_rule: lyon::tessellation::FillRule,
    ) {
        let cx = gradient.cx();
        let cy = gradient.cy();
        let r = gradient.r();
        let stops = gradient.stops();

        let mut buffers: VertexBuffers<Vertex, u32> = VertexBuffers::new();
        let base_vertex_idx = params.vertices.len() as u32;
        if let Err(e) = params.fill_tessellator.tessellate_path(
            lyon_path,
            &FillOptions::default(),
            &mut BuffersBuilder::new(
                &mut buffers,
                SceneVertexConstructor {
                    color: [1.0, 1.0, 1.0, 1.0],
                },
            ),
        ) {
            tracing::warn!(
                "SVG radial gradient fill tessellation failed for path '{}': {:?}, skipping",
                node_id,
                e
            );
            return;
        }

        for mut vertex in buffers.vertices {
            let px = vertex.position[0];
            let py = vertex.position[1];
            let dist = ((px - cx) * (px - cx) + (py - cy) * (py - cy)).sqrt();
            let r_val = r.get();
            let t = if r_val < 0.001 {
                0.5
            } else {
                (dist / r_val).clamp(0.0, 1.0)
            };
            vertex.color = Self::gradient_color_at(stops, t, fill_opacity);
            params.vertices.push(vertex);
        }
        for idx in buffers.indices {
            params.indices.push(base_vertex_idx + idx);
        }
    }

    /// draw_svg -- Renders a pre-loaded SVG icon at the specified logical rect.
    /// animation_time_offset shifts the animation phase for this instance,
    /// allowing multiple draws of the same SVG to animate independently.
    pub fn draw_svg(&mut self, name: &str, rect: Rect, color: Option<[f32; 4]>, material_id: u32) {
        if let Some(m) = self.svg.model_cache.get(name) {}
        self.draw_svg_with_offset(name, rect, color, material_id, 0.0);
    }

    pub fn draw_svg_with_offset(
        &mut self,
        name: &str,
        rect: Rect,
        color: Option<[f32; 4]>,
        material_id: u32,
        animation_time_offset: f32,
    ) {
        let maybe = self.svg.model_cache.get(name);
        if let Some(m) = maybe {}
        self.draw_svg_with_order(name, rect, color, material_id, animation_time_offset, 0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_svg_fit(
        &mut self,
        name: &str,
        rect: Rect,
        color: Option<[f32; 4]>,
        material_id: u32,
        animation_time_offset: f32,
        draw_order: i32,
        fit: cvkg_core::SvgFit,
    ) {
        if self.svg.model_cache.get(name).is_none() {
            self.load_svg(name, name.as_bytes());
        }
        let fitted = if let Some(model) = self.svg.model_cache.get(name) {
            let vb = model.view_box;
            let (vw, vh) = (vb.width.max(0.001), vb.height.max(0.001));
            let (sx, sy) = match fit {
                cvkg_core::SvgFit::Stretch => (rect.width / vw, rect.height / vh),
                cvkg_core::SvgFit::Meet => {
                    let s = (rect.width / vw).min(rect.height / vh);
                    (s, s)
                }
                cvkg_core::SvgFit::Slice => {
                    let s = (rect.width / vw).max(rect.height / vh);
                    (s, s)
                }
            };
            let w = vw * sx;
            let h = vh * sy;
            Rect {
                x: rect.x + (rect.width - w) * 0.5,
                y: rect.y + (rect.height - h) * 0.5,
                width: w,
                height: h,
            }
        } else {
            rect
        };
        self.draw_svg_with_order(
            name,
            fitted,
            color,
            material_id,
            animation_time_offset,
            draw_order,
        );
    }

    pub fn draw_svg_with_order(
        &mut self,
        name: &str,
        rect: Rect,
        color: Option<[f32; 4]>,
        material_id: u32,
        animation_time_offset: f32,
        draw_order: i32,
    ) {
        let clip_rect = self.clip_stack.last().copied().unwrap_or(cvkg_core::Rect {
            x: -10000.0,
            y: -10000.0,
            width: 20000.0,
            height: 20000.0,
        });
        let scale = self.current_scale_factor();
        let screen_w = self.current_width() as f32 / scale;
        let screen_h = self.current_height() as f32 / scale;

        // Cull in world space: `rect` is in the caller's local coordinate
        // space and is translated/transformed by the active VNode/transform
        // stack just like filled rects. Comparing local rect bounds against
        // the world-space clip dropped every icon under a pushed translation
        // (e.g. sidebar/editor panels).
        let m = self
            .transform_stack
            .last()
            .copied()
            .unwrap_or(glam::Mat3::IDENTITY);
        let translation = self.current_translation();
        let transform_point = |x: f32, y: f32| {
            let p = m * glam::Vec3::new(x + translation.x, y + translation.y, 1.0);
            (p.x, p.y)
        };
        let (x0, y0) = transform_point(rect.x, rect.y);
        let (x1, y1) = transform_point(rect.x + rect.width, rect.y + rect.height);
        let world = cvkg_core::Rect {
            x: x0.min(x1),
            y: y0.min(y1),
            width: (x1 - x0).abs(),
            height: (y1 - y0).abs(),
        };

        if world.x > clip_rect.x + clip_rect.width
            || world.x + world.width < clip_rect.x
            || world.y > clip_rect.y + clip_rect.height
            || world.y + world.height < clip_rect.y
        {
            return;
        }

        tracing::trace!(
            "DRAW_SVG '{}' called with rect: {:?}, model_view_box: {:?}",
            name,
            rect,
            self.svg.model_cache.get(name).map(|m| m.view_box)
        );

        if world.x > screen_w
            || world.x + world.width < 0.0
            || world.y > screen_h
            || world.y + world.height < 0.0
        {
            return;
        }

        // The `Renderer` trait takes raw SVG markup in `name` (the software
        // renderer parses it directly on every draw) while `load_svg` exists
        // for named preloaded assets. Lazily parse and cache markup strings so
        // icons and inline SVGs render on the GPU path too.
        if self.svg.model_cache.get(name).is_none() {
            self.load_svg(name, name.as_bytes());
        }
        let base_model = match self.svg.model_cache.get(name) {
            Some(m) => m.clone(),
            None => return,
        };
        let effective_time = self.current_scene.time + animation_time_offset;
        let (model, used_snapshot) = if !base_model.animations.is_empty() {
            if let Some(src) = &base_model.source_xml {
                // Quantize time to 60Hz frames so repeated draws in the same frame reuse
                // the tessellated snapshot; mark_source_dirty invalidates all frames.
                let tick = (effective_time * 60.0).round().max(0.0) as u32;
                let key = (name.to_string(), tick);
                if let Some(m) = self.svg.animated_frame_cache.get(&key).cloned() {
                    (m, true)
                } else {
                    let xml = cvkg_core::svg_animation::apply_svg_animations_to_xml(
                        src,
                        &base_model.animations,
                        effective_time,
                    );
                    match self.build_svg_model(xml.as_bytes()) {
                        Some((m, _)) => {
                            self.svg.animated_frame_cache.put(key, m.clone());
                            (m, true)
                        }
                        None => (base_model, false),
                    }
                }
            } else {
                (base_model, false)
            }
        } else {
            (base_model, false)
        };

        let base_idx = self.vertices.len() as u32;
        let clip_rect = self.clip_stack.last().copied().unwrap_or(cvkg_core::Rect {
            x: -10000.0,
            y: -10000.0,
            width: 20000.0,
            height: 20000.0,
        });
        let clip = [clip_rect.x, clip_rect.y, clip_rect.width, clip_rect.height];
        let scale = self.current_scale_factor();
        let snap = |v: f32| (v * scale).round() / scale;

        if model.paths.is_empty() {
            // Fallback: no path data, treat all vertices as one blob.
            let mut local_vertices = model.vertices.clone();
            Self::position_vertices(
                &mut local_vertices,
                model.view_box,
                rect,
                material_id,
                clip,
                snap,
            );
            let z = -self.current_z;
            for v in &mut local_vertices {
                v.position[2] = z;
            }
            let base_vertex = self.vertices.len() as u32;
            self.vertices.extend(local_vertices);
            let index_count = model.indices.len();
            for idx in &model.indices {
                self.indices.push(base_vertex + *idx);
            }
            let material =
                Self::resolve_material_with_context(material_id, &self.current_draw_material);
            let tid = self.get_texture_id("__mega_heim");
            Self::emit_draw_call(
                self,
                material,
                tid,
                clip_rect,
                index_count as u32,
                base_vertex,
            );
        } else {
            // Per-path rendering: each path gets its own transform and draw call.
            for path in &model.paths {
                let mut path_verts: Vec<Vertex> =
                    model.vertices[path.vertex_range.clone()].to_vec();
                // Apply local transform (translate, rotate, scale) in SVG space.
                if path.local_transform.scale != 1.0
                    || path.local_transform.rotation != 0.0
                    || path.local_transform.translate != [0.0, 0.0]
                {
                    let s = path.local_transform.scale;
                    let rad = path.local_transform.rotation.to_radians();
                    let c = rad.cos();
                    let sn = rad.sin();
                    let tx = path.local_transform.translate[0];
                    let ty = path.local_transform.translate[1];
                    for v in &mut path_verts {
                        let px = v.position[0] * s;
                        let py = v.position[1] * s;
                        v.position[0] = px * c - py * sn + tx;
                        v.position[1] = px * sn + py * c + ty;
                    }
                }
                // Apply animations targeting this path (shared SMIL evaluator).
                if !used_snapshot {
                    for anim in &model.animations {
                        if anim.target_id != path.id {
                            continue;
                        }
                        match anim.attribute_name.as_str() {
                            "motion" => {
                                if !anim.motion_path.is_empty() {
                                    let (mut mx, mut my, ang) =
                                        cvkg_core::svg_animation::sample_motion_path_by_distance(
                                            &anim.motion_path,
                                            anim.motion_distance_at(effective_time),
                                        );
                                    if anim.motion_origin.eq_ignore_ascii_case("default") {
                                        let min_x = anim
                                            .motion_path
                                            .iter()
                                            .map(|p| p.0)
                                            .fold(f32::MAX, f32::min);
                                        let max_x = anim
                                            .motion_path
                                            .iter()
                                            .map(|p| p.0)
                                            .fold(f32::MIN, f32::max);
                                        let min_y = anim
                                            .motion_path
                                            .iter()
                                            .map(|p| p.1)
                                            .fold(f32::MAX, f32::min);
                                        let max_y = anim
                                            .motion_path
                                            .iter()
                                            .map(|p| p.1)
                                            .fold(f32::MIN, f32::max);
                                        mx -= (min_x + max_x) * 0.5;
                                        my -= (min_y + max_y) * 0.5;
                                    }
                                    let rot = match anim.motion_rotate.as_str() {
                                        "auto" => Some(ang),
                                        "auto-reverse" => Some(ang + 180.0),
                                        s => s.parse::<f32>().ok(),
                                    };
                                    let rad = rot.unwrap_or(0.0).to_radians();
                                    let c = rad.cos();
                                    let sn = rad.sin();
                                    for v in &mut path_verts {
                                        let px = v.position[0];
                                        let py = v.position[1];
                                        v.position[0] = px * c - py * sn + mx;
                                        v.position[1] = px * sn + py * c + my;
                                    }
                                }
                            }
                            "transform" => {
                                let Some(val) = anim.evaluate_at(effective_time) else {
                                    continue;
                                };
                                let mut min_x = f32::MAX;
                                let mut min_y = f32::MAX;
                                let mut max_x = f32::MIN;
                                let mut max_y = f32::MIN;
                                for v in &path_verts {
                                    min_x = min_x.min(v.position[0]);
                                    min_y = min_y.min(v.position[1]);
                                    max_x = max_x.max(v.position[0]);
                                    max_y = max_y.max(v.position[1]);
                                }
                                let cx = (min_x + max_x) * 0.5;
                                let cy = (min_y + max_y) * 0.5;
                                match anim.transform_type.as_str() {
                                    "translate" => {
                                        for v in &mut path_verts {
                                            v.position[0] += val;
                                            v.position[1] += 0.0;
                                        }
                                    }
                                    "scale" => {
                                        for v in &mut path_verts {
                                            let dx = v.position[0] - cx;
                                            let dy = v.position[1] - cy;
                                            v.position[0] = cx + dx * val;
                                            v.position[1] = cy + dy * val;
                                        }
                                    }
                                    _ => {
                                        let c = val.to_radians().cos();
                                        let s = val.to_radians().sin();
                                        for v in &mut path_verts {
                                            let dx = v.position[0] - cx;
                                            let dy = v.position[1] - cy;
                                            v.position[0] = cx + dx * c - dy * s;
                                            v.position[1] = cy + dx * s + dy * c;
                                        }
                                    }
                                }
                            }
                            "opacity" => {
                                let Some(val) = anim.evaluate_at(effective_time) else {
                                    continue;
                                };
                                for v in &mut path_verts {
                                    v.color[3] *= val.clamp(0.0, 1.0);
                                }
                            }
                            "stroke-dashoffset" => {
                                let Some(val) = anim.evaluate_at(effective_time) else {
                                    continue;
                                };
                                // Values <= 1.0 are treated as normalized fractions (legacy/default);
                                // larger values are treated as SVG user-unit lengths.
                                let norm = if val.abs() <= 1.0 {
                                    val.clamp(0.0, 1.0)
                                } else {
                                    let len = if path.path_length > 0.0 {
                                        path.path_length
                                    } else {
                                        1.0
                                    };
                                    (val / len).clamp(0.0, 1.0)
                                };
                                for v in &mut path_verts {
                                    v.slice[3] = 1.0 - norm;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                // Position into output rect.
                Self::position_vertices(
                    &mut path_verts,
                    model.view_box,
                    rect,
                    material_id,
                    clip,
                    snap,
                );
                let z = -self.current_z;
                for v in &mut path_verts {
                    v.position[2] = z;
                }
                let base_vertex = self.vertices.len() as u32;
                let index_start = self.indices.len();
                self.vertices.extend(path_verts);
                // Remap indices for this path's vertex offset. `model.indices`
                // stores absolute indices into `model.vertices`, so local
                // indices are relative to the path's *vertex* range start
                // (not its index-buffer offset).
                let path_vertex_start = path.vertex_range.start as u32;
                for idx in &model.indices[path.index_range.clone()] {
                    self.indices
                        .push(base_vertex + idx.saturating_sub(path_vertex_start));
                }
                let index_count = path.index_range.len() as u32;
                let material =
                    Self::resolve_material_with_context(material_id, &self.current_draw_material);
                let tid = self.get_texture_id("__mega_heim");
                Self::emit_draw_call(self, material, tid, clip_rect, index_count, base_vertex);
            }
        }
    }

    /// Find a filter by ID in the SVG tree's filter list.
    pub(crate) fn find_filter<'a>(
        tree: &'a usvg::Tree,
        filter_id: &str,
    ) -> Option<&'a usvg::filter::Filter> {
        tree.filters()
            .iter()
            .find(|f| f.id() == filter_id)
            .map(|arc| arc.as_ref())
    }
}

#[cfg(test)]
mod dash_tests {
    use super::dashed_path;
    use lyon::path::{Path, PathEvent};

    #[test]
    fn dashed_path_emits_separate_segments() {
        let mut b = Path::builder();
        b.begin(lyon::math::point(0.0, 0.0));
        b.line_to(lyon::math::point(20.0, 0.0));
        b.end(false);
        let solid = b.build();
        let dashed = dashed_path(&solid, &[2.0, 2.0], 0.0);
        let begins = dashed
            .iter()
            .filter(|e| matches!(e, PathEvent::Begin { .. }))
            .count();
        assert!(
            (4..=6).contains(&begins),
            "expected ~5 dash segments, got {begins}"
        );
    }
}
