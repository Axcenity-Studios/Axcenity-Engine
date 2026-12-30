//! Painted parts (`TerrainLayers::on_mesh`, `TerrainLayer::mesh_uv`): a
//! wall drawn by the terrain pipeline with its own look read at its own
//! texture coordinates and a layer painted over half of it, placed in the
//! wall's own space so it turns with the wall.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};

use super::*;

/// A 4 by 4 wall facing +Z in its own space, as two halves: its left
/// half reads weight texel 0 and its right half texel 1, so the line
/// between them is sharp. Its own coordinates (in the tangents) run from
/// 0 at its left and top to 1 at its right and bottom.
struct Wall;

const WALL: [[f32; 2]; 8] = [
    [-2.0, -2.0],
    [0.0, -2.0],
    [0.0, 2.0],
    [-2.0, 2.0],
    [0.0, -2.0],
    [2.0, -2.0],
    [2.0, 2.0],
    [0.0, 2.0],
];

impl MeshSource for Wall {
    fn key(&self) -> u64 {
        7100
    }
    fn positions(&self) -> &[[f32; 3]] {
        static POSITIONS: std::sync::OnceLock<Vec<[f32; 3]>> = std::sync::OnceLock::new();
        POSITIONS.get_or_init(|| WALL.iter().map(|&[x, y]| [x, y, 0.0]).collect())
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 8]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        // The middles of the left and right weight texels.
        &[
            [0.25, 0.5],
            [0.25, 0.5],
            [0.25, 0.5],
            [0.25, 0.5],
            [0.75, 0.5],
            [0.75, 0.5],
            [0.75, 0.5],
            [0.75, 0.5],
        ]
    }
    fn tangents(&self) -> &[[f32; 4]] {
        static TANGENTS: std::sync::OnceLock<Vec<[f32; 4]>> = std::sync::OnceLock::new();
        TANGENTS.get_or_init(|| {
            WALL.iter()
                .map(|&[x, y]| [(x + 2.0) / 4.0, (2.0 - y) / 4.0, 0.0, 1.0])
                .collect()
        })
    }
    fn indices(&self) -> &[u32] {
        &[0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7]
    }
}

/// A texture of `w` by `h` texels from `rgba`.
struct Picture(u64, (u32, u32), Vec<u8>);

impl TextureSource for Picture {
    fn key(&self) -> u64 {
        self.0
    }
    fn size(&self) -> (u32, u32) {
        self.1
    }
    fn rgba(&self) -> &[u8] {
        &self.2
    }
}

/// Stripes across X, a unit each, red then black, on a layer tiled every
/// 2 units: placed by position, they run up the wall.
fn stripes(key: u64) -> Picture {
    let red = [230, 20, 20, 255];
    let black = [10, 10, 10, 255];
    let rgba = (0..16u32)
        .flat_map(|_| (0..16u32).map(|x| if x < 8 { red } else { black }))
        .flatten()
        .collect();
    Picture(key, (16, 16), rgba)
}

/// The wall turned by `turn` about the view's axis, painted with stripes
/// over its right half, seen straight on.
fn painted_wall(gpu: (&wgpu::Device, &wgpu::Queue), key: u64, turn: f32) -> Vec<u8> {
    aged_wall(gpu, key, turn, Vec::new())
}

/// [`painted_wall`] with its layers aged by `aging` (one per layer).
fn aged_wall(
    gpu: (&wgpu::Device, &wgpu::Queue),
    key: u64,
    turn: f32,
    aging: Vec<crate::Aging>,
) -> Vec<u8> {
    // Its own look: blue at the top of its coordinates, white below.
    let own = Picture(key + 1, (1, 2), vec![30, 60, 230, 255, 235, 235, 235, 255]);
    let layers = Arc::new(crate::TerrainLayers {
        id: key,
        key,
        layers: vec![
            crate::TerrainLayer {
                base_color_texture: Some(Arc::new(own)),
                mesh_uv: true,
                ..terrain::tests::layer()
            },
            crate::TerrainLayer {
                base_color_texture: Some(Arc::new(stripes(key + 2))),
                tile_size: 2.0,
                triplanar: true,
                ..terrain::tests::layer()
            },
        ],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [0.0, 0.0],
        grid_cell: [1.0, 1.0],
        on_mesh: true,
        aging,
        shore: None,
    });
    // Left texel the wall's own look, right texel the stripes.
    let low = Picture(key + 3, (2, 1), vec![255, 0, 0, 0, 0, 255, 0, 0]);
    let high = Picture(key + 4, (2, 1), vec![0; 8]);
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Wall)),
        transform: Mat4::from_rotation_translation(
            Quat::from_rotation_z(turn),
            Vec3::new(0.0, 0.0, -4.0),
        ),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [Arc::new(low), Arc::new(high)],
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
    list.sun.intensity = 0.0;
    list.ambient.intensity = 1.0;
    let mut renderer = TextureRenderer::new(gpu.0, gpu.1, 64, 64);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * 64 + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2]]
}

fn is_red(p: [u8; 3]) -> bool {
    p[0] > 60 && u16::from(p[0]) > 3 * u16::from(p[1]) && u16::from(p[0]) > 3 * u16::from(p[2])
}

/// How the colour changes along a line of pixels: the number of times it
/// goes between red and not red.
fn changes(pixels: &[u8], points: impl Iterator<Item = (u32, u32)>) -> usize {
    let reds: Vec<bool> = points.map(|(x, y)| is_red(pixel(pixels, x, y))).collect();
    reds.windows(2).filter(|w| w[0] != w[1]).count()
}

#[test]
fn a_painted_walls_own_look_is_read_at_its_own_coordinates_and_its_layer_turns_with_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let upright = painted_wall(gpu, 7200, 0.0);
    // Its left (own look): blue at the top, white at the bottom, as its
    // coordinates say (placed by position it would be one colour).
    let top_left = pixel(&upright, 22, 22);
    let bottom_left = pixel(&upright, 22, 42);
    assert!(
        top_left[2] > 120 && u16::from(top_left[2]) > 2 * u16::from(top_left[0]),
        "blue at the top left: {top_left:?}"
    );
    assert!(
        bottom_left.iter().all(|&c| c > 150),
        "white at the bottom left: {bottom_left:?}"
    );
    // Its right: the stripes, which run up the wall (they change along X).
    let along = changes(&upright, (34..46).map(|x| (x, 32)));
    let up = changes(&upright, (24..40).map(|y| (40, y)));
    assert!(
        along >= 1 && up == 0,
        "stripes up the wall: {along} across, {up} up"
    );

    // Turned a quarter about the view, the stripes turn with it: they now
    // change going up the picture, and not across it.
    let turned = painted_wall(gpu, 7300, std::f32::consts::FRAC_PI_2);
    let along = changes(&turned, (24..40).map(|x| (x, 24)));
    let up = changes(&turned, (18..30).map(|y| (32, y)));
    assert!(
        up >= 1 && along == 0,
        "turned with the wall: {along} across, {up} up"
    );
}

#[test]
fn a_painted_wall_ages_layer_by_layer() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let new = painted_wall(gpu, 7400, 0.0);
    // Damp and grime all over the painted layer, none on the own look.
    let place = crate::Aging {
        moss: 0.0,
        damp: 0.0,
        rust: 0.0,
        peel: 0.0,
        grime: 0.0,
        ground: Some(-10.0),
        damp_height: 50.0,
        indoors: 0.2,
        seed: 0.0,
        wood_under: false,
        steel_under: false,
        grain: None,
    };
    let aged = aged_wall(
        gpu,
        7500,
        0.0,
        vec![
            place,
            crate::Aging {
                damp: 1.0,
                grime: 1.0,
                ..place
            },
        ],
    );
    let brightness = |pixels: &[u8], x: u32| -> u32 {
        (24..40)
            .map(|y| {
                pixel(pixels, x, y)
                    .iter()
                    .map(|&c| u32::from(c))
                    .sum::<u32>()
            })
            .sum()
    };
    // The painted half is darker; the own look is as it was.
    assert!(
        brightness(&aged, 40) * 10 < brightness(&new, 40) * 9,
        "the aged layer darkens: {} against {}",
        brightness(&aged, 40),
        brightness(&new, 40)
    );
    let (left_aged, left_new) = (brightness(&aged, 22), brightness(&new, 22));
    assert!(
        left_aged.abs_diff(left_new) * 50 < left_new,
        "the own look doesn't age: {left_aged} against {left_new}"
    );
}
