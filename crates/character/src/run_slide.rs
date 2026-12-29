//! Sliding from a run (Paul's movement brief, 2026-12-29). With
//! `RunSlide` on, Crouch pressed while the character runs on the ground
//! starts a slide: it goes on low (crouched) at the speed it ran, the way
//! it ran, and slows by `SlideFriction` units a second each second. The
//! keys steer it a little (at most [`STEER`] a second). It ends when it is
//! down to a crouched walk's speed, when Jump is pressed (it jumps from
//! the slide), when a hit interrupts it, or off an edge (it falls,
//! keeping its speed as momentum where its feel keeps any). A wall stops
//! it as it stops a walk; along a wall it slides on at the speed the wall
//! leaves it. After the slide it stays crouched while Crouch is held, and
//! stands once nothing overhead is in the way.
//!
//! A slide is never faster than the run it came from, so a server's
//! across-the-ground budget for a running character covers it. Off by
//! default: Crouch while running crouches, as always.

use axcenity_core::{InstanceId, World};

use crate::{Fall, flag, number};

/// The most a slide turns toward the keys, radians a second (about 50°).
pub(crate) const STEER: f32 = 0.9;
/// A slide never ends faster than this, units a second, whatever the
/// crouched walk's speed.
const SLOWEST_END: f32 = 1.0;

/// Whether controller `id` slides when Crouch is pressed at a run.
pub(crate) fn on(world: &World, id: InstanceId) -> bool {
    flag(world, id, "RunSlide")
}

/// How fast controller `id`'s slide slows, units a second each second.
pub(crate) fn friction(world: &World, id: InstanceId) -> f32 {
    number(world, id, "SlideFriction")
        .filter(|friction| friction.is_finite())
        .unwrap_or(14.0)
        .max(0.0)
}

/// The slide that starts this step, if one does: its velocity across the
/// ground. `began` is whether Crouch was pressed this step (it wasn't
/// crouched and now wants to be); it starts only on the ground, holding
/// nothing and not sliding down a slope, going faster than halfway from
/// `walk` to `run` (the speed the Humanoid plays a run from).
pub(crate) fn starts(fall: &Fall, began: bool, walk: f32, run: f32) -> Option<[f32; 2]> {
    if !began || !fall.grounded || fall.climb.is_some() || fall.slide.is_some() {
        return None;
    }
    let [vx, vz] = fall.run;
    let speed = vx.hypot(vz);
    let from = (walk + run.max(walk)) * 0.5;
    (speed.is_finite() && speed > from.max(SLOWEST_END)).then_some([vx, vz])
}

/// One step of a slide going at `velocity`, with the keys asking for
/// `wish` (any length; nothing held is zero): its velocity for this step,
/// slowed by `friction` and turned toward `wish` by at most [`STEER`], and
/// whether it slides on after this step (it's still faster than
/// `end_speed`).
pub(crate) fn step(
    velocity: [f32; 2],
    wish: (f32, f32),
    friction: f32,
    end_speed: f32,
    dt: f32,
) -> ([f32; 2], bool) {
    let [vx, vz] = velocity;
    let speed = vx.hypot(vz);
    if !(speed.is_finite() && speed > 0.0) || dt <= 0.0 {
        return (velocity, speed > end_speed.max(SLOWEST_END));
    }
    let slowed = (speed - friction * dt).max(0.0);
    let (ux, uz) = (vx / speed, vz / speed);
    let (wx, wz) = wish;
    let mut turn = 0.0;
    if wx.hypot(wz) > 1e-6 {
        // How far round the keys are from the slide (positive turns from
        // +Z toward +X). Only steering, never turning round: a key held
        // straight against the slide slows it as friction does, no more.
        let off = (wx * uz - wz * ux).atan2(ux * wx + uz * wz);
        if off.abs() < 0.9 * std::f32::consts::PI {
            turn = off.clamp(-STEER * dt, STEER * dt);
        }
    }
    let (sin, cos) = turn.sin_cos();
    let next = [
        (ux * cos + uz * sin) * slowed,
        (uz * cos - ux * sin) * slowed,
    ];
    (next, slowed > end_speed.max(SLOWEST_END))
}

/// A slide's velocity after its step moved the body at `moved` (units a
/// second across the ground): a wall that stopped or turned it leaves it
/// what the wall let through.
pub(crate) fn after_walls(velocity: [f32; 2], moved: [f32; 2]) -> [f32; 2] {
    let wanted = velocity[0].hypot(velocity[1]);
    let got = moved[0].hypot(moved[1]);
    if got.is_finite() && got < wanted * 0.98 {
        moved
    } else {
        velocity
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slide_slows_by_its_friction_and_ends_at_the_crouched_walk() {
        let (next, on) = step([0.0, -17.0], (0.0, 0.0), 14.0, 2.5, 0.5);
        assert!(
            (next[1] + 10.0).abs() < 1e-4 && next[0].abs() < 1e-4,
            "{next:?}"
        );
        assert!(on);
        let (_, on) = step([0.0, -3.0], (0.0, 0.0), 14.0, 2.5, 0.1);
        assert!(!on, "1.6 a second is under the crouched walk's 2.5");
    }

    #[test]
    fn the_keys_steer_a_slide_a_little_and_never_turn_it_round() {
        // Going -Z, the keys asking for +X: it turns at most STEER * dt.
        let (next, _) = step([0.0, -10.0], (1.0, 0.0), 0.0, 1.0, 0.1);
        let turned = next[0].atan2(-next[1]);
        assert!((turned - STEER * 0.1).abs() < 1e-4, "{turned}");
        // Asking for the way back only slows it.
        let (next, _) = step([0.0, -10.0], (0.0, 1.0), 0.0, 1.0, 0.1);
        assert!(next[0].abs() < 1e-5 && next[1] < -9.99, "{next:?}");
    }

    #[test]
    fn a_slide_starts_only_from_a_run_on_the_ground() {
        let running = Fall {
            grounded: true,
            run: [0.0, -12.0],
            ..Fall::default()
        };
        assert_eq!(starts(&running, true, 5.0, 12.0), Some([0.0, -12.0]));
        assert_eq!(starts(&running, false, 5.0, 12.0), None, "not pressed");
        let walking = Fall {
            run: [0.0, -5.0],
            ..running
        };
        assert_eq!(starts(&walking, true, 5.0, 12.0), None, "a walk crouches");
        let flying = Fall {
            grounded: false,
            ..running
        };
        assert_eq!(starts(&flying, true, 5.0, 12.0), None, "in the air");
    }
}
