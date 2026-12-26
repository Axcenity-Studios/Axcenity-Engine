//! Rock pieces for a shaped cliff (`coast::Shore::Cliff`): where to stand
//! rocks along its top edge, leaning out over the water, and against its
//! face, standing up it. A heightfield has one height a point, so its
//! top edge is only as sharp as its sample grid (and the blend that keeps
//! that edge from drawing as a row of teeth) and it can't overhang; rock
//! models standing on and against it break the edge up and hang out over
//! the face. Which models they are is the caller's (the editor stands the
//! debris generator's rocks, `procedural::debris`, there).

use glam::{Vec2, Vec3};

use crate::Placement;
use crate::coast::{Coast, CoastPlan, Shore};
use crate::river::speckle;
use axcenity_core::TerrainData;

/// About how far apart rocks stand along a cliff's top edge, in units.
pub const CREST_EVERY: f32 = 4.5;
/// About how far apart rocks stand against a cliff's face.
pub const FACE_EVERY: f32 = 6.0;
/// The least a cliff stands over the water where rocks go on it: its ends
/// come down to the water, and a rock there would stand on the beach.
pub const LEAST_RISE: f32 = 4.0;
/// How far a rock on the top edge leans out over the face, in degrees:
/// from the least to the most.
pub const CREST_LEAN: [f32; 2] = [4.0, 14.0];
/// How much of a rock on a top edge's height is sunk into the land (less
/// stood it on the edge like a stone put there).
pub const CREST_SUNK: f32 = 0.6;
/// The share of rocks on a top edge that stand well out past it, leaning
/// 16 to 26 degrees, hanging over the face.
pub const OVERHANG_SHARE: f32 = 0.3;
/// A face ends, going up it, where it gets gentler than this (rise over
/// run): its top edge.
const EDGE_SLOPE: f32 = 0.7;

/// Where on a cliff a rock stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RockPlace {
    /// On its top edge, leaning out over the face.
    Crest,
    /// Against its face, standing up it like a rib.
    Face,
}

/// A rock to stand on a shaped cliff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoastRock {
    pub place: RockPlace,
    /// The middle of its box (world), as leaned.
    pub middle: Vec3,
    /// Flat, toward the water (unit, world X and Z).
    pub facing: Vec2,
    /// How far it leans out toward the water, in degrees (under 0 back
    /// into the cliff).
    pub lean: f32,
    /// Its box: across (along the cliff), up and deep (toward the water).
    pub size: Vec3,
    /// Which piece to stand there (any number: the caller takes it modulo
    /// how many it has).
    pub pick: u32,
}

impl CoastRock {
    /// Its Orientation, in degrees (about Y, then X, then Z, as parts
    /// are): its -Z toward the water and its top leaned out that way.
    pub fn orientation(&self) -> Vec3 {
        let yaw = (-self.facing.x).atan2(-self.facing.y).to_degrees();
        Vec3::new(-self.lean, yaw, 0.0)
    }

    /// Its up (its box's Y), leaned out.
    pub fn up(&self) -> Vec3 {
        let lean = self.lean.to_radians();
        Vec3::new(0.0, lean.cos(), 0.0) + Vec3::new(self.facing.x, 0.0, self.facing.y) * lean.sin()
    }
}

/// A number from 0 to 1 for `n` and `seed`, the same every run.
fn hash(n: f32, seed: f32) -> f32 {
    let h = (n * 12.9898 + seed * 78.233).sin() * 43_758.547;
    h - h.floor()
}

fn lerp(range: [f32; 2], t: f32) -> f32 {
    range[0] + (range[1] - range[0]) * t
}

/// Where on `curve` (its points `alongs` from its start) `along` is, and
/// the way it runs there.
fn point_at(curve: &[Vec2], alongs: &[f32], along: f32) -> (Vec2, Vec2) {
    let i = alongs
        .partition_point(|&a| a <= along)
        .clamp(1, curve.len() - 1);
    let (a, b) = (curve[i - 1], curve[i]);
    let span = (alongs[i] - alongs[i - 1]).max(1e-6);
    let t = ((along - alongs[i - 1]) / span).clamp(0.0, 1.0);
    (a + (b - a) * t, (b - a).normalize_or_zero())
}

/// The rocks to stand on the cliff `coast` shaped as `planned` into
/// `data` (as shaped): in groups along its top edge (where its face, up
/// from its steepest, gets gentler than 1 in 0.7), nearly half sunk into
/// the land, their fronts a little out past the edge and leaning out (some
/// well out, hanging over the face), and fewer against its face, standing
/// up it, both sized by how high the cliff stands there. None for a beach or a quay, or where the cliff stands under
/// [`LEAST_RISE`] over the water. The same every time for the same cliff.
pub fn cliff_rocks(
    data: &TerrainData,
    placement: &Placement,
    coast: &Coast,
    planned: &CoastPlan,
) -> Vec<CoastRock> {
    let curve = &planned.curve;
    if coast.shore != Shore::Cliff || curve.len() < 2 {
        return Vec::new();
    }
    let mut alongs = vec![0.0];
    for pair in curve.windows(2) {
        alongs.push(alongs.last().unwrap() + pair[0].distance(pair[1]));
    }
    let length = *alongs.last().unwrap();
    let to_land = if planned.water_left { -1.0 } else { 1.0 };
    let (inland, out) = coast.band();
    let mut rocks = Vec::new();
    for (place, every, seed) in [
        (RockPlace::Crest, CREST_EVERY, 3.7),
        (RockPlace::Face, FACE_EVERY, 8.1),
    ] {
        let count = (length / every).floor() as i32;
        for k in 0..count {
            let n = k as f32;
            let along = (n + 0.5 + 0.7 * (hash(n, seed) - 0.5)) * every;
            // In groups, with bare stretches between.
            let gather = speckle(Vec2::new(along, seed * 11.0), 23.0);
            let keep = match place {
                RockPlace::Crest => 0.18,
                RockPlace::Face => 0.3,
            };
            if gather < keep || along < 2.0 || along > length - 2.0 {
                continue;
            }
            let (at, runs) = point_at(curve, &alongs, along);
            let landward = runs.perp() * to_land;
            let ground = |s: f32| {
                let p = at + landward * s;
                placement.ground_y(data, p.x, p.y)
            };
            // Across its band, from out in the water (a cliff's face is
            // built out past its line) to its inland end.
            let profile: Vec<(f32, f32)> = (-(out * 2.0) as i32 - 4..=(inland * 2.0) as i32)
                .filter_map(|i| {
                    let s = i as f32 * 0.5;
                    ground(s).map(|y| (s, y))
                })
                .collect();
            // Its face: the steepest rise across it, then on up while it
            // stays steep, to its top edge (not a hill further inland).
            let slopes: Vec<f32> = profile
                .windows(2)
                .map(|p| (p[1].1 - p[0].1) / (p[1].0 - p[0].0))
                .collect();
            let Some((steepest, &most)) =
                slopes.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))
            else {
                continue;
            };
            if most < 1.0 {
                continue;
            }
            let last = (steepest..slopes.len())
                .take_while(|&i| slopes[i] > EDGE_SLOPE)
                .last()
                .unwrap_or(steepest);
            let (edge, top) = profile[last + 1];
            let rise = top - coast.water;
            if rise < LEAST_RISE {
                continue;
            }
            let r = |salt: f32| hash(n + salt, seed);
            let facing = -landward;
            let rock = match place {
                RockPlace::Crest => {
                    let high = (rise * lerp([0.12, 0.22], r(0.1))).clamp(1.5, 6.0);
                    let size = Vec3::new(
                        high * lerp([1.4, 2.2], r(0.2)),
                        high,
                        high * lerp([0.7, 1.0], r(0.3)),
                    );
                    // Its front a little out past the edge (some well out,
                    // hanging over), most of it sunk in the land, so
                    // its top stands up over the edge as a broken skyline.
                    let hangs = r(0.4) < OVERHANG_SHARE;
                    let (out, lean) = if hangs {
                        (0.4, lerp([16.0, 26.0], r(0.5)))
                    } else {
                        (0.15, lerp(CREST_LEAN, r(0.5)))
                    };
                    let back = edge + size.z * (0.5 - out);
                    let foot = at + landward * back;
                    let mut rock = CoastRock {
                        place,
                        middle: Vec3::ZERO,
                        facing,
                        lean,
                        size,
                        pick: (r(0.6) * 1000.0) as u32,
                    };
                    // Sunk from the lowest ground under it, so no side of it
                    // stands clear of the land.
                    let low = [-0.5, 0.0, 0.5]
                        .iter()
                        .filter_map(|&k| ground(back + k * size.z))
                        .fold(top, f32::min);
                    let sunk = Vec3::new(foot.x, low - high * CREST_SUNK, foot.y);
                    rock.middle = sunk + rock.up() * (high * 0.5);
                    rock
                }
                RockPlace::Face => {
                    let up = lerp([0.35, 0.7], r(0.1));
                    let y = coast.water + up * rise;
                    // Down the face from its edge to that height.
                    let Some(&(on, _)) = profile[..=last + 1].iter().rev().find(|&&(_, h)| h <= y)
                    else {
                        continue;
                    };
                    let high = (rise * lerp([0.25, 0.45], r(0.2))).clamp(1.5, 12.0);
                    let wide = high * lerp([0.3, 0.5], r(0.3));
                    let size = Vec3::new(wide, high, wide * lerp([0.8, 1.2], r(0.4)));
                    // Nearly half its depth into the face, a rib standing
                    // out of it (further out, it drew as a lump stuck on).
                    let middle = at + landward * (on + size.z * 0.45);
                    CoastRock {
                        place,
                        middle: Vec3::new(middle.x, y, middle.y),
                        facing,
                        lean: lerp([-4.0, 6.0], r(0.5)),
                        size,
                        pick: (r(0.6) * 1000.0) as u32,
                    }
                }
            };
            rocks.push(rock);
        }
    }
    rocks
}

#[cfg(test)]
#[path = "coast_rocks_tests.rs"]
mod tests;
