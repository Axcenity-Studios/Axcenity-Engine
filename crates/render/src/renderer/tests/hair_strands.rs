//! Hair strands (`MeshSource::anchors`, hair.wgsl's `strand_spread`,
//! `docs/rendering/hair.md`, "Strands"): a strand far thinner than a pixel
//! is still drawn about a pixel wide, a wide one as wide as it is, and a
//! strand's corners move with their anchors' blend shapes, the same every
//! frame.

use super::card_set::{dark_scene, hair, on_screen};
use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
use crate::{GraphicsSettings, NO_ANCHOR, Skin};

/// The frame size, square.
const SIZE: u32 = 256;

/// A strand corner's tangent `w`, as assets' `groom::strand_code` packs
/// it: `side`, `width` (a share of the model's height) and how far along
/// the strand it is.
fn strand_code(side: f32, width: f32, along: f32) -> f32 {
    side * (2.0 + 2.0 * (width * 1.0e6).round() + along)
}

/// One strand down the middle of the view, 0.8 units long and `width`
/// units wide, as a groom's strands are made: two corners a point, both
/// at the point.
struct Strand {
    width: f32,
    tangents: Vec<[f32; 4]>,
}

impl Strand {
    fn new(width: f32) -> Self {
        let tangents = [(-1.0, 0.0), (1.0, 0.0), (-1.0, 0.99), (1.0, 0.99)]
            .map(|(side, along)| [0.0, -1.0, 0.0, strand_code(side, width, along)])
            .to_vec();
        Self { width, tangents }
    }
}

impl MeshSource for Strand {
    fn key(&self) -> u64 {
        0x57_0000 + (self.width * 1.0e6) as u64
    }
    fn positions(&self) -> &[[f32; 3]] {
        &[
            [0.0, 0.4, 0.0],
            [0.0, 0.4, 0.0],
            [0.0, -0.4, 0.0],
            [0.0, -0.4, 0.0],
        ]
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 4]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[[0.5, 0.5]; 4]
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.tangents
    }
    fn indices(&self) -> &[u32] {
        &[0, 1, 2, 1, 3, 2]
    }
    fn anchors(&self) -> &[u32] {
        &[0, 0, 0, 0]
    }
}

/// How many pixels across the middle row the strand lights.
fn strand_pixels(width: f32) -> usize {
    let Some((device, queue)) = test_device() else {
        return usize::MAX;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        ..msaa_preset(Quality::High)
    });
    let mut item = item(Shape::Mesh(Arc::new(Strand::new(width))), Vec3::ZERO, 1.0);
    item.material = hair([0.6; 3], 0.3, |_| {});
    item.material.emissive = [1.0; 3];
    item.material.alpha_cutoff = 0.5;
    item.material.double_sided = true;
    let list = dark_scene(vec![item], 6.0, 30.0, Vec3::new(0.0, 0.2, 1.0));
    let middle = on_screen(&list, Vec3::ZERO, SIZE);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let row = middle.y as u32;
    (0..SIZE)
        .filter(|&x| {
            let at = ((row * SIZE + x) * 4) as usize;
            u32::from(pixels[at]) + u32::from(pixels[at + 1]) + u32::from(pixels[at + 2]) > 60
        })
        .count()
}

#[test]
fn a_strand_thinner_than_a_pixel_is_still_drawn_about_a_pixel_wide() {
    // A tenth of a millimetre at 6 units: a hundredth of a pixel.
    let drawn = strand_pixels(1.0e-4);
    if drawn == usize::MAX {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    assert!((1..=2).contains(&drawn), "{drawn} pixels across");
}

#[test]
fn a_strand_wider_than_a_pixel_is_drawn_as_wide_as_it_is() {
    // 0.06 units at 6 units with a 30° view 256 pixels high: 4.8 pixels.
    let drawn = strand_pixels(0.06);
    if drawn == usize::MAX {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    }
    assert!((4..=6).contains(&drawn), "{drawn} pixels across");
}

/// Two shell corners with a blend shape, then one strand of two points
/// anchored to them: its root to the first, its tip to the second.
struct AnchoredStrand;

const SHAPE_CORNERS: [u32; 2] = [0, 1];
const SHAPE_MOVES: [[f32; 3]; 2] = [[0.0, 0.5, 0.0], [0.2, 0.0, 0.0]];
const SHAPE_NORMALS: [[f32; 3]; 2] = [[0.0; 3]; 2];
const ANCHORED_REST: [[f32; 3]; 6] = [
    [0.0, 0.4, 0.0],
    [0.0, -0.4, 0.0],
    [0.0, 0.4, 0.0],
    [0.0, 0.4, 0.0],
    [0.0, -0.4, 0.0],
    [0.0, -0.4, 0.0],
];

impl MeshSource for AnchoredStrand {
    fn key(&self) -> u64 {
        0x57_a4c4
    }
    fn positions(&self) -> &[[f32; 3]] {
        &ANCHORED_REST
    }
    fn normals(&self) -> &[[f32; 3]] {
        &[[0.0, 0.0, 1.0]; 6]
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &[
            [1.0, 0.0, 0.0, 1.0],
            [1.0, 0.0, 0.0, 1.0],
            [0.0, -1.0, 0.0, -102.0],
            [0.0, -1.0, 0.0, 102.0],
            [0.0, -1.0, 0.0, -102.9],
            [0.0, -1.0, 0.0, 102.9],
        ]
    }
    fn indices(&self) -> &[u32] {
        &[2, 3, 4, 3, 5, 4]
    }
    fn anchors(&self) -> &[u32] {
        &[NO_ANCHOR, NO_ANCHOR, 0, 0, 1, 1]
    }
    fn morph_count(&self) -> usize {
        1
    }
    fn morph(&self, index: usize) -> Option<crate::MorphView<'_>> {
        (index == 0).then_some(crate::MorphView {
            target: 0,
            corners: &SHAPE_CORNERS,
            positions: &SHAPE_MOVES,
            normals: &SHAPE_NORMALS,
        })
    }
}

#[test]
fn a_strands_corners_move_with_their_anchors_blend_shape_every_frame() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    for weight in [1.0, 1.0, 0.5] {
        let mut skin = Skin::default();
        skin.set_morph_weights(&[weight]);
        let skin = Arc::new(skin);
        let mut item = item(
            Shape::Mesh(Arc::new(AnchoredStrand)),
            Vec3::new(0.0, 0.0, -3.0),
            1.0,
        );
        item.material.emissive = [1.0; 3];
        item.skin = Some(skin.clone());
        renderer.render(&list_of(vec![item])).unwrap();
        let posed = renderer
            .scene
            .read_posed(&skin, MeshKey::Custom(0x57_a4c4))
            .expect("the strand is posed");
        for (corner, posed) in posed.iter().enumerate() {
            let anchor = [0, 1, 0, 0, 1, 1][corner];
            let expected =
                Vec3::from(ANCHORED_REST[corner]) + Vec3::from(SHAPE_MOVES[anchor]) * weight;
            assert!(
                posed[0].distance(expected) < 1e-4,
                "weight {weight}, corner {corner}: {} vs {expected}",
                posed[0]
            );
        }
    }
}
