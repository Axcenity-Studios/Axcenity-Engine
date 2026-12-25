//! The World tab's Terrain and Nature pictures: blocks of ground in the
//! Roads panel's look (grass on soil) with what each button makes on them,
//! mountains, a raised bump under a brush ring, scattered rocks and
//! bushes, a road, a utility pole, a tree.

use super::super::road_pictures::{GRASS, GRASS_DARK, ground, noise, tufts};
use super::parts::{ball, upright};
use super::*;

const ROCK: Color32 = Color32::from_rgb(138, 140, 136);
const SNOW: Color32 = Color32::from_rgb(240, 244, 248);
const BARK: Color32 = Color32::from_rgb(120, 84, 56);
const LEAVES: Color32 = Color32::from_rgb(86, 160, 70);
const LEAVES_LIGHT: Color32 = Color32::from_rgb(120, 190, 88);
const BUSH: Color32 = Color32::from_rgb(74, 138, 60);

/// Half the width of a block of ground.
const HALF: f32 = 3.0;

/// A grid of ground over the block's top, raised by `height` (0 at the
/// edges), each little face coloured by `color` from its height.
fn hills(scene: &mut Scene, height: impl Fn(f32, f32) -> f32, color: impl Fn(f32) -> Color32) {
    let n = 14;
    let at = |i: usize, j: usize| {
        let x = -HALF + 2.0 * HALF * i as f32 / n as f32;
        let z = -HALF + 2.0 * HALF * j as f32 / n as f32;
        Vec3::new(x, height(x, z), z)
    };
    scene.layer = 1.0;
    for i in 0..n {
        for j in 0..n {
            let quad = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let middle = quad.iter().copied().sum::<Vec3>() / 4.0;
            let fill = color(middle.y);
            // Two triangles, as a bent quad isn't flat.
            for tri in [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]] {
                scene.mark(tri.to_vec(), middle - Vec3::Y * 2.0, fill);
            }
        }
    }
}

/// A smooth bump `tall` high and `wide` across round (`x`, `z`), dropping
/// to nothing well inside the block's edge.
fn bump(x: f32, z: f32, (cx, cz): (f32, f32), wide: f32, tall: f32) -> f32 {
    let d = ((x - cx).powi(2) + (z - cz).powi(2)) / (wide * wide);
    tall * (-d * 2.2).exp() * (1.0 - (x.abs().max(z.abs()) / HALF).powi(6)).max(0.0)
}

/// Terrain: green mountains with grey rock and snow on the peak.
pub(super) fn draw_terrain(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    ground(&mut scene, (-HALF, HALF), (-HALF, HALF), 1.6);
    hills(
        &mut scene,
        |x, z| {
            bump(x, z, (-0.6, -0.8), 1.7, 3.6)
                + bump(x, z, (1.3, 0.6), 1.3, 2.1)
                + bump(x, z, (-1.4, 1.4), 1.1, 1.0)
        },
        |y| {
            if y > 2.7 {
                SNOW
            } else if y > 1.6 {
                ROCK
            } else if y > 0.7 {
                GRASS_DARK
            } else {
                GRASS
            }
        },
    );
    scene.paint(painter, rect);
}

/// Brush: a bump being raised under the brush's ring, with an arrow up.
pub(super) fn draw_brush(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    ground(&mut scene, (-HALF, HALF), (-HALF, HALF), 1.2);
    let height = |x: f32, z: f32| bump(x, z, (0.0, 0.0), 1.4, 1.5);
    hills(
        &mut scene,
        height,
        |y| if y > 0.6 { GRASS_DARK } else { GRASS },
    );
    // The ring lies on the ground round the bump.
    scene.layer = 2.0;
    let ring: Vec<Vec3> = (0..=40)
        .map(|k| {
            let t = std::f32::consts::TAU * k as f32 / 40.0;
            let (x, z) = (t.cos() * 2.1, t.sin() * 2.1);
            Vec3::new(x, height(x, z) + 0.05, z)
        })
        .collect();
    bold(&mut scene, ring, WHITE, false);
    bold(
        &mut scene,
        vec![Vec3::new(0.0, 1.8, 0.0), Vec3::new(0.0, 3.6, 0.0)],
        WHITE,
        true,
    );
    scene.paint(painter, rect);
}

/// Scatter: rocks, bushes and grass spread over the ground.
pub(super) fn draw_scatter(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    ground(&mut scene, (-HALF, HALF), (-HALF, HALF), 1.2);
    tufts(&mut scene, (-HALF, HALF), (-HALF, HALF), -10.0, 16);
    scene.layer = 1.0;
    for k in 0..9u32 {
        let x = -2.3 + 4.6 * noise(k * 5 + 11);
        let z = -2.3 + 4.6 * noise(k * 5 + 12);
        if k % 3 == 0 {
            let r = 0.32 + 0.18 * noise(k + 40);
            scene.cuboid(
                Vec3::new(x - r, 0.0, z - r * 0.8),
                Vec3::new(x + r, r * 1.1, z + r * 0.8),
                ROCK,
            );
        } else {
            let r = 0.42 + 0.2 * noise(k + 50);
            ball(&mut scene, Vec3::new(x, r * 0.75, z), r, BUSH);
        }
    }
    scene.paint(painter, rect);
}

/// A broadleaf tree on (`x`, `z`), `size` tall.
pub(super) fn tree(scene: &mut Scene, x: f32, z: f32, size: f32) {
    let layer = scene.layer;
    upright(scene, Vec3::new(x, 0.0, z), 0.13 * size, 0.55 * size, BARK);
    scene.layer = layer + 2.0;
    let crown = Vec3::new(x, 0.72 * size, z);
    ball(scene, crown, 0.36 * size, LEAVES);
    scene.layer = layer + 4.0;
    ball(
        scene,
        crown + Vec3::new(0.12, 0.14, 0.12) * size,
        0.22 * size,
        LEAVES_LIGHT,
    );
    scene.layer = layer;
}

/// Nature: a tree on a patch of grass.
pub(super) fn draw_nature(painter: &Painter, rect: Rect) {
    let mut scene = scene();
    ground(&mut scene, (-HALF, HALF), (-HALF, HALF), 1.0);
    tufts(&mut scene, (-HALF, HALF), (-HALF, HALF), 1.0, 10);
    scene.layer = 1.0;
    tree(&mut scene, 0.0, 0.0, 5.6);
    scene.paint(painter, rect);
}
