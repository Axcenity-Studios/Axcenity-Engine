//! Far wires (`Material::wire_radius`, shader.wgsl's `wire_spread`): a
//! power line thinner than a pixel broke into dots along its length (Paul's
//! utility poles, 2026-12-24). Marked as a wire, it's drawn a pixel wide
//! and faded by how much of that pixel it covers, so under TAA it stays an
//! unbroken faint line; near, where it's wide enough, it's drawn as it is.

use std::sync::Arc;

use glam::Vec3;

use super::card_set::{dark_scene, evidence, rgb_at, sum};
use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, MotionBlurQuality, Quality};
use crate::{GraphicsSettings, Shading};

/// The frame size, square.
const SIZE: u32 = 128;
/// The lens, degrees high.
const FOV: f32 = 40.0;
/// The wire's radius, in units.
const RADIUS: f32 = 0.01;

/// A straight tube `RADIUS` thick along X, 16 units long, a little
/// tilted so it crosses the rows of pixels, its normals out from its
/// middle as a street kit's wires' are.
struct Tube {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Tube {
    fn new() -> Tube {
        let (sides, steps) = (6u32, 64u32);
        let tilt = 3f32.to_radians();
        let along = Vec3::new(tilt.cos(), tilt.sin(), 0.0);
        let up = Vec3::new(-tilt.sin(), tilt.cos(), 0.0);
        let (mut positions, mut normals, mut uvs, mut indices) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for step in 0..=steps {
            let t = step as f32 / steps as f32;
            let middle = along * (t * 16.0 - 8.0);
            for side in 0..sides {
                let a = std::f32::consts::TAU * side as f32 / sides as f32;
                let out = up * a.cos() + Vec3::Z * a.sin();
                positions.push((middle + out * RADIUS).to_array());
                normals.push(out.to_array());
                uvs.push([t, side as f32 / sides as f32]);
            }
        }
        for step in 0..steps {
            for side in 0..sides {
                let (a, b) = (step * sides + side, step * sides + (side + 1) % sides);
                let (c, d) = (a + sides, b + sides);
                indices.extend([a, b, d, a, d, c]);
            }
        }
        Tube {
            positions,
            normals,
            uvs,
            indices,
        }
    }
}

impl MeshSource for Tube {
    fn key(&self) -> u64 {
        0x31_7e5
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

fn settings(anti_aliasing: AntiAliasing) -> GraphicsSettings {
    GraphicsSettings {
        anti_aliasing: Some(anti_aliasing),
        motion_blur: Some(MotionBlurQuality::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        contact_shadows: Some(false),
        volumetric_fog: Some(false),
        ..msaa_preset(Quality::Low)
    }
}

/// The glowing wire seen from `distance` in the dark, marked as a wire or
/// not.
fn scene(distance: f32, marked: bool) -> DrawList {
    let wire = DrawItem {
        material: Material {
            base_color: [0.0; 3],
            emissive: [1.0; 3],
            wire_radius: if marked { RADIUS } else { 0.0 },
            ..Material::default()
        },
        ..item(Shape::Mesh(Arc::new(Tube::new())), Vec3::ZERO, 1.0)
    };
    dark_scene(vec![wire], distance, FOV, Vec3::new(0.1, 0.2, 1.0))
}

/// Each column's light over the rows the wire crosses, the frames' last 8
/// of 24 averaged (TAA's settled picture). One renderer draws every scene
/// of the test: a software GPU builds a renderer's pipelines for minutes,
/// gigabytes at a time. So each scene starts as a camera cut does
/// (`forget_history`): otherwise TAA settles it from the scene before, and
/// the near plain wire, settling from the far one's dark frame, came out
/// 3% darker than the near marked one, settling from the near plain one's.
fn columns(renderer: &mut TextureRenderer, list: &DrawList, name: &str) -> Vec<f32> {
    renderer.forget_history();
    let mut light = vec![0.0; SIZE as usize];
    for frame in 0..24 {
        renderer.render(list).unwrap();
        if frame < 16 {
            continue;
        }
        let pixels = renderer.read_pixels();
        if frame == 23 {
            evidence(name, &pixels, SIZE, SIZE);
        }
        for (x, column) in light.iter_mut().enumerate() {
            *column += (0..SIZE)
                .map(|y| sum(rgb_at(&pixels, SIZE, x as u32, y)))
                .sum::<f32>()
                / 8.0;
        }
    }
    // The middle of the frame: the tube's ends are past its edges.
    light[16..112].to_vec()
}

/// How many of the columns show the wire at all, and the dimmest lit
/// column's light over the brightest's.
fn unbroken(columns: &[f32]) -> (usize, f32) {
    let brightest = columns.iter().copied().fold(0.0, f32::max);
    let lit = columns.iter().filter(|&&c| c > brightest * 0.05).count();
    let dimmest = columns.iter().copied().fold(f32::MAX, f32::min);
    (lit, dimmest / brightest.max(1e-6))
}

#[test]
fn a_far_wire_marked_as_one_stays_an_unbroken_line_and_a_near_one_is_left_as_it_is() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&settings(AntiAliasing::Taa));
    // About a fifth of a pixel across.
    let far = 18.0;
    let plain = columns(&mut renderer, &scene(far, false), "wire-far-plain");
    let marked = columns(&mut renderer, &scene(far, true), "wire-far-marked");
    eprintln!("plain columns {plain:?}\nmarked columns {marked:?}");
    let (plain_lit, plain_even) = unbroken(&plain);
    let (marked_lit, marked_even) = unbroken(&marked);
    eprintln!("plain: {plain_lit} lit, evenness {plain_even}; marked: {marked_lit}, {marked_even}");
    assert_eq!(
        marked_lit,
        marked.len(),
        "every column shows the marked wire"
    );
    assert!(
        marked_even > 0.3,
        "the marked wire is about as bright all along: {marked_even}"
    );
    assert!(
        marked_even > plain_even,
        "more even than the plain one ({marked_even} against {plain_even})"
    );
    // About two pixels across: wide enough to be drawn as it is, the same
    // marked or not.
    let near = 2.0;
    let near_plain = columns(&mut renderer, &scene(near, false), "wire-near-plain");
    let near_marked = columns(&mut renderer, &scene(near, true), "wire-near-marked");
    let total = |columns: &[f32]| columns.iter().sum::<f32>();
    let (a, b) = (total(&near_plain), total(&near_marked));
    eprintln!("near: plain {a}, marked {b}");
    assert!((a - b).abs() <= a * 0.03, "near, plain {a} and marked {b}");
    // Far, it's fainter: it covers a fifth of its pixel, not all of it.
    assert!(
        total(&marked) < total(&near_marked) * 0.6,
        "far it's fainter than near ({} against {})",
        total(&marked),
        total(&near_marked)
    );
}

#[test]
fn a_wires_radius_rides_in_its_material_binding_with_standard_shading_only() {
    let mut list = scene(10.0, true);
    let wire = list.items.remove(0);
    let maps = maps_uniform_of(&material_key(&wire));
    assert_eq!(maps.levels[1], RADIUS);
    let mut plain = wire.clone();
    plain.material.wire_radius = 0.0;
    assert_eq!(maps_uniform_of(&material_key(&plain)).levels[1], 0.0);
    assert_ne!(material_key(&plain), material_key(&wire));
    let mut toon = wire.clone();
    toon.material.shading = Shading::Toon(Default::default());
    assert_eq!(maps_uniform_of(&material_key(&toon)).levels[1], 0.0);
    // A retroreflective wire keeps its radius beside its sheeting, which
    // has a place of its own (lighting.wgsl's `retroreflection`).
    let mut beaded = wire.clone();
    beaded.material.retroreflection = 0.5;
    let maps = maps_uniform_of(&material_key(&beaded));
    assert_eq!((maps.levels[1], maps.levels[2]), (RADIUS, 0.5));
}
