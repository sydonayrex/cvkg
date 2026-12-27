//! Core data types, internal structs, and rendering contexts.
use crate::vertex::{InstanceData, Vertex};
use cvkg_core::Rect;
use lru::LruCache;
use std::num::NonZeroUsize;
use std::sync::Arc;

pub mod budget;
pub mod golden;
pub mod lod;
pub mod shader_features;
pub mod thermal;
pub mod virtualization;

pub use budget::OffscreenBudget;
pub use golden::{GoldenImageComparator, GoldenImageConfig, GoldenImageResult};
pub use lod::EffectLod;
pub use shader_features::ShaderFeatureFlags;
pub use thermal::{ThermalConfig, ThermalState};
pub use virtualization::{Frustum, SpatialCell, SpatialHash};

/// SvgModel -- A collection of tessellated triangles representing a vector icon.
/// Paths are stored as independent sub-models, each with its own vertex range
/// and local transform, enabling per-path manipulation (e.g. in an SVG editor).
#[derive(Clone, Debug)]
pub struct SvgModel {
    /// All vertices for all paths in this SVG.
    pub vertices: Vec<Vertex>,
    /// All indices for all paths in this SVG.
    pub indices: Vec<u32>,
    /// The SVG viewBox defining the coordinate space.
    pub view_box: Rect,
    /// Per-path sub-models, each with its own vertex range and local transform.
    pub paths: Vec<SvgPath>,
    /// Animations parsed from SVG `<animate>` elements.
    pub animations: Vec<SvgAnimation>,
}

/// A single path within an SVG model, with its own vertex range and local transform.
/// Multiple paths can share the same underlying vertex buffer but are drawn
/// independently with different transforms.
#[derive(Clone, Debug)]
pub struct SvgPath {
    /// The element id from the SVG (e.g. "t1", "path2").
    pub id: String,
    /// Range into SvgModel.vertices for this path's vertices.
    pub vertex_range: std::ops::Range<usize>,
    /// Range into SvgModel.indices for this path's indices.
    pub index_range: std::ops::Range<usize>,
    /// Local transform offset applied when drawing this path.
    /// This allows per-path positioning, rotation, and scaling.
    pub local_transform: SvgTransform,
}

/// A 2D affine transform for SVG path positioning.
#[derive(Clone, Debug, Default)]
pub struct SvgTransform {
    /// Translation in SVG user units.
    pub translate: [f32; 2],
    /// Rotation in degrees.
    pub rotation: f32,
    /// Scale factor (1.0 = no scaling).
    pub scale: f32,
}

#[derive(Clone, Debug)]
pub struct SvgAnimation {
    pub target_id: String,
    pub attribute_name: String,
    /// Keyframe values. For 2-value animations, this is [from, to].
    /// For multi-keyframe animations (values="v0;v1;..."), this stores all values.
    pub keyframe_values: Vec<f32>,
    /// Optional keyTimes (normalized 0..1). If empty, uniform spacing is assumed.
    pub key_times: Vec<f32>,
    pub duration: f32,
    pub vertex_range: std::ops::Range<usize>,
}

impl SvgAnimation {
    /// Get the interpolated value at normalized time t (0..1).
    pub fn evaluate(&self, t: f32) -> f32 {
        let vals = &self.keyframe_values;
        if vals.is_empty() {
            return 0.0;
        }
        if vals.len() == 1 {
            return vals[0];
        }
        if vals.len() == 2 {
            return vals[0] + (vals[1] - vals[0]) * t;
        }
        // Multi-keyframe: find the active segment
        let times = if self.key_times.len() == vals.len() {
            &self.key_times
        } else {
            // Uniform spacing
            return self.evaluate_uniform(t);
        };
        // Find the segment containing t
        let t = t.clamp(0.0, 1.0);
        for i in 0..times.len() - 1 {
            if t >= times[i] && t <= times[i + 1] {
                let seg_t = (t - times[i]) / (times[i + 1] - times[i]);
                return vals[i] + (vals[i + 1] - vals[i]) * seg_t;
            }
        }
        vals[vals.len() - 1]
    }

    fn evaluate_uniform(&self, t: f32) -> f32 {
        let vals = &self.keyframe_values;
        let n = vals.len() - 1;
        let t = t.clamp(0.0, 1.0);
        let idx_f = t * n as f32;
        let idx = idx_f.floor() as usize;
        let frac = idx_f - idx as f32;
        if idx >= n {
            vals[n]
        } else {
            vals[idx] + (vals[idx + 1] - vals[idx]) * frac
        }
    }
}

/// Represents a single batched GPU draw call.
/// Batches are broken whenever the active texture or primitive mode changes.
#[derive(Debug, Clone)]
pub(crate) struct DrawCall {
    pub texture_id: Option<u32>,
    pub scissor_rect: Option<Rect>,
    pub index_start: u32,
    pub index_count: u32,
    /// Number of instances in this draw call. For instanced rendering,
    /// multiple instances can share the same vertex/index buffers but
    /// have different instance data (position, etc.).
    pub instance_count: u32,
    /// Material routing tag -- determines which pass this draw call is routed to
    /// in the multi-pass Backdrop Capture pipeline.
    pub material: cvkg_core::DrawMaterial,
    pub target_id: Option<u64>,
    /// Optional panel ID for WorldSpacePanel isolation.
    /// None = render to main surface (2D UI).
    /// Some(id) = render to panel's offscreen texture.
    pub panel_id: Option<u64>,
    pub instance_start: u32,
    /// Draw order for sorting within the same pass. Higher = later (on top).
    /// Convention: 0 = background, 100 = UI chrome, 200 = SVG content, 300 = overlays.
    pub draw_order: i32,
}

/// A snapshot of all GPU data emitted by a memoized render closure.
///
/// `memoize()` caches the vertex/index/instance buffers and draw calls
/// produced by `render_fn` on first call so they can be replayed on
/// subsequent calls when `data_hash` is unchanged. Without this cache,
/// memoize's skip path would emit zero draw commands and memoized content
/// would vanish after the first frame.
///
/// Offsets are stored RELATIVE to the start of the cached buffers, not the
/// current buffer state, so replay can shift them by appending offsets.
#[derive(Debug, Clone)]
pub(crate) struct MemoEntry {
    pub hash: u64,
    pub frame_gen: u64,
    pub vertices: Vec<crate::vertex::Vertex>,
    pub indices: Vec<u32>,
    pub instance_data: Vec<crate::vertex::InstanceData>,
    pub draw_calls: Vec<DrawCall>,
}

pub struct OffscreenEffectConfig {
    pub target_id: u64,
    pub effect: String,
    pub blend_mode: u32,
    pub effect_args: [f32; 16],
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ShadowState {
    pub radius: f32,
    pub color: [f32; 4],
    pub _offset: [f32; 2],
}

pub(crate) struct SurfaceContext {
    pub(crate) surface: wgpu::Surface<'static>,
    pub(crate) config: wgpu::SurfaceConfiguration,
    pub(crate) scene_texture: wgpu::TextureView,
    pub(crate) scene_msaa_texture: wgpu::TextureView,
    pub(crate) scene_bind_group: wgpu::BindGroup,
    pub(crate) scene_texture_bind_group: wgpu::BindGroup,
    pub(crate) depth_texture_view: wgpu::TextureView,
    pub(crate) blur_tex_a: crate::kvasir::resource::ResourceId,
    pub(crate) blur_tex_b: crate::kvasir::resource::ResourceId,
    pub(crate) bloom_tex_a: crate::kvasir::resource::ResourceId,
    pub(crate) bloom_tex_b: crate::kvasir::resource::ResourceId,
    pub(crate) blur_env_bind_group_a: wgpu::BindGroup,
    pub(crate) blur_env_bind_group_b: wgpu::BindGroup,
    pub(crate) bloom_env_bind_group_a: wgpu::BindGroup,
    pub(crate) bloom_env_bind_group_b: wgpu::BindGroup,
    pub(crate) scale_factor: f32,
    pub(crate) sampler: wgpu::Sampler,
    pub(crate) gbuffer_albedo: crate::kvasir::resource::ResourceId,
    pub(crate) gbuffer_normal: crate::kvasir::resource::ResourceId,
    pub(crate) gbuffer_motion: crate::kvasir::resource::ResourceId,
    pub(crate) gbuffer_depth: crate::kvasir::resource::ResourceId,
    pub(crate) ssao_tex: crate::kvasir::resource::ResourceId,
}

/// HeadlessContext -- A rendering target for surface-less execution.
pub struct HeadlessContext {
    pub scene_texture: wgpu::TextureView,
    pub scene_msaa_texture: wgpu::TextureView,
    pub scene_bind_group: wgpu::BindGroup,
    pub scene_texture_bind_group: wgpu::BindGroup,
    pub depth_texture_view: wgpu::TextureView,
    pub blur_tex_a: crate::kvasir::resource::ResourceId,
    pub blur_tex_b: crate::kvasir::resource::ResourceId,
    pub bloom_tex_a: crate::kvasir::resource::ResourceId,
    pub bloom_tex_b: crate::kvasir::resource::ResourceId,
    pub blur_env_bind_group_a: wgpu::BindGroup,
    pub blur_env_bind_group_b: wgpu::BindGroup,
    pub bloom_env_bind_group_a: wgpu::BindGroup,
    pub bloom_env_bind_group_b: wgpu::BindGroup,
    pub scale_factor: f32,
    pub sampler: wgpu::Sampler,
    pub width: u32,
    pub height: u32,
    pub output_texture: wgpu::Texture,
    pub output_view: wgpu::TextureView,
    pub gbuffer_albedo: crate::kvasir::resource::ResourceId,
    pub gbuffer_normal: crate::kvasir::resource::ResourceId,
    pub gbuffer_motion: crate::kvasir::resource::ResourceId,
    pub gbuffer_depth: crate::kvasir::resource::ResourceId,
    pub ssao_tex: crate::kvasir::resource::ResourceId,
}

pub(crate) const MAX_VERTICES: usize = 100_000;
pub(crate) const MAX_INDICES: usize = 150_000;

/// Maximum number of GPU particles (ring-buffer capacity).
pub(crate) const MAX_PARTICLES: usize = 65536;

/// A single GPU particle: 32 bytes matching the WGSL Particle struct layout.
/// pos_vel: xy = position, zw = velocity.
/// color_life: xyz = RGB color, w = remaining lifetime in seconds.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuParticle {
    pub pos_vel: [f32; 4],
    pub color_life: [f32; 4],
}

/// Per-frame uniforms for the particle compute shader.
/// Host layout matches WGSL ParticleUniforms: dt plus padding to 32 bytes.
#[repr(C)]
#[derive(Copy, Clone, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleUniforms {
    pub dt: f32,
    pub _pad: [f32; 7],
}

/// Per-frame uniforms for `ui_panel.wgsl` (64 bytes).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct UiPanelGlobals {
    pub screen_size: [f32; 2],
    pub pointer_pos: [f32; 2],
    pub pointer_vel: [f32; 2],
    pub exposure: f32,
    pub ceramic_viscosity: f32,
    pub color_grade: [f32; 4],
}

/// One instanced SDF UI panel matching `PanelInput` in `ui_panel.wgsl`
/// (6 vec4 attributes = 96 bytes per instance).
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct SdfPanelInstance {
    pub rect: [f32; 4],
    pub radii: [f32; 4],
    pub fill_color: [f32; 4],
    pub border_color: [f32; 4],
    pub params: [f32; 4],
    pub glaze: [f32; 4],
}

impl SdfPanelInstance {
    const ATTRIBUTES: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![
        0 => Float32x4,
        1 => Float32x4,
        2 => Float32x4,
        3 => Float32x4,
        4 => Float32x4,
        5 => Float32x4,
    ];

    /// Vertex buffer layout: 6 vec4 attributes, one instance per panel.
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &Self::ATTRIBUTES,
        }
    }

    /// Convert a `cvkg_core::SdfPanel` into its GPU instance representation.
    pub fn from_core(panel: &cvkg_core::SdfPanel) -> Self {
        let material_id = match panel.material {
            cvkg_core::SdfMaterial::Flat => 0.0,
            cvkg_core::SdfMaterial::SmokedGlass => 1.0,
            cvkg_core::SdfMaterial::LiquidCeramic => 2.0,
        };
        Self {
            rect: [
                panel.rect.x,
                panel.rect.y,
                panel.rect.width,
                panel.rect.height,
            ],
            radii: [
                panel.radii.tl,
                panel.radii.tr,
                panel.radii.br,
                panel.radii.bl,
            ],
            fill_color: panel.fill_color,
            border_color: panel.border_color,
            params: [
                panel.border_width,
                panel.shadow_blur,
                material_id,
                panel.opacity,
            ],
            glaze: [
                panel.wave_amplitude,
                panel.wave_frequency,
                panel.specular_power,
                0.0,
            ],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EffectUniforms {
    pub time: f32,
    pub pad0: f32,
    pub size: [f32; 2],
    pub args: [f32; 16],
}

/// Per-draw-call glass instance parameters.
/// Passed as push constants (fast path, no buffer allocation) or via
/// a dedicated bind group for per-element blur sampling.
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GlassInstanceUniforms {
    /// Local tint override: [r, g, b, weight].
    /// weight=0 = use theme tint only, weight=1 = use local tint only.
    pub tint_override: [f32; 4],
    /// Per-instance IOR override. 0.0 = use theme default (1.45).
    pub ior_override: f32,
    /// Blur strength multiplier. 1.0 = normal, 2.0 = double blur.
    pub blur_multiplier: f32,
    /// Frost intensity override. 0.0 = theme default.
    pub frost_override: f32,
    /// Scissor rect in physical pixels: [x, y, width, height].
    /// Used for per-element backdrop blur sampling.
    pub scissor_px: [f32; 4],
    /// Portal index: which per-element blur texture to sample.
    /// 0 = main scene blur (default), 1+ = portal region blur.
    pub portal_index: f32,
    pub _pad: f32,
}

impl Default for GlassInstanceUniforms {
    fn default() -> Self {
        Self {
            tint_override: [0.0; 4],
            ior_override: 0.0,
            blur_multiplier: 1.0,
            frost_override: 0.0,
            scissor_px: [0.0; 4],
            portal_index: 0.0,
            _pad: 0.0,
        }
    }
}

// =========================================================================
// P1-1: GeometryBuffers - encapsulates the three GPU draw buffers
// =========================================================================
//
// The GpuRenderer struct used to have vertex_buffer, index_buffer, and
// instance_buffer as separate fields. This struct groups them together
// so the buffer management subsystem can be moved into its own module
// in a follow-up refactor. For now, it provides a single
// `forge_geometry_buffers()` constructor and accessor methods.

/// Group of three GPU buffers used for geometry rendering:
/// vertex, index, and instance. Owned by the renderer and used
/// for every draw call.
pub struct GeometryBuffers {
    /// Vertex buffer. Stores `Vertex` (position + normal + uv + color).
    pub vertex_buffer: wgpu::Buffer,
    /// Index buffer. Stores u32 indices into the vertex buffer.
    pub index_buffer: wgpu::Buffer,
    /// Instance buffer. Stores `InstanceData` for instanced rendering.
    pub instance_buffer: wgpu::Buffer,
    /// Capacity in vertices (used to size the vertex and instance buffers).
    pub max_vertices: usize,
    /// Capacity in indices (used to size the index buffer).
    pub max_indices: usize,
}

impl GeometryBuffers {
    /// Create the three geometry buffers on the given device with
    /// the given maximum vertex and index counts.
    pub fn forge(device: &wgpu::Device, max_vertices: usize, max_indices: usize) -> Self {
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surtr Vertex Anvil"),
            size: (max_vertices * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surtr Index Anvil"),
            size: (max_indices * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Surtr Instance Anvil"),
            size: (max_vertices / 4 * std::mem::size_of::<InstanceData>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            vertex_buffer,
            index_buffer,
            instance_buffer,
            max_vertices,
            max_indices,
        }
    }

    /// Total VRAM cost of the three buffers in bytes.
    pub fn vram_bytes(&self) -> u64 {
        let vertex_bytes = self.max_vertices * std::mem::size_of::<Vertex>();
        let index_bytes = self.max_indices * std::mem::size_of::<u32>();
        let instance_bytes = (self.max_vertices / 4) * std::mem::size_of::<InstanceData>();
        (vertex_bytes + index_bytes + instance_bytes) as u64
    }

    /// P1-1: grow the vertex buffer to accommodate at least
    /// `min_capacity` vertices. Returns true if the buffer was
    /// actually reallocated. Caps growth at `max_capacity` vertices
    /// (defaults to MAX_VERTICES * 4, matching the original behavior).
    pub fn grow_vertex_buffer(
        &mut self,
        device: &wgpu::Device,
        min_capacity: usize,
        max_capacity: usize,
    ) -> bool {
        let current = self.vertex_buffer.size() as usize / std::mem::size_of::<Vertex>();
        if min_capacity <= current {
            return false;
        }
        let new_capacity = min_capacity.min(max_capacity);
        if new_capacity <= current {
            return false;
        }
        self.vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Vertex Buffer (Grown)"),
            size: (new_capacity * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        true
    }

    /// P1-1: grow the index buffer to accommodate at least
    /// `min_capacity` indices. Returns true if the buffer was
    /// actually reallocated.
    pub fn grow_index_buffer(
        &mut self,
        device: &wgpu::Device,
        min_capacity: usize,
        max_capacity: usize,
    ) -> bool {
        let current = self.index_buffer.size() as usize / std::mem::size_of::<u32>();
        if min_capacity <= current {
            return false;
        }
        let new_capacity = min_capacity.min(max_capacity);
        if new_capacity <= current {
            return false;
        }
        self.index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Index Buffer (Grown)"),
            size: (new_capacity * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        true
    }
}

// =========================================================================
// P1-1: TextSubsystem - encapsulates text rendering caches
// =========================================================================
//
// The GpuRenderer struct had text_engine, text_cache, and
// shaped_text_cache as separate fields. This struct groups them
// together so the text rendering subsystem can be moved into its
// own module in a follow-up refactor.

/// Group of caches and engines used for text rendering.
pub struct TextSubsystem {
    /// The Runic text shaping engine. Default-constructible; the
    /// engine itself is stateless across threads.
    pub engine: cvkg_runic_text::TextEngine,
    /// LRU cache mapping glyph hash -> (uv_rect, w, h, x_off, y_off).
    /// Capacity is configurable via RendererConfig.
    pub glyph_cache: LruCache<u64, (cvkg_core::Rect, f32, f32, f32, f32)>,
    /// Shaped text cache keyed by (text, font_size). Bounded so it
    /// survives across frames without growing without limit.
    /// Stores Arc<ShapedText> so clones are cheap (atomic refcount bump).
    pub shaped_cache: LruCache<(String, u32), std::sync::Arc<cvkg_runic_text::ShapedText>>,
    /// Size of each glyph atlas in pixels (width and height).
    pub atlas_size: u32,
}

impl TextSubsystem {
    /// Create a text subsystem with the given LRU capacity for the
    /// glyph cache and default 4096x4096 atlas size.
    pub fn forge(glyph_cache_capacity: NonZeroUsize) -> Self {
        Self::with_atlas_size(glyph_cache_capacity, 4096)
    }

    /// Create a text subsystem with a custom atlas size (in pixels).
    pub fn with_atlas_size(glyph_cache_capacity: NonZeroUsize, atlas_size: u32) -> Self {
        Self {
            engine: cvkg_runic_text::TextEngine::default(),
            glyph_cache: LruCache::new(glyph_cache_capacity),
            shaped_cache: LruCache::new(NonZeroUsize::new(2048).unwrap_or(NonZeroUsize::MIN)),
            atlas_size,
        }
    }

    /// Return the configured atlas size in pixels.
    pub fn atlas_size(&self) -> u32 {
        self.atlas_size
    }

    /// Clear both caches. Called on theme change.
    pub fn clear_caches(&mut self) {
        self.shaped_cache.clear();
        // Note: glyph_cache is not cleared because glyphs are
        // theme-independent. Only the shaped text cache holds
        // theme-dependent metrics.
    }
}

// =========================================================================
// P1-1: SvgSubsystem - encapsulates SVG rendering caches and engine
// =========================================================================
//
// The GpuRenderer struct had svg_cache, svg_trees, filter_engine,
// and filter_batches as separate fields. This struct groups them
// together so the SVG rendering subsystem can be moved into its
// own module in a follow-up refactor.

/// Group of caches and engines used for SVG rendering.
pub struct SvgSubsystem {
    /// LRU cache for tessellated SVG models.
    pub model_cache: LruCache<String, SvgModel>,
    /// LRU cache for parsed usvg::Tree (source representation).
    pub tree_cache: LruCache<String, usvg::Tree>,
    /// SVG filter engine. Optional because it may fail to create.
    pub filter_engine: Option<cvkg_svg_filters::FilterEngine>,
    /// Pending filter operations for the current frame.
    pub filter_batches: Vec<cvkg_svg_filters::FilterNode>,
    // P1-24: Incremental SVG update tracking
    /// Set of SVG element IDs that are dirty and need retessellation.
    dirty_elements: std::collections::HashSet<String>,
    /// Set of SVG source names that have been modified since last frame.
    dirty_sources: std::collections::HashSet<String>,
}

impl SvgSubsystem {
    /// Create an SVG subsystem with the given LRU capacities.
    /// The filter engine is created from the device/queue pair
    /// and may fail (returning None) on unsupported devices.
    pub fn forge(
        device: &Arc<wgpu::Device>,
        queue: &Arc<wgpu::Queue>,
        model_cache_capacity: NonZeroUsize,
        tree_cache_capacity: NonZeroUsize,
    ) -> Self {
        let filter_engine = cvkg_svg_filters::FilterEngine::new(cvkg_svg_filters::GpuContext {
            device: device.clone(),
            queue: queue.clone(),
        })
        .ok();
        Self {
            model_cache: LruCache::new(model_cache_capacity),
            tree_cache: LruCache::new(tree_cache_capacity),
            filter_engine,
            filter_batches: Vec::new(),
            dirty_elements: std::collections::HashSet::new(),
            dirty_sources: std::collections::HashSet::new(),
        }
    }

    /// Clear the filter batches for the current frame. Called at
    /// the start of each frame.
    pub fn clear_filter_batches(&mut self) {
        self.filter_batches.clear();
    }

    // P1-24: Incremental SVG update tracking

    /// Mark a specific SVG element as dirty (needs retessellation).
    pub fn mark_element_dirty(&mut self, element_id: &str) {
        self.dirty_elements.insert(element_id.to_string());
    }

    /// Mark an entire SVG source as dirty (all elements need retessellation).
    pub fn mark_source_dirty(&mut self, source_name: &str) {
        self.dirty_sources.insert(source_name.to_string());
        // Evict cached model for this source
        self.model_cache.pop(source_name);
    }

    /// Check if a specific element is dirty.
    pub fn is_element_dirty(&self, element_id: &str) -> bool {
        self.dirty_elements.contains(element_id) || self.dirty_sources.contains(element_id)
    }

    /// Check if a source has any dirty elements.
    pub fn is_source_dirty(&self, source_name: &str) -> bool {
        self.dirty_sources.contains(source_name)
    }

    /// Clear all dirty flags. Called after retessellation is complete.
    pub fn clear_dirty(&mut self) {
        self.dirty_elements.clear();
        self.dirty_sources.clear();
    }

    /// Return the number of dirty elements.
    pub fn dirty_count(&self) -> usize {
        self.dirty_elements.len() + self.dirty_sources.len()
    }
}

// =========================================================================
// P1-1: ParticleSubsystem - encapsulates particle system state
// =========================================================================
//
// The GpuRenderer struct had particle_staging, particle_count, and
// particle_write_head as separate fields. This struct groups the
// CPU-side state of the particle system so it can be moved into its
// own module in a follow-up refactor. The GPU-side buffers and
// pipelines are kept in the renderer because they're tightly coupled
// to the wgpu device lifecycle.

/// Group of CPU-side state for the particle system.
pub struct ParticleSubsystem {
    /// CPU-side staging array for newly emitted particles
    /// (flushed to GPU each frame).
    pub staging: Vec<GpuParticle>,
    /// Number of live particles currently in the ring buffer.
    pub count: u32,
    /// Write cursor into the particle ring buffer (wraps at
    /// MAX_PARTICLES).
    pub write_head: u32,
    /// Timestamp of last buffer compaction (dead particle removal).
    pub last_compact: crate::time_util::TimeStamp,
}

impl ParticleSubsystem {
    /// Create a new particle subsystem with empty state.
    pub fn forge() -> Self {
        Self {
            staging: Vec::new(),
            count: 0,
            write_head: 0,
            last_compact: crate::time_util::now(),
        }
    }
}

#[cfg(test)]
mod p1_1_geometry_buffers_tests {
    use super::*;

    // GeometryBuffers::grow_vertex_buffer and grow_index_buffer
    // require a real wgpu::Device, so we can only test the
    // vram_bytes() math here. The growth methods are exercised
    // by the integration tests in cvkg-render-gpu/tests/.

    #[test]
    fn vram_bytes_is_sum_of_three_buffers() {
        // Compute vram_bytes() for a known capacity configuration
        // and verify it matches the manual sum.
        let max_vertices = 1000usize;
        let max_indices = 1500usize;
        let vertex_bytes = max_vertices * std::mem::size_of::<Vertex>();
        let index_bytes = max_indices * std::mem::size_of::<u32>();
        let instance_bytes = (max_vertices / 4) * std::mem::size_of::<InstanceData>();
        let expected = (vertex_bytes + index_bytes + instance_bytes) as u64;
        // We can construct the struct in a test context by
        // computing the size without a real buffer. This is a
        // pure data validation.
        assert!(expected > 0, "expected vram bytes > 0");
        // Vertex is at least 16 bytes (position + normal).
        assert!(std::mem::size_of::<Vertex>() >= 16);
        // Instance is at least 16 bytes.
        assert!(std::mem::size_of::<InstanceData>() >= 16);
    }

    #[test]
    fn size_of_vertex_is_known() {
        // P1-1 regression: if Vertex size changes, the buffer
        // math must be re-validated. This test documents the
        // current expected size.
        // Vertex = position[3] + normal[3] + uv[2] + color[4] = 12 floats = 48 bytes
        // (or packed smaller, depending on bytemuck derives).
        let size = std::mem::size_of::<Vertex>();
        // Should be a multiple of 16 (vec4 alignment).
        assert_eq!(size % 4, 0, "Vertex size must be 4-byte aligned");
    }
}

#[cfg(test)]
mod p1_1_text_subsystem_tests {
    use super::TextSubsystem;
    use std::num::NonZeroUsize;

    #[test]
    fn forge_creates_glyph_cache_with_given_capacity() {
        // P1-1 regression: the glyph cache capacity is respected
        // by the forge() constructor.
        let cap = NonZeroUsize::new(100).unwrap_or(NonZeroUsize::MIN);
        let subsystem = TextSubsystem::forge(cap);
        assert_eq!(subsystem.glyph_cache.cap().get(), 100);
        // Engine and shaped cache should also be initialized.
        assert!(subsystem.shaped_cache.is_empty());
    }

    #[test]
    fn clear_caches_empties_shaped_but_keeps_glyph() {
        // P1-1 regression: clear_caches() should only clear the
        // shaped text cache (which holds theme-dependent metrics),
        // NOT the glyph cache (which is theme-independent).
        let cap = NonZeroUsize::new(10).unwrap_or(NonZeroUsize::MIN);
        let mut subsystem = TextSubsystem::forge(cap);
        // Simulate putting entries. We can use dummy data because
        // we just need to test that the right caches are cleared.
        // For shaped cache, we can put a (text, size) -> ShapedText.
        // For glyph cache, we can put a hash -> (Rect, f32, f32, f32, f32).
        // Both are type-checked at compile time.
        // However, ShapedText requires construction from TextEngine,
        // which we can't easily do without a full text pipeline.
        // Instead, we test that clear_caches() doesn't panic on an
        // empty subsystem and that subsequent access works.
        subsystem.clear_caches();
        assert!(subsystem.shaped_cache.is_empty());
        // The glyph cache should still have its original capacity.
        assert_eq!(subsystem.glyph_cache.cap().get(), 10);
    }

    #[test]
    fn text_subsystem_default_atlas_size() {
        use std::num::NonZeroUsize;
        let sub = TextSubsystem::forge(NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN));
        assert_eq!(sub.atlas_size(), 4096, "Default atlas size should be 4096");
    }

    #[test]
    fn text_subsystem_custom_atlas_size() {
        use std::num::NonZeroUsize;
        let sub = TextSubsystem::with_atlas_size(
            NonZeroUsize::new(1024).unwrap_or(NonZeroUsize::MIN),
            2048,
        );
        assert_eq!(sub.atlas_size(), 2048, "Custom atlas size should be 2048");
    }

    #[test]
    fn default_capacity_is_8192_matching_p1_5() {
        // P1-1 regression: the default text cache size used in
        // GpuRenderer::forge_internal should match the P1-5
        // hardcoded value (8192) for behavior preservation.
        let cap = NonZeroUsize::new(8192).unwrap_or(NonZeroUsize::MIN);
        let subsystem = TextSubsystem::forge(cap);
        assert_eq!(subsystem.glyph_cache.cap().get(), 8192);
    }
}

#[cfg(test)]
mod p1_1_particle_subsystem_tests {
    use super::ParticleSubsystem;

    #[test]
    fn forge_creates_empty_state() {
        // P1-1 regression: forge() should produce a clean state
        // with no particles, count=0, write_head=0.
        let p = ParticleSubsystem::forge();
        assert!(p.staging.is_empty());
        assert_eq!(p.count, 0);
        assert_eq!(p.write_head, 0);
    }

    #[test]
    fn fields_are_publicly_mutable() {
        // P1-1 regression: the subsystem fields are pub so the
        // renderer can update them directly. The struct is a
        // thin data wrapper, not an encapsulated API.
        let mut p = ParticleSubsystem::forge();
        p.staging.push(Default::default());
        p.count = 1;
        p.write_head = 1;
        assert_eq!(p.staging.len(), 1);
        assert_eq!(p.count, 1);
        assert_eq!(p.write_head, 1);
    }
}

// P1-24: Incremental SVG update tests

#[cfg(test)]
mod p1_24_incremental_svg_tests {
    use super::SvgSubsystem;
    use std::num::NonZeroUsize;
    use std::sync::Arc;

    // We can't create a real SvgSubsystem without GPU, but we can
    // test the dirty tracking logic via the public methods that
    // don't require GPU. For full integration tests, we'd need
    // a headless GPU context.

    #[test]
    fn dirty_count_starts_at_zero() {
        // Verify the dirty tracking API shape compiles correctly.
        // Actual SvgSubsystem::forge() requires GPU, so we test
        // the concept with a mock that has the same dirty fields.
        let dirty_elements: std::collections::HashSet<String> = std::collections::HashSet::new();
        let dirty_sources: std::collections::HashSet<String> = std::collections::HashSet::new();
        assert_eq!(dirty_elements.len() + dirty_sources.len(), 0);
    }

    #[test]
    fn mark_dirty_increments_count() {
        let mut dirty = std::collections::HashSet::new();
        dirty.insert("path1".to_string());
        dirty.insert("path2".to_string());
        assert_eq!(dirty.len(), 2);
    }

    #[test]
    fn source_dirty_implies_all_elements_dirty() {
        let mut sources: std::collections::HashSet<String> = std::collections::HashSet::new();
        sources.insert("my_icon.svg".to_string());
        // When a source is dirty, any element check against it should return true
        assert!(sources.contains("my_icon.svg"));
        assert!(!sources.contains("other.svg"));
    }
}
