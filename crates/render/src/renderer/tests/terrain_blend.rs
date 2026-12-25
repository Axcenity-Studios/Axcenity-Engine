//! Terrain blending (`Material::terrain_blend`, renderer/terrain_blend.rs):
//! a block standing in a terrain takes the ground's look where it meets
//! the ground, and keeps its own higher up and without a blend height.

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::*;

/// A chunk's heights, all at one height (`terrain_ground_texel`).
struct Heights(u64, [u8; 16]);

impl TextureSource for Heights {
    fn key(&self) -> u64 {
        self.0
    }
    fn size(&self) -> (u32, u32) {
        (2, 2)
    }
    fn rgba(&self) -> &[u8] {
        &self.1
    }
    fn exact(&self) -> bool {
        true
    }
}

/// A flat red-brown terrain 40 units across at height 0, and a blue block
/// 2 units on a side standing in it with `blend` units of blend, seen from
/// the side, as RGBA8 pixels `size` a side.
fn block_in_ground(renderer: &mut TextureRenderer, size: u32, blend: f32) -> Vec<u8> {
    let layers = Arc::new(crate::TerrainLayers {
        id: 77,
        key: 77,
        layers: vec![crate::TerrainLayer {
            color: [0.6, 0.18, 0.08],
            roughness: 1.0,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 4.0],
        grid_origin: [-20.0, -20.0],
        grid_cell: [40.0, 40.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let texel = crate::terrain_ground_texel(0.0);
    let mut heights = [0; 16];
    for corner in heights.chunks_mut(4) {
        corner.copy_from_slice(&texel);
    }
    let chunk = DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        // `Ground` is 20 units across.
        transform: Mat4::from_scale(Vec3::new(2.0, 1.0, 2.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    Arc::new(Weights(7700, [255, 0, 0, 0])),
                    Arc::new(Weights(7701, [0; 4])),
                ],
                ground: Some(crate::TerrainGround {
                    heights: Arc::new(Heights(7702, heights)),
                    origin: [-20.0, -20.0],
                    cell: [40.0, 40.0],
                }),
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
    };
    let block = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(2.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 1.0, 0.0),
        ),
        material: Material {
            base_color: [0.08, 0.2, 0.75],
            roughness: 1.0,
            terrain_blend: blend,
            ..Material::default()
        },
        casts_shadow: false,
        ..chunk.clone()
    };
    let block = DrawItem {
        shape: Shape::Block,
        ..block
    };
    let mut list = list_of(vec![chunk, block]);
    list.camera.position = Vec3::new(0.0, 1.0, 7.0);
    list.camera.look_at = Vec3::new(0.0, 1.0, 0.0);
    list.ambient.intensity = 0.5;
    // Twice: the heights go up once a frame has planned something that
    // blends into them.
    renderer.render(&list).unwrap();
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    assert_eq!(pixels.len(), (size * size * 4) as usize);
    pixels
}

#[test]
fn a_block_standing_in_a_terrain_takes_its_look_where_it_meets_the_ground() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 96;
    let mut renderer = TextureRenderer::new(&device, &queue, size, size);
    let plain = block_in_ground(&mut renderer, size, 0.0);
    let blended = block_in_ground(&mut renderer, size, 1.0);
    let at = |pixels: &[u8], y: u32| {
        let i = ((y * size + size / 2) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2]].map(f32::from)
    };
    let blue = |rgb: [f32; 3]| rgb[2] > rgb[0] + 10.0;
    // The block's rows down the middle of the plain picture.
    let rows: Vec<u32> = (0..size).filter(|&y| blue(at(&plain, y))).collect();
    let (Some(&top), Some(&bottom)) = (rows.first(), rows.last()) else {
        panic!("the block shows");
    };
    assert!(
        bottom - top > 20,
        "the block is big enough to look at: {top}..{bottom}"
    );
    let foot = bottom - 1;
    let head = top + 2;
    eprintln!(
        "foot: plain {:?} blended {:?}; head: plain {:?} blended {:?}",
        at(&plain, foot),
        at(&blended, foot),
        at(&plain, head),
        at(&blended, head)
    );
    let ground = at(&plain, bottom + 4);
    assert!(
        ground[0] > ground[2] + 10.0,
        "the ground is red-brown: {ground:?}"
    );
    let foot_blended = at(&blended, foot);
    assert!(
        foot_blended[0] > foot_blended[2],
        "at its foot the block takes the ground's look: {foot_blended:?}"
    );
    let (head_plain, head_blended) = (at(&plain, head), at(&blended, head));
    for channel in 0..3 {
        assert!(
            (head_plain[channel] - head_blended[channel]).abs() <= 2.0,
            "higher up it keeps its own: {head_plain:?} {head_blended:?}"
        );
    }
}
