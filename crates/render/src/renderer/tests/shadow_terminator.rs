//! The shadow terminator: where a smooth-shaded mesh turns away from a low
//! sun, its own shadow must end as smoothly as its shading does, not in
//! steps that follow its triangles (faces thread, 2026-12-25: in low side
//! sun a face's shadow edge broke into facets along its 3 to 4 mm
//! triangles). And the fix must not let light through a thin flap close
//! in front of a surface, as an ear is to a head.

use super::*;

/// The frame size these tests draw at.
const SIZE: u32 = 192;

/// A sphere of `segments` round and half as many rings, radius 0.5, its
/// normals smooth (each corner's points out from the middle): a coarse
/// one is a low-poly head.
struct CoarseSphere {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl CoarseSphere {
    fn new(segments: u32) -> Self {
        let rings = segments / 2;
        let (mut positions, mut normals, mut uvs, mut indices) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for ring in 0..=rings {
            let down = std::f32::consts::PI * ring as f32 / rings as f32;
            for segment in 0..=segments {
                let around = std::f32::consts::TAU * segment as f32 / segments as f32;
                let normal = Vec3::new(
                    down.sin() * around.cos(),
                    down.cos(),
                    down.sin() * around.sin(),
                );
                positions.push((normal * 0.5).to_array());
                normals.push(normal.to_array());
                uvs.push([segment as f32 / segments as f32, ring as f32 / rings as f32]);
            }
        }
        let row = segments + 1;
        for ring in 0..rings {
            for segment in 0..segments {
                let top = ring * row + segment;
                let bottom = top + row;
                if ring > 0 {
                    indices.extend([top, top + 1, bottom + 1]);
                }
                if ring < rings - 1 {
                    indices.extend([top, bottom + 1, bottom]);
                }
            }
        }
        Self {
            positions,
            normals,
            uvs,
            indices,
        }
    }
}

impl MeshSource for CoarseSphere {
    fn key(&self) -> u64 {
        0x5eed_7e44 + self.positions.len() as u64
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

fn matte(shape: Shape, transform: Mat4) -> DrawItem {
    let mut item = item(shape, Vec3::ZERO, 1.0);
    item.transform = transform;
    item.material.base_color = [0.8; 3];
    item.material.roughness = 1.0;
    item
}

/// The camera these tests look through: from +Z at the origin.
fn camera() -> Camera {
    Camera {
        position: Vec3::new(0.0, 0.0, 2.4),
        look_at: Vec3::ZERO,
        fov_y_degrees: 36.0,
    }
}

/// Where the camera's ray through pixel `(x, y)` goes.
fn ray(x: u32, y: u32) -> Vec3 {
    let camera = camera();
    let forward = (camera.look_at - camera.position).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let half = (camera.fov_y_degrees.to_radians() * 0.5).tan();
    let sx = (2.0 * (x as f32 + 0.5) / SIZE as f32 - 1.0) * half;
    let sy = (1.0 - 2.0 * (y as f32 + 0.5) / SIZE as f32) * half;
    (forward + right * sx + up * sy).normalize()
}

/// A coarse sphere (16 round, 8 rings, so its triangles are about 0.2
/// across) under a low sun from the side, with no other light: its own
/// shadow is all that darkens its lit side.
fn sphere_in_side_sun(shadows: bool) -> DrawList {
    let sphere = matte(Shape::Mesh(Arc::new(CoarseSphere::new(16))), Mat4::IDENTITY);
    let mut list = list_of(vec![sphere]);
    list.sun.direction = sun();
    list.shadows.enabled = shadows;
    list.camera = camera();
    list
}

fn sun() -> Vec3 {
    Vec3::new(1.0, 0.25, 0.35).normalize()
}

fn frame(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

/// Writes `pixels` as a PPM picture into `AXCENITY_TERMINATOR_STILLS`, if
/// set.
fn keep(name: &str, pixels: &[u8]) {
    let Some(folder) = std::env::var_os("AXCENITY_TERMINATOR_STILLS") else {
        return;
    };
    let mut out = format!("P6\n{SIZE} {SIZE}\n255\n").into_bytes();
    for pixel in pixels.chunks_exact(4) {
        out.extend_from_slice(&pixel[..3]);
    }
    let _ = std::fs::write(
        std::path::Path::new(&folder).join(format!("{name}.ppm")),
        out,
    );
}

/// The smooth sphere's normal where pixel `(x, y)` sees it, if it does and
/// not too near its outline.
fn sphere_normal(x: u32, y: u32) -> Option<Vec3> {
    let origin = camera().position;
    let dir = ray(x, y);
    // |origin + t dir| = 0.5
    let b = origin.dot(dir);
    let c = origin.length_squared() - 0.25;
    let disc = b * b - c;
    if disc <= 0.0 {
        return None;
    }
    let t = -b - disc.sqrt();
    let normal = (origin + dir * t).normalize();
    (normal.dot(-dir) > 0.35).then_some(normal)
}

/// A low side sun's shadow on a coarse smooth-shaded sphere's lit side: no
/// pixel the smooth shading lights (n·l over `LIT`) is darkened by more
/// than a sixth by the sphere's own shadow. Before the terminator offset
/// whole triangles along its terminator fell into its shadow, in steps.
#[test]
fn a_coarse_spheres_own_shadow_ends_where_its_shading_does() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const LIT: f32 = 0.15;
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&msaa_default());
    let shadowed = frame(&mut renderer, &sphere_in_side_sun(true));
    let open = frame(&mut renderer, &sphere_in_side_sun(false));
    keep("sphere-shadowed", &shadowed);
    keep("sphere-open", &open);
    let (mut lit, mut darkened, mut worst) = (0, 0, 0.0f32);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let Some(normal) = sphere_normal(x, y) else {
                continue;
            };
            if normal.dot(sun()) <= LIT {
                continue;
            }
            let at = ((y * SIZE + x) * 4) as usize;
            let (with, without) = (f32::from(shadowed[at]), f32::from(open[at]));
            if without < 8.0 {
                continue;
            }
            lit += 1;
            let lost = 1.0 - with / without;
            worst = worst.max(lost);
            if lost > 1.0 / 6.0 {
                darkened += 1;
            }
        }
    }
    eprintln!(
        "the coarse sphere's lit side: {darkened} of {lit} pixels darkened by its own shadow, at most {:.0}%",
        worst * 100.0
    );
    assert!(lit > 2000, "too little of the sphere is lit: {lit}");
    assert!(
        darkened * 100 <= lit,
        "{darkened} of {lit} lit pixels fall in the sphere's own shadow"
    );
}

/// A thin flap (a centimetre thick, like an ear) standing 4 cm in front of
/// a wall, under a sun grazing the wall: its shadow on the wall stays dark.
/// A terminator offset that pushed the wall's points out past the flap
/// would let the light through.
#[test]
fn a_thin_flap_close_in_front_of_a_wall_still_shades_it_in_grazing_sun() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gap = 0.04;
    let flap_middle = Vec3::new(0.25, 0.0, gap + 0.005);
    let wall = matte(
        Shape::Block,
        Mat4::from_scale_rotation_translation(
            Vec3::new(6.0, 6.0, 0.2),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -0.1),
        ),
    );
    let flap = matte(
        Shape::Block,
        Mat4::from_scale_rotation_translation(
            Vec3::new(0.3, 0.4, 0.01),
            glam::Quat::IDENTITY,
            flap_middle,
        ),
    );
    let sun = Vec3::new(1.0, 0.2, 0.22).normalize();
    let mut list = list_of(vec![wall, flap]);
    list.sun.direction = sun;
    list.camera = Camera {
        position: Vec3::new(-0.5, 0.0, 1.6),
        look_at: Vec3::new(-0.3, 0.0, 0.0),
        fov_y_degrees: 36.0,
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&msaa_default());
    let shaded = frame(&mut renderer, &list);
    list.items[1].casts_shadow = false;
    let open = frame(&mut renderer, &list);
    keep("flap-shaded", &shaded);
    keep("flap-open", &open);
    // The wall's points whose way to the sun crosses the flap's middle
    // half: the core of its shadow, seen through the camera.
    let to_flap = flap_middle.z / sun.z;
    let camera = list.camera;
    let forward = (camera.look_at - camera.position).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let up = right.cross(forward);
    let half = (camera.fov_y_degrees.to_radians() * 0.5).tan();
    let (mut dark, mut points) = (0.0, 0);
    for i in -3..=3 {
        for j in -3..=3 {
            let on_flap = flap_middle + Vec3::new(i as f32 * 0.02, j as f32 * 0.03, 0.0);
            let on_wall = on_flap - sun * to_flap;
            let d = on_wall - camera.position;
            let ahead = d.dot(forward);
            let x = ((d.dot(right) / ahead / half * 0.5 + 0.5) * SIZE as f32) as usize;
            let y = ((0.5 - d.dot(up) / ahead / half * 0.5) * SIZE as f32) as usize;
            let at = (y.min(SIZE as usize - 1) * SIZE as usize + x.min(SIZE as usize - 1)) * 4;
            let without = f32::from(open[at]).max(1.0);
            dark += f32::from(shaded[at]) / without;
            points += 1;
        }
    }
    let kept = dark / points as f32;
    eprintln!(
        "the flap's shadow on the wall keeps {:.0}% of the light",
        kept * 100.0
    );
    assert!(
        kept < 0.35,
        "light comes through the flap's shadow: {:.0}% kept",
        kept * 100.0
    );
}

/// A cheek (a flat skin-shaded face, or a plain matte one) with a thin bar
/// 1.5 cm in front of it, as a nose's edge stands off the cheek, under a
/// low sun from the side, seen close up: how wide the bar's shadow's edge
/// is on it, in millimetres (from a fifth to four fifths of the light, in
/// green, along the rows across it).
fn nose_edge_mm(device: &wgpu::Device, queue: &wgpu::Queue, skin: bool, rays: bool) -> f32 {
    const MM_PER_UNIT: f32 = 350.0;
    let stand_off = 15.0 / MM_PER_UNIT;
    let mut cheek = matte(
        Shape::Block,
        Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 1.0, 0.1),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -0.05),
        ),
    );
    if skin {
        cheek.material.shading = crate::Shading::Skin(crate::SkinShading::default());
        cheek.material.base_color = [0.8, 0.6, 0.5];
        // A character's skin: the prepass marks its pixels, which is what
        // ray traced shadows' blur goes by.
        cheek.decal_role = crate::DecalRole::Character;
    }
    let bar = matte(
        Shape::Block,
        Mat4::from_scale_rotation_translation(
            Vec3::new(0.05, 0.6, 0.02),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, stand_off + 0.01),
        ),
    );
    let sun = Vec3::new(0.5, 0.0, 0.866).normalize();
    // The shadow's left edge on the cheek: the bar's left side, carried
    // along the sun's way back to the cheek.
    let edge_x = -0.025 - sun.x * (stand_off / sun.z);
    let mut list = list_of(vec![cheek, bar]);
    list.sun.direction = sun;
    list.shadows.distance = 2.0;
    list.shadows.softness = 0.05;
    list.camera = Camera {
        position: Vec3::new(edge_x - 0.01, 0.0, 0.25),
        look_at: Vec3::new(edge_x - 0.01, 0.0, 0.0),
        fov_y_degrees: 30.0,
    };
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    if rays {
        renderer.set_graphics(&GraphicsSettings {
            shadow_quality: Some(crate::ShadowQuality::Off),
            ray_traced_shadows: Some(crate::RayTracedShadows::High),
            ..msaa_default()
        });
        // Ray traced shadows settle over a few frames.
        for _ in 0..7 {
            renderer.render(&list).unwrap();
        }
    } else {
        renderer.set_graphics(&msaa_default());
    }
    let pixels = frame(&mut renderer, &list);
    keep(
        match (skin, rays) {
            (true, false) => "nose-skin",
            (false, false) => "nose-matte",
            (true, true) => "nose-skin-rays",
            (false, true) => "nose-matte-rays",
        },
        &pixels,
    );
    // Each pixel's width on the cheek.
    let view_width = 2.0 * 0.25 * (15.0f32).to_radians().tan();
    let pixel_mm = view_width / SIZE as f32 * MM_PER_UNIT;
    let green = |x: u32, y: u32| f32::from(pixels[((y * SIZE + x) * 4 + 1) as usize]);
    let mut widths = Vec::new();
    for y in SIZE / 2 - 20..SIZE / 2 + 20 {
        let lit = green(4, y);
        let (mut fifth, mut most) = (None, None);
        for x in 0..SIZE {
            let v = green(x, y);
            if most.is_none() && v < lit * 0.8 {
                most = Some(x);
            }
            if fifth.is_none() && v < lit * 0.2 {
                fifth = Some(x);
            }
        }
        if let (Some(a), Some(b)) = (most, fifth) {
            widths.push((b as f32 - a as f32 + 1.0) * pixel_mm);
        }
    }
    assert!(!widths.is_empty(), "no shadow edge found");
    widths.iter().sum::<f32>() / widths.len() as f32
}

/// A nose's shadow across a cheek in low side sun is as soft on skin as
/// the light scattering under its edge makes it, a couple of millimetres,
/// not the sun's own fraction of a millimetre 1.5 cm behind the nose: at
/// that sharpness the shadow showed the nose's triangles as straight steps
/// along its edge (faces thread, 2026-12-25). A plain matte surface keeps
/// the sun's own edge.
#[test]
fn a_noses_shadow_on_skin_is_as_soft_as_skin_scatters_light() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let matte = nose_edge_mm(&device, &queue, false, false);
    let skin = nose_edge_mm(&device, &queue, true, false);
    eprintln!("the nose's shadow edge: {skin:.2} mm on skin, {matte:.2} mm on a matte surface");
    assert!(skin >= 1.5, "the edge on skin is {skin:.2} mm");
    assert!(
        skin >= matte * 1.5,
        "skin {skin:.2} mm against matte {matte:.2} mm"
    );
}

/// The same with ray traced shadows: their blur (`smoothed_along` in
/// ray_shadows.wgsl) is as wide on a character's skin as skin scatters
/// light, so the nose's shadow on the cheek is as soft as with shadow maps.
#[test]
fn a_noses_ray_traced_shadow_on_skin_is_as_soft_as_skin_scatters_light() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let matte = nose_edge_mm(&device, &queue, false, true);
    let skin = nose_edge_mm(&device, &queue, true, true);
    eprintln!(
        "the nose's ray traced shadow edge: {skin:.2} mm on skin, {matte:.2} mm on a matte surface"
    );
    assert!(skin >= 1.5, "the edge on skin is {skin:.2} mm");
    assert!(
        skin >= matte * 1.5,
        "skin {skin:.2} mm against matte {matte:.2} mm"
    );
}
