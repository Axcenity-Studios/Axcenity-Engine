//! Edge weeds: the dandelions, plantain, clover, meadow grass and the odd
//! tall sow thistle that come up along the foot of walls, fences, posts and kerbs, in the crack where
//! they meet the ground. This places them: the caller gives the surface
//! they grow along (the same triangles ivy climbs, `ivy::Surface`) and a
//! way to find the ground's height, and gets back where each weed stands.
//!
//! The weeds themselves are the built-in ground plants
//! `assets/plants/{Dandelion,Plantain,CloverPatch,MeadowGrass,SowThistle}.glb`, drawn
//! by `assets/plants/bake.py`.
//!
//! Deterministic: the same amount and seed on the same surface give the
//! same weeds ([`EDGE_WEEDS_VERSION`] changes when the output does).

use glam::{Quat, Vec3};

use crate::ivy::{self, Surface};
use crate::rng::Rng;

/// Bump when the same amount and seed on the same surface would give
/// other weeds.
pub const EDGE_WEEDS_VERSION: u32 = 1;

/// One kind of weed: its model, and the box round it at scale 1, in units,
/// its foot at the origin (the model's own box, so a part sized to it
/// draws the model at its real size).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weed {
    pub name: &'static str,
    pub model: &'static str,
    pub min: Vec3,
    pub max: Vec3,
    /// How likely it is beside the others.
    share: f32,
    /// How far out from the wall its middle stands, as a share of its
    /// half width: a grass tuft in the crack itself, a rosette's leaves
    /// lying up against the wall.
    out: (f32, f32),
}

/// The weeds, most common first.
pub const WEEDS: [Weed; 5] = [
    Weed {
        name: "Meadow grass",
        model: "assets/plants/MeadowGrass.glb",
        min: Vec3::new(-0.255, -0.026, -0.331),
        max: Vec3::new(0.231, 0.503, 0.385),
        share: 0.44,
        out: (0.0, 0.5),
    },
    Weed {
        name: "Dandelion",
        model: "assets/plants/Dandelion.glb",
        min: Vec3::new(-0.494, -0.025, -0.52),
        max: Vec3::new(0.502, 0.75, 0.403),
        share: 0.22,
        out: (0.35, 0.8),
    },
    Weed {
        name: "Plantain",
        model: "assets/plants/Plantain.glb",
        min: Vec3::new(-0.43, -0.045, -0.504),
        max: Vec3::new(0.548, 0.943, 0.525),
        share: 0.16,
        out: (0.4, 0.9),
    },
    Weed {
        name: "Clover",
        model: "assets/plants/CloverPatch.glb",
        min: Vec3::new(-0.355, -0.01, -0.384),
        max: Vec3::new(0.378, 0.243, 0.369),
        share: 0.1,
        out: (0.5, 1.2),
    },
    // The one tall weed: a sow thistle standing up out of the low ones,
    // close in to the wall.
    Weed {
        name: "Sow thistle",
        model: "assets/plants/SowThistle.glb",
        min: Vec3::new(-0.426, -0.013, -0.39),
        max: Vec3::new(0.419, 1.256, 0.549),
        share: 0.08,
        out: (0.25, 0.6),
    },
];

/// A run of meadow grass grown along a crack, 1.4 units long down its x
/// (a road's joints and gutters, `road_weeds`; never picked along a wall).
pub const JOINT_GRASS: Weed = Weed {
    name: "Joint grass",
    model: "assets/plants/JointGrass.glb",
    min: Vec3::new(-0.796, -0.053, -0.4),
    max: Vec3::new(0.789, 0.382, 0.367),
    share: 0.0,
    out: (0.0, 0.0),
};

impl Weed {
    /// The middle of the box round it standing at `foot`, turned by `yaw`
    /// about the up axis, at `scale`, in the world, and the box's size: a
    /// part's Position and Size that draw it there.
    pub fn part_box(&self, foot: Vec3, yaw: f32, scale: f32) -> (Vec3, Vec3) {
        let middle = (self.min + self.max) / 2.0 * scale;
        (
            foot + Quat::from_rotation_y(yaw) * middle,
            (self.max - self.min) * scale,
        )
    }

    /// Half its width across the ground, in units at scale 1.
    fn half_width(&self) -> f32 {
        let size = self.max - self.min;
        size.x.max(size.z) / 2.0
    }
}

/// How weedy the foot is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Amount {
    /// A weed here and there, mostly in the corners.
    Few,
    /// A broken line of weeds along the foot.
    Weedy,
    /// A neglected foot: weeds all along, two or three deep.
    Overgrown,
}

impl Amount {
    pub const ALL: [Amount; 3] = [Amount::Few, Amount::Weedy, Amount::Overgrown];

    /// How far apart the spots along the foot are, in units, how many
    /// weeds stand at each, and how much of the foot is left bare between
    /// clumps (0 none, 1 all).
    fn spacing(self) -> (f32, (usize, usize), f32) {
        match self {
            Amount::Few => (2.0, (1, 1), 0.5),
            Amount::Weedy => (0.9, (1, 2), 0.25),
            Amount::Overgrown => (0.55, (2, 3), 0.05),
        }
    }
}

/// A weed as placed: which one ([`WEEDS`]), where its foot is, its turn
/// about the vertical (radians) and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub weed: usize,
    pub foot: Vec3,
    pub yaw: f32,
    pub scale: f32,
}

impl Placed {
    /// The middle of the box round it, in the world, and the box's size:
    /// a part's Position and Size that draw it there (turned by `yaw`).
    pub fn part_box(&self) -> (Vec3, Vec3) {
        WEEDS[self.weed].part_box(self.foot, self.yaw, self.scale)
    }
}

/// The most weeds one go places.
pub const MOST: usize = 4000;

/// Places weeds along the foot of `surface`'s steep faces (the bottom
/// band, where a wall meets the ground). `ground(x, z)` is the ground's
/// height there if there is ground (a terrain); without it the weeds stand
/// at the bottom of the surface.
pub fn place(
    surface: &Surface,
    amount: Amount,
    seed: u32,
    ground: impl Fn(f32, f32) -> Option<f32>,
) -> Vec<Placed> {
    if surface.is_empty() {
        return Vec::new();
    }
    let (spacing, (fewest, most), bare) = amount.spacing();
    let (low, _) = surface.bounds();
    let spots = ivy::roots(surface, seed, spacing, MOST);
    let total: f32 = WEEDS.iter().map(|w| w.share).sum();
    let mut placed = Vec::new();
    for (k, spot) in spots.iter().enumerate() {
        let out = Vec3::new(spot.normal.x, 0.0, spot.normal.z);
        if out.length_squared() < 0.25 {
            continue;
        }
        let out = out.normalize();
        // Clumps along the foot with bare stretches between: a slow noise
        // of where the spot is.
        if clump(spot.point, seed) < bare {
            continue;
        }
        let mut rng = Rng::new(u64::from(seed), 7919 + k as u64);
        let along = Vec3::Y.cross(out);
        let count = fewest + rng.below(most - fewest + 1);
        for _ in 0..count {
            let mut pick = rng.unit() * total;
            let mut weed = WEEDS.len() - 1;
            for (i, w) in WEEDS.iter().enumerate() {
                if pick < w.share {
                    weed = i;
                    break;
                }
                pick -= w.share;
            }
            let kind = &WEEDS[weed];
            // Young and old: from a small first-year rosette to a big
            // old plant.
            let scale = rng.range(0.55, 1.25);
            let mut reach = kind.half_width() * scale * rng.range(kind.out.0, kind.out.1);
            // A wall the other way (a corner) keeps it from going in.
            let from = Vec3::new(
                spot.point.x,
                low.y.max(spot.point.y - 0.5) + 0.1,
                spot.point.z,
            ) + out * 0.02;
            if let Some(hit) = surface.ray(from, out, reach + 0.05) {
                reach = (hit.distance - 0.05).max(0.0);
            }
            let slide = along * rng.range(-0.5, 0.5) * spacing;
            let mut foot =
                Vec3::new(spot.point.x, 0.0, spot.point.z) + out * (reach + 0.02) + slide;
            let bottom = low.y;
            // Slid into a corner, or off the end of a face another part
            // covers: inside the selection, so left out.
            // (The nearest face alone can be the face of the wall it
            // started from, where two walls meet.)
            let probe = Vec3::new(foot.x, bottom + 0.1, foot.z);
            if surface.inside(probe, 8.0)
                || surface
                    .nearest(probe, 1.0, out)
                    .is_some_and(|hit| (probe - hit.point).dot(hit.normal) < 0.0)
            {
                continue;
            }
            foot.y = ground(foot.x, foot.z)
                .filter(|h| (*h - bottom).abs() < 2.0)
                .unwrap_or(bottom);
            placed.push(Placed {
                weed,
                foot,
                yaw: rng.range(0.0, std::f32::consts::TAU),
                scale,
            });
            if placed.len() >= MOST {
                return placed;
            }
        }
    }
    placed
}

/// A smooth noise from 0 to 1 over the ground, about 4 units across, for
/// clumping.
pub(crate) fn clump(p: Vec3, seed: u32) -> f32 {
    let at = |x: i32, z: i32| {
        let mut rng = Rng::new(
            u64::from(seed) ^ 0x5eed,
            (x as i64 as u64).wrapping_mul(73_856_093) ^ (z as i64 as u64).wrapping_mul(19_349_663),
        );
        rng.unit()
    };
    let (x, z) = (p.x / 4.0, p.z / 4.0);
    let (ix, iz) = (x.floor() as i32, z.floor() as i32);
    let (fx, fz) = (x - x.floor(), z - z.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(fx), s(fz));
    let top = at(ix, iz) * (1.0 - sx) + at(ix + 1, iz) * sx;
    let bottom = at(ix, iz + 1) * (1.0 - sx) + at(ix + 1, iz + 1) * sx;
    top * (1.0 - sz) + bottom * sz
}

#[cfg(test)]
#[path = "edge_weeds_tests.rs"]
mod tests;
