//! Landing from high up (Paul's movement brief, 2026-12-29). A fall from
//! no higher than `HardLandingHeight` lands as always: a character going
//! on runs on, one standing still lands where it is. From higher, it
//! lands hard: for [`HARD_TIME`] it goes at only a share of its speed,
//! slowest for the first [`LOW_TIME`] while it takes the fall in its legs
//! ([`SLOWEST`]), and can't jump until then. With `LandingRoll` on, a hard
//! landing at a run, the keys still pointing the way it goes, rolls
//! instead: for [`ROLL_TIME`] it goes on low (crouched) at the speed it
//! landed, the keys steering it a little as they steer a slide, and comes
//! up running (crouched, if something overhead is in the way).
//!
//! How high it fell is worked out from how fast it was falling when it
//! landed and the gravity it falls by (the Workspace's `Gravity` times
//! `GravityScale`), so the same drop lands the same way whatever the
//! gravity. Neither kind is ever faster than the fall came in, so a
//! server's budget for a running character covers a roll. Off by default
//! (`HardLandingHeight` 0): every landing is as it always was.

use axcenity_core::{InstanceId, World};

use crate::{flag, number, run_slide};

/// Seconds a hard landing slows the character.
pub const HARD_TIME: f32 = 0.45;
/// Seconds of a hard landing it is slowest and can't jump: its legs take
/// the fall.
pub const LOW_TIME: f32 = 0.2;
/// The share of its speed a hard landing leaves it, at its slowest.
pub const SLOWEST: f32 = 0.2;
/// Seconds a roll lasts, from landing to running on.
pub const ROLL_TIME: f32 = 0.7;
/// How much of the landing's way across the ground the keys must point
/// for it to roll (the cosine between them).
const TOWARD: f32 = 0.7;

/// A landing from high up being taken: a roll or a hard landing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recovery {
    /// It rolls (`LandingRoll`), rather than landing hard.
    pub roll: bool,
    /// Seconds since it landed.
    pub time: f32,
    /// A roll's velocity across the ground (x, z), units a second.
    pub velocity: [f32; 2],
}

impl Recovery {
    /// Seconds the whole of it lasts.
    pub fn seconds(&self) -> f32 {
        if self.roll { ROLL_TIME } else { HARD_TIME }
    }

    /// How far through it is, 0 to 1.
    pub fn phase(&self) -> f32 {
        (self.time / self.seconds()).clamp(0.0, 1.0)
    }

    /// The share of its speed it may go at (a hard landing's; a roll goes
    /// at its own velocity).
    pub fn speed_scale(&self) -> f32 {
        if self.roll {
            return 1.0;
        }
        let up = ((self.time - LOW_TIME) / (HARD_TIME - LOW_TIME)).clamp(0.0, 1.0);
        let eased = up * up * (3.0 - 2.0 * up);
        SLOWEST + (1.0 - SLOWEST) * eased
    }

    /// Whether Jump may jump yet: not in a roll, nor while the legs take a
    /// hard landing.
    pub fn may_jump(&self) -> bool {
        !self.roll && self.time >= LOW_TIME
    }

    /// For the prediction state: roll (1 or 0), time, velocity.
    pub fn to_array(&self) -> [f32; 4] {
        [
            f32::from(u8::from(self.roll)),
            self.time,
            self.velocity[0],
            self.velocity[1],
        ]
    }

    pub fn from_array(values: [f32; 4]) -> Self {
        Self {
            roll: values[0] > 0.5,
            time: values[1],
            velocity: [values[2], values[3]],
        }
    }

    /// Every number finite and the time inside its course: what a state
    /// from the network may carry.
    pub fn sane(&self) -> bool {
        self.to_array().iter().all(|n| n.is_finite()) && (0.0..=self.seconds()).contains(&self.time)
    }
}

/// How high above the ground controller `id`'s landing must have fallen
/// from to be hard (`HardLandingHeight`); 0 is never.
pub(crate) fn hard_height(world: &World, id: InstanceId) -> f32 {
    number(world, id, "HardLandingHeight")
        .filter(|height| height.is_finite())
        .unwrap_or(0.0)
        .max(0.0)
}

/// Whether controller `id` rolls out of a hard landing at a run.
pub(crate) fn rolls(world: &World, id: InstanceId) -> bool {
    flag(world, id, "LandingRoll")
}

/// How high a fall that lands at `speed` units a second came from, under
/// `gravity` units a second each second.
pub fn drop_height(speed: f32, gravity: f32) -> f32 {
    if gravity > 0.0 && speed.is_finite() {
        speed * speed / (2.0 * gravity)
    } else {
        0.0
    }
}

/// What a landing at `speed` units a second, under `gravity`, starts:
/// none when it fell from no higher than `hard` (or `hard` is 0); a roll
/// when `roll` is on and it came in across the ground at `run` (units a
/// second, x and z) faster than `from` with the keys (`wish`) pointing
/// that way; else a hard landing.
pub(crate) fn starts(
    speed: f32,
    gravity: f32,
    hard: f32,
    roll: bool,
    run: [f32; 2],
    wish: (f32, f32),
    from: f32,
) -> Option<Recovery> {
    if hard <= 0.0 || drop_height(speed, gravity) <= hard {
        return None;
    }
    let across = run[0].hypot(run[1]);
    let wanted = wish.0.hypot(wish.1);
    let toward = across > 0.0
        && wanted > 0.0
        && (run[0] * wish.0 + run[1] * wish.1) / (across * wanted) >= TOWARD;
    let rolling = roll && across.is_finite() && across > from.max(1.0) && toward;
    Some(Recovery {
        roll: rolling,
        time: 0.0,
        velocity: if rolling { run } else { [0.0, 0.0] },
    })
}

/// One step of a roll with the keys asking for `wish`: its velocity for
/// this step, turned toward the keys as a slide turns, never slowed.
pub(crate) fn roll_step(velocity: [f32; 2], wish: (f32, f32), dt: f32) -> [f32; 2] {
    run_slide::step(velocity, wish, 0.0, 0.0, dt).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_fall_from_higher_than_the_hard_height_lands_hard() {
        // Under 10 units a second each second, landing at 10 is a 5 high fall.
        assert!((drop_height(10.0, 10.0) - 5.0).abs() < 1e-5);
        let still = ([0.0, 0.0], (0.0, 0.0));
        assert_eq!(starts(10.0, 10.0, 6.0, true, still.0, still.1, 8.0), None);
        assert_eq!(
            starts(10.0, 10.0, 0.0, true, still.0, still.1, 8.0),
            None,
            "off"
        );
        let hard = starts(12.0, 10.0, 6.0, true, still.0, still.1, 8.0).unwrap();
        assert!(!hard.roll, "standing still it lands hard");
    }

    #[test]
    fn at_a_run_with_the_keys_held_it_rolls_and_keeps_its_speed() {
        let run = [0.0, -12.0];
        let roll = starts(12.0, 10.0, 6.0, true, run, (0.0, -1.0), 8.0).unwrap();
        assert!(roll.roll);
        assert_eq!(roll.velocity, run);
        assert!(
            !starts(12.0, 10.0, 6.0, false, run, (0.0, -1.0), 8.0)
                .unwrap()
                .roll,
            "LandingRoll off"
        );
        assert!(
            !starts(12.0, 10.0, 6.0, true, run, (1.0, 0.0), 8.0)
                .unwrap()
                .roll,
            "keys aside"
        );
        assert!(
            !starts(12.0, 10.0, 6.0, true, [0.0, -5.0], (0.0, -1.0), 8.0)
                .unwrap()
                .roll,
            "a walk"
        );
        assert_eq!(roll_step(run, (0.0, 0.0), 0.1), run, "never slowed");
    }

    #[test]
    fn a_hard_landing_is_slowest_while_its_legs_take_it_and_then_eases_back() {
        let at = |time| Recovery {
            roll: false,
            time,
            velocity: [0.0, 0.0],
        };
        assert_eq!(at(0.0).speed_scale(), SLOWEST);
        assert_eq!(at(LOW_TIME).speed_scale(), SLOWEST);
        assert!(!at(0.1).may_jump() && at(LOW_TIME).may_jump());
        assert!((at(HARD_TIME).speed_scale() - 1.0).abs() < 1e-6);
        let middle = at((LOW_TIME + HARD_TIME) * 0.5).speed_scale();
        assert!(middle > SLOWEST && middle < 1.0, "{middle}");
        let back = Recovery::from_array(at(0.3).to_array());
        assert_eq!(back, at(0.3));
        assert!(back.sane() && !at(f32::NAN).sane() && !at(1.0).sane());
    }
}
