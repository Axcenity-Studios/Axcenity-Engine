//! Boats' wakes (`docs/architecture/water.md`): something long through
//! the water's surface (a ferry's hull; at least [`BOAT_LENGTH`] along the
//! water) leaves a trail of where its bow went, which the water's shader
//! draws as its bow wave, the V of waves behind it, the white band its
//! propellers leave and the water stirred round its stern while it speeds
//! up or slows down (`render::WaterWake`, water.wgsl's `water_wakes`).
//! Seen from how parts move, like the splashes and rings beside it
//! (`splashes.rs`, which hands each part through the surface here), on
//! each device that draws. Cosmetic only.

use axcenity_core::{InstanceId, Vector3};
use axcenity_render::glam::{Mat3, Vec2, Vec3};
use axcenity_render::{WATER_WAKE_LIFE, WakePoint, WaterWake};
use rustc_hash::FxHashMap;

/// Shorter than this along the water (units; 4 m), a part through the
/// surface only sends rings, like a wading leg.
pub(crate) const BOAT_LENGTH: f32 = 12.0;
/// The most trail points kept for each boat.
const MOST_POINTS: usize = 64;
/// A trail point each time the bow has gone this share of the beam, or a
/// quarter of its length (so 64 reach 16 lengths back), whichever is more
/// (at least [`POINT_STEP`] units).
const POINT_SPACING: f32 = 0.6;
const POINT_LENGTHS: f32 = 0.25;
const POINT_STEP: f32 = 6.0;
/// Speeding up or slowing down by this much (units a second, each second)
/// stirs the water behind it fully (a ferry's 0.12 m/s² is about 0.34).
const FULL_CHURN: f32 = 0.3;
/// Slower than this (units a second; 1.4 m/s) a boat's change of speed
/// churns the water fully, and from twice it not at all.
const CHURN_SLOW: f32 = 4.0;
/// How quickly the churn follows (seconds).
const CHURN_EASE: f32 = 1.5;
/// Not seen moving for this long, a boat stands still.
const STILL_AFTER: f64 = 0.25;

/// A boat followed: where it was last seen, how it lies, and its trail.
#[derive(Clone, Debug)]
struct Boat {
    center: Vec3,
    surface: f32,
    /// Its length's way along the water (either end), its length and
    /// beam.
    axis: Vec2,
    length: f32,
    beam: f32,
    /// The way it goes along its axis.
    heading: Vec2,
    speed: f32,
    churn: f32,
    seen: f64,
    /// Where its bow went, oldest first: where, when and how fast.
    trail: Vec<(Vec3, f64, f32)>,
}

impl Boat {
    fn bow(&self) -> Vec3 {
        let flat = self.heading * self.length * 0.5;
        Vec3::new(self.center.x + flat.x, self.surface, self.center.z + flat.y)
    }
}

/// How a part lies along the water: its long way (flat, a unit long), its
/// length and its width that way.
pub(crate) fn footprint(size: Vector3, rotation: Mat3) -> (Vec2, f32, f32) {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    let x = flat(rotation.x_axis);
    let z = flat(rotation.z_axis);
    let (along_x, along_z) = (size.x.abs() * x.length(), size.z.abs() * z.length());
    if along_x >= along_z {
        (x.normalize_or(Vec2::X), along_x, along_z)
    } else {
        (z.normalize_or(Vec2::Y), along_z, along_x)
    }
}

/// Every boat's wake.
#[derive(Debug, Default)]
pub(crate) struct Wakes {
    boats: FxHashMap<InstanceId, Boat>,
}

impl Wakes {
    pub(crate) fn clear(&mut self) {
        self.boats.clear();
    }

    pub(crate) fn count(&self) -> usize {
        self.boats.len()
    }

    /// Whether a part that size, turned so, is long enough along the water
    /// to be a boat
    /// (followed here, not sent rings), lying upright.
    pub(crate) fn is_boat(size: Vector3, rotation: Mat3) -> bool {
        // Upright: a ramp swinging down into the water isn't one.
        rotation.y_axis.y > 0.9 && footprint(size, rotation).1 >= BOAT_LENGTH
    }

    /// The part `id`, a boat through the surface at `surface`, seen at
    /// `center` lying `rotation` at `clock`.
    pub(crate) fn saw(
        &mut self,
        id: InstanceId,
        center: Vector3,
        size: Vector3,
        rotation: Mat3,
        surface: f32,
        clock: f64,
    ) {
        let (axis, length, beam) = footprint(size, rotation);
        let center = Vec3::new(center.x, center.y, center.z);
        let boat = self.boats.entry(id).or_insert_with(|| Boat {
            center,
            surface,
            axis,
            length,
            beam,
            heading: axis,
            speed: 0.0,
            churn: 0.0,
            seen: clock,
            trail: Vec::new(),
        });
        let elapsed = (clock - boat.seen) as f32;
        if elapsed > 0.0 {
            let moved = Vec2::new(center.x - boat.center.x, center.z - boat.center.z);
            let speed = moved.length() / elapsed;
            // Along its length, the end it goes toward is its bow.
            if speed > 0.5 {
                let along = moved.dot(axis);
                if along.abs() > 1e-4 {
                    boat.heading = axis * along.signum();
                }
            } else if boat.heading.dot(axis) < 0.0 {
                boat.heading = -axis;
            } else {
                boat.heading = axis;
            }
            let speeding = (speed - boat.speed).abs() / elapsed;
            // Hardest near a standstill: setting off from a slip or
            // coming in to one. At speed its wash is the white band.
            let slow = 1.0 - ((speed - CHURN_SLOW) / CHURN_SLOW).clamp(0.0, 1.0);
            let stir = (speeding / FULL_CHURN).min(1.0) * slow;
            let ease = 1.0 - (-elapsed / CHURN_EASE).exp();
            boat.churn += (stir - boat.churn) * ease;
            // Speed eases too: one frame's step is noisy.
            boat.speed += (speed - boat.speed) * (1.0 - (-elapsed / 0.3).exp());
        }
        boat.center = center;
        boat.surface = surface;
        boat.axis = axis;
        boat.length = length;
        boat.beam = beam;
        boat.seen = clock;
        let bow = boat.bow();
        let step = (beam * POINT_SPACING).max(length * POINT_LENGTHS).max(POINT_STEP);
        let far_enough = boat
            .trail
            .last()
            .is_none_or(|(last, ..)| Vec2::new(bow.x - last.x, bow.z - last.z).length() >= step);
        if far_enough {
            boat.trail.push((bow, clock, boat.speed));
            if boat.trail.len() > MOST_POINTS {
                boat.trail.remove(0);
            }
        }
    }

    /// Ages the trails to `clock`: a boat not seen moving stands still,
    /// and its stirring settles; one gone and its trail faded is forgotten.
    pub(crate) fn age(&mut self, clock: f64, seconds: f32) {
        let life = f64::from(WATER_WAKE_LIFE);
        self.boats.retain(|_, boat| {
            boat.trail.retain(|(_, born, _)| clock - born < life);
            if clock - boat.seen > STILL_AFTER {
                boat.speed = 0.0;
                boat.churn *= (-seconds / CHURN_EASE).exp();
            }
            clock - boat.seen < life || !boat.trail.is_empty()
        });
    }

    /// Every boat's wake now, for the water's shader.
    pub(crate) fn wakes(&self, clock: f64) -> impl Iterator<Item = WaterWake> + '_ {
        self.boats.values().map(move |boat| WaterWake {
            bow: boat.bow(),
            heading: boat.heading.to_array(),
            length: boat.length,
            beam: boat.beam,
            speed: boat.speed,
            churn: boat.churn,
            trail: boat
                .trail
                .iter()
                .rev()
                .map(|&(at, born, speed)| WakePoint {
                    at,
                    age: (clock - born) as f32,
                    speed,
                })
                .collect(),
        })
    }
}
