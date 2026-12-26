//! Turning a walk toward where it goes (movement stage 4, 2026-12-26): a
//! character that faces one way and goes another (strafing in first
//! person, where the body faces the camera, or backing away) would play
//! its walk straight ahead and slide its feet sideways. A state with a
//! `heading` ([`HeadingTurn`]) turns the hips, and the legs with them,
//! toward the way the movement record says it goes ([`MoveFrame::heading`])
//! by up to [`MOST`], and turns the spine back by as much, shared between
//! its bones, so the chest and head still face ahead (and a first-person
//! camera at the eyes doesn't swing). A backward walk turns toward the
//! way straight behind it goes.
//!
//! Going sideways at a walk, the steps are also shorter and quicker
//! ([`shortening`], 2026-12-26): the legs swing a share less far from
//! straight under the hips and the walk's clock runs as much faster, so
//! the feet still keep up with the ground and cross over less.
//!
//! The turn eases in and out ([`EASE`]), so starting a strafe or turning
//! out of one doesn't snap the hips round. It runs after the clips and
//! before the feet are placed, on any thread: everything it needs from the
//! World is worked out on the main one first ([`Turning::step`]).

use std::sync::Arc;

use axcenity_assets::{BoneTransform, Rig};
use axcenity_core::locomotion::{MoveFrame, MoveKind};
use glam::Quat;

use crate::anatomy::{Anatomy, Joint};
use crate::files::HeadingTurn;
use crate::ik;
use crate::retarget::Side;

/// The most the hips turn from where the body faces, either way: past
/// it the legs go a little across (a person's hips turn about this far
/// before the feet cross over).
pub const MOST: f32 = 60.0 * std::f32::consts::PI / 180.0;
/// Seconds the turn takes to come most of the way (63%) to a new one.
pub const EASE: f32 = 0.12;
/// A forward walk going further round than this (radians) is backing
/// away with no backward walk to play: it isn't turned at all, as before.
const AHEAD_UNTIL: f32 = 120.0 * std::f32::consts::PI / 180.0;
/// Under this (radians), the turn is left off.
const NONE_UNDER: f32 = 1e-3;
/// The share shorter a step is going straight sideways at a walk (and,
/// so the feet keep up, the share more steps a second it takes).
pub const SHORTER: f32 = 0.2;
/// The speeds (units a second) over which shorter steps give way to the
/// walk's own as a walk becomes a jog: the Natural preset walks at 5 and
/// runs at 12.
pub const SHORTER_UNTIL: [f32; 2] = [6.0, 12.0];

/// One character's turn, kept between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct Turning {
    /// The turn now, radians (positive to the left), eased.
    angle: f32,
    /// How much shorter the steps are now ([`shortening`]), eased.
    shorter: f32,
    /// The rig's joints, found once per rig (by its address).
    anatomy: Option<(usize, Option<Arc<Anatomy>>)>,
}

/// What to turn a pose by this frame.
#[derive(Clone, Debug)]
pub(crate) struct Turn {
    anatomy: Arc<Anatomy>,
    /// Radians about up, positive to the left.
    angle: f32,
    /// The share of their swing the legs keep, 1 for all of it.
    stride: f32,
}

/// The turn a state playing with `heading` wants for `frame`, radians.
pub fn wanted(heading: Option<HeadingTurn>, frame: Option<&MoveFrame>) -> f32 {
    toward(heading, frame).clamp(-MOST, MOST)
}

/// Which way, from where the walk played goes, the character goes
/// (radians, positive to the left), or 0 when nothing is to turn.
fn toward(heading: Option<HeadingTurn>, frame: Option<&MoveFrame>) -> f32 {
    let (Some(heading), Some(frame)) = (heading, frame) else {
        return 0.0;
    };
    let walking = frame.grounded
        && matches!(
            frame.kind,
            MoveKind::Walk | MoveKind::Run | MoveKind::CrouchWalk
        );
    let Some(going) = frame.heading.filter(|_| walking) else {
        return 0.0;
    };
    match heading {
        HeadingTurn::Ahead if going.abs() > AHEAD_UNTIL => 0.0,
        HeadingTurn::Ahead => going,
        // Played backward, it goes the way straight behind it faces.
        HeadingTurn::Back => {
            let behind = going - std::f32::consts::PI * going.signum();
            if behind.abs() > AHEAD_UNTIL {
                0.0
            } else {
                behind
            }
        }
    }
}

/// How much shorter (a share) the steps a state playing with `heading`
/// wants for `frame`: up to [`SHORTER`] going straight sideways, less
/// toward ahead, and none from a jog ([`SHORTER_UNTIL`]).
pub fn shortening(heading: Option<HeadingTurn>, frame: Option<&MoveFrame>) -> f32 {
    let Some(frame) = frame else {
        return 0.0;
    };
    let sideways = toward(heading, Some(frame)).sin().abs();
    let speed = frame.velocity.x.hypot(frame.velocity.z);
    let [from, until] = SHORTER_UNTIL;
    let jog = ((speed - from) / (until - from)).clamp(0.0, 1.0);
    let walking = 1.0 - jog * jog * (3.0 - 2.0 * jog);
    SHORTER * sideways * walking
}

impl Turning {
    /// Eases toward `wanted` (radians) and steps `shorter` ([`shortening`])
    /// over `dt` seconds; the turn to make, if there's one and the rig has
    /// hips and a spine.
    pub(crate) fn step(
        &mut self,
        rig: &Arc<Rig>,
        wanted: f32,
        shorter: f32,
        dt: f32,
    ) -> Option<Turn> {
        if dt.is_finite() && dt > 0.0 {
            let ease = 1.0 - (-dt / EASE).exp();
            self.angle += (wanted - self.angle) * ease;
            self.shorter += (shorter.clamp(0.0, 0.9) - self.shorter) * ease;
        }
        if !self.angle.is_finite() {
            self.angle = 0.0;
        }
        if !self.shorter.is_finite() {
            self.shorter = 0.0;
        }
        if self.angle.abs() < NONE_UNDER && self.shorter < NONE_UNDER {
            return None;
        }
        let key = Arc::as_ptr(rig) as usize;
        if self.anatomy.as_ref().is_none_or(|(at, _)| *at != key) {
            self.anatomy = Some((key, Anatomy::of(rig).map(Arc::new)));
        }
        let anatomy = self.anatomy.as_ref()?.1.clone()?;
        Some(Turn {
            anatomy,
            angle: self.angle,
            stride: 1.0 - self.shorter,
        })
    }

    /// How much faster the walk's clock runs, so shorter steps keep up
    /// with the ground: 1 for steps as played.
    pub(crate) fn quicker(&self) -> f64 {
        1.0 / f64::from(1.0 - self.shorter.clamp(0.0, 0.9))
    }
}

/// Turns `pose`'s hips by `turn` and its spine back by as much, and
/// brings its legs' swing in toward straight under the hips by its stride.
pub(crate) fn apply(rig: &Rig, pose: &mut [BoneTransform], turn: &Turn) {
    let anatomy = &turn.anatomy;
    if turn.stride < 1.0 {
        for side in [Side::Left, Side::Right] {
            if let Some(hip) = anatomy.get(Joint::Hip(side)) {
                let rest = rig.bones[hip.bone].rest.rotation;
                let swing = &mut pose[hip.bone].rotation;
                *swing = rest.slerp(*swing, turn.stride);
            }
        }
    }
    if turn.angle.abs() < NONE_UNDER {
        return;
    }
    let spine: Vec<usize> = [Joint::Spine, Joint::Chest, Joint::UpperChest]
        .into_iter()
        .filter_map(|joint| anatomy.get(joint).map(|found| found.bone))
        .collect();
    if spine.is_empty() {
        return;
    }
    let up = anatomy.up;
    let world = rig.world(pose);
    ik::turn_bone(
        rig,
        pose,
        &world,
        anatomy.hips,
        Quat::from_axis_angle(up, turn.angle),
    );
    let back = Quat::from_axis_angle(up, -turn.angle / spine.len() as f32);
    for bone in spine {
        let world = rig.world(pose);
        ik::turn_bone(rig, pose, &world, bone, back);
    }
}
