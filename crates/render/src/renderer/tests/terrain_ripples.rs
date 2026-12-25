//! A TerrainLayer's wind ripples (terrain_ripples.wgsl): off, a layer
//! draws exactly as before they existed; on, they break up the light up
//! close, fade away far off without leaving a speckle, and leave a dune's
//! steep slip face smooth.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;
use crate::Ripples;

/// A dune 60 units across: a long windward side rising toward +X to a
/// crest, then a slip face of about 34 degrees, its crest swinging along Z.
struct Dune {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

/// Samples along each side of [`Dune`].
const DUNE_SAMPLES: u32 = 161;
const DUNE_SIZE: f32 = 60.0;

fn dune_height(x: f32, z: f32) -> f32 {
    // As the landscape generator's `crested`: up the windward 70%, down
    // the slip face.
    let phase = (x + 30.0 + 2.0 * (z / 9.0).sin()) / 40.0;
    let t = phase - phase.floor();
    let profile = if t < 0.7 {
        (t / 0.7).powf(1.6)
    } else {
        (1.0 - (t - 0.7) / 0.3).powf(1.2)
    };
    profile * 7.0
}

impl Dune {
    fn new() -> Self {
        let n = DUNE_SAMPLES;
        let step = DUNE_SIZE / (n - 1) as f32;
        let mut out = Dune {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
        };
        for iz in 0..n {
            for ix in 0..n {
                let (x, z) = (
                    ix as f32 * step - DUNE_SIZE / 2.0,
                    iz as f32 * step - DUNE_SIZE / 2.0,
                );
                out.positions.push([x, dune_height(x, z), z]);
                let e = 0.05;
                let dx = (dune_height(x + e, z) - dune_height(x - e, z)) / (2.0 * e);
                let dz = (dune_height(x, z + e) - dune_height(x, z - e)) / (2.0 * e);
                let normal = Vec3::new(-dx, 1.0, -dz).normalize();
                out.normals.push(normal.into());
                out.uvs
                    .push([ix as f32 / (n - 1) as f32, iz as f32 / (n - 1) as f32]);
            }
        }
        for iz in 0..n - 1 {
            for ix in 0..n - 1 {
                let i = iz * n + ix;
                out.indices
                    .extend_from_slice(&[i, i + n, i + 1, i + 1, i + n, i + n + 1]);
            }
        }
        out
    }
}

impl MeshSource for Dune {
    fn key(&self) -> u64 {
        9071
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

/// Dry sand's ripples, as the Desert Dunes biome's might be.
fn sand_ripples() -> Ripples {
    Ripples {
        strength: 0.45,
        scale: 0.4,
        direction_degrees: 0.0,
        breakup: 0.6,
        max_slope_degrees: 28.0,
    }
}

/// A sand field with `ripples`, on `mesh` (`flat`: `Ground` scaled 30
/// times, 600 units across), lit by a sun 30 degrees up from -X (the side
/// the wind comes from, so the ripples' steep sides face away from it).
fn sand_list(mesh: Arc<dyn MeshSource>, flat: bool, ripples: Ripples, key: u64) -> DrawList {
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers: vec![crate::TerrainLayer {
            color: [0.82, 0.68, 0.5],
            roughness: 0.95,
            ripples,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-300.0, -300.0],
        grid_cell: [600.0, 600.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let scale = if flat { 30.0 } else { 1.0 };
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(mesh),
        transform: Mat4::from_scale(Vec3::new(scale, 1.0, scale)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(key + 1, [255, 0, 0, 0])),
                    Arc::new(Weights(key + 2, [0; 4])),
                ],
                ground: None,
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: true,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }]);
    let elevation = 30f32.to_radians();
    list.sun.direction = Vec3::new(-elevation.cos(), elevation.sin(), 0.2).normalize();
    list.sun.intensity = 2.5;
    list.ambient.intensity = 0.35;
    list.ambient.color = [0.75, 0.85, 1.0];
    list
}

/// The picture `list` draws, `size` pixels wide and high: each pixel's
/// luminance (0 to 255).
fn luminance(device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList, size: u32) -> Vec<f32> {
    let mut renderer = TextureRenderer::new(device, queue, size, size);
    renderer.render(list).unwrap();
    renderer
        .read_pixels()
        .chunks(4)
        .map(|p| 0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2]))
        .collect()
}

/// The standard deviation of `values`.
fn spread(values: &[f32]) -> f32 {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt()
}

/// Rows `rows` of a `size` wide picture.
fn rows(picture: &[f32], size: u32, rows: std::ops::Range<u32>) -> Vec<f32> {
    picture[(rows.start * size) as usize..(rows.end * size) as usize].to_vec()
}

#[test]
fn a_layer_with_ripples_off_draws_exactly_as_before() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = sand_list(Arc::new(Ground), true, Ripples::OFF, 7100);
    list.camera = Camera {
        position: Vec3::new(0.0, 3.4, 0.0),
        look_at: Vec3::new(4.0, 0.0, -1.0),
        fov_y_degrees: 50.0,
    };
    let before = luminance(&device, &queue, &list, 96);
    // Every other ripple setting changed, the strength still 0.
    let off = Ripples {
        scale: 2.0,
        direction_degrees: 70.0,
        breakup: 1.0,
        max_slope_degrees: 60.0,
        ..Ripples::OFF
    };
    let camera = list.camera;
    let mut list = sand_list(Arc::new(Ground), true, off, 7110);
    list.camera = camera;
    let after = luminance(&device, &queue, &list, 96);
    let most = before
        .iter()
        .zip(&after)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(most == 0.0, "ripples at strength 0 change nothing: {most}");
}

#[test]
fn ripples_show_up_close_and_fade_away_far_off() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 128;
    // Standing in the sand, looking across the wind toward the horizon:
    // the bottom rows are a few units off, the top ones hundreds.
    let camera = Camera {
        position: Vec3::new(0.0, 3.4, 0.0),
        look_at: Vec3::new(0.0, 2.6, -30.0),
        fov_y_degrees: 50.0,
    };
    let mut plain = sand_list(Arc::new(Ground), true, Ripples::OFF, 7200);
    plain.camera = camera;
    let mut rippled = sand_list(Arc::new(Ground), true, sand_ripples(), 7210);
    rippled.camera = camera;
    let plain = luminance(&device, &queue, &plain, size);
    let rippled = luminance(&device, &queue, &rippled, size);
    // Near: the bottom fifth of the picture, under about 15 units away.
    let near = size * 4 / 5..size;
    let (near_plain, near_rippled) = (
        spread(&rows(&plain, size, near.clone())),
        spread(&rows(&rippled, size, near)),
    );
    eprintln!("near spread: plain {near_plain}, rippled {near_rippled}");
    assert!(
        near_rippled > near_plain + 3.0,
        "up close the ripples break up the light: {near_plain} then {near_rippled}"
    );
    // Far: just under the horizon, where a crest is far smaller than a
    // pixel. What's left is the plain field's own tone, without speckle.
    let horizon = (0..size)
        .find(|&row| plain[(row * size + size / 2) as usize] > 1.0)
        .expect("the ground is in the picture");
    let far = horizon + 2..horizon + 8;
    let diff: Vec<f32> = rows(&rippled, size, far.clone())
        .iter()
        .zip(rows(&plain, size, far))
        .map(|(a, b)| a - b)
        .collect();
    let mean = diff.iter().sum::<f32>() / diff.len() as f32;
    eprintln!("far: mean change {mean}, speckle {}", spread(&diff));
    assert!(mean.abs() < 4.0, "far off they leave the tone: {mean}");
    assert!(
        spread(&diff) < 1.5,
        "far off they leave no speckle: {}",
        spread(&diff)
    );
}

#[test]
fn a_slip_face_holds_no_ripples() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 96;
    // Looking back up the slip face of the dune's crest at x = 10, from
    // past its foot.
    let camera = Camera {
        position: Vec3::new(19.0, 3.0, 0.0),
        look_at: Vec3::new(13.0, 3.5, 0.0),
        fov_y_degrees: 30.0,
    };
    let dune: Arc<dyn MeshSource> = Arc::new(Dune::new());
    let mut plain = sand_list(dune.clone(), false, Ripples::OFF, 7300);
    plain.camera = camera;
    let mut rippled = sand_list(dune, false, sand_ripples(), 7310);
    rippled.camera = camera;
    let plain = luminance(&device, &queue, &plain, size);
    let rippled = luminance(&device, &queue, &rippled, size);
    let middle = size * 2 / 5..size * 3 / 5;
    let diff: Vec<f32> = rows(&rippled, size, middle.clone())
        .iter()
        .zip(rows(&plain, size, middle))
        .map(|(a, b)| (a - b).abs())
        .collect();
    let most = diff.iter().copied().fold(0.0, f32::max);
    assert!(most < 2.0, "the slip face is as smooth as without: {most}");
}

/// Pictures of a dune with and without ripples for looking at by eye: set
/// AXCENITY_SNAPSHOTS to a folder. (cargo test -p axcenity-render --lib
/// ripple_pictures -- --ignored)
#[test]
#[ignore = "writes pictures to look at"]
fn ripple_pictures() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let folder =
        std::path::PathBuf::from(std::env::var("AXCENITY_SNAPSHOTS").unwrap_or("/tmp".into()));
    let (w, h) = (640, 360);
    let mut renderer = TextureRenderer::with_graphics(&device, &queue, (w, h), msaa_default());
    let dune: Arc<dyn MeshSource> = Arc::new(Dune::new());
    for (name, ripples) in [("off", Ripples::OFF), ("on", sand_ripples())] {
        for (view, position, look_at) in [
            // 1.2 m eye height, 35 degrees down, on the windward side.
            (
                "close",
                Vec3::new(-14.0, 3.9, 6.0),
                Vec3::new(-9.0, 0.4, 5.0),
            ),
            (
                "medium",
                Vec3::new(-24.0, 5.0, 0.0),
                Vec3::new(-2.0, 1.8, -4.0),
            ),
            (
                "wide",
                Vec3::new(-29.0, 8.0, -28.0),
                Vec3::new(25.0, 3.0, 25.0),
            ),
        ] {
            let mut list = sand_list(dune.clone(), false, ripples, 7400);
            list.camera = Camera {
                position,
                look_at,
                fov_y_degrees: 50.0,
            };
            list.sky.top_color = [0.3, 0.45, 0.75];
            list.sky.horizon_color = [0.75, 0.8, 0.85];
            renderer.render(&list).unwrap();
            let pixels = renderer.read_pixels();
            let path = folder.join(format!("ripples-{view}-{name}.ppm"));
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            ppm.extend(pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
            std::fs::write(&path, ppm).unwrap();
            eprintln!("wrote {}", path.display());
        }
    }
}
