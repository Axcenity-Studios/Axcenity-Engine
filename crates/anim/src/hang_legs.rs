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
//! Catching the ledge (2026-12-30) has weight: the clip's hips come down
//! into the hang and stop, and the body goes on a little past them, a few
//! centimetres, before the arms take it back up (a spring started at the
//! clip's own speed, so it only answers the stop: [`CATCH`], [`CATCH_SETTLE`],
//! at most [`MOST_DIP`]). The legs rock once from the catch, out from a
//! wall under the ledge and back onto it, or, with none, swinging on under
//! the ledge ([`ROCK`], at least [`LEAST_ROCK`], at most [`MOST_ROCK`]).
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
/// How quickly the body takes the catch (radians a second), how much of
/// each bounce it keeps (the damping ratio), and the most it goes past the
/// clip's hips (a share of the leg's length: about 5 cm).
pub(crate) const CATCH: f32 = 9.0;
pub(crate) const CATCH_SETTLE: f32 = 0.45;
pub(crate) const MOST_DIP: f32 = 0.06;
/// The clip's hips changing speed by more than this in a frame (units a
/// second) is a jump of the hold, not a catch.
const MOST_CATCH_SPEED: f32 = 4.0;
/// How fast the legs rock from the catch (radians a second for each unit a
/// second the body came in at the wall), and the least and most.
pub(crate) const ROCK: f32 = 0.35;
pub(crate) const LEAST_ROCK: f32 = 0.4;
pub(crate) const MOST_ROCK: f32 = 0.8;
/// Rocking back onto a wall, the legs keep this much of their speed.
const BOUNCE: f32 = 0.4;
/// Slower along the ledge than this (units a second), the hang is still.
const STILL: f32 = 0.3;
/// Leaving the hang, the swing and the toes ease off in about this long.
const OFF_TIME: f32 = 0.12;

/// The legs' bones.
#[derive(Clone, Debug)]
pub(crate) struct LegBones {
    hips: usize,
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
            hips: anatomy.hips,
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
    /// Whether it hung last frame.
    hung: bool,
    /// The legs' rock toward the wall (radians about the ledge's along) and
    /// how fast it changes.
    rock: f32,
    rock_spin: f32,
    /// How far the hips are past the clip's (units, up) and how fast that
    /// changes.
    dip: f32,
    dip_speed: f32,
    /// The clip's hips' height and speed last frame.
    clip: Option<(f32, Option<f32>)>,
}

impl Run {
    pub(crate) fn busy(&self) -> bool {
        [self.swing, self.spin, self.rock, self.rock_spin, self.dip]
            .iter()
            .any(|v| v.abs() > 1e-4)
            || self.wall > 1e-4
    }
}

/// The swing after `seconds` of a pendulum at `swing` going `spin`, pulled
/// toward `wanted`.
pub(crate) fn swung(swing: f32, spin: f32, wanted: f32, seconds: f32) -> (f32, f32) {
    sprung(swing, spin, wanted, seconds, SWING, SETTLE)
}

/// The same for a spring that swings `rate` radians a second, keeping
/// `settle` (the damping ratio).
pub(crate) fn sprung(
    swing: f32,
    spin: f32,
    wanted: f32,
    seconds: f32,
    rate: f32,
    settle: f32,
) -> (f32, f32) {
    let (mut swing, mut spin) = (swing, spin);
    let steps = (seconds / (1.0 / 120.0)).ceil().clamp(1.0, 16.0);
    let dt = seconds / steps;
    for _ in 0..steps as usize {
        let pull = rate * rate * (wanted - swing) - 2.0 * settle * rate * spin;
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
    let still = frame.is_some_and(|frame| frame.kind == MoveKind::Hang);
    let caught = hanging.is_some() && !run.hung;
    run.hung = hanging.is_some();
    if caught {
        run.clip = None;
        run.dip_speed = 0.0;
    }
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
        run.rock *= ease;
        run.rock_spin *= ease;
    }

    let (_, turned, _) = place.to_scale_rotation_translation();
    let in_world = |point: Vec3| place.transform_point3(point);

    // The body goes on past the clip's hips as the clip stops them.
    let joints = rig.world(pose);
    let length = {
        let [thigh, shin, foot] = bones.legs[0].0;
        let at = |bone: usize| in_world(joints[bone].w_axis.truncate());
        at(thigh).distance(at(shin)) + at(shin).distance(at(foot))
    };
    let clip_y = in_world(joints[bones.hips].w_axis.truncate()).y;
    if still && seconds > 0.0 {
        let speed = run.clip.map(|(was, _)| (clip_y - was) / seconds);
        if let (Some((_, Some(was))), Some(speed)) = (run.clip, speed) {
            let change = speed - was;
            if change.abs() < MOST_CATCH_SPEED {
                run.dip_speed -= change;
            }
        }
        run.clip = Some((clip_y, speed));
        (run.dip, run.dip_speed) =
            sprung(run.dip, run.dip_speed, 0.0, seconds, CATCH, CATCH_SETTLE);
        let most = length * MOST_DIP;
        if run.dip.abs() > most {
            run.dip = run.dip.clamp(-most, most);
            run.dip_speed = 0.0;
        }
    } else {
        let ease = (-seconds / OFF_TIME).exp();
        run.dip *= ease;
        run.dip_speed = 0.0;
        run.clip = None;
    }
    if run.dip.abs() > 1e-5 {
        let in_file = place.inverse().transform_vector3(Vec3::Y * run.dip);
        let parent = rig.bones[bones.hips]
            .parent
            .map_or(glam::Mat4::IDENTITY, |parent| joints[parent]);
        pose[bones.hips].translation += parent.inverse().transform_vector3(in_file);
    }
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

    // The legs rock from the catch: out from a wall under them and back
    // onto it, or on under the ledge with none.
    let on_wall = walls.iter().all(Option::is_some);
    if caught {
        let into = -run.velocity.dot(out);
        let kick = (ROCK * into).clamp(LEAST_ROCK, MOST_ROCK);
        run.rock_spin = if on_wall { -kick } else { kick };
    }
    if hanging.is_some() {
        (run.rock, run.rock_spin) = swung(run.rock, run.rock_spin, 0.0, seconds);
        if on_wall && run.rock > 0.0 && run.rock_spin > 0.0 {
            run.rock = 0.0;
            run.rock_spin *= -BOUNCE;
        }
    }
    let forward_axis = (turned.inverse() * Vec3::Y.cross(out)).normalize_or_zero();
    if run.rock.abs() > 1e-5 {
        for ([thigh, _, _], _) in bones.legs {
            let joints = rig.world(pose);
            crate::ik::turn_bone(
                rig,
                pose,
                &joints,
                thigh,
                Quat::from_axis_angle(forward_axis, run.rock),
            );
        }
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

    /// The clip's hips stopping at the bottom of a catch, the body goes on
    /// a few centimetres past them and comes back without bouncing much.
    #[test]
    fn the_body_goes_on_past_a_catch_and_comes_back() {
        // The default character's hips come into the hang at about 2.3
        // units a second (0.8 m/s) and its legs are about 2.6 units long.
        let (mut dip, mut speed) = (0.0, -2.3);
        let (mut lowest, mut highest) = (0.0_f32, 0.0_f32);
        for _ in 0..90 {
            (dip, speed) = sprung(dip, speed, 0.0, 1.0 / 60.0, CATCH, CATCH_SETTLE);
            lowest = lowest.min(dip);
            highest = highest.max(dip);
        }
        let cm = 35.0;
        assert!(
            (-6.0..-3.0).contains(&(lowest * cm)),
            "goes on {} cm",
            lowest * cm
        );
        assert!(lowest.abs() < 2.6 * MOST_DIP, "within the most: {lowest}");
        assert!(highest * cm < 1.5, "comes back up {} cm", highest * cm);
        assert!(dip.abs() * cm < 0.2, "settled at {} cm", dip * cm);
    }
}
