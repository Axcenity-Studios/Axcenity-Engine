//! Gears (mechanisms M3): a GearConstraint couples two joints so that
//! `Joint1` moves `Ratio` times as far as `Joint0`, against it (meshed
//! gears) or with it (a belt). A turning joint is a hinge or a cylindrical
//! constraint (around its axis), a sliding one a prismatic constraint, so a
//! hinge and a prismatic make a rack and pinion.
//!
//! rapier has no gear joint, so before every step each gear pushes the two
//! joints' bodies with equal and opposite impulses, about each joint's own
//! axis, until Joint1's speed is the ratio of Joint0's. It also pulls back
//! any drift from where the two were when the gear started (a share of it
//! each step), so the gears never slip a tooth. Both ways: a motor on either
//! joint turns the other, and holding one holds the other.

use std::collections::BTreeMap;

use axcenity_core::{ClassName, InstanceId, Value, World};
use rapier3d::glamx::Vec3;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{RigidBody, RigidBodyHandle};

use crate::STEP_SECONDS;
use crate::joints::{self, Joint};

/// How much of the drift between the two joints a step takes back.
const DRIFT_TAKEN: f32 = 0.2;

/// What a joint does along its axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    /// Turns (radians).
    Turn,
    /// Slides (units).
    Slide,
}

/// One enabled GearConstraint between two joints, read every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gear {
    id: InstanceId,
    joints: [(InstanceId, Motion); 2],
    /// Joint1's move for each of Joint0's, in radians or units, signed.
    scale: f32,
}

/// Where a gear's joints have got to since it started, so drift shows.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Track {
    /// What the gear was made from: when it changes, it starts again.
    gear: Option<Gear>,
    /// Each joint's angle or offset when last measured.
    last: [f32; 2],
    /// How far each has moved since the gear started (turns unwrapped).
    moved: [f32; 2],
}

/// The enabled GearConstraints in the Workspace, in ID order, whose
/// joints are both turning or sliding joints.
pub(crate) fn read(world: &World) -> Vec<Gear> {
    world
        .all_below(world.workspace(), |class| {
            class == ClassName::GearConstraint
        })
        .into_iter()
        .filter_map(|id| gear(world, id))
        .collect()
}

fn gear(world: &World, id: InstanceId) -> Option<Gear> {
    let constraint = world.get(id)?;
    if constraint.property("Enabled") != Some(&Value::Bool(true)) {
        return None;
    }
    let joint = |name| {
        let joint = constraint.property(name)?.as_instance()?;
        let motion = match world.get(joint)?.class() {
            ClassName::HingeConstraint | ClassName::CylindricalConstraint => Motion::Turn,
            ClassName::PrismaticConstraint => Motion::Slide,
            _ => return None,
        };
        Some((joint, motion))
    };
    let joints = [joint("Joint0")?, joint("Joint1")?];
    if joints[0].0 == joints[1].0 {
        return None;
    }
    let ratio = constraint
        .property("Ratio")
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())? as f32;
    let same = matches!(
        constraint.property("Direction"),
        Some(Value::EnumItem(item)) if item.item == "Same"
    );
    Some(Gear {
        id,
        joints,
        scale: scale(ratio, joints[0].1, joints[1].1) * if same { 1.0 } else { -1.0 },
    })
}

/// Joint1's move for each of Joint0's in radians or units, for a `ratio`
/// in turns (or units) for each turn (or unit).
fn scale(ratio: f32, from: Motion, to: Motion) -> f32 {
    use std::f32::consts::TAU;
    match (from, to) {
        (Motion::Turn, Motion::Turn) | (Motion::Slide, Motion::Slide) => ratio,
        // Units for each turn: units for each radian.
        (Motion::Turn, Motion::Slide) => ratio / TAU,
        // Turns for each unit: radians for each unit.
        (Motion::Slide, Motion::Turn) => ratio * TAU,
    }
}

/// One joint's end of a gear, as it is before a step.
struct End {
    bodies: (RigidBodyHandle, RigidBodyHandle),
    motion: Motion,
    /// Its axis in the world.
    axis: Vec3,
    /// Its angle or offset.
    at: f32,
    /// How fast it turns or slides along its axis.
    speed: f32,
    /// How much an impulse of 1 along the axis changes that speed.
    give: f32,
}

impl End {
    fn of(rapier: &PhysicsWorld, joint: &Joint, motion: Motion) -> Option<Self> {
        let (frame1, frame2) = joint.frames(rapier)?;
        let bodies = joint.bodies();
        let (body1, body2) = (rapier.bodies.get(bodies.0)?, rapier.bodies.get(bodies.1)?);
        let axis = frame1.rotation * Vec3::X;
        let (at, speed, give) = match motion {
            Motion::Turn => (
                joints::angle(frame1, frame2),
                (body2.angvel() - body1.angvel()).dot(axis),
                turn_give(body1, axis) + turn_give(body2, axis),
            ),
            Motion::Slide => (
                joints::offset(frame1, frame2),
                (body2.linvel() - body1.linvel()).dot(axis),
                slide_give(body1, axis) + slide_give(body2, axis),
            ),
        };
        Some(Self {
            bodies,
            motion,
            axis,
            at,
            speed,
            give,
        })
    }

    /// Pushes this joint's second body by `impulse` along its axis, and its
    /// first body back.
    fn push(&self, rapier: &mut PhysicsWorld, impulse: f32) {
        for (handle, sign) in [(self.bodies.1, 1.0), (self.bodies.0, -1.0)] {
            let Some(body) = rapier.bodies.get_mut(handle) else {
                continue;
            };
            if !body.is_dynamic() {
                continue;
            }
            let push = self.axis * (impulse * sign);
            match self.motion {
                Motion::Turn => body.apply_torque_impulse(push, true),
                Motion::Slide => body.apply_impulse(push, true),
            }
        }
    }
}

fn turn_give(body: &RigidBody, axis: Vec3) -> f32 {
    if !body.is_dynamic() {
        return 0.0;
    }
    (body.mass_properties().effective_world_inv_inertia * axis).dot(axis)
}

fn slide_give(body: &RigidBody, axis: Vec3) -> f32 {
    if !body.is_dynamic() {
        return 0.0;
    }
    (body.mass_properties().effective_inv_mass * axis).dot(axis)
}

/// Before a step: keeps each gear's Joint1 moving its ratio of Joint0.
pub(crate) fn apply(
    rapier: &mut PhysicsWorld,
    joints: &BTreeMap<InstanceId, Joint>,
    gears: &[Gear],
    tracks: &mut BTreeMap<InstanceId, Track>,
) {
    let dt = STEP_SECONDS as f32;
    for gear in gears {
        let end = |n: usize| {
            let (id, motion) = gear.joints[n];
            End::of(rapier, joints.get(&id)?, motion)
        };
        let (Some(end0), Some(end1)) = (end(0), end(1)) else {
            continue;
        };
        let at = [end0.at, end1.at];
        let track = tracks.entry(gear.id).or_default();
        if track.gear != Some(*gear) {
            *track = Track {
                gear: Some(*gear),
                last: at,
                moved: [0.0; 2],
            };
        }
        for (n, end) in [&end0, &end1].into_iter().enumerate() {
            let step = at[n] - track.last[n];
            track.moved[n] += match end.motion {
                Motion::Turn => joints::wrap(step),
                Motion::Slide => step,
            };
        }
        track.last = at;
        let k = gear.scale;
        let give = end1.give + k * k * end0.give;
        if give <= 0.0 {
            // Both joints are between bodies that can't move.
            continue;
        }
        let drift = track.moved[1] - k * track.moved[0];
        let slip = end1.speed - k * end0.speed + DRIFT_TAKEN * drift / dt;
        let impulse = -slip / give;
        end1.push(rapier, impulse);
        end0.push(rapier, -k * impulse);
    }
    tracks.retain(|id, _| gears.iter().any(|gear| gear.id == *id));
}
