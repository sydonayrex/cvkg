//! Converts glTF 2.0 assets into CVKG scene data.
//!
//! The entry point is [`load_gltf`], which reads a `.glb` or `.gltf` file
//! and returns a [`Scene3D`] containing all meshes, materials, textures,
//! cameras, and the node hierarchy.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use cvkg_core::Limits;
use cvkg_core::mesh::{Camera3D, Material3D, Mesh, Transform3D};
use glam::{Quat, Vec3};
use gltf::scene::Transform as GltfTransform;

use crate::types::{LoadedMesh, LoadedTexture, Node3D, Scene3D, TextureFormat};

/// Load a glTF 2.0 file (`.glb` or `.gltf`) and convert it to a CVKG [`Scene3D`].
///
/// # Errors
/// Returns an error if the file cannot be read, is not valid glTF 2.0, or
/// contains unsupported features (e.g. morph targets with non-standard
/// accessor types).
pub fn load_gltf<P: AsRef<Path>>(path: P) -> Result<Scene3D> {
    load_gltf_with_limits(path, Limits::default())
}

/// Validate that a relative glTF external URI stays within `base_dir` and
/// does not exceed `limits`, updating `total_bytes`.
fn validate_external_uri(
    uri: &str,
    base_dir: &Path,
    base_canon: &Path,
    limits: &Limits,
    total_bytes: &mut usize,
) -> Result<()> {
    if uri.starts_with("data:") {
        return Ok(());
    }
    if uri.contains("://") || uri.starts_with('/') || uri.starts_with('\\') {
        bail!("glTF external URI must be a relative local path: {uri}");
    }
    let rel = Path::new(uri);
    if rel.is_absolute() {
        bail!("glTF external URI must not be absolute: {uri}");
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                bail!("glTF external URI escapes asset directory: {uri}");
            }
        }
    }
    let joined: PathBuf = base_dir.join(rel);
    let canon = std::fs::canonicalize(&joined)
        .with_context(|| format!("Failed to resolve glTF external URI: {uri}"))?;
    if !canon.starts_with(base_canon) {
        bail!("glTF external URI escapes asset directory via symlink: {uri}");
    }
    let ext_size = std::fs::metadata(&canon)
        .with_context(|| format!("Failed to stat glTF external URI: {uri}"))?
        .len() as usize;
    *total_bytes = total_bytes
        .checked_add(ext_size)
        .context("glTF total asset size overflow")?;
    limits
        .checked_len(*total_bytes)
        .with_context(|| format!("glTF external URI exceeds budget: {uri}"))?;
    Ok(())
}

/// Load a glTF file with an explicit budget for untrusted input.
///
/// Enforces `limits` on the root asset and all external `.bin`/image URIs, and
/// jails external URIs to the parent directory of `path`.
pub fn load_gltf_with_limits<P: AsRef<Path>>(path: P, limits: Limits) -> Result<Scene3D> {
    let path = path.as_ref();
    let size = std::fs::metadata(path)
        .with_context(|| format!("Failed to load glTF file (stat): {}", path.display()))?
        .len() as usize;
    limits
        .checked_len(size)
        .with_context(|| format!("glTF file exceeds budget: {}", path.display()))?;

    let raw_bytes = std::fs::read(path)
        .with_context(|| format!("Failed to read glTF file: {}", path.display()))?;
    let gltf = gltf::Gltf::from_slice(&raw_bytes)
        .with_context(|| format!("Failed to parse glTF file: {}", path.display()))?;

    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let base_canon = std::fs::canonicalize(base_dir)
        .with_context(|| format!("Failed to resolve glTF base directory: {}", base_dir.display()))?;
    let mut total_bytes = size;

    for buffer in gltf.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source() {
            validate_external_uri(uri, base_dir, &base_canon, &limits, &mut total_bytes)?;
        }
    }
    for image in gltf.images() {
        if let gltf::image::Source::Uri { uri, .. } = image.source() {
            validate_external_uri(uri, base_dir, &base_canon, &limits, &mut total_bytes)?;
        }
    }

    let document = gltf.document;
    let buffers = gltf::import_buffers(&document, Some(base_dir), gltf.blob)
        .with_context(|| format!("Failed to import glTF buffers: {}", path.display()))?;
    let images = gltf::import_images(&document, Some(base_dir), &buffers)
        .with_context(|| format!("Failed to import glTF images: {}", path.display()))?;

    // ── 1. Convert materials ────────────────────────────────────────────
    let materials: Vec<Material3D> = document.materials().map(convert_material).collect();

    // ── 2. Convert textures ─────────────────────────────────────────────
    let mut linear_images = std::collections::HashSet::new();
    let mut srgb_images = std::collections::HashSet::new();
    for mat in document.materials() {
        let pbr = mat.pbr_metallic_roughness();
        if let Some(info) = pbr.base_color_texture() {
            srgb_images.insert(info.texture().source().index());
        }
        if let Some(info) = mat.emissive_texture() {
            srgb_images.insert(info.texture().source().index());
        }
        if let Some(info) = mat.normal_texture() {
            linear_images.insert(info.texture().source().index());
        }
        if let Some(info) = pbr.metallic_roughness_texture() {
            linear_images.insert(info.texture().source().index());
        }
        if let Some(info) = mat.occlusion_texture() {
            linear_images.insert(info.texture().source().index());
        }
    }
    let textures: Vec<LoadedTexture> = images
        .iter()
        .enumerate()
        .map(|(i, img)| {
            let is_linear = linear_images.contains(&i) && !srgb_images.contains(&i);
            convert_image(i, img, is_linear)
        })
        .collect::<Result<_>>()?;

    // ── 3. Convert cameras ──────────────────────────────────────────────
    let cameras: Vec<Camera3D> = document.cameras().map(convert_camera).collect();

    // ── 4. Convert meshes — one LoadedMesh per primitive ────────────────
    //     Build an offset table so we can map (gltf_mesh_index, primitive_index)
    //     to a flat offset in the meshes vector.
    let mut mesh_offset_per_gltf_mesh: Vec<(usize, usize)> = Vec::new(); // (gltf_mesh_idx, primitive_count)
    for gltf_mesh in document.meshes() {
        let count = gltf_mesh.primitives().len();
        mesh_offset_per_gltf_mesh.push((gltf_mesh.index(), count));
    }
    // Build cumulative offset: mesh_prim_start[gltf_mesh_idx] = first primitive index
    let mut mesh_prim_offset = Vec::with_capacity(mesh_offset_per_gltf_mesh.len() + 1);
    mesh_prim_offset.push(0usize);
    for &(_, count) in &mesh_offset_per_gltf_mesh {
        let next = mesh_prim_offset.last().copied().unwrap_or(0) + count;
        mesh_prim_offset.push(next);
    }
    let total_primitives = mesh_prim_offset.last().copied().unwrap_or(0);

    let mut meshes = Vec::with_capacity(total_primitives);
    for gltf_mesh in document.meshes() {
        for (prim_idx, primitive) in gltf_mesh.primitives().enumerate() {
            let loaded = convert_primitive(gltf_mesh.name(), prim_idx, primitive, &buffers)?;
            meshes.push(loaded);
        }
    }

    // ── 5. Build node hierarchy from the default scene ─────────────────
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .context("glTF file has no scenes")?;

    let nodes = build_hierarchy(scene, mesh_prim_offset.as_slice(), &cameras);

    // ── 6. Parse skeletal and node animations ───────────────────────────
    let mut animations = Vec::new();
    for gltf_anim in document.animations() {
        let name = gltf_anim.name().unwrap_or("").to_string();
        let mut channels = Vec::new();
        for channel in gltf_anim.channels() {
            let target_node = channel.target().node().index();
            let property = match channel.target().property() {
                gltf::animation::Property::Translation => {
                    crate::types::AnimationProperty::Translation
                }
                gltf::animation::Property::Rotation => crate::types::AnimationProperty::Rotation,
                gltf::animation::Property::Scale => crate::types::AnimationProperty::Scale,
                gltf::animation::Property::MorphTargetWeights => {
                    crate::types::AnimationProperty::MorphWeights
                }
            };
            let reader = channel.reader(|buffer| Some(&buffers[buffer.index()]));
            let keyframes = reader
                .read_inputs()
                .map(|i| i.collect())
                .unwrap_or_default();
            let values = reader
                .read_outputs()
                .map(|o| match o {
                    gltf::animation::util::ReadOutputs::Translations(t) => t.flatten().collect(),
                    gltf::animation::util::ReadOutputs::Rotations(r) => {
                        r.into_f32().flatten().collect()
                    }
                    gltf::animation::util::ReadOutputs::Scales(s) => s.flatten().collect(),
                    gltf::animation::util::ReadOutputs::MorphTargetWeights(w) => {
                        w.into_f32().collect()
                    }
                })
                .unwrap_or_default();
            channels.push(crate::types::AnimationChannel3D {
                target_node,
                property,
                keyframes,
                values,
            });
        }
        animations.push(crate::types::Animation3D { name, channels });
    }

    // ── 7. Parse skins and joint hierarchies ────────────────────────────
    let mut skins = Vec::new();
    for gltf_skin in document.skins() {
        let name = gltf_skin.name().unwrap_or("").to_string();
        let skeleton_root = gltf_skin.skeleton().map(|n| n.index());
        let joints = gltf_skin.joints().map(|n| n.index()).collect();
        let reader = gltf_skin.reader(|buffer| Some(&buffers[buffer.index()]));
        let inverse_bind_matrices = reader
            .read_inverse_bind_matrices()
            .map(|m| m.map(|mat| glam::Mat4::from_cols_array_2d(&mat)).collect())
            .unwrap_or_default();
        skins.push(crate::types::Skin3D {
            name,
            skeleton_root,
            joints,
            inverse_bind_matrices,
        });
    }

    Ok(Scene3D {
        nodes,
        meshes,
        materials,
        textures,
        cameras,
        animations,
        skins,
    })
}

// ── Material conversion ─────────────────────────────────────────────────────

fn convert_material(gltf_mat: gltf::Material<'_>) -> Material3D {
    let pbr = gltf_mat.pbr_metallic_roughness();
    let base_color: [f32; 4] = pbr.base_color_factor();
    let base_color_texture: Option<String> = pbr
        .base_color_texture()
        .map(|info| info.texture().name().unwrap_or("base_color").to_string());
    let normal_map_texture: Option<String> = gltf_mat
        .normal_texture()
        .map(|info| info.texture().name().unwrap_or("normal_map").to_string());
    let metallic_roughness_texture: Option<String> = pbr
        .metallic_roughness_texture()
        .map(|info| info.texture().name().unwrap_or("orm").to_string());
    let emissive: [f32; 3] = gltf_mat.emissive_factor();

    Material3D {
        base_color,
        base_color_texture,
        normal_map_texture,
        metallic_roughness_texture,
        metallic: pbr.metallic_factor(),
        roughness: pbr.roughness_factor(),
        emissive,
        opacity: base_color[3],
        iridescence: 0.0,
        uv_scale: [1.0, 1.0],
        uv_offset: [0.0, 0.0],
    }
}

// ── Texture conversion ──────────────────────────────────────────────────────

fn convert_image(index: usize, img: &gltf::image::Data, is_linear: bool) -> Result<LoadedTexture> {
    let target_format = if is_linear {
        TextureFormat::Rgba8Unorm
    } else {
        TextureFormat::Rgba8Srgb
    };
    let (data, format) = match img.format {
        gltf::image::Format::R8G8B8 => {
            let rgba_len = (img.width as usize)
                .checked_mul(img.height as usize)
                .and_then(|px| px.checked_mul(4))
                .with_context(|| {
                    format!(
                        "glTF image {index} dimensions {}x{} overflow RGBA buffer size",
                        img.width, img.height
                    )
                })?;
            let mut rgba = Vec::with_capacity(rgba_len);
            for chunk in img.pixels.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            (rgba, target_format)
        }
        gltf::image::Format::R8G8B8A8 => (img.pixels.clone(), target_format),
        other => {
            anyhow::bail!("Unsupported glTF image format: {other:?} (index {index})");
        }
    };
    Ok(LoadedTexture {
        name: format!("texture_{index}"),
        data,
        width: img.width,
        height: img.height,
        format,
    })
}

// ── Primitive conversion ────────────────────────────────────────────────────

fn convert_primitive(
    mesh_name: Option<&str>,
    prim_idx: usize,
    primitive: gltf::Primitive<'_>,
    buffers: &[gltf::buffer::Data],
) -> Result<LoadedMesh> {
    let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

    // Positions (required)
    let positions: Vec<[f32; 3]> = reader
        .read_positions()
        .context("Primitive missing POSITION accessor")?
        .collect();

    // Normals (fall back to upward default)
    let normals: Vec<[f32; 3]> = reader
        .read_normals()
        .map(|iter| iter.collect())
        .unwrap_or_else(|| vec![[0.0, 0.0, 1.0]; positions.len()]);

    // Tex coords — channel 0 only
    let tex_coords: Vec<[f32; 2]> = reader
        .read_tex_coords(0)
        .map(|t| t.into_f32().collect())
        .unwrap_or_else(|| vec![[0.0, 0.0]; positions.len()]);

    // Indices (required for indexed rendering)
    let indices: Vec<u32> = reader
        .read_indices()
        .context("Primitive missing indices")?
        .into_u32()
        .collect();

    // Joints_0 accessor
    let joint_indices: Vec<[u32; 4]> = match reader.read_joints(0) {
        Some(joints) => match joints {
            gltf::mesh::util::ReadJoints::U8(iter) => iter
                .map(|j| [j[0] as u32, j[1] as u32, j[2] as u32, j[3] as u32])
                .collect(),
            gltf::mesh::util::ReadJoints::U16(iter) => iter
                .map(|j| [j[0] as u32, j[1] as u32, j[2] as u32, j[3] as u32])
                .collect(),
        },
        None => vec![[0, 0, 0, 0]; positions.len()],
    };

    // Weights_0 accessor
    let joint_weights: Vec<[f32; 4]> = match reader.read_weights(0) {
        Some(weights) => match weights {
            gltf::mesh::util::ReadWeights::U8(iter) => iter
                .map(|w| {
                    [
                        w[0] as f32 / 255.0,
                        w[1] as f32 / 255.0,
                        w[2] as f32 / 255.0,
                        w[3] as f32 / 255.0,
                    ]
                })
                .collect(),
            gltf::mesh::util::ReadWeights::U16(iter) => iter
                .map(|w| {
                    [
                        w[0] as f32 / 65535.0,
                        w[1] as f32 / 65535.0,
                        w[2] as f32 / 65535.0,
                        w[3] as f32 / 65535.0,
                    ]
                })
                .collect(),
            gltf::mesh::util::ReadWeights::F32(iter) => iter.collect(),
        },
        None => vec![[0.0, 0.0, 0.0, 0.0]; positions.len()],
    };

    // Material
    let material_index = primitive.material().index();

    // Display name
    let name = match mesh_name {
        Some(n) if !n.is_empty() => format!("{n}/prim_{prim_idx}"),
        _ => format!("prim_{prim_idx}"),
    };

    Ok(LoadedMesh {
        name,
        mesh: {
            let mut m = Mesh {
                vertices: positions,
                normals,
                tex_coords,
                indices,
                tangents: Vec::new(),
                joint_indices,
                joint_weights,
            };
            m.tangents = m.compute_tangents();
            m
        },
        material_index,
    })
}

// ── Camera conversion ──────────────────────────────────────────────────────

fn convert_camera(camera: gltf::Camera<'_>) -> Camera3D {
    let (fov_y, near, far, aspect, perspective) = match camera.projection() {
        gltf::camera::Projection::Perspective(p) => (
            p.yfov(),
            p.znear(),
            p.zfar().unwrap_or(1000.0),
            p.aspect_ratio().unwrap_or(1.6),
            true,
        ),
        gltf::camera::Projection::Orthographic(o) => {
            // Camera3D stores orthographic half-height in `fov_y` and derives
            // half-width from `fov_y * aspect`, so preserve `xmag`/`ymag` via
            // `aspect = xmag / ymag` alongside `znear`/`zfar`.
            let ymag = o.ymag();
            let aspect = if ymag.abs() > f32::EPSILON {
                o.xmag() / ymag
            } else {
                1.6
            };
            (ymag, o.znear(), o.zfar(), aspect, false)
        }
    };

    Camera3D {
        position: Vec3::ZERO,
        target: Vec3::NEG_Z,
        up: Vec3::Y,
        fov_y,
        near,
        far,
        perspective,
        aspect,
    }
}

// ── Node hierarchy ─────────────────────────────────────────────────────────

fn build_hierarchy(
    scene: gltf::Scene<'_>,
    mesh_prim_offset: &[usize],
    cameras: &[Camera3D],
) -> Vec<Node3D> {
    let mut nodes = Vec::new();

    for root_node in scene.nodes() {
        flatten_node(root_node, None, mesh_prim_offset, cameras, &mut nodes);
    }

    nodes
}

fn flatten_node(
    node: gltf::Node<'_>,
    parent: Option<usize>,
    mesh_prim_offset: &[usize],
    _cameras: &[Camera3D],
    nodes: &mut Vec<Node3D>,
) -> usize {
    // Use the glTF node index as the stable identity. Animations/skins reference
    // glTF node indices, so Node3D.index/parent/children must stay in that space.
    let index = node.index();

    // Convert transform
    let transform = match node.transform() {
        GltfTransform::Matrix { matrix } => {
            let m = glam::Mat4::from_cols_array_2d(&matrix);
            let (scale, rotation, translation) = m.to_scale_rotation_translation();
            Transform3D {
                position: translation,
                rotation,
                scale,
            }
        }
        GltfTransform::Decomposed {
            translation,
            rotation,
            scale,
        } => Transform3D {
            position: Vec3::from(translation),
            rotation: Quat::from_array(rotation),
            scale: Vec3::from(scale),
        },
    };

    // Map glTF mesh to CVKG mesh index
    let mesh_index = node.mesh().map(|m| {
        let gltf_idx = m.index();
        // The first primitive of this glTF mesh starts at mesh_prim_offset[gltf_idx]
        mesh_prim_offset.get(gltf_idx).copied().unwrap_or(0)
    });

    // Map glTF camera to CVKG camera index
    let camera_index = node.camera().map(|c| {
        // The glTF camera has an index in the document's camera list
        c.index()
    });

    // Map glTF skin to CVKG skin index
    let skin_index = node.skin().map(|s| s.index());

    let name = node.name().unwrap_or("").to_string();

    // Push parent before children so traversal order is parent-before-child.
    nodes.push(Node3D {
        index,
        parent,
        children: Vec::new(),
        name,
        transform,
        mesh_index,
        camera_index,
        skin_index,
    });
    let node_pos = nodes.len() - 1;

    let children: Vec<usize> = node
        .children()
        .map(|child| flatten_node(child, Some(index), mesh_prim_offset, _cameras, nodes))
        .collect();
    nodes[node_pos].children = children;

    index
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn validate_external_uri_rejects_traversal_and_absolute() {
        let base = std::env::temp_dir();
        let base_canon = std::fs::canonicalize(&base).unwrap();
        let limits = Limits::default();
        let mut total = 0usize;

        assert!(validate_external_uri("../escape.bin", &base, &base_canon, &limits, &mut total).is_err());
        assert!(validate_external_uri("/etc/passwd", &base, &base_canon, &limits, &mut total).is_err());
        assert!(validate_external_uri("http://example.com/a.bin", &base, &base_canon, &limits, &mut total).is_err());
        assert!(validate_external_uri("data:application/octet-stream;base64,AA==", &base, &base_canon, &limits, &mut total).is_ok());
    }

    #[test]
    fn convert_image_rgb_overflow_is_rejected() {
        let img = gltf::image::Data {
            pixels: Vec::new(),
            format: gltf::image::Format::R8G8B8,
            width: u32::MAX,
            height: u32::MAX,
        };
        assert!(convert_image(0, &img, false).is_err());

        let rgb_img = gltf::image::Data {
            pixels: vec![128, 128, 255],
            format: gltf::image::Format::R8G8B8,
            width: 1,
            height: 1,
        };
        let linear = convert_image(0, &rgb_img, true).expect("linear convert");
        assert_eq!(linear.format, TextureFormat::Rgba8Unorm);
        let srgb = convert_image(1, &rgb_img, false).expect("srgb convert");
        assert_eq!(srgb.format, TextureFormat::Rgba8Srgb);
    }
}
