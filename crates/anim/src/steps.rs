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
//! - A stop that brakes on its feet (`other_foot`, such as the default
//!   character's stop from a jog) switched to from a walk brakes on the
//!   foot the walk is swinging forward, the one that comes down next, and
//!   blends in until it does ([`until_down`]). Of the points in the stop
//!   (and in its other-foot twin) where that foot comes down
//!   ([`Brakes`]), it starts at the one whose feet glide on as far as the
//!   body will still go, so a stop from a sprint takes two braking steps
//!   and one from a slower jog one, and the planted foot doesn't slide
//!   (distance matching, as in Unreal's Lyra sample; 2026-12-26).
//!
//! All read the poses the state would play, so they work for any walk
//! and any rig with legs ([`Anatomy`]).

use axcenity_assets::{Pose, Rig};
use glam::Vec3;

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

/// How far ahead `playing`'s left foot is going on the right, in rig
/// units a second: above 0 while the left foot swings forward (or the
/// right one stands back), below while the right one does.
pub fn swinging(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    playing: Playing,
) -> Option<f32> {
    let duration = compiled.duration(playing.state, parameters);
    if !(duration.is_finite() && duration > 0.0) {
        return None;
    }
    let step = MOST / AHEAD as f64;
    let at = |seconds: f64| {
        let phase = playing.phase + seconds / duration;
        apart(
            rig,
            anatomy,
            &posed(compiled, rig, parameters, Playing { phase, ..playing }),
        )
    };
    Some((at(step)? - at(0.0)?) / step as f32)
}

/// How far `playing`'s left foot is ahead of the right `seconds` on.
pub fn apart_in(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    playing: Playing,
    seconds: f64,
) -> Option<f32> {
    let duration = compiled.duration(playing.state, parameters);
    if !(duration.is_finite() && duration > 0.0) {
        return None;
    }
    let phase = playing.phase + seconds / duration;
    apart(
        rig,
        anatomy,
        &posed(compiled, rig, parameters, Playing { phase, ..playing }),
    )
}

/// The foot a stop `state` brakes on: the one ahead as it starts (above 0
/// the left, below the right; see [`apart`]).
pub fn braking_foot(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    state: usize,
) -> Option<f32> {
    apart(
        rig,
        anatomy,
        &posed(compiled, rig, parameters, Playing { state, phase: 0.0 }),
    )
}

/// Points of a stop looked at for its braking steps.
const BRAKE_POINTS: usize = 60;
/// The lower foot is on the ground within this share of the hips' height
/// of the lowest its ankle gets in the stop (more, it's in the air).
const DOWN: f32 = 0.12;

/// Where a stop's feet come down to brake and how far they glide back
/// under the body from there to its end (the way the body still goes),
/// read from its poses: the foot on the ground is the lower one, and it
/// glides as it goes back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Brakes {
    pub steps: Vec<Brake>,
    /// How far the feet still glide from each of [`BRAKE_POINTS`] + 1
    /// points of the stop on, in rig units.
    pub left: Vec<f32>,
    /// The way the body faces at rest, in the rig's file space.
    pub ahead: Vec3,
}

/// The least and most times as fast a stop plays while its feet glide as
/// far as the body goes ([`Brakes::matched`]).
pub const SLOWEST: f64 = 0.4;
pub const QUICKEST: f64 = 2.5;
/// The share of a stop's glide left at which it counts as done.
const SETTLING: f32 = 0.05;

impl Brakes {
    /// How far the feet still glide from `phase` on.
    fn left_at(&self, phase: f64) -> f32 {
        let points = self.left.len().saturating_sub(1).max(1);
        let x = phase.clamp(0.0, 1.0) * points as f64;
        let i = (x.floor() as usize).min(points - 1);
        let f = (x - i as f64) as f32;
        let at = |i: usize| self.left.get(i).copied().unwrap_or(0.0);
        at(i) * (1.0 - f) + at(i + 1) * f
    }

    /// The phase to play the stop at, moving on from `phase` by `step`
    /// (its phase a frame at its own pace), so its planted feet glide back
    /// as far as the body went this frame (`went`, rig units; `None` once
    /// it has stopped, when the stop hurries on to where they've done
    /// gliding). `None` once they're done.
    pub fn matched(&self, phase: f64, step: f64, went: Option<f32>) -> Option<f64> {
        let left = self.left_at(phase);
        // What's left of a few frames' glide is the feet settling.
        if phase < 0.0 || left <= SETTLING * self.left.first().copied().unwrap_or(0.0) {
            return None;
        }
        let wanted = left - went.unwrap_or(f32::MAX);
        // The first point on where the feet have only that far to go.
        let points = self.left.len().saturating_sub(1).max(1);
        let mut found = 1.0;
        let mut p = phase;
        for i in 1..=points * 4 {
            let next = phase + i as f64 / (points * 4) as f64;
            if self.left_at(next) <= wanted || next >= 1.0 {
                // Between the last look and this one.
                let (a, b) = (self.left_at(p), self.left_at(next));
                let share = if a > b {
                    f64::from((a - wanted.max(b)) / (a - b))
                } else {
                    1.0
                };
                found = p + (next - p) * share.clamp(0.0, 1.0);
                break;
            }
            p = next;
        }
        Some(found.clamp(phase + step * SLOWEST, phase + step * QUICKEST))
    }
}

/// One braking step of a stop ([`Brakes`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brake {
    /// Where in the stop the foot is down.
    pub phase: f64,
    /// The foot: above 0 the left, below the right (as [`apart`]).
    pub foot: f32,
    /// How far the feet glide back from here to the end, in rig units.
    pub glide: f32,
}

/// The braking steps of stop `state`: where each foot takes the ground
/// from the other (or is on it as the stop starts) and glides back.
pub fn brakes(
    compiled: &Compiled,
    rig: &Rig,
    anatomy: &Anatomy,
    parameters: &Parameters,
    state: usize,
) -> Option<Brakes> {
    let left = anatomy.get(Joint::Ankle(Side::Left))?.bone;
    let right = anatomy.get(Joint::Ankle(Side::Right))?.bone;
    let feet: Vec<[(f32, f32); 2]> = (0..=BRAKE_POINTS)
        .map(|i| {
            let phase = i as f64 / BRAKE_POINTS as f64;
            let world = rig.world(&posed(compiled, rig, parameters, Playing { state, phase }));
            [left, right].map(|bone| {
                let at = world[bone].w_axis.truncate();
                (at.dot(anatomy.up), at.dot(anatomy.ahead))
            })
        })
        .collect();
    let ground = feet
        .iter()
        .flatten()
        .map(|foot| foot.0)
        .fold(f32::MAX, f32::min);
    let hips = rig.world(&rig.rest_pose())[anatomy.hips]
        .w_axis
        .truncate()
        .dot(anatomy.up);
    let near = DOWN * (hips - ground).abs();
    // The foot on the ground at each point, if one is.
    let standing: Vec<Option<usize>> = feet
        .iter()
        .map(|pair| {
            let lower = if pair[0].0 <= pair[1].0 { 0 } else { 1 };
            (pair[lower].0 < ground + near).then_some(lower)
        })
        .collect();
    // The foot gliding back between each point and the next, and how far.
    let gliding: Vec<Option<(usize, f32)>> = (0..BRAKE_POINTS)
        .map(|i| match standing[i] {
            Some(k) if standing[i + 1] == Some(k) && feet[i][k].1 > feet[i + 1][k].1 => {
                Some((k, feet[i][k].1 - feet[i + 1][k].1))
            }
            _ => None,
        })
        .collect();
    let after = |i: usize| {
        gliding[i.min(BRAKE_POINTS)..]
            .iter()
            .flatten()
            .map(|(_, glide)| glide)
            .sum::<f32>()
    };
    let left = (0..=BRAKE_POINTS).map(after).collect();
    let sign = |k: usize| if k == 0 { 1.0 } else { -1.0 };
    // A step: a foot starting to glide after the other did (or first).
    let mut steps = Vec::new();
    let mut last = None;
    for (i, glide) in gliding.iter().enumerate() {
        let Some((k, _)) = *glide else { continue };
        // One that has hardly anything left to glide isn't a brake.
        if last != Some(k) && after(i) > 0.05 * after(0) {
            steps.push(Brake {
                phase: i as f64 / BRAKE_POINTS as f64,
                foot: sign(k),
                glide: after(i),
            });
        }
        last = Some(k);
    }
    Some(Brakes {
        steps,
        left,
        ahead: anatomy.ahead,
    })
}

/// Seconds until `playing`'s swinging foot comes down: until its feet
/// are as far apart as they get and start to close, if that's within
/// [`MOST`].
pub fn until_down(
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
        apart(
            rig,
            anatomy,
            &posed(compiled, rig, parameters, Playing { phase, ..playing }),
        )
    };
    let step = MOST / AHEAD as f64;
    let mut now = at(0.0)?;
    let mut going: Option<f32> = None;
    for i in 1..=AHEAD {
        let seconds = step * i as f64;
        let next = at(seconds)?;
        let change = next - now;
        if going.is_some_and(|going| going.signum() != change.signum()) {
            return Some(seconds - step);
        }
        going = Some(change);
        now = next;
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A stop whose feet glide a unit, evenly, over its first half.
    fn even() -> Brakes {
        Brakes {
            steps: Vec::new(),
            left: (0..=BRAKE_POINTS)
                .map(|i| (1.0 - 2.0 * i as f32 / BRAKE_POINTS as f32).max(0.0))
                .collect(),
            ahead: Vec3::Z,
        }
    }

    /// Distance matching plays a stop as fast as its feet must glide to
    /// keep up with the body, within bounds, and hurries on once the body
    /// has stopped.
    #[test]
    fn a_stop_plays_as_fast_as_the_body_goes() {
        let brakes = even();
        let step = 0.01;
        // A frame's travel of 0.02 units is the stop's own pace.
        let at = brakes.matched(0.1, step, Some(0.02)).unwrap();
        assert!((at - 0.11).abs() < 1e-3, "{at}");
        // Twice as far, twice as fast.
        let at = brakes.matched(0.1, step, Some(0.04)).unwrap();
        assert!((at - 0.12).abs() < 1e-3, "{at}");
        // Never slower or quicker than the bounds.
        assert!(
            (brakes.matched(0.1, step, Some(0.0)).unwrap() - (0.1 + step * SLOWEST)).abs() < 1e-9
        );
        assert!(
            (brakes.matched(0.1, step, Some(1.0)).unwrap() - (0.1 + step * QUICKEST)).abs() < 1e-9
        );
        // Stopped, it hurries on.
        assert!((brakes.matched(0.1, step, None).unwrap() - (0.1 + step * QUICKEST)).abs() < 1e-9);
        // Done gliding, or held before its start, it plays at its own pace.
        assert_eq!(brakes.matched(0.6, step, Some(0.02)), None);
        assert_eq!(brakes.matched(-0.1, step, Some(0.02)), None);
    }
}
