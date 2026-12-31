//! Weeds in a road's cracks (a TerrainPath's `Weeds`, 0 to 1): grass,
//! small dandelions, plantain and clover come up where the gutter meets
//! the curb's face and where the asphalt meets the gutter, in the joint
//! between the curb and the sidewalk, across the sidewalk's slab joints
//! and along its back edge; on a road without curbs, along the paving's
//! edge. Mostly runs of meadow grass end to end along the crack
//! ([`edge_weeds::JOINT_GRASS`], as photos of weedy joints show them),
//! with edge weeds' own rosettes and tufts between ([`edge_weeds::WEEDS`]),
//! smaller (a crack holds little soil), never the tall sow thistle in a
//! narrow joint.
//!
//! [`spots`] says where along the road, from its settings and the
//! stretches its curbs and sidewalks are laid over; [`Tops`] finds the
//! height of what's laid there (the pieces as made, bent to the roads
//! they meet and crowned), so a weed stands on the gutter, slab or edge
//! as it is, and one where nothing is laid (a junction's mouth, a curb
//! ramp) is left out.
//!
//! Deterministic: the same road always grows the same weeds.

use glam::{DVec3, Vec2, Vec3};

use crate::edge_weeds::{self, JOINT_GRASS, Placed, WEEDS, Weed};
use crate::paths::{CURB_WIDTH, GUTTER, PathSettings, SURFACE_RISE, Surface};
use crate::rng::Rng;
use crate::streetscape::{self, JOINT_SPACING};

/// What a road's weeds are made as: MeshParts of this name.
pub const PIECE: &str = "Weed";

/// The most weeds one road grows.
pub const MOST: usize = 6000;

/// A line along the road weeds come up in: how far right of the road's
/// line it is (units, the right side; the left is the same mirrored), how
/// far apart spots along it are (or a run of grass's length), the share of
/// spots that have a weed there, and the scales its rosettes come in.
#[derive(Clone, Copy, Debug)]
struct Crack {
    x: f64,
    spacing: f64,
    share: f32,
    scale: (f32, f32),
    /// Which weeds grow there: a share for each of [`KINDS`].
    kinds: [f32; KIND_COUNT],
    /// On the sidewalk (laid where its slabs are), not the curb.
    walk: bool,
}

/// The weeds a road grows: the edge weeds ([`WEEDS`]), then runs of
/// grass along a crack ([`JOINT_GRASS`]).
pub const KINDS: [Weed; KIND_COUNT] = [
    WEEDS[0],
    WEEDS[1],
    WEEDS[2],
    WEEDS[3],
    WEEDS[4],
    JOINT_GRASS,
];
const KIND_COUNT: usize = 6;
/// Which of [`KINDS`] is a run of grass.
const GRASS_RUN: usize = 5;

/// In a narrow crack: mostly runs of grass, the odd tuft and small rosette
/// (shares of [`KINDS`]).
const NARROW: [f32; KIND_COUNT] = [0.12, 0.12, 0.06, 0.08, 0.0, 0.62];
/// Against a face with soil behind it (a sidewalk's back edge): more
/// rosettes, and the odd sow thistle.
const OPEN: [f32; KIND_COUNT] = [0.16, 0.2, 0.14, 0.12, 0.06, 0.32];
/// Along a slab joint: grass, now and then a rosette.
const JOINT: [f32; KIND_COUNT] = [0.0, 0.1, 0.04, 0.06, 0.0, 0.8];

/// The cracks along `path`'s right side.
fn cracks(path: &PathSettings) -> Vec<Crack> {
    let half = f64::from(path.width) / 2.0;
    let mut out = Vec::new();
    let paved = !matches!(
        path.surface,
        Surface::None | Surface::Track | Surface::Planks
    );
    if path.curbs {
        let gutter = f64::from(GUTTER).min(half);
        // Where the gutter meets the curb's face: grit and silt gather
        // there, the commonest line of weeds on a street.
        out.push(Crack {
            x: half - 0.08,
            spacing: 0.38,
            share: 0.85,
            scale: (0.5, 0.95),
            kinds: NARROW,
            walk: false,
        });
        if paved && half - gutter > 0.0 {
            // The seam between the asphalt and the gutter's concrete.
            out.push(Crack {
                x: half - gutter,
                spacing: 0.45,
                share: 0.35,
                scale: (0.45, 0.8),
                kinds: NARROW,
                walk: false,
            });
        }
    } else if paved {
        // A road with no curbs: along its edge, where it breaks up.
        out.push(Crack {
            x: half - 0.1,
            spacing: 0.4,
            share: 0.7,
            scale: (0.55, 1.05),
            kinds: OPEN,
            walk: false,
        });
    }
    if path.sidewalk > 0.0 {
        let from = if path.curbs {
            half + f64::from(CURB_WIDTH)
        } else {
            half
        } + f64::from(path.verge);
        if path.curbs && path.verge <= 0.0 {
            // The joint between the curb's top and the sidewalk.
            out.push(Crack {
                x: from + 0.02,
                spacing: 0.45,
                share: 0.5,
                scale: (0.45, 0.85),
                kinds: NARROW,
                walk: true,
            });
        }
        // Its back edge, against the ground or a wall.
        out.push(Crack {
            x: from + f64::from(path.sidewalk) - 0.06,
            spacing: 0.4,
            share: 0.75,
            scale: (0.55, 1.1),
            kinds: OPEN,
            walk: true,
        });
    }
    out
}

/// Where a weed might stand: its foot from above, the height the road's
/// line has there (the piece it's on is near it), and the weed (one of
/// [`KINDS`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub weed: usize,
    pub foot: Vec2,
    pub near: f32,
    pub yaw: f32,
    pub scale: f32,
}

/// The yaw that turns a model's x (a run of joint grass) along `way`.
fn yaw_along(way: DVec3) -> f32 {
    (-way.z).atan2(way.x) as f32
}

/// The spots along `open` (the road's line, a ring's first point again at
/// its end; `length` its length from above) where `path`'s weeds might
/// stand, on each side (right, then left) only over `curbs[side]` and
/// `walks[side]`, where its curbs and sidewalks are laid. `seed` the
/// road's own.
pub fn spots(
    path: &PathSettings,
    open: &[DVec3],
    length: f64,
    curbs: &[Vec<(f64, f64)>; 2],
    walks: &[Vec<(f64, f64)>; 2],
    seed: u64,
) -> Vec<Spot> {
    let weeds = f64::from(path.weeds);
    if weeds <= 0.0 || open.len() < 2 || length <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let pick = |rng: &mut Rng, kinds: &[f32; KIND_COUNT]| {
        let total: f32 = kinds.iter().sum();
        let mut at = rng.unit() * total;
        for (i, &share) in kinds.iter().enumerate() {
            if at < share {
                return i;
            }
            at -= share;
        }
        0
    };
    // Its foot `x` right of the line `along` it (mirrored on the left),
    // the line's height there and its way.
    let place = |along: f64, x: f64, side: usize| -> (Vec2, f32, DVec3) {
        let (at, way) = streetscape::at_along(open, along);
        let right = streetscape::right_of(way);
        let x = if side == 0 { x } else { -x };
        let p = at + right * x;
        (Vec2::new(p.x as f32, p.z as f32), at.y as f32, way)
    };
    // How far a run of joint grass reaches along its crack at `scale`.
    let grass_long = |scale: f32| f64::from((JOINT_GRASS.max.x - JOINT_GRASS.min.x) * scale);
    // Weeds grow in runs along a crack, as its soil and shelter let them
    // (in photos a weedy joint is an unbroken line of short grass, a clean
    // one bare): a slow noise over the ground says where, and the weedier
    // the road, the more of each crack is in a run. Inside a run they're
    // close, grass end to end with the odd rosette between.
    let bare = 0.92 - 0.62 * weeds as f32;
    for side in 0..2 {
        for (k, crack) in cracks(path).into_iter().enumerate() {
            let runs = if crack.walk {
                &walks[side]
            } else {
                &curbs[side]
            };
            for &(a, b) in runs {
                let mut along = a + crack.spacing * 0.5;
                let mut n = 0u64;
                while along < b {
                    let mut rng = Rng::new(seed, ((side * 16 + k) as u64) << 40 | n);
                    n += 1;
                    let here = along + f64::from(rng.range(-0.3, 0.3)) * crack.spacing;
                    let (foot, near, way) = place(here, crack.x, side);
                    let lump = edge_weeds::clump(Vec3::new(foot.x, 0.0, foot.y), seed as u32);
                    if lump < bare || rng.unit() > crack.share {
                        along += crack.spacing;
                        continue;
                    }
                    let weed = pick(&mut rng, &crack.kinds);
                    let (yaw, scale, long) = if weed == GRASS_RUN {
                        // Down the crack, either way round.
                        let flip = if rng.unit() < 0.5 {
                            0.0
                        } else {
                            std::f32::consts::PI
                        };
                        let scale = rng.range(0.75, 1.15);
                        (
                            yaw_along(way) + flip + rng.range(-0.08, 0.08),
                            scale,
                            grass_long(scale),
                        )
                    } else {
                        let (low, high) = crack.scale;
                        (
                            rng.range(0.0, std::f32::consts::TAU),
                            rng.range(low, high),
                            0.0,
                        )
                    };
                    along += crack.spacing.max(long * 0.8);
                    // A run's ends inside what's laid.
                    if here - long / 2.0 <= a || here + long / 2.0 >= b {
                        continue;
                    }
                    out.push(Spot {
                        weed,
                        foot,
                        near,
                        yaw,
                        scale,
                    });
                    if out.len() >= MOST {
                        return out;
                    }
                }
            }
        }
        // Across the sidewalk at its slab joints (each stretch is poured
        // in whole slabs from its start, as `streetscape::slabs` lays it).
        if path.sidewalk > 0.0 {
            let half = f64::from(path.width) / 2.0;
            let from = if path.curbs {
                half + f64::from(CURB_WIDTH)
            } else {
                half
            } + f64::from(path.verge);
            let wide = f64::from(path.sidewalk);
            for &(a, b) in &walks[side] {
                let count = ((b - a) / JOINT_SPACING).round().max(1.0);
                let pitch = (b - a) / count;
                for j in 1..count as usize {
                    // In the joint, the 0.04 before the next slab.
                    let along = a + j as f64 * pitch - 0.02;
                    let mut rng = Rng::new(seed ^ 0x6a01, ((side as u64) << 40) | j as u64);
                    let (mid, _, _) = place(along, from + wide / 2.0, side);
                    let lump = edge_weeds::clump(Vec3::new(mid.x, 0.0, mid.y), seed as u32);
                    if lump < bare - 0.08 || rng.unit() > 0.3 + 0.6 * weeds as f32 {
                        continue;
                    }
                    // A run along the joint, most often from one of its
                    // ends, where feet don't wear it off; the weedier, the
                    // longer, right across at the most.
                    let long =
                        wide * f64::from(rng.range(0.25, 0.45 + 0.55 * weeds as f32)).min(1.0);
                    let start = match rng.below(3) {
                        0 => 0.0,
                        1 => wide - long,
                        _ => f64::from(rng.unit()) * (wide - long),
                    };
                    let mut t = start;
                    while t < start + long - 0.2 {
                        let weed = pick(&mut rng, &JOINT);
                        let (x, yaw, scale, step) = if weed == GRASS_RUN {
                            let scale = rng.range(0.8, 1.15);
                            let reach = grass_long(scale);
                            // Its middle half a run on, kept off the ends.
                            let middle = (t + reach / 2.0)
                                .clamp(reach / 2.0, (wide - reach / 2.0).max(reach / 2.0));
                            let (_, _, way) = place(along, from, side);
                            let across =
                                streetscape::right_of(way) * if side == 0 { 1.0 } else { -1.0 };
                            let flip = if rng.unit() < 0.5 {
                                0.0
                            } else {
                                std::f32::consts::PI
                            };
                            (
                                middle,
                                yaw_along(across) + flip + rng.range(-0.06, 0.06),
                                scale,
                                reach * 0.85,
                            )
                        } else {
                            let x = (t + 0.15).clamp(0.08, wide - 0.08);
                            (
                                x,
                                rng.range(0.0, std::f32::consts::TAU),
                                rng.range(0.4, 0.8),
                                0.35,
                            )
                        };
                        if reach_past(x, scale, weed, wide) {
                            break;
                        }
                        let slide = f64::from(rng.range(-0.015, 0.015));
                        let (foot, near, _) = place(along + slide, from + x, side);
                        out.push(Spot {
                            weed,
                            foot,
                            near,
                            yaw,
                            scale,
                        });
                        if out.len() >= MOST {
                            return out;
                        }
                        t += step;
                    }
                }
            }
        }
    }
    out
}

/// Whether a run of joint grass with its middle `x` into a sidewalk
/// `wide` across would reach well past either edge.
fn reach_past(x: f64, scale: f32, weed: usize, wide: f64) -> bool {
    if weed != GRASS_RUN {
        return false;
    }
    let half = f64::from((JOINT_GRASS.max.x - JOINT_GRASS.min.x) * scale) / 2.0;
    x - half < -0.1 || x + half > wide + 0.1
}

/// The tops of what a road laid, from above: its pieces' triangles that
/// face up, in 4-unit cells.
#[derive(Default)]
pub struct Tops {
    triangles: Vec<[Vec3; 3]>,
    cells: std::collections::HashMap<(i32, i32), Vec<u32>>,
}

const CELL: f32 = 4.0;

impl Tops {
    /// Adds the triangles of a piece (world positions) that face up.
    pub fn add(&mut self, positions: &[[f32; 3]], indices: &[u32]) {
        for tri in indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(positions[tri[i] as usize]));
            let normal = (b - a).cross(c - a);
            if normal.y <= 0.0 || normal.y * normal.y < 0.25 * normal.length_squared() {
                continue;
            }
            let index = self.triangles.len() as u32;
            self.triangles.push([a, b, c]);
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            for x in (low.x / CELL).floor() as i32..=(high.x / CELL).floor() as i32 {
                for z in (low.z / CELL).floor() as i32..=(high.z / CELL).floor() as i32 {
                    self.cells.entry((x, z)).or_default().push(index);
                }
            }
        }
    }

    /// The height of the top nearest `near` at `foot`, within `reach`.
    pub fn at(&self, foot: Vec2, near: f32, reach: f32) -> Option<f32> {
        let cell = (
            (foot.x / CELL).floor() as i32,
            (foot.y / CELL).floor() as i32,
        );
        let mut best: Option<f32> = None;
        for &i in self.cells.get(&cell)? {
            let [a, b, c] = self.triangles[i as usize];
            let Some(y) = height_in(foot, a, b, c) else {
                continue;
            };
            if (y - near).abs() <= reach
                && best.is_none_or(|best| (y - near).abs() < (best - near).abs())
            {
                best = Some(y);
            }
        }
        best
    }
}

/// The height of triangle `a b c` over `p` (from above), if it's over it.
fn height_in(p: Vec2, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (a2, b2, c2) = (
        Vec2::new(a.x, a.z),
        Vec2::new(b.x, b.z),
        Vec2::new(c.x, c.z),
    );
    let d = (b2 - a2).perp_dot(c2 - a2);
    if d.abs() < 1e-9 {
        return None;
    }
    let u = (p - a2).perp_dot(c2 - a2) / d;
    let v = (b2 - a2).perp_dot(p - a2) / d;
    if u < -1e-4 || v < -1e-4 || u + v > 1.0 + 1e-4 {
        return None;
    }
    Some(a.y + u * (b.y - a.y) + v * (c.y - a.y))
}

/// The weeds at `spots` that stand on `tops` (within a curb's height of
/// the road's line there), each on it.
pub fn stand(spots: &[Spot], tops: &Tops) -> Vec<Placed> {
    // A curb and a sidewalk stand up to about a unit over the road's line.
    let reach = 1.2 + SURFACE_RISE;
    spots
        .iter()
        .filter_map(|spot| {
            let y = tops.at(spot.foot, spot.near + 0.4, reach)?;
            Some(Placed {
                weed: spot.weed,
                // A hair down into the crack, so no gap shows under it.
                foot: Vec3::new(spot.foot.x, y - 0.01, spot.foot.y),
                yaw: spot.yaw,
                scale: spot.scale,
            })
        })
        .collect()
}

/// The properties of the MeshPart that draws `weed` (one of [`KINDS`]).
pub fn part_properties(weed: &Placed) -> Vec<(&'static str, axcenity_core::Value)> {
    use axcenity_core::{Value, Vector3};
    let kind = &KINDS[weed.weed];
    let (p, s) = kind.part_box(weed.foot, weed.yaw, weed.scale);
    vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(kind.model.to_owned())),
        ("Position", Value::Vector3(Vector3::new(p.x, p.y, p.z))),
        ("Size", Value::Vector3(Vector3::new(s.x, s.y, s.z))),
        (
            "Orientation",
            Value::Vector3(Vector3::new(0.0, weed.yaw.to_degrees(), 0.0)),
        ),
        ("CanCollide", Value::Bool(false)),
        // Too small for their shadows to show past their own feet.
        ("CastShadow", Value::Bool(false)),
    ]
}

#[cfg(test)]
#[path = "road_weeds_tests.rs"]
mod tests;
