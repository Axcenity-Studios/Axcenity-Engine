//! A TerrainLayer's macro variation (realism pass RP4): a big field of one
//! layer drifts in brightness and saturation from place to place, and with
//! none it's one flat tone. And a grassy layer follows the time of year
//! (`DrawList::season`) while soil doesn't.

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
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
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
                ground: None,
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

struct SpottedTile {
    key: u64,
    pixels: Vec<u8>,
}

impl SpottedTile {
    fn new(key: u64) -> Self {
        // High-contrast dot in one corner of the tile so periodic repetition
        // produces identical rows/columns unless anti-tiling breaks the grid.
        let mut pixels = vec![180u8; 32 * 32 * 4];
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) * 4;
                if x < 10 && y < 10 {
                    pixels[i] = 30;
                    pixels[i + 1] = 30;
                    pixels[i + 2] = 30;
                }
                pixels[i + 3] = 255;
            }
        }
        Self { key, pixels }
    }
}

impl crate::TextureSource for SpottedTile {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        (32, 32)
    }
    fn rgba(&self) -> &[u8] {
        &self.pixels
    }
}

#[test]
fn stochastic_anti_tiling_breaks_periodic_grid_repeats() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let render_field = |key: u64, anti_tiling: f32| -> Vec<u8> {
        let layers = Arc::new(crate::TerrainLayers {
            id: key,
            key,
            layers: vec![crate::TerrainLayer {
                color: [1.0; 3],
                base_color_texture: Some(Arc::new(SpottedTile::new(key + 100))),
                tile_size: 4.0,
                roughness: 1.0,
                anti_tiling,
                macro_variation: 0.0,
                shore_wetness: 0.0,
                submerged_color: [1.0; 3],
                ..terrain::tests::layer()
            }],
            view: crate::TerrainView::Shaded,
            height_range: [0.0, 1.0],
            grid_origin: [-200.0, -200.0],
            grid_cell: [400.0, 400.0],
            on_mesh: false,
            aging: Vec::new(),
            shore: None,
        });
        let mut list = list_of(vec![DrawItem {
            lod_bias: 1.0,
            shape: Shape::Mesh(Arc::new(Ground)),
            transform: Mat4::from_scale(Vec3::new(20.0, 1.0, 20.0)),
            material: Material {
                terrain: Some(crate::TerrainSurface {
                    layers,
                    weights: [
                        Arc::new(Weights(key * 2, [255, 0, 0, 0])),
                        Arc::new(Weights(key * 2 + 1, [0; 4])),
                    ],
                    ground: None,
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
        list.camera.position = Vec3::new(0.0, 32.0, 0.0);
        list.camera.look_at = Vec3::new(0.0, 0.0, -0.001);
        list.ambient.intensity = 0.6;
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.render(&list).unwrap();
        renderer.read_pixels()
    };

    let tiled = render_field(901, 0.0);
    let broken = render_field(902, 0.8);
    let diff: u64 = tiled
        .chunks_exact(4)
        .zip(broken.chunks_exact(4))
        .map(|(a, b)| a[0].abs_diff(b[0]) as u64)
        .sum();
    assert!(
        diff > 20_000,
        "stochastic anti-tiling should visibly break up the periodic grid (diff={diff})"
    );
}

/// The middle 32 × 32 pixels' mean linear colour of a 64 × 64 picture of
/// a field of one layer of `color`, seen from straight above at time of
/// year `season`.
fn field_colour(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    key: u64,
    color: [f32; 3],
    season: crate::Season,
) -> Vec3 {
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers: vec![crate::TerrainLayer {
            color,
            roughness: 1.0,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-200.0, -200.0],
        grid_cell: [400.0, 400.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::from_scale(Vec3::new(20.0, 1.0, 20.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(key * 2, [255, 0, 0, 0])),
                    Arc::new(Weights(key * 2 + 1, [0; 4])),
                ],
                ground: None,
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
    list.season = season;
    let size = 64;
    let mut renderer = TextureRenderer::new(device, queue, size, size);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    // The frame is sRGB.
    let linear = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
    let mut sum = Vec3::ZERO;
    for y in 16..48 {
        for x in 16..48 {
            let i = ((y * size + x) * 4) as usize;
            sum += Vec3::new(
                linear(pixels[i]),
                linear(pixels[i + 1]),
                linear(pixels[i + 2]),
            );
        }
    }
    sum / (32.0 * 32.0)
}

/// Paul's showcase review (2026-12-14): the grass's colour didn't change
/// with the seasons. A grassy layer dries toward straw in autumn and comes
/// in lighter in spring; soil keeps its colour all year; high summer
/// changes nothing.
#[test]
fn a_grassy_layer_follows_the_season_and_soil_does_not() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let grass = [0.16, 0.3, 0.08];
    let soil = [0.33, 0.27, 0.19];
    let autumn = crate::Season {
        turned: 1.0,
        bare: 0.7,
        dry: 0.65,
        ..crate::Season::default()
    };
    let spring = crate::Season {
        fresh: 1.0,
        ..crate::Season::default()
    };
    let warmth = |c: Vec3| c.x / c.y.max(1e-4);
    let summer_grass = field_colour(&device, &queue, 51, grass, crate::Season::default());
    let autumn_grass = field_colour(&device, &queue, 52, grass, autumn);
    let spring_grass = field_colour(&device, &queue, 53, grass, spring);
    let summer_soil = field_colour(&device, &queue, 54, soil, crate::Season::default());
    let autumn_soil = field_colour(&device, &queue, 55, soil, autumn);
    eprintln!(
        "grass: summer {summer_grass}, autumn {autumn_grass}, spring {spring_grass}; \
         soil: summer {summer_soil}, autumn {autumn_soil}"
    );
    assert!(
        warmth(autumn_grass) > 1.6 * warmth(summer_grass),
        "autumn's grass {autumn_grass} is straw against summer's {summer_grass}"
    );
    assert!(
        spring_grass.y > summer_grass.y && warmth(spring_grass) > warmth(summer_grass),
        "spring's grass {spring_grass} is lighter and yellower than summer's {summer_grass}"
    );
    assert!(
        (autumn_soil - summer_soil).abs().max_element() < 0.01,
        "soil keeps its colour: {summer_soil} then {autumn_soil}"
    );
}
