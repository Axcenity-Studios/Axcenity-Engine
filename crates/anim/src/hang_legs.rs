//! Loose legs while hanging (2026-12-29): while the movement record says
//! the character hangs from a ledge or goes along it (`MoveKind::Hang`,
//! `MoveKind::Shimmy`), its legs hang from the hips like a pendulum. Going
//! along the ledge they trail a little behind the hips, more the faster it
//! goes ([`TRAIL`], at most [`MOST`]); stopping, they swing past and settle
//! over a second or so, as legs do ([`SWING`], [`SETTLE`]).
//!
//! Still, with a wall under the ledge within reach of the toes (the host's
//! rays, the [`GroundProbe`] feet are placed with), the legs swing forward
//! from the hips until the toes rest on it, and leave it again as the hang
//! sets off along the ledge. Without a wall there (a beam, an overhang) the legs
//! hang free.
//!
//! It runs with the controller's `FootPlacement` on, after the feet are
//! placed and before the hands (which only move the arms).

use axcenity_assets::{Assets, Pose, Rig};
use axcenity_core::locomotion::{MoveFrame, MoveKind};
use axcenity_core::{InstanceId, Value, Vector3, World};
use glam::{Quat, Vec3};

use crate::anatomy::Anatomy;
use crate::feet::GroundProbe;
use crate::limb::{self, Limb};
use crate::ragdoll;
use crate::retarget::{HumanBone, HumanoidMap, Side};

/// How far the legs trail behind the hips going along (radians a unit a
/// second of the hang's speed: about 4 degrees at the Natural preset's 2),
/// and the most they do.
pub(crate) const TRAIL: f32 = 0.035;
pub(crate) const MOST: f32 = 0.14;
/// How quickly the legs swing (radians a second: a 0.9 m pendulum's
/// square root of g over its length) and how much of each swing a swing
/// keeps (the damping ratio): stopping, they swing past about twice.
pub(crate) const SWING: f32 = 3.3;
pub(crate) const SETTLE: f32 = 0.22;
/// The toes rest on a wall this close in front of them (a share of the
/// leg's length) once the hang has been still about this long (seconds),
/// the tips of its toes (this far past the toes' joint, as shares of the
/// leg) just off it: each leg swings forward from its hip.
const TOE_REACH: f32 = 0.3;
const WALL_TIME: f32 = 0.35;
const TOE_OFF: f32 = 0.07;
/// Slower along the ledge than this (units a second), the hang is still.
const STILL: f32 = 0.3;
/// Leaving the hang, the swing and the toes ease off in about this long.
const OFF_TIME: f32 = 0.12;

/// The legs' bones.
#[derive(Clone, Debug)]
pub(crate) struct LegBones {
    /// Each leg's thigh, shin and foot, and the bone its toes are, if any.
    legs: [([usize; 3], Option<usize>); 2],
}

impl LegBones {
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let anatomy = Anatomy::of(rig)?;
        let map = HumanoidMap::detect(&rig.bones);
        let leg = |side: Side, toes: HumanBone| {
            Some((limb::bones(&anatomy, Limb::Leg(side))?, map.get(toes)))
        };
        Some(Self {
            legs: [
                leg(Side::Left, HumanBone::LeftToes)?,
                leg(Side::Right, HumanBone::RightToes)?,
            ],
        })
    }
}

/// Where the legs have swung to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Run {
    /// The swing (radians, the feet going along the ledge's `along`) and
    /// how fast it changes.
    swing: f32,
    spin: f32,
    /// How far onto the wall the toes are, 0 to 1.
    wall: f32,
    at: Option<Vec3>,
    velocity: Vec3,
    /// The ledge's way along and out of its face, and a point on its face,
    /// kept to ease off with.
    axes: Option<(Vec3, Vec3, Vec3)>,
}

impl Run {
    pub(crate) fn busy(&self) -> bool {
        self.swing.abs() > 1e-4 || self.spin.abs() > 1e-4 || self.wall > 1e-4
    }
}

/// The swing after `seconds` of a pendulum at `swing` going `spin`, pulled
/// toward `wanted`.
pub(crate) fn swung(swing: f32, spin: f32, wanted: f32, seconds: f32) -> (f32, f32) {
    let (mut swing, mut spin) = (swing, spin);
    let steps = (seconds / (1.0 / 120.0)).ceil().clamp(1.0, 16.0);
    let dt = seconds / steps;
    for _ in 0..steps as usize {
        let pull = SWING * SWING * (wanted - swing) - 2.0 * SETTLE * SWING * spin;
        spin += pull * dt;
        swing += spin * dt;
    }
    (swing, spin)
}

/// Swings the legs of the skinned MeshPart `owner` in `pose` while the
/// movement record `frame` says it hangs. `holder` is what its parts are in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hang(
    world: &World,
    assets: &Assets,
    probe: GroundProbe,
    owner: InstanceId,
    holder: InstanceId,
    rig: &Rig,
    bones: &LegBones,
    pose: &mut Pose,
    run: &mut Run,
    frame: Option<MoveFrame>,
    dt: f64,
) {
    let seconds = (dt as f32).max(0.0);
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let box_at = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .map(ragdoll::to_vec3);
    if let (Some(now), true) = (box_at, seconds > 0.0) {
        let moved = run.at.map_or(Vec3::ZERO, |was| (now - was) / seconds);
        let moved = if moved.length() > 400.0 {
            Vec3::ZERO
        } else {
            moved
        };
        run.velocity += (moved - run.velocity) * (1.0 - (-seconds / 0.08).exp());
        run.at = Some(now);
    }
    let hanging = frame
        .filter(|frame| matches!(frame.kind, MoveKind::Hang | MoveKind::Shimmy))
        .and_then(|frame| frame.ledge);
    if let Some(ledge) = hanging {
        let along = Vec3::new(ledge.along.x, 0.0, ledge.along.z).normalize_or_zero();
        let out = Vec3::new(ledge.normal.x, 0.0, ledge.normal.z).normalize_or_zero();
        run.axes = Some((along, out, ragdoll::to_vec3(ledge.edge)));
    } else if !run.busy() {
        *run = Run {
            at: run.at,
            velocity: run.velocity,
            ..Run::default()
        };
        return;
    }
    let Some((along, out, face)) = run.axes else {
        return;
    };
    if along == Vec3::ZERO || out == Vec3::ZERO {
        return;
    }
    let speed = run.velocity.dot(along);
    if hanging.is_some() {
        let wanted = (-TRAIL * speed).clamp(-MOST, MOST);
        (run.swing, run.spin) = swung(run.swing, run.spin, wanted, seconds);
    } else {
        let ease = (-seconds / OFF_TIME).exp();
        run.swing *= ease;
        run.spin *= ease;
        run.wall *= ease;
    }

    let (_, turned, _) = place.to_scale_rotation_translation();
    let in_world = |point: Vec3| place.transform_point3(point);
    let joints = rig.world(pose);
    let at = |bone: usize| in_world(joints[bone].w_axis.truncate());
    let lengths = bones
        .legs
        .map(|([thigh, shin, foot], _)| at(thigh).distance(at(shin)) + at(shin).distance(at(foot)));

    // The toes onto a wall in front of them, still.
    let skip = parts_of(world, holder);
    let walls: [Option<Vec3>; 2] = std::array::from_fn(|side| {
        let ((leg, toes), length) = (bones.legs[side], lengths[side]);
        let ball = at(toes.unwrap_or(leg[2]));
        let from = ball + out * (length * TOE_REACH);
        probe(
            world,
            assets,
            vector(from),
            vector(-out * (length * TOE_REACH * 2.0)),
            &skip,
        )
        .filter(|hit| hit.distance > 0.0)
        .filter(|hit| Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z).dot(out) > 0.8)
        .map(|hit| ragdoll::to_vec3(hit.position))
    });
    if hanging.is_some() {
        let wanted = if walls.iter().all(Option::is_some) && speed.abs() < STILL {
            1.0
        } else {
            0.0
        };
        run.wall += (wanted - run.wall) * (1.0 - (-seconds / WALL_TIME).exp());
    }

    // Swing each thigh about the way out of the wall, through its hip.
    let swing_axis = (turned.inverse() * out).normalize_or_zero();
    // A turn about `out` by a positive angle moves the feet this way.
    let feet_go = -out.cross(Vec3::Y);
    let swing = run.swing * feet_go.dot(along).signum();
    if swing.abs() > 1e-5 {
        for ([thigh, _, _], _) in bones.legs {
            let joints = rig.world(pose);
            crate::ik::turn_bone(
                rig,
                pose,
                &joints,
                thigh,
                Quat::from_axis_angle(swing_axis, swing),
            );
        }
    }
    if run.wall <= 1e-4 {
        return;
    }
    // Each leg swung forward from its hip, straight, until its toes rest
    // on the wall.
    let forward_axis = (turned.inverse() * Vec3::Y.cross(out)).normalize_or_zero();
    for (side, ((leg, toes), length)) in bones.legs.iter().zip(lengths).enumerate() {
        let wall = walls[side].unwrap_or(face);
        let joints = rig.world(pose);
        let at = |bone: usize| in_world(joints[bone].w_axis.truncate());
        let (hip, ball) = (at(leg[0]), at(toes.unwrap_or(leg[2])));
        let gap = (ball - wall).dot(out) - length * TOE_OFF;
        let down = hip.y - ball.y;
        if gap <= 0.0 || gap > length * TOE_REACH * 2.0 || down <= length * 0.3 {
            continue;
        }
        // From the hip, the ball's way out of the wall and down.
        let from = (ball - hip).dot(out);
        let turn = (from.atan2(down) - (from - gap).atan2(down)) * run.wall;
        crate::ik::turn_bone(
            rig,
            pose,
            &joints,
            leg[0],
            Quat::from_axis_angle(forward_axis, turn),
        );
    }
}

/// Every part in the character, which the rays pass by.
fn parts_of(world: &World, holder: InstanceId) -> Vec<InstanceId> {
    std::iter::once(holder)
        .chain(world.descendants_iter(holder))
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class().is_base_part())
        })
        .collect()
}

fn vector(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Going along, the legs come to trail behind; stopping, they swing
    /// past and settle.
    #[test]
    fn legs_trail_going_along_and_settle_after_a_stop() {
        let (mut swing, mut spin) = (0.0, 0.0);
        let speed = 2.0;
        for _ in 0..180 {
            (swing, spin) = swung(swing, spin, -TRAIL * speed, 1.0 / 60.0);
        }
        assert!((swing + TRAIL * speed).abs() < 0.01, "trails at {swing}");
        let mut crossed = 0;
        let mut was = swing;
        let mut most_past = 0.0_f32;
        for _ in 0..240 {
            (swing, spin) = swung(swing, spin, 0.0, 1.0 / 60.0);
            if was.signum() != swing.signum() {
                crossed += 1;
            }
            most_past = most_past.max(swing);
            was = swing;
        }
        assert!(crossed >= 1, "swings past: crossed {crossed}");
        assert!(
            most_past > 0.01 && most_past < TRAIL * speed,
            "past by {most_past}"
        );
        assert!(
            swing.abs() < 0.01 && spin.abs() < 0.05,
            "settled: {swing} {spin}"
        );
    }
}
