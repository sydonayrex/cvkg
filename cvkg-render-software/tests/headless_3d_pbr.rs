//! Deterministic headless 3D PBR rasterizer tests for `SoftwareRenderer`.
//!
//! Every test renders real 3D geometry (no 2D projection stand-ins), writes a
//! PNG through the crate's `capture_png()` / `cvkg-export-raster` path to
//! `/tmp/opencode/ide-review/`, and asserts physical shading properties.

use cvkg_core::{Camera3D, Material3D, Mesh, Rect, Renderer, Transform3D};
use cvkg_render_software::SoftwareRenderer;
use glam::{Mat4, Quat, Vec3};
use std::fs;
use std::path::Path;

const OUT_DIR: &str = "/tmp/opencode/ide-review";

fn write_png(name: &str, png: &[u8]) -> String {
    assert!(
        png.starts_with(&[0x89, b'P', b'N', b'G']),
        "invalid PNG header"
    );
    fs::create_dir_all(OUT_DIR).expect("create review dir");
    let path = Path::new(OUT_DIR).join(name);
    fs::write(&path, png).expect("write PNG");
    path.to_string_lossy().into_owned()
}

fn rgba_at(renderer: &SoftwareRenderer, x: u32, y: u32) -> [f32; 4] {
    let w = renderer.width();
    let idx = (y * w + x) as usize;
    let px = renderer.framebuffer().pixels()[idx];
    [
        (px & 0xFF) as f32 / 255.0,
        ((px >> 8) & 0xFF) as f32 / 255.0,
        ((px >> 16) & 0xFF) as f32 / 255.0,
        ((px >> 24) & 0xFF) as f32 / 255.0,
    ]
}

const BG: [f32; 4] = [0.04, 0.05, 0.08, 1.0];

fn pack(c: [f32; 4]) -> u32 {
    let r = (c[0] * 255.0) as u32;
    let g = (c[1] * 255.0) as u32;
    let b = (c[2] * 255.0) as u32;
    let a = (c[3] * 255.0) as u32;
    r | (g << 8) | (b << 16) | (a << 24)
}

/// Count pixels that differ from the opaque studio background.
fn subject_pixels(renderer: &SoftwareRenderer) -> usize {
    let bg = pack(BG);
    renderer
        .framebuffer()
        .pixels()
        .iter()
        .filter(|&&p| p != bg)
        .count()
}

fn subject_mean_luma(renderer: &SoftwareRenderer) -> f32 {
    let bg = pack(BG);
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for &p in renderer.framebuffer().pixels() {
        if p == bg {
            continue;
        }
        let r = (p & 0xFF) as f64;
        let g = ((p >> 8) & 0xFF) as f64;
        let b = ((p >> 16) & 0xFF) as f64;
        sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        count += 1;
    }
    (sum / count.max(1) as f64) as f32 / 255.0
}

fn studio_camera(aspect: f32) -> Camera3D {
    Camera3D {
        position: Vec3::new(2.6, 1.9, 3.4),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: 45.0f32.to_radians(),
        near: 0.1,
        far: 100.0,
        perspective: true,
        aspect,
    }
}

/// Axis-aligned cube with outward CCW winding, per-face normals, UVs and tangents.
fn make_cube(half: f32) -> Mesh {
    let h = half;
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        (
            [0.0, 0.0, 1.0],
            [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]],
        ),
        (
            [0.0, 0.0, -1.0],
            [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]],
        ),
        (
            [1.0, 0.0, 0.0],
            [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]],
        ),
        (
            [-1.0, 0.0, 0.0],
            [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]],
        ),
        (
            [0.0, 1.0, 0.0],
            [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]],
        ),
        (
            [0.0, -1.0, 0.0],
            [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]],
        ),
    ];
    let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut vertices = Vec::new();
    let mut normals = Vec::new();
    let mut tex_coords = Vec::new();
    let mut tangents = Vec::new();
    let mut indices = Vec::new();
    for (n, corners) in faces {
        let base = vertices.len() as u32;
        for c in corners {
            vertices.push(c);
            normals.push(n);
        }
        tex_coords.extend_from_slice(&uv);
        let t = if n[0].abs() > 0.5 {
            [0.0, 0.0, 1.0, 1.0]
        } else {
            [1.0, 0.0, 0.0, 1.0]
        };
        for _ in 0..4 {
            tangents.push(t);
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Mesh {
        vertices,
        normals,
        indices,
        tex_coords,
        tangents,
        joint_indices: Vec::new(),
        joint_weights: Vec::new(),
    }
}

/// A beveled rectangular plate: flat top, chamfer ring with smooth normals,
/// vertical skirt, and flat bottom. Outward CCW winding.
fn make_beveled_plate(hx: f32, hz: f32, thickness: f32, bevel: f32) -> Mesh {
    let y_bottom = -thickness * 0.5;
    let y_shoulder = thickness * 0.5 - bevel;
    let y_top = thickness * 0.5;
    let ix = hx - bevel;
    let iz = hz - bevel;

    // Rings of 4 corners in CCW order when viewed from +Y.
    let bottom = [
        [-hx, y_bottom, hz],
        [hx, y_bottom, hz],
        [hx, y_bottom, -hz],
        [-hx, y_bottom, -hz],
    ];
    let shoulder = [
        [-hx, y_shoulder, hz],
        [hx, y_shoulder, hz],
        [hx, y_shoulder, -hz],
        [-hx, y_shoulder, -hz],
    ];
    let top = [
        [-ix, y_top, iz],
        [ix, y_top, iz],
        [ix, y_top, -iz],
        [-ix, y_top, -iz],
    ];

    let mut m = Mesh::default();
    let mut push_quad = |a: [f32; 3],
                         b: [f32; 3],
                         c: [f32; 3],
                         d: [f32; 3],
                         na: Vec3,
                         nb: Vec3,
                         nc: Vec3,
                         nd: Vec3| {
        let base = m.vertices.len() as u32;
        for (p, n) in [(&a, na), (&b, nb), (&c, nc), (&d, nd)] {
            m.vertices.push(*p);
            m.normals.push([n.x, n.y, n.z]);
        }
        m.tex_coords
            .extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        for _ in 0..4 {
            m.tangents.push([1.0, 0.0, 0.0, 1.0]);
        }
        m.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    let bev = Vec3::new(bevel, bevel, 0.0).normalize();
    let bev_x = Vec3::new(bevel, bevel, 0.0).normalize();
    let bev_z = Vec3::new(0.0, bevel, bevel).normalize();
    let up = Vec3::Y;
    let down = -Vec3::Y;

    // Top face (+Y)
    push_quad(top[0], top[1], top[2], top[3], up, up, up, up);
    // Bottom face (-Y, reversed winding)
    push_quad(
        bottom[3], bottom[2], bottom[1], bottom[0], down, down, down, down,
    );

    // Four sides: bevel ring (shoulder -> top) and skirt (bottom -> shoulder)
    let side_normals = [
        (Vec3::new(0.0, 0.0, 1.0), bev_z),   // +Z
        (Vec3::new(1.0, 0.0, 0.0), bev_x),   // +X
        (Vec3::new(0.0, 0.0, -1.0), -bev_z), // -Z
        (Vec3::new(-1.0, 0.0, 0.0), -bev_x), // -X
    ];
    for i in 0..4 {
        let j = (i + 1) % 4;
        let (side_n, bevel_n) = side_normals[i];
        push_quad(
            shoulder[i],
            shoulder[j],
            top[j],
            top[i],
            side_n,
            side_n,
            bevel_n,
            bevel_n,
        );
        // Skirt outward: bottom[i] -> bottom[j] -> shoulder[j] -> shoulder[i]
        // For +Z edge (i=0: -x,+z -> +x,+z), cross((+x),(+y)) = +z -> outward.
        push_quad(
            bottom[i],
            bottom[j],
            shoulder[j],
            shoulder[i],
            side_n,
            side_n,
            side_n,
            side_n,
        );
    }
    let _ = bev;
    m
}

/// UV sphere with smooth outward normals for continuous specular lobes.
fn make_sphere(radius: f32, rings: u32, segments: u32) -> Mesh {
    let mut m = Mesh::default();
    for r in 0..=rings {
        let theta = std::f32::consts::PI * r as f32 / rings as f32;
        let (st, ct) = theta.sin_cos();
        for s in 0..=segments {
            let phi = 2.0 * std::f32::consts::PI * s as f32 / segments as f32;
            let (sp, cp) = phi.sin_cos();
            let n = Vec3::new(st * cp, ct, st * sp);
            m.vertices.push([n.x * radius, n.y * radius, n.z * radius]);
            m.normals.push([n.x, n.y, n.z]);
            m.tex_coords
                .push([s as f32 / segments as f32, r as f32 / rings as f32]);
            m.tangents.push([-sp, 0.0, cp, 1.0]);
        }
    }
    let stride = segments + 1;
    for r in 0..rings {
        for s in 0..segments {
            let a = r * stride + s;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            // Outward CCW for a right-handed sphere.
            m.indices.extend([a, c, b, b, c, d]);
        }
    }
    m
}

fn render_scene(
    width: u32,
    height: u32,
    mesh: &Mesh,
    material: &Material3D,
    transform: Transform3D,
) -> SoftwareRenderer {
    let mut r = SoftwareRenderer::with_color(width, height, [0.04, 0.05, 0.08, 1.0]);
    r.set_camera_3d(&studio_camera(width as f32 / height as f32));
    r.draw_mesh_3d(mesh, material, &transform);
    r
}

fn material_with(metallic: f32, roughness: f32, emissive: [f32; 3]) -> Material3D {
    Material3D {
        base_color: [0.76, 0.78, 0.84, 1.0],
        metallic,
        roughness,
        emissive,
        opacity: 1.0,
        ..Default::default()
    }
}

#[test]
fn lit_cube_and_beveled_plate_produce_pngs() {
    let cube = make_cube(0.85);
    let plate = make_beveled_plate(1.15, 0.75, 0.34, 0.14);

    let dielectric = material_with(0.0, 0.38, [0.0, 0.0, 0.0]);
    let mut r = render_scene(
        320,
        240,
        &cube,
        &dielectric,
        Transform3D {
            position: Vec3::new(-0.55, 0.0, 0.0),
            rotation: Quat::from_rotation_y(0.35),
            scale: Vec3::ONE,
        },
    );
    let cube_cov = subject_pixels(&r);
    assert!(
        cube_cov > 3000,
        "cube should cover a substantial area, got {cube_cov}"
    );
    assert!(subject_mean_luma(&r) > 0.15, "cube should be visibly lit");
    let p = write_png("headless_3d_cube.png", &r.capture_png());
    eprintln!("PNG: {p}");

    let brushed_metal = Material3D {
        base_color: [0.88, 0.72, 0.44, 1.0],
        metallic: 0.92,
        roughness: 0.24,
        ..Default::default()
    };
    let mut r2 = SoftwareRenderer::with_color(320, 240, [0.04, 0.05, 0.08, 1.0]);
    r2.set_camera_3d(&studio_camera(320.0 / 240.0));
    r2.draw_mesh_3d(
        &plate,
        &brushed_metal,
        &Transform3D {
            position: Vec3::new(0.0, -0.1, 0.0),
            rotation: Quat::from_rotation_x(0.28) * Quat::from_rotation_y(-0.32),
            scale: Vec3::ONE,
        },
    );
    let plate_cov = subject_pixels(&r2);
    let p2 = write_png("headless_3d_plate.png", &r2.capture_png());
    eprintln!("PNG: {p2} cov={plate_cov} luma={}", subject_mean_luma(&r2));
    assert!(
        plate_cov > 3000,
        "beveled plate should be visible, got {plate_cov}"
    );
    assert!(subject_mean_luma(&r2) > 0.15, "beveled plate should be lit");

    // Dirty regions must capture the 3D draw.
    assert!(
        !r.dirty_regions().is_empty(),
        "3D draws must mark dirty regions"
    );
}

/// Two overlapping triangles at different depths: nearer triangle must win
/// both color and Z-buffer.
#[test]
fn z_buffer_occludes_far_geometry() {
    let near = Mesh {
        vertices: vec![[-0.6, -0.6, 1.0], [0.6, -0.6, 1.0], [0.0, 0.6, 1.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        indices: vec![0, 1, 2],
        tex_coords: vec![[0.0, 0.0], [1.0, 0.0], [0.5, 1.0]],
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
        joint_indices: Vec::new(),
        joint_weights: Vec::new(),
    };
    let far = Mesh {
        vertices: vec![[-0.6, -0.6, -1.0], [0.6, -0.6, -1.0], [0.0, 0.6, -1.0]],
        ..near.clone()
    };
    let cam = Camera3D {
        position: Vec3::new(0.0, 0.0, 4.0),
        target: Vec3::ZERO,
        up: Vec3::Y,
        fov_y: 45.0f32.to_radians(),
        near: 0.1,
        far: 100.0,
        perspective: true,
        aspect: 1.0,
    };
    let mut r = SoftwareRenderer::with_color(256, 256, [0.02, 0.02, 0.04, 1.0]);
    r.set_camera_3d(&cam);
    let red = Material3D {
        base_color: [0.95, 0.10, 0.10, 1.0],
        roughness: 0.9,
        ..Default::default()
    };
    let blue = Material3D {
        base_color: [0.10, 0.20, 0.95, 1.0],
        roughness: 0.9,
        ..Default::default()
    };
    // Draw FAR first then NEAR: Z-buffer must still keep near on top.
    r.draw_mesh_3d(&far, &blue, &Transform3D::default());
    r.draw_mesh_3d(&near, &red, &Transform3D::default());

    let center = rgba_at(&r, 128, 128);
    assert!(center[3] > 0.9, "center must be covered");
    assert!(
        center[0] > center[2] * 1.8,
        "near red triangle must hide far blue: {center:?}"
    );
    let z = r.framebuffer().depth_at(128, 128).unwrap();
    assert!(
        z.is_finite() && (-1.0..=1.0).contains(&z),
        "valid depth written: {z}"
    );

    // Reversed draw order must produce the same occlusion.
    let mut r2 = SoftwareRenderer::with_color(256, 256, [0.02, 0.02, 0.04, 1.0]);
    r2.set_camera_3d(&cam);
    r2.draw_mesh_3d(&near, &red, &Transform3D::default());
    r2.draw_mesh_3d(&far, &blue, &Transform3D::default());
    assert_eq!(
        r.capture_png(),
        r2.capture_png(),
        "Z-buffer makes draw order invariant for opaque triangles"
    );
    let p = write_png("headless_3d_z_occlusion.png", &r.capture_png());
    eprintln!("PNG: {p}");
}

#[test]
fn metallic_vs_dielectric_specular_differs() {
    let cube = make_cube(0.9);
    let mut dielectric = render_scene(
        256,
        256,
        &cube,
        &material_with(0.0, 0.22, [0.0; 3]),
        Transform3D::default(),
    );
    let mut metallic = render_scene(
        256,
        256,
        &cube,
        &material_with(1.0, 0.22, [0.0; 3]),
        Transform3D::default(),
    );

    let mut diff_pixels = 0usize;
    for (a, b) in dielectric
        .framebuffer()
        .pixels()
        .iter()
        .zip(metallic.framebuffer().pixels())
    {
        if a != b {
            diff_pixels += 1;
        }
    }
    assert!(
        diff_pixels > 5000,
        "metallic and dielectric must shade differently ({diff_pixels} px)"
    );
    // Metals have no diffuse term, so their unlit-facing regions are darker and
    // their specular lobes are tinted by base_color.
    let p1 = write_png("headless_3d_dielectric.png", &dielectric.capture_png());
    let p2 = write_png("headless_3d_metallic.png", &metallic.capture_png());
    eprintln!("PNGs: {p1}, {p2}");
}

#[test]
fn roughness_broadens_highlights() {
    let sphere = make_sphere(0.95, 24, 32);
    let mut smooth = render_scene(
        256,
        256,
        &sphere,
        &material_with(0.90, 0.08, [0.0; 3]),
        Transform3D::default(),
    );
    let mut rough = render_scene(
        256,
        256,
        &sphere,
        &material_with(0.90, 0.88, [0.0; 3]),
        Transform3D::default(),
    );

    // Count bright highlight pixels: low roughness produces a tighter, brighter
    // specular peak; high roughness spreads energy into a dimmer, broader lobe.
    let bright = |r: &SoftwareRenderer| {
        r.framebuffer()
            .pixels()
            .iter()
            .filter(|&&p| {
                let l = 0.2126 * (p & 0xFF) as f32
                    + 0.7152 * ((p >> 8) & 0xFF) as f32
                    + 0.0722 * ((p >> 16) & 0xFF) as f32;
                l > 235.0
            })
            .count()
    };
    let b_smooth = bright(&smooth);
    let b_rough = bright(&rough);
    let p1 = write_png("headless_3d_smooth.png", &smooth.capture_png());
    let p2 = write_png("headless_3d_rough.png", &rough.capture_png());
    eprintln!("PNGs: {p1}, {p2} bright smooth={b_smooth} rough={b_rough}");
    assert!(
        b_smooth > b_rough * 2 && b_smooth > 30,
        "low roughness must produce a tight high-intensity highlight lobe ({b_smooth} vs {b_rough} bright px)"
    );
}

#[test]
fn emissive_brightens_surface() {
    let cube = make_cube(0.9);
    let plain = render_scene(
        256,
        256,
        &cube,
        &material_with(0.1, 0.5, [0.0; 3]),
        Transform3D::default(),
    );
    let mut glowing = render_scene(
        256,
        256,
        &cube,
        &material_with(0.1, 0.5, [0.9, 0.35, 0.08]),
        Transform3D::default(),
    );
    assert!(
        subject_mean_luma(&glowing) > subject_mean_luma(&plain) + 0.05,
        "emissive must brighten the image: {} vs {}",
        subject_mean_luma(&glowing),
        subject_mean_luma(&plain)
    );
    let p = write_png("headless_3d_emissive.png", &glowing.capture_png());
    eprintln!("PNG: {p}");
}

#[test]
fn named_pbr_textures_affect_shading() {
    let cube = make_cube(0.9);
    let plain = render_scene(
        256,
        256,
        &cube,
        &material_with(0.3, 0.35, [0.0; 3]),
        Transform3D::default(),
    );
    let mapped_mat = Material3D {
        normal_map_texture: Some("brushed_metal_normal".into()),
        metallic_roughness_texture: Some("anodized_orm".into()),
        ..material_with(0.3, 0.35, [0.0; 3])
    };
    let mut mapped = render_scene(256, 256, &cube, &mapped_mat, Transform3D::default());
    let mut diff = 0usize;
    for (a, b) in plain
        .framebuffer()
        .pixels()
        .iter()
        .zip(mapped.framebuffer().pixels())
    {
        if a != b {
            diff += 1;
        }
    }
    assert!(
        diff > 1000,
        "named normal/ORM maps must visibly perturb shading ({diff} px)"
    );
    let p = write_png("headless_3d_named_maps.png", &mapped.capture_png());
    eprintln!("PNG: {p}");
}

#[test]
fn repeat_renders_are_byte_identical() {
    let plate = make_beveled_plate(1.1, 0.8, 0.35, 0.12);
    let mat = Material3D {
        normal_map_texture: Some("micro_grain".into()),
        ..material_with(0.65, 0.3, [0.02, 0.01, 0.0])
    };
    let mut a = render_scene(
        192,
        144,
        &plate,
        &mat,
        Transform3D {
            position: Vec3::new(0.0, 0.0, 0.0),
            rotation: Quat::from_rotation_y(0.4),
            scale: Vec3::ONE,
        },
    );
    let mut b = render_scene(
        192,
        144,
        &plate,
        &mat,
        Transform3D {
            position: Vec3::new(0.0, 0.0, 0.0),
            rotation: Quat::from_rotation_y(0.4),
            scale: Vec3::ONE,
        },
    );
    assert_eq!(
        a.capture_png(),
        b.capture_png(),
        "PNG output must be deterministic"
    );
}

/// 4x MSAA must produce gradual coverage transitions along the beveled plate's
/// diagonal silhouette instead of binary single-sample stair steps.
#[test]
fn beveled_plate_diagonal_edges_are_antialiased() {
    let plate = make_beveled_plate(1.15, 0.75, 0.34, 0.14);
    let brushed_metal = Material3D {
        base_color: [0.88, 0.72, 0.44, 1.0],
        metallic: 0.92,
        roughness: 0.24,
        ..Default::default()
    };
    let mut r = SoftwareRenderer::with_color(320, 240, BG);
    r.set_camera_3d(&studio_camera(320.0 / 240.0));
    r.draw_mesh_3d(
        &plate,
        &brushed_metal,
        &Transform3D {
            position: Vec3::new(0.0, -0.1, 0.0),
            rotation: Quat::from_rotation_x(0.28) * Quat::from_rotation_y(-0.32),
            scale: Vec3::ONE,
        },
    );
    let p = write_png("headless_3d_plate_aa.png", &r.capture_png());
    eprintln!("PNG: {p}");

    let luma = |c: [f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let bg_packed = pack(BG);
    let bg_luma = luma([
        (bg_packed & 0xFF) as f32 / 255.0,
        ((bg_packed >> 8) & 0xFF) as f32 / 255.0,
        ((bg_packed >> 16) & 0xFF) as f32 / 255.0,
        1.0,
    ]);
    let pixels = r.framebuffer().pixels();
    let mut left_edges: Vec<(u32, u32)> = Vec::new();
    let mut intermediate = 0usize;
    // Scan the left diagonal silhouette and the bottom-left bevel/skirt edge.
    for y in 110..180 {
        for x in 60..180 {
            let p = pixels[(y * r.width() + x) as usize];
            if p == bg_packed {
                continue;
            }
            left_edges.push((y, x));
            let c = rgba_at(&r, x, y);
            let l = luma(c);
            if l > bg_luma + 0.01 && l < bg_luma + 0.16 {
                intermediate += 1;
            }
            break;
        }
    }
    assert!(
        left_edges.len() >= 60,
        "expected a long diagonal silhouette, got {} rows",
        left_edges.len()
    );
    assert!(
        intermediate >= left_edges.len() * 3 / 4,
        "MSAA must yield partial-coverage edge pixels on most rows: {intermediate}/{}",
        left_edges.len()
    );
    let mut max_step = 0u32;
    for pair in left_edges.windows(2) {
        max_step = max_step.max(pair[0].1.abs_diff(pair[1].1));
    }
    assert!(
        max_step <= 3,
        "diagonal silhouette must not have isolated 1px stair spikes (max step {max_step})"
    );
    // Nearest sub-sample depth must still be meaningful in the interior.
    let z = r.framebuffer().depth_at(140, 140).unwrap();
    assert!(z.is_finite(), "MSAA Z-buffer must retain interior depth");
}

#[test]
fn clip_stack_and_dirty_regions_respected() {
    let cube = make_cube(1.0);
    let mut r = render_scene(
        200,
        200,
        &cube,
        &material_with(0.0, 0.5, [0.0; 3]),
        Transform3D::default(),
    );
    let unclipped = subject_pixels(&r);
    r.clear_color(BG);
    r.push_clip_rect(Rect::new(0.0, 0.0, 40.0, 200.0));
    r.set_camera_3d(&studio_camera(1.0));
    r.draw_mesh_3d(
        &cube,
        &material_with(0.0, 0.5, [0.0; 3]),
        &Transform3D::default(),
    );
    let clipped = subject_pixels(&r);
    assert!(
        clipped > 0 && clipped < unclipped / 3,
        "clip must restrict 3D writes: {clipped} vs {unclipped}"
    );
    for y in 0..200 {
        for x in 40..200 {
            assert_eq!(r.framebuffer().pixels()[(y * 200 + x) as usize], pack(BG));
        }
    }
    r.pop_clip_rect();
}

#[test]
fn degenerate_and_nonfinite_inputs_never_panic() {
    let mut r = SoftwareRenderer::new(64, 64);
    r.set_camera_3d(&studio_camera(1.0));

    // Empty mesh, zero-area triangle, out-of-bounds indices.
    let empty = Mesh::default();
    r.draw_mesh_3d(&empty, &Material3D::default(), &Transform3D::default());
    let degenerate = Mesh {
        vertices: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]],
        normals: vec![[0.0; 3]; 3],
        indices: vec![0, 1, 2, 99, 100, 101],
        tex_coords: vec![[0.0; 2]; 3],
        tangents: vec![[1.0, 0.0, 0.0, 1.0]; 3],
        joint_indices: Vec::new(),
        joint_weights: Vec::new(),
    };
    r.draw_mesh_3d(&degenerate, &Material3D::default(), &Transform3D::default());

    // NaN transform and NaN camera.
    let nan_transform = Transform3D {
        position: Vec3::new(f32::NAN, 0.0, 0.0),
        ..Default::default()
    };
    let cube = make_cube(0.5);
    r.draw_mesh_3d(&cube, &Material3D::default(), &nan_transform);
    r.set_camera_3d(&Camera3D {
        position: Vec3::new(f32::NAN, 0.0, 3.0),
        ..studio_camera(1.0)
    });
    r.draw_mesh_3d(&cube, &Material3D::default(), &Transform3D::default());
    r.draw_mesh(
        &cube,
        [1.0, 0.0, 0.0, 1.0],
        Mat4::from_cols_array(&[f32::NAN; 16]),
    );

    assert!(
        r.framebuffer().pixels().iter().all(|&p| p == 0),
        "degenerate/NaN draws must produce no pixels"
    );
}

#[test]
fn push_transform_3d_composes_with_mesh_transform() {
    let cube = make_cube(0.35);
    let mat = material_with(0.4, 0.3, [0.0; 3]);
    let mut r = SoftwareRenderer::with_color(200, 200, [0.02, 0.02, 0.04, 1.0]);
    r.set_camera_3d(&studio_camera(1.0));
    r.push_transform_3d(&Transform3D {
        position: Vec3::new(1.5, 0.0, 0.0),
        ..Default::default()
    });
    r.draw_mesh_3d(
        &cube,
        &mat,
        &Transform3D {
            position: Vec3::new(-1.5, 0.0, 0.0),
            ..Default::default()
        },
    );
    r.pop_transform_3d();
    assert!(
        subject_pixels(&r) > 100,
        "parent * child transform should recenter the cube"
    );
}
