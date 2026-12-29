//! Parallax occlusion mapping on terrain layers (`TerrainLayer::
//! parallax_depth`) and on items' materials (`TextureMaps::height` and
//! `parallax_depth`): a height map is drawn as depth, so seen low across
//! the ground the raised bands hide the grooves behind them, and a depth
//! of 0 draws the surface exactly as before.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;

/// A 64-pixel texture of bands across its height, 8 pixels each (a unit
/// on a layer tiled every 8): `high`
/// on the even ones, `low` on the odd.
struct Bands(u64, Vec<u8>);

impl Bands {
    fn new(key: u64, high: [u8; 4], low: [u8; 4]) -> Self {
        let rgba = (0..64u32)
            .flat_map(|y| (0..64).map(move |_| y))
            .flat_map(|y| if (y / 8) % 2 == 0 { high } else { low })
            .collect();
        Bands(key, rgba)
    }
}

impl TextureSource for Bands {
    fn key(&self) -> u64 {
        self.0
    }
    fn size(&self) -> (u32, u32) {
        (64, 64)
    }
    fn rgba(&self) -> &[u8] {
        &self.1
    }
}

/// A frame of ground laid with white bands standing over red grooves (by
/// its height map, when `height` is set), `parallax_depth` units deep,
/// seen low across it from a few units away.
fn banded_ground(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    key: u64,
    height: bool,
    parallax_depth: f32,
) -> Vec<u8> {
    let white = [235, 235, 235, 255];
    let red = [200, 20, 20, 255];
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers: vec![crate::TerrainLayer {
            base_color_texture: Some(Arc::new(Bands::new(key + 1, white, red))),
            height: height.then(|| crate::ChannelMap {
                texture: Arc::new(Bands::new(key + 2, [255; 4], [0, 0, 0, 255])),
                channel: crate::Channel::Red,
                invert: false,
            }),
            roughness: 1.0,
            tile_size: 8.0,
            parallax_depth,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-10.0, -10.0],
        grid_cell: [20.0, 20.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::IDENTITY,
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(key + 3, [255, 0, 0, 0])),
                    Arc::new(Weights(key + 4, [0; 4])),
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
    // A metre up, looking along the ground at a low angle.
    list.camera.position = Vec3::new(0.0, 1.0, 2.0);
    list.camera.look_at = Vec3::new(0.0, 0.0, -2.0);
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.8;
    let mut renderer = TextureRenderer::new(device, queue, 96, 96);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// How many pixels of `pixels` are mostly red (the grooves).
fn red_pixels(pixels: &[u8]) -> usize {
    pixels
        .chunks_exact(4)
        .filter(|p| p[0] > 60 && u16::from(p[0]) > 3 * u16::from(p[1]))
        .count()
}

#[test]
fn a_terrain_layers_height_map_is_drawn_as_depth_and_none_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let flat = banded_ground(gpu, 5100, false, 0.0);
    let no_depth = banded_ground(gpu, 5110, true, 0.0);
    let deep = banded_ground(gpu, 5120, true, 0.2);
    assert!(flat == no_depth, "a depth of 0 draws the layer as before");
    let flat_red = red_pixels(&flat);
    assert!(flat_red > 1000, "the grooves show: {flat_red}");

    // Grooves a unit wide and a fifth deep, seen 10° to 30° above the
    // ground: the band beyond each shows its wall over the groove's far
    // part.
    let deep_red = red_pixels(&deep);
    assert!(
        deep_red * 10 < flat_red * 8,
        "seen low across it, the raised bands hide the grooves behind them: {deep_red} of \
         {flat_red} red pixels"
    );
    assert!(deep_red > flat_red / 5, "{deep_red} vs {flat_red}");
}

/// As `banded_ground`, but a plain item's material carries the bands: its
/// texture tiles every 8 units (the test ground's coordinates run 0 to 1
/// over 20 units).
fn banded_item(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    key: u64,
    height: bool,
    parallax_depth: f32,
) -> Vec<u8> {
    let white = [235, 235, 235, 255];
    let red = [200, 20, 20, 255];
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::IDENTITY,
        material: Material {
            base_color: [1.0; 3],
            base_color_texture: Some(Arc::new(Bands::new(key + 1, white, red))),
            roughness: 1.0,
            maps: crate::TextureMaps {
                height: height.then(|| crate::ChannelMap {
                    texture: Arc::new(Bands::new(key + 2, [255; 4], [0, 0, 0, 255])),
                    channel: crate::Channel::Red,
                    invert: false,
                }),
                parallax_depth,
                ..crate::TextureMaps::default()
            },
            uv_scale: [2.5, 2.5],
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
    list.camera.position = Vec3::new(0.0, 1.0, 2.0);
    list.camera.look_at = Vec3::new(0.0, 0.0, -2.0);
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.8;
    let mut renderer = TextureRenderer::new(device, queue, 96, 96);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

#[test]
fn an_items_height_map_is_drawn_as_depth_and_none_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let flat = banded_item(gpu, 5200, false, 0.0);
    let no_depth = banded_item(gpu, 5210, true, 0.0);
    let deep = banded_item(gpu, 5220, true, 0.2);
    assert!(
        flat == no_depth,
        "a depth of 0 draws the material as before"
    );
    let flat_red = red_pixels(&flat);
    assert!(flat_red > 1000, "the grooves show: {flat_red}");
    let deep_red = red_pixels(&deep);
    assert!(
        deep_red * 10 < flat_red * 8,
        "seen low across it, the raised bands hide the grooves behind them: {deep_red} of \
         {flat_red} red pixels"
    );
    assert!(deep_red > flat_red / 5, "{deep_red} vs {flat_red}");
}
