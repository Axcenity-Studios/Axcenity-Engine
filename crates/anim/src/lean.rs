//! A character controller's `BodyLean` (2026-12-25, characters reacting to
//! their surroundings): the body leans the way a moving body does, worked
//! out each frame from how the character's box moves, after the Animator's
//! pose and before the feet are planted.
//!
//! - **Into turns**: a turn pushes the body sideways (the centripetal
//!   acceleration); the body banks toward the inside of the turn, more the
//!   faster and tighter it is.
//! - **Speeding up and slowing down**: setting off leans the body forward,
//!   pulling up leans it back.
//! - **Up and down slopes and stairs**: walking up leans it forward into
//!   the climb, walking down a little back. Not in the air: a body falling
//!   or jumping (its box speeding downward by about gravity) doesn't lean
//!   for its climb.
//!
//! The lean goes to the spine, chest and upper chest in even shares, and
//! the head turns back half of it so the eyes stay about level, as people
//! keep them. With `FootPlacement` on, the hips take a quarter of it too
//! (the feet are planted again after, so they stay where they stand).
//! `BodyLean` (0 to 1) is how much of the lean is used; 0 is none.
//!
//! The pure part, what lean a motion asks for, is [`lean_for`].

use axcenity_assets::{Pose, Rig};
use axcenity_core::{InstanceId, Value, World};
use glam::{Quat, Vec2, Vec3};

use crate::ragdoll;
use crate::retarget::{HumanBone, HumanoidMap};

/// What share of an acceleration's own lean (the angle a body leans to
/// stand against it) a body speeding up or slowing down takes, and what
/// share of a turn's.
const SPEED_SHARE: f32 = 0.5;
const TURN_SHARE: f32 = 0.6;
/// What share of the slope it climbs a body leans forward going up, and
/// back going down.
const UPHILL_SHARE: f32 = 0.3;
const DOWNHILL_SHARE: f32 = 0.15;
/// A body slower than this across (units a second) leans for no slope.
const SLOPE_SPEED: f32 = 2.0;
/// The most a body leans forward or back, and to the side, in radians.
const MOST_FORWARD: f32 = 0.24;
const MOST_SIDEWAYS: f32 = 0.28;
/// How fast the box's speed is followed, the acceleration taken from it,
/// and the lean eased, in seconds.
const VELOCITY_TIME: f32 = 0.05;
const ACCELERATION_TIME: f32 = 0.12;
const LEAN_TIME: f32 = 0.1;
/// A box that moved faster than this (units a second) was put somewhere,
/// not moved: the lean starts again from still.
const TELEPORT_SPEED: f32 = 400.0;
/// The share of the lean the head turns back, and the share the hips take
/// when the feet are planted after.
const HEAD_LEVEL: f32 = 0.5;
const HIPS_SHARE: f32 = 0.25;
/// Gravity when the Workspace doesn't say.
const GRAVITY: f32 = 196.2;

/// How much of BodyLean is left by what the character does
/// ([`crate::hands::Moving`]): none while its hands hold on (a vault, a
/// climb, a hang) or a hit has taken control (a stagger, knocked down),
/// and less by as much as a fight move owns the pose.
pub(crate) fn share_left(moving: &crate::hands::Moving) -> f32 {
    if moving
        .frame
        .is_some_and(|frame| frame.kind.holds_on() || frame.kind.interrupted())
    {
        return 0.0;
    }
    let combat = if moving.combat.is_finite() {
        moving.combat.clamp(0.0, 1.0)
    } else {
        0.0
    };
    1.0 - combat
}

/// How far a body leans, in radians: forward (positive) or back, and to
/// its right (positive) or left, for one moving at `velocity` and speeding
/// up by `acceleration` (units a second, and a second squared, in the
/// world), facing `forward` (flat), under `gravity`.
pub(crate) fn lean_for(velocity: Vec3, acceleration: Vec3, forward: Vec3, gravity: f32) -> Vec2 {
    let forward = Vec3::new(forward.x, 0.0, forward.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y);
    let gravity = gravity.max(1.0);
    let across = Vec3::new(acceleration.x, 0.0, acceleration.z);
    let mut ahead = (across.dot(forward) / gravity).atan() * SPEED_SHARE;
    let side = (across.dot(right) / gravity).atan() * TURN_SHARE;
    let speed = Vec2::new(velocity.x, velocity.z).length();
    // Falling or jumping, the box speeds downward by about gravity.
    let in_air = acceleration.y < -0.5 * gravity;
    if speed > SLOPE_SPEED && !in_air {
        let climb = (velocity.y / speed).atan();
        ahead += climb
            * if climb > 0.0 {
                UPHILL_SHARE
            } else {
                DOWNHILL_SHARE
            };
    }
    Vec2::new(
        ahead.clamp(-MOST_FORWARD, MOST_FORWARD),
        side.clamp(-MOST_SIDEWAYS, MOST_SIDEWAYS),
    )
}

/// The bones a lean turns, and the way the skeleton faces, found once per
/// model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LeanBones {
    hips: usize,
    /// The spine's bones from the hips up (spine, chest, upper chest).
    spine: Vec<usize>,
    head: Option<usize>,
    /// The way the toes point at rest, in the file's space.
    forward: Vec3,
}

impl LeanBones {
    /// A humanoid skeleton's, or `None` for one with no spine.
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let map = HumanoidMap::detect(&rig.bones);
        let spine: Vec<usize> = [HumanBone::Spine, HumanBone::Chest, HumanBone::UpperChest]
            .into_iter()
            .filter_map(|role| map.get(role))
            .collect();
        if spine.is_empty() {
            return None;
        }
        Some(Self {
            hips: map.get(HumanBone::Hips)?,
            spine,
            head: map.get(HumanBone::Head),
            forward: crate::feet::rig_forward(rig).unwrap_or(Vec3::Z),
        })
    }
}

/// Where a character's lean has got to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Run {
    /// Where its box was at the last update.
    last: Option<Vec3>,
    velocity: Vec3,
    acceleration: Vec3,
    /// The lean now, forward and to the right, in radians.
    lean: Vec2,
}

impl Run {
    /// Whether the body still leans, so it's posed until it's upright.
    pub(crate) fn busy(&self) -> bool {
        self.lean.length() > 1e-4
    }
}

/// The controller's `BodyLean` (0 to 1) for the skinned MeshPart `owner`,
/// or `None` with no controller.
pub(crate) fn wanted(world: &World, owner: InstanceId) -> Option<f32> {
    let mut at = Some(owner);
    while let Some(id) = at.filter(|&id| id != world.workspace()) {
        let instance = world.get(id)?;
        for &child in instance.children() {
            let Some(child) = world.get(child) else {
                continue;
            };
            if child.class().is_character_controller() {
                let amount = child.property("BodyLean").and_then(Value::as_number);
                return Some(amount.unwrap_or(0.0).clamp(0.0, 1.0) as f32);
            }
        }
        at = instance.parent();
    }
    None
}

/// Leans the body of the skinned MeshPart `owner` in `pose` by `amount` of
/// the lean its motion asks for (0 eases it upright). `hips` says the feet
/// are planted after, so the hips may lean too.
#[allow(clippy::too_many_arguments)]
pub(crate) fn lean(
    world: &World,
    owner: InstanceId,
    rig: &Rig,
    bones: &LeanBones,
    pose: &mut Pose,
    run: &mut Run,
    amount: f32,
    hips: bool,
    dt: f64,
) {
    let seconds = dt as f32;
    let Some(at) = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .map(ragdoll::to_vec3)
    else {
        return;
    };
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let (_, turned, _) = place.to_scale_rotation_translation();
    if seconds > 0.0 {
        let moved = run.last.map(|last| (at - last) / seconds);
        match moved {
            Some(velocity) if velocity.length() <= TELEPORT_SPEED => {
                let follow = 1.0 - (-seconds / VELOCITY_TIME).exp();
                let before = run.velocity;
                run.velocity += (velocity - run.velocity) * follow;
                let speeding = (run.velocity - before) / seconds;
                let follow = 1.0 - (-seconds / ACCELERATION_TIME).exp();
                run.acceleration += (speeding - run.acceleration) * follow;
            }
            _ => {
                run.velocity = Vec3::ZERO;
                run.acceleration = Vec3::ZERO;
            }
        }
        run.last = Some(at);
        let gravity = world
            .get(world.workspace())
            .and_then(|workspace| workspace.property("Gravity"))
            .and_then(Value::as_number)
            .map_or(GRAVITY, |gravity| gravity as f32);
        let forward = turned * bones.forward;
        let wanted = lean_for(run.velocity, run.acceleration, forward, gravity) * amount;
        let follow = 1.0 - (-seconds / LEAN_TIME).exp();
        run.lean += (wanted - run.lean) * follow;
        if run.lean.length() <= 1e-4 {
            run.lean = Vec2::ZERO;
        }
    }
    if run.lean == Vec2::ZERO {
        return;
    }

    // The lean in the world, about the way the character faces.
    let forward = turned * bones.forward;
    let forward = Vec3::new(forward.x, 0.0, forward.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z);
    let right = forward.cross(Vec3::Y);
    let top = Vec3::Y + forward * run.lean.x.tan() + right * run.lean.y.tan();
    let Some(top) = top.try_normalize() else {
        return;
    };
    let (axis, angle) = Quat::from_rotation_arc(Vec3::Y, top).to_axis_angle();
    // The same turn about the file's axes.
    let axis = (turned.inverse() * axis).normalize_or_zero();
    if axis == Vec3::ZERO || !angle.is_finite() {
        return;
    }
    let world_pose = rig.world(pose);
    let turn = |pose: &mut Pose, bone: usize, share: f32| {
        let parent = rig.bones[bone].parent.map_or(Quat::IDENTITY, |parent| {
            world_pose[parent].to_scale_rotation_translation().1
        });
        let here = Quat::from_axis_angle(parent.inverse() * axis, angle * share);
        if let Some(local) = pose.get_mut(bone) {
            local.rotation = (here * local.rotation).normalize();
        }
    };
    let hips_share = if hips { HIPS_SHARE } else { 0.0 };
    if hips_share > 0.0 {
        turn(pose, bones.hips, hips_share);
    }
    let each = (1.0 - hips_share) / bones.spine.len() as f32;
    for &bone in &bones.spine {
        turn(pose, bone, each);
    }
    if let Some(head) = bones.head {
        turn(pose, head, -HEAD_LEVEL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: f32 = GRAVITY;

    #[test]
    fn standing_still_leans_nowhere() {
        assert_eq!(lean_for(Vec3::ZERO, Vec3::ZERO, Vec3::NEG_Z, G), Vec2::ZERO);
    }

    #[test]
    fn setting_off_leans_forward_and_pulling_up_leans_back() {
        let ahead = Vec3::NEG_Z;
        let off = lean_for(Vec3::ZERO, ahead * 80.0, ahead, G);
        assert!(off.x > 0.1 && off.y.abs() < 1e-6, "{off}");
        let stop = lean_for(ahead * 16.0, -ahead * 80.0, ahead, G);
        assert!(stop.x < -0.1, "{stop}");
    }

    #[test]
    fn a_turn_banks_toward_its_inside_and_a_tighter_one_more() {
        // Running toward -Z, turning right (toward +X): the body is pushed
        // toward the inside of the turn, its right.
        let velocity = Vec3::NEG_Z * 32.0;
        let gentle = lean_for(velocity, Vec3::X * 40.0, Vec3::NEG_Z, G);
        let tight = lean_for(velocity, Vec3::X * 120.0, Vec3::NEG_Z, G);
        assert!(gentle.y > 0.05, "{gentle}");
        assert!(tight.y > gentle.y, "{tight} > {gentle}");
        let left = lean_for(velocity, Vec3::NEG_X * 40.0, Vec3::NEG_Z, G);
        assert!((left.y + gentle.y).abs() < 1e-6, "turning left mirrors it");
    }

    #[test]
    fn walking_uphill_leans_forward_downhill_a_little_back_and_never_past_the_limits() {
        let up = lean_for(Vec3::new(0.0, 8.0, -16.0), Vec3::ZERO, Vec3::NEG_Z, G);
        let down = lean_for(Vec3::new(0.0, -8.0, -16.0), Vec3::ZERO, Vec3::NEG_Z, G);
        assert!(up.x > 0.0 && down.x < 0.0 && up.x > -down.x, "{up} {down}");
        let hard = lean_for(
            Vec3::new(0.0, 0.0, -32.0),
            Vec3::new(1e5, 0.0, 1e5),
            Vec3::NEG_Z,
            G,
        );
        assert!(hard.x.abs() <= MOST_FORWARD + 1e-6 && hard.y.abs() <= MOST_SIDEWAYS + 1e-6);
    }

    #[test]
    fn a_jump_or_fall_leans_for_no_climb() {
        let rising = lean_for(
            Vec3::new(0.0, 40.0, -16.0),
            Vec3::new(0.0, -G, 0.0),
            Vec3::NEG_Z,
            G,
        );
        assert!(rising.x.abs() < 1e-6, "{rising}");
    }

    #[test]
    fn holding_on_a_hit_and_a_fight_move_take_the_lean_away() {
        use crate::hands::Moving;
        use axcenity_core::locomotion::{MoveFrame, MoveKind};
        let doing = |kind, combat| Moving {
            frame: Some(MoveFrame {
                kind,
                ..Default::default()
            }),
            combat,
        };
        assert_eq!(share_left(&Moving::default()), 1.0);
        assert_eq!(share_left(&doing(MoveKind::Run, 0.0)), 1.0);
        assert_eq!(share_left(&doing(MoveKind::Run, 0.25)), 0.75);
        for kind in [MoveKind::Vault, MoveKind::Hang, MoveKind::Stagger, MoveKind::Down] {
            assert_eq!(share_left(&doing(kind, 0.0)), 0.0, "{kind:?}");
        }
    }
}
