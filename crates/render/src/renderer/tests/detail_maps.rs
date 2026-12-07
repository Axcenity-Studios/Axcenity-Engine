//! Detail maps (`TextureMaps::detail`): a small texture tiled many times
//! over a material's own maps, packed as Unity HDRP's (red brightness,
//! green normal Y, blue smoothness, alpha normal X), that adds fine grain
//! up close, and changes nothing where it's neutral or left out.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;

/// A 4 by 4 texture whose left half is `a` and right half `b`, across its
/// U.
struct Halves(u64, Vec<u8>);

impl Halves {
    fn new(key: u64, a: [u8; 4], b: [u8; 4]) -> Self {
        let rgba = (0..16u32)
            .flat_map(|i| if i % 4 < 2 { a } else { b })
            .collect();
        Halves(key, rgba)
    }
}

impl TextureSource for Halves {
    fn key(&self) -> u64 {
        self.0
    }
    fn size(&self) -> (u32, u32) {
        (4, 4)
    }
    fn rgba(&self) -> &[u8] {
        &self.1
    }
}

/// A frame of grey ground seen from straight above, lit by a sun low in
/// the west (along U) and a little ambient light, with `detail` (tiled
/// every 0.625 units) and `specular`, a specular map, if any.
fn ground(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    detail: Option<(Halves, f32)>,
    specular: bool,
) -> Vec<u8> {
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::IDENTITY,
        material: Material {
            base_color: [0.6; 3],
            roughness: 0.7,
            maps: crate::TextureMaps {
                detail: detail.map(|(texture, strength)| crate::DetailMap {
                    texture: Arc::new(texture),
                    tiling: 32.0,
                    strength,
                }),
                specular: specular
                    .then(|| Arc::new(Halves::new(6390, [128; 4], [128; 4])) as Arc<_>),
                ..crate::TextureMaps::default()
            },
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }]);
    list.camera.position = Vec3::new(0.0, 3.0, 0.0);
    list.camera.look_at = Vec3::new(0.0, 0.0, -0.01);
    list.sun = Sun {
        direction: Vec3::new(-1.0, 0.6, 0.0).normalize(),
        color: [1.0; 3],
        intensity: 1.5,
    };
    list.ambient.intensity = 0.3;
    let mut renderer = TextureRenderer::new(device, queue, 96, 96);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// Each pixel's brightness (the mean of its red, green and blue).
fn brightness(pixels: &[u8]) -> Vec<f32> {
    pixels
        .chunks_exact(4)
        .map(|p| (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / 3.0)
        .collect()
}

/// The mean and spread (standard deviation) of `values`.
fn mean_and_spread(values: &[f32]) -> (f32, f32) {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let variance =
        values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / values.len() as f32;
    (mean, variance.sqrt())
}

/// The most any channel of any pixel differs between `a` and `b`.
fn most_apart(a: &[u8], b: &[u8]) -> u8 {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.abs_diff(*y))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_detail_map_adds_fine_grain_and_a_neutral_or_missing_one_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let neutral = [128; 4];
    let plain = ground(gpu, None, false);
    let (plain_mean, plain_spread) = mean_and_spread(&brightness(&plain));
    assert!(
        plain_spread < 2.0,
        "flat grey ground is even: {plain_spread}"
    );

    // At strength 0 it isn't bound at all; a neutral one changes next to
    // nothing (128 is a hair over half).
    assert!(ground(gpu, Some((Halves::new(6300, neutral, neutral), 0.0)), false) == plain);
    let flat = ground(gpu, Some((Halves::new(6310, neutral, neutral), 1.0)), false);
    let apart = most_apart(&flat, &plain);
    assert!(
        apart <= 2,
        "a neutral detail map changes nothing: {apart} levels"
    );

    // Brightness: darker and lighter halves, the mean about the same.
    let shaded = ground(
        gpu,
        Some((
            Halves::new(6320, [64, 128, 128, 128], [192, 128, 128, 128]),
            1.0,
        )),
        false,
    );
    let (mean, spread) = mean_and_spread(&brightness(&shaded));
    eprintln!("brightness: mean {plain_mean} -> {mean}, spread {plain_spread} -> {spread}");
    assert!(spread > 15.0, "the detail's halves show: spread {spread}");
    assert!(
        (mean - plain_mean).abs() < 8.0,
        "mean {mean} vs {plain_mean}"
    );
    // Half strength, half the grain.
    let half = ground(
        gpu,
        Some((
            Halves::new(6330, [64, 128, 128, 128], [192, 128, 128, 128]),
            0.5,
        )),
        false,
    );
    let (_, half_spread) = mean_and_spread(&brightness(&half));
    assert!(
        half_spread < spread * 0.75 && half_spread > spread * 0.25,
        "half strength: {half_spread} vs {spread}"
    );

    // Its normal (alpha is X, along U): halves tipped toward and away
    // from the low sun in the west light unevenly.
    let tipped = ground(
        gpu,
        Some((
            Halves::new(6340, [128, 128, 128, 40], [128, 128, 128, 216]),
            1.0,
        )),
        false,
    );
    let (_, tipped_spread) = mean_and_spread(&brightness(&tipped));
    eprintln!("normal: spread {plain_spread} -> {tipped_spread}");
    assert!(
        tipped_spread > 8.0,
        "the tipped halves show: {tipped_spread}"
    );

    // With a specular map it's left out (it's read in that map's place).
    let with_specular = ground(gpu, None, true);
    let both = ground(
        gpu,
        Some((
            Halves::new(6350, [64, 128, 128, 128], [192, 128, 128, 128]),
            1.0,
        )),
        true,
    );
    assert!(both == with_specular, "a specular map wins");
}
