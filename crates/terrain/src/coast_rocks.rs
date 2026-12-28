//! Rock blocks for a shaped cliff (`coast::Shore::Cliff`): its face built
//! from tall blocks standing side by side in columns, stepping forward
//! and back, a dark wet band of low blocks along the waterline and rubble
//! at its foot, and the soil laid over the top blocks to a ragged edge. A
//! heightfield has one height a point, so its face is only as sharp as
//! its sample grid (and the blend that keeps its edge from drawing as a
//! row of teeth) and smooth between; blocks give it flat faces, sharp
//! corners and clefts. Which models they are is the caller's (the editor
//! stands the debris generator's Crags, `procedural::debris`, there).

use glam::{Vec2, Vec3};

use crate::Placement;
use crate::coast::{Coast, CoastPlan, Shore};
use axcenity_core::{SampleRect, TerrainData};

/// The least a cliff stands over the water where blocks go on it: its
/// ends come down to the water, and a block there would stand on the
/// beach.
pub const LEAST_RISE: f32 = 4.0;
/// How far landward of a face's steepest point (in half units) its crest
/// is looked for.
const CREST_REACH: usize = 50;
/// The share of columns that are narrow (a slab), not wide.
pub const NARROW_SHARE: f32 = 0.25;
/// How far the soil is laid over a top block's top, in units.
pub const SOIL_OVER: f32 = 0.3;
/// How far under a top block's top the ground is cut in front of the
/// soil's edge, so the rock shows there.
const SOIL_CUT: f32 = 0.6;
/// How far behind and beside the top blocks the laid soil eases back up
/// to the land, in units.
const SOIL_EASE: f32 = 6.0;
/// The slope (rise over run) of the soil eased out from a top block.
const SOIL_SLOPE: f32 = 0.35;
/// The tint over a wet block's colour: the band along the waterline.
pub const WET: [f32; 3] = [0.42, 0.4, 0.39];

/// What part of a cliff a block is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RockPlace {
    /// The top of a column: the soil is laid over it.
    Top,
    /// A block under it, further down the column.
    Lower,
    /// A low, dark block along the waterline, out in front of the face.
    Foot,
    /// A fallen piece at the foot, partly in the water.
    Rubble,
}

/// A rock to stand on a shaped cliff.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoastRock {
    pub place: RockPlace,
    /// The middle of its box (world).
    pub middle: Vec3,
    /// Flat, toward the water (unit, world X and Z).
    pub facing: Vec2,
    /// How far it's turned about its up beyond facing the water, in
    /// degrees (half the blocks are turned right round, 180 more: the same
    /// few shapes look different).
    pub turn: f32,
    /// How far it leans out toward the water, in degrees (under 0 back
    /// into the cliff).
    pub lean: f32,
    /// How far it leans to one side, in degrees.
    pub roll: f32,
    /// Its box: across (along the cliff), up and deep (toward the water).
    pub size: Vec3,
    /// Narrow for its height: a slab (the caller gives it a narrow shape,
    /// not a wide one squeezed).
    pub narrow: bool,
    /// Which piece to stand there (any number: the caller takes it modulo
    /// how many it has).
    pub pick: u32,
    /// A tint over its colour (linear): grey to warm tan, or [`WET`].
    pub tint: [f32; 3],
}

impl CoastRock {
    /// Its Orientation, in degrees (about Y, then X, then Z, as parts
    /// are): its -Z toward the water (before its `turn`), leaned and
    /// rolled.
    pub fn orientation(&self) -> Vec3 {
        let yaw = (-self.facing.x).atan2(-self.facing.y).to_degrees();
        Vec3::new(-self.lean, yaw + self.turn, self.roll)
    }

    /// The top of its box (world Y), ignoring its lean.
    pub fn top(&self) -> f32 {
        self.middle.y + self.size.y * 0.5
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

/// A block's colour: grey to warm tan (`warm`, 0 to 1), lighter or darker
/// (`light`).
fn stone(warm: f32, light: f32) -> [f32; 3] {
    let warm = 0.75 * warm.powf(1.5);
    let k = 0.8 + 0.2 * light;
    let grey = [0.78, 0.78, 0.8];
    let tan = [0.95, 0.8, 0.62];
    std::array::from_fn(|c| (grey[c] + (tan[c] - grey[c]) * warm) * k)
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

/// The blocks to build the face of the cliff `coast` shaped as `planned`
/// into `data` (as shaped) from: columns along it, a quarter narrow,
/// each of one to three tall blocks from just under its top (where its
/// land first comes within a unit of its crest, up from its steepest) down to the
/// water, each stepping forward or back and leaning a little; a low, dark
/// block along the waterline in front of each column, and a piece or two
/// of rubble. All sized by how high the cliff stands there, so a low
/// cove's face gets as many blocks as a high cliff's. None for a beach or
/// a quay, or where the cliff stands under [`LEAST_RISE`] over the water.
/// The same every time for the same cliff.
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
    let water = coast.water;
    let mut rocks = Vec::new();
    let mut along = 1.5;
    let mut k = 0.0;
    while along < length - 1.5 {
        k += 1.0;
        let r = |salt: f32| hash(k + salt, 5.3);
        let (at, runs) = point_at(curve, &alongs, along);
        let landward = runs.perp() * to_land;
        let facing = -landward;
        let ground = |s: f32| {
            let p = at + landward * s;
            placement.ground_y(data, p.x, p.y)
        };
        // Across its band, from out in the water (a cliff's face is built
        // out past its line) to its inland end.
        let profile: Vec<(f32, f32)> = (-(out * 2.0) as i32 - 4..=(inland * 2.0) as i32)
            .filter_map(|i| {
                let s = i as f32 * 0.5;
                ground(s).map(|y| (s, y))
            })
            .collect();
        let slopes: Vec<f32> = profile
            .windows(2)
            .map(|p| (p[1].1 - p[0].1) / (p[1].0 - p[0].0))
            .collect();
        // Its face: the steepest rise above the water (the dug sea floor
        // is steep too), then on up while it stays steep, to its shoulder
        // (not a hill further inland).
        let steepest = (0..slopes.len())
            .filter(|&i| profile[i].1 > water + 2.0)
            .max_by(|&a, &b| slopes[a].total_cmp(&slopes[b]));
        let Some(steepest) = steepest.filter(|&i| slopes[i] >= 1.0) else {
            along += 3.0;
            continue;
        };
        // Its top: where the land first comes within a unit of its crest
        // (the highest ground within `CREST_REACH` landward), past any
        // ledge part way up its face; a top block on a ledge laid the soil
        // over it well under the land behind, a wall no one could walk up.
        let reach = (steepest + CREST_REACH).min(profile.len() - 1);
        let crest = profile[steepest..=reach]
            .iter()
            .map(|&(_, y)| y)
            .fold(f32::MIN, f32::max);
        let last = (steepest..reach)
            .find(|&i| profile[i + 1].1 >= crest - 1.0)
            .unwrap_or(steepest);
        let top = profile[last + 1].1;
        let rise = top - water;
        if rise < LEAST_RISE {
            along += 3.0;
            continue;
        }
        // Where the face stands at height `y`, landward of the line.
        let face_at = |y: f32| {
            profile[..=last + 1]
                .iter()
                .rev()
                .find(|&&(_, h)| h <= y)
                .map_or(0.0, |&(s, _)| s)
        };
        let place_at = |s: f32, y: f32| {
            let p = at + landward * s;
            Vec3::new(p.x, y, p.y)
        };
        let narrow = r(0.15) < NARROW_SHARE;
        let wide = if narrow {
            rise * lerp([0.12, 0.2], r(0.1))
        } else {
            rise * lerp([0.32, 0.55], r(0.1))
        }
        .max(2.0);
        // The waterline's own turn and a little more either way.
        let turn = (r(0.2) - 0.5) * 20.0;
        // Each column out in front of the face by its own amount (never
        // behind it, where the smooth face would show in front of it).
        let step = r(0.3) * rise * 0.12;
        // Never over the land's edge: the soil is laid over it.
        // (All nearly level: the soil laid over them is walked on, and a step
        // of two units between neighbours stopped a character. The edge is
        // ragged where the soil stops, not in the rock's tops.)
        let mut upper = top - (0.6 + r(0.4) * 0.5).min(rise * 0.1);
        let mut tier = 0.0;
        // A narrow one is a single tall slab in front of its neighbours,
        // whose blocks run on behind it.
        let tiers = if narrow { 1.0 } else { 3.0 };
        while upper > water - 1.0 && tier < tiers {
            let rt = |salt: f32| hash(k * 7.0 + tier + salt, 9.1);
            let high = rise
                * if narrow {
                    lerp([0.6, 0.95], rt(0.5))
                } else {
                    lerp([0.5, 1.0], rt(0.5))
                };
            // Its front out past the face at its foot (the face leans
            // back as it rises), deep enough to reach into the face at
            // its top.
            let bottom = upper - high;
            let (near, far) = (face_at(bottom.max(water)), face_at(upper.min(top)));
            let front = near - rise * 0.03 - step - rt(0.7) * rise * 0.05;
            let deep = (far - front + 3.0).max(rise * lerp([0.26, 0.34], rt(0.6)));
            let top_block = tier == 0.0;
            let flip = rt(0.95) < 0.5;
            rocks.push(CoastRock {
                place: if top_block {
                    RockPlace::Top
                } else {
                    RockPlace::Lower
                },
                middle: place_at(front + deep * 0.5, upper - high * 0.5),
                facing,
                turn: turn + if flip { 180.0 } else { 0.0 },
                // Level along its top, so the soil lies over it; the
                // others lean forward or back.
                lean: if top_block {
                    0.0
                } else {
                    (rt(0.8) - 0.5) * 8.0
                },
                roll: (rt(0.85) - 0.5) * if top_block { 5.0 } else { 8.0 },
                size: Vec3::new(
                    if top_block {
                        wide
                    } else {
                        wide * lerp([0.8, 1.1], rt(0.9))
                    },
                    high,
                    deep,
                ),
                narrow: narrow && top_block,
                pick: (rt(1.0) * 1000.0) as u32,
                tint: stone(rt(1.1), rt(1.2)),
            });
            upper -= high - rise * 0.09;
            tier += 1.0;
        }
        // The wet band along the waterline, out in front of the face.
        let rw = |salt: f32| hash(k * 11.0 + salt, 4.4);
        let scale = (rise / 35.0).clamp(0.3, 1.0);
        let foot_high = (rise * lerp([0.12, 0.19], rw(0.1))).clamp(1.5, 6.5);
        let foot_top = water + lerp([1.2, 2.5], rw(0.2)) * scale;
        let foot_front = face_at(water + 1.0) - (2.5 + step.max(0.0) + 2.0 * rw(0.3)) * scale;
        let foot_deep = (rise * 0.23).clamp(3.0, 8.0);
        if !narrow {
            rocks.push(CoastRock {
                place: RockPlace::Foot,
                middle: place_at(foot_front + foot_deep * 0.5, foot_top - foot_high * 0.5),
                facing,
                turn: turn + 90.0 * (rw(0.6) * 4.0).floor(),
                lean: (rw(0.5) - 0.5) * 6.0,
                roll: 0.0,
                size: Vec3::new(wide * 1.5, foot_high, foot_deep),
                narrow: false,
                pick: (rw(0.4) * 1000.0) as u32,
                tint: WET,
            });
        }
        // Rubble in front of it, partly in the water: one, now and then
        // none.
        let rr = |salt: f32| hash(k * 13.0 + salt, 2.7);
        if rr(0.9) >= 0.4 {
            let big = (1.5 + 4.5 * rr(0.1) * rr(0.2)) * scale.max(0.5);
            let s = foot_front - (1.0 + 5.0 * rr(0.4)) * scale;
            let (p, _) = point_at(curve, &alongs, along + (rr(0.3) - 0.5) * wide);
            let p = p + landward * s;
            let y = placement
                .ground_y(data, p.x, p.y)
                .unwrap_or(water - 3.0)
                .max(water - 3.0)
                + big * 0.25;
            rocks.push(CoastRock {
                place: RockPlace::Rubble,
                middle: Vec3::new(p.x, y, p.y),
                facing,
                turn: rr(0.7) * 360.0,
                lean: (rr(0.6) - 0.5) * 30.0,
                roll: (rr(0.8) - 0.5) * 30.0,
                size: Vec3::new(big * 1.2, big * 0.8, big),
                narrow: false,
                pick: (rr(0.5) * 1000.0) as u32,
                tint: if y < water + 2.0 {
                    WET
                } else {
                    stone(rr(1.1), rr(1.2))
                },
            });
        }
        along += wide * if narrow { 0.8 } else { 0.6 };
    }
    rocks
}

/// How far in from a top block's front the soil laid over it stops, at
/// world (`x`, `z`): a ragged line, here at its front, there well back.
fn soil_edge(x: f32, z: f32) -> f32 {
    let t = x + 0.7 * z;
    (1.3 + 1.3 * (t * 0.41).sin() + 0.8 * (t * 1.37 + 0.7).sin()).clamp(0.0, 3.5)
}

/// Lays the soil over `rocks`' top blocks in `data`: over them
/// [`SOIL_OVER`] deep out to a ragged line short of their fronts (only
/// some rock showing), cut [`SOIL_CUT`] under their tops in front of that
/// line, and eased back up to the land behind and beside them. Only
/// lowers the ground, but over a top block (where it lies on it). The
/// samples it changed, or `None`.
pub fn lay_soil(
    data: &mut TerrainData,
    placement: &Placement,
    rocks: &[CoastRock],
) -> Option<SampleRect> {
    let tops: Vec<&CoastRock> = rocks.iter().filter(|r| r.place == RockPlace::Top).collect();
    if tops.is_empty() {
        return None;
    }
    let (size_x, size_z) = data.size();
    let (mut low, mut high) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for rock in &tops {
        let reach = rock.size.x.max(rock.size.z) + SOIL_EASE;
        let at = Vec2::new(rock.middle.x, rock.middle.z);
        low = low.min(placement.to_grid(data, at.x - reach, at.y - reach));
        high = high.max(placement.to_grid(data, at.x + reach, at.y + reach));
    }
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x - 1);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z - 1);
    let (x0, z0) = (clamp_x(low.x.floor()), clamp_z(low.y.floor()));
    let (x1, z1) = (clamp_x(high.x.ceil()), clamp_z(high.y.ceil()));
    if x1 <= x0 || z1 <= z0 {
        return None;
    }
    let heights = data.heights();
    let mut changes = Vec::new();
    for z in z0..=z1 {
        for x in x0..=x1 {
            let world = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let here = placement.world_y(heights[z * size_x + x]);
            let (mut over, mut cut, mut ease, mut fill) =
                (None::<f32>, None::<f32>, None::<f32>, None::<f32>);
            for rock in &tops {
                let d = world - Vec2::new(rock.middle.x, rock.middle.z);
                let across = rock.facing.perp().dot(d).abs();
                let (half_w, half_d) = (rock.size.x * 0.5, rock.size.z * 0.5);
                // From its front (toward the water) back.
                let from_front = half_d - rock.facing.dot(d);
                let rolled = half_w * rock.roll.to_radians().sin().abs();
                let soil = rock.top() + rolled + SOIL_OVER;
                let outside = (across - half_w).max(from_front - 2.0 * half_d);
                if from_front < 0.0 {
                    continue;
                }
                if outside <= 0.0 {
                    if from_front >= soil_edge(world.x, world.y) {
                        over = Some(over.map_or(soil, |o| o.max(soil)));
                    } else {
                        let below = rock.top() - SOIL_CUT;
                        cut = Some(cut.map_or(below, |c| c.min(below)));
                    }
                } else if outside < SOIL_EASE {
                    let up = soil + SOIL_SLOPE * outside;
                    ease = Some(ease.map_or(up, |e| e.min(up)));
                    // Over a lower neighbour's top, sloping down to it: a
                    // step of two units between them stopped a character.
                    let down = soil - SOIL_SLOPE * outside;
                    fill = Some(fill.map_or(down, |f| f.max(down)));
                }
            }
            let new = match (over, cut, ease) {
                (Some(over), ..) => fill.map_or(over, |f| over.max(f)),
                (None, Some(cut), _) => here.min(cut),
                (None, None, Some(ease)) => here.min(ease),
                _ => continue,
            };
            if (new - here).abs() > 1e-4 {
                changes.push((z * size_x + x, placement.height_of(new).clamp(0.0, 1.0)));
            }
        }
    }
    if changes.is_empty() {
        return None;
    }
    let rect = SampleRect::new(x0, z0, x1 + 1, z1 + 1);
    let heights = data.heights_mut_in(rect);
    for (i, height) in changes {
        heights[i] = height;
    }
    Some(rect)
}

#[cfg(test)]
#[path = "coast_rocks_tests.rs"]
mod tests;
