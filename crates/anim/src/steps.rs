//! Starts and stops in step (movement stage 4b, 2026-12-26). A walk used
//! to start from its first frame, the left foot a stride ahead, so setting
//! off from standing threw the legs apart over the blend; and stopping
//! blended to standing over a fixed quarter second from wherever the
//! stride was, so a stop from a jog slid the feet together.
//!
//! - A walk (a state with a `heading`) starts at the point of its cycle
//!   where the feet are as far apart as they are now: from standing, where
//!   they pass each other, so the first step swings out from under the
//!   body; from another walk (strafing into walking backward), in stride.
//! - A state that ends a walk (`ends_walk`, such as Idle) switched to from
//!   a walk blends in until the walk's feet next pass each other, between
//!   [`LEAST`] and [`MOST`] seconds, so the last step comes down as the
//!   body stops.
//!
//! Both read the poses the state would play, so they work for any walk
//! and any rig with legs ([`Anatomy`]).

use axcenity_assets::{Pose, Rig};

use crate::Parameters;
use crate::anatomy::{Anatomy, Joint};
use crate::controller::{Compiled, Playing};
use crate::retarget::Side;

/// The fewest and most seconds a stop blends over.
pub const LEAST: f64 = 0.15;
pub const MOST: f64 = 0.4;
/// Points of a cycle looked at for where to start.
const CYCLE: usize = 48;
/// Points looked at ahead for where a stop ends.
const AHEAD: usize = 16;

/// How far the left ankle is ahead of the right, along where the body
/// faces at rest, in the rig's units.
pub fn apart(rig: &Rig, anatomy: &Anatomy, pose: &Pose) -> Option<f32> {
    let left = anatomy.get(Joint::Ankle(Side::Left))?.bone;
    let right = anatomy.get(Joint::Ankle(Side::Right))?.bone;
    let world = rig.world(pose);
    let between = world[left].w_axis.truncate() - world[right].w_axis.truncate();
    Some(between.dot(anatomy.ahead))
}

fn posed(compiled: &Compiled, rig: &Rig, parameters: &Parameters, playing: Playing) -> Pose {
    let mut pose = rig.rest_pose();
    compiled.sample(playing.state, playing.phase, rig, parameters, &mut pose);
    pose
}

/// The phase to start walk `state` at so its feet are as far apart as in
/// `now` (the pose before the switch).
pub fn start_phase(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    state: usize,
    now: &Pose,
) -> Option<f64> {
    let wanted = apart(rig, anatomy, now)?;
    (0..CYCLE)
        .filter_map(|i| {
            let phase = i as f64 / CYCLE as f64;
            let pose = posed(compiled, rig, parameters, Playing { state, phase });
            Some((phase, (apart(rig, anatomy, &pose)? - wanted).abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(phase, _)| phase)
}

/// Seconds until `playing`'s feet next pass each other, if they do
/// within [`MOST`]; never under [`LEAST`].
pub fn until_together(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    playing: Playing,
) -> Option<f64> {
    let duration = compiled.duration(playing.state, parameters);
    if !(duration.is_finite() && duration > 0.0) {
        return None;
    }
    let at = |seconds: f64| {
        let phase = playing.phase + seconds / duration;
        let pose = posed(compiled, rig, parameters, Playing { phase, ..playing });
        apart(rig, anatomy, &pose)
    };
    let mut before = at(0.0)?;
    for i in 1..=AHEAD {
        let seconds = MOST * i as f64 / AHEAD as f64;
        let after = at(seconds)?;
        if before == 0.0 || before.signum() != after.signum() {
            // Where between the two looks the line crossed.
            let share = f64::from(before.abs() / (before.abs() + after.abs()).max(1e-6));
            let crossed = seconds - MOST / AHEAD as f64 * (1.0 - share);
            return Some(crossed.max(LEAST));
        }
        before = after;
    }
    None
}
