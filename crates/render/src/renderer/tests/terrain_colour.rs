//! A TerrainLayer's macro variation (realism pass RP4): a big field of one
//! layer drifts in brightness and saturation from place to place, and with
//! none it's one flat tone.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;

/// How much the red channel varies over a 96 × 96 picture of a field 400
/// units across of one grey-green layer, seen from straight above, with
/// `macro_variation`: its standard deviation in levels. The sun is straight
/// above and the layer fully rough, so with none every pixel is alike.
fn patchiness(device: &wgpu::Device, queue: &wgpu::Queue, macro_variation: f32) -> f32 {
    let layers = Arc::new(crate::TerrainLayers {
        id: 41,
        key: 41,
        layers: vec![crate::TerrainLayer {
            color: [0.45, 0.5, 0.3],
            roughness: 1.0,
            macro_variation,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-200.0, -200.0],
        grid_cell: [400.0, 400.0],
    });
    let key = 4100 + (macro_variation * 10.0) as u64 * 2;
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        // `Ground` is 20 units across.
        transform: Mat4::from_scale(Vec3::new(20.0, 1.0, 20.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(key, [255, 0, 0, 0])),
                    Arc::new(Weights(key + 1, [0; 4])),
                ],
            }),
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
    list.camera.position = Vec3::new(0.0, 250.0, 0.0);
    list.camera.look_at = Vec3::new(0.0, 0.0, -0.001);
    list.ambient.intensity = 0.3;
    let size = 96;
    let mut renderer = TextureRenderer::new(device, queue, size, size);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let red = |x: u32, y: u32| f32::from(pixels[((y * size + x) * 4) as usize]);
    let count = (size * size) as f32;
    let mean = (0..size * size)
        .map(|i| red(i % size, i / size))
        .sum::<f32>()
        / count;
    assert!(
        mean > 20.0 && mean < 235.0,
        "the field is lit, not black or white: {mean}"
    );
    let spread = (0..size * size)
        .map(|i| (red(i % size, i / size) - mean).powi(2))
        .sum::<f32>()
        / count;
    spread.sqrt()
}

#[test]
fn macro_variation_breaks_up_a_field_of_one_layer() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let flat = patchiness(&device, &queue, 0.0);
    let varied = patchiness(&device, &queue, 1.0);
    eprintln!("patchiness: none {flat}, full {varied}");
    assert!(flat < 2.0, "with none the field is one tone: {flat}");
    assert!(
        varied > 4.0 && varied > flat * 3.0,
        "with full variation it drifts: {flat} then {varied}"
    );
}
