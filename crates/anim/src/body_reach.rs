//! Reaching with the whole body (character realism stage 4): a hand or a
//! foot whose arm or leg can't reach its target alone gets help from the
//! spine and the hips, as a person leans and bends to reach.
//!
//! [`lean_toward`] runs before each limb reaches ([`crate::limb`]):
//!
//! 1. **The spine** turns toward what the hands reach for: the turn about
//!    the spine's base that would bring each shoulder within reach, shared
//!    evenly among the spine, chest and upper chest, each held to its
//!    limits ([`crate::anatomy`]), so a body bends and turns no further
//!    than a back does.
//! 2. **The hips** move by what's left (a hand past what the bent spine
//!    gives, a foot past its leg's length), but no further than lets each
//!    foot the animation has on the ground keep it there, so a body
//!    reaching low crouches on bent knees instead of floating.
//! 3. Those **feet** reach back to where they were, turned as they were
//!    as far as the ankle allows (deep in a crouch the heel lifts).
//!
//! The passes repeat a few times, since each changes what the others need.

use axcenity_assets::{BoneTransform, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::anatomy::{Anatomy, Joint};
use crate::ik;
use crate::limb::{self, Limb};
use crate::retarget::Side;

/// A limb's reach counts as within it up to this share of its length:
/// a little short of [`limb::SOFT_START`], so the limb isn't eased.
pub const WITHIN_REACH: f32 = 0.95;
/// How often the spine and hips passes run.
const PASSES: usize = 6;

/// A hand or foot the body helps reach.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyGoal {
    pub limb: Limb,
    /// Where its end goes, in the rig's file space.
    pub target: Vec3,
}

fn place(world: &[Mat4], bone: usize) -> Vec3 {
    world[bone].w_axis.truncate()
}

fn turn(world: &[Mat4], bone: usize) -> Quat {
    world[bone].to_scale_rotation_translation().1.normalize()
}

/// `limb`'s socket bone and its length (socket to hinge to end).
fn reach_of(anatomy: &Anatomy, world: &[Mat4], limb: Limb) -> Option<(usize, f32)> {
    let [upper, lower, end] = limb::bones(anatomy, limb)?;
    let length = place(world, upper).distance(place(world, lower))
        + place(world, lower).distance(place(world, end));
    (length > f32::EPSILON).then_some((upper, length))
}

/// How far, and which way, the socket of `goal`'s limb must move for its
/// end to be within reach ([`WITHIN_REACH`]); zero if it is already.
fn shortfall(anatomy: &Anatomy, world: &[Mat4], goal: &BodyGoal) -> Vec3 {
    let Some((socket, length)) = reach_of(anatomy, world, goal.limb) else {
        return Vec3::ZERO;
    };
    let to = goal.target - place(world, socket);
    let past = to.length() - WITHIN_REACH * length;
    if past > 0.0 {
        to.normalize_or_zero() * past
    } else {
        Vec3::ZERO
    }
}

/// A foot left where the animation has it while the hips move.
struct Planted {
    side: Side,
    /// Where its joint is, and how it's turned, in the rig's file space.
    at: Vec3,
    turn: Quat,
    /// The leg's hip joint bone and its length.
    hip: usize,
    length: f32,
}

/// Leans, turns and lowers `pose`'s body so each of `goals` is within its
/// limb's reach, as far as the spine's limits and the feet left on the
/// ground allow (see the module's notes). The limbs of `goals` aren't
/// moved: they reach afterwards, as they would anyway.
pub fn lean_toward(anatomy: &Anatomy, rig: &Rig, pose: &mut [BoneTransform], goals: &[BodyGoal]) {
    if goals.is_empty() || goals.iter().any(|goal| !goal.target.is_finite()) {
        return;
    }
    let before = pose.to_vec();
    let world = rig.world(pose);
    if goals
        .iter()
        .all(|goal| shortfall(anatomy, &world, goal) == Vec3::ZERO)
    {
        return;
    }
    let planted: Vec<Planted> = [Side::Left, Side::Right]
        .into_iter()
        .filter(|side| !goals.iter().any(|goal| goal.limb == Limb::Leg(*side)))
        .filter_map(|side| {
            let leg = Limb::Leg(side);
            let [hip, _, foot] = limb::bones(anatomy, leg)?;
            let (_, length) = reach_of(anatomy, &world, leg)?;
            Some(Planted {
                side,
                at: place(&world, foot),
                turn: turn(&world, foot),
                hip,
                length,
            })
        })
        .collect();
    let spine: Vec<usize> = [Joint::Spine, Joint::Chest, Joint::UpperChest]
        .into_iter()
        .filter_map(|joint| anatomy.get(joint).map(|found| found.bone))
        .collect();
    for _ in 0..PASSES {
        if let Some(&base) = spine.first() {
            bend_spine(anatomy, rig, pose, &spine, base, goals);
        }
        if !move_hips(anatomy, rig, pose, goals, &planted) {
            continue;
        }
        for foot in &planted {
            replant(anatomy, rig, pose, foot);
        }
    }
    if pose
        .iter()
        .any(|bone| !bone.rotation.is_finite() || !bone.translation.is_finite())
    {
        pose.copy_from_slice(&before);
    }
}

/// Puts a planted foot back where it was, the leg bending as the
/// animation had it (a plain two-bone reach, as foot placement's, so a hip
/// the clip has past its limits stays as the clip has it), turned as it was
/// as far as the ankle bends: deep in a crouch, the heel lifts.
fn replant(anatomy: &Anatomy, rig: &Rig, pose: &mut [BoneTransform], foot: &Planted) {
    let Some([thigh, calf, end]) = limb::bones(anatomy, Limb::Leg(foot.side)) else {
        return;
    };
    let world = rig.world(pose);
    let rest = rig.world(&rig.rest_pose());
    // The knee points the way the foot does.
    let toes = (foot.turn * turn(&rest, end).inverse() * anatomy.ahead).normalize_or_zero();
    let knee = place(&world, calf);
    let pole = knee + toes * knee.distance(place(&world, thigh));
    ik::reach_toward(rig, pose, &[calf, thigh], end, foot.at, Some(pole));
    let world = rig.world(pose);
    let parent = ik::parent_turn(rig, &world, end);
    pose[end].rotation = (parent.inverse() * foot.turn).normalize();
    anatomy.clamp_bone(rig, pose, end);
}

/// Turns the spine's bones (`spine`, from `base` up) toward the hands'
/// goals: each takes an even share of the turn about `base` that brings
/// the shoulders within reach, then is held to its limits.
fn bend_spine(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &mut [BoneTransform],
    spine: &[usize],
    base: usize,
    goals: &[BodyGoal],
) {
    let world = rig.world(pose);
    let pivot = place(&world, base);
    // The shoulders' joints and where each would have to be.
    let (mut from, mut to, mut count) = (Vec3::ZERO, Vec3::ZERO, 0.0);
    for goal in goals {
        let Limb::Arm(_) = goal.limb else {
            continue;
        };
        let Some((socket, _)) = reach_of(anatomy, &world, goal.limb) else {
            continue;
        };
        let at = place(&world, socket);
        from += at;
        to += at + shortfall(anatomy, &world, goal);
        count += 1.0;
    }
    if count == 0.0 || from.distance(to) < 1e-6 * count {
        return;
    }
    let (Some(from), Some(to)) = (
        ((from / count) - pivot).try_normalize(),
        ((to / count) - pivot).try_normalize(),
    ) else {
        return;
    };
    let share = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), 1.0 / spine.len() as f32);
    for &bone in spine {
        let world = rig.world(pose);
        ik::turn_bone(rig, pose, &world, bone, share);
        anatomy.clamp_bone(rig, pose, bone);
    }
}

/// Moves the hips by what the goals still lack (their shortfalls, summed),
/// then back as far as each planted foot needs to stay in its leg's reach.
/// Returns whether they moved.
fn move_hips(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &mut [BoneTransform],
    goals: &[BodyGoal],
    planted: &[Planted],
) -> bool {
    let world = rig.world(pose);
    let wanted: Vec3 = goals
        .iter()
        .map(|goal| shortfall(anatomy, &world, goal))
        .sum();
    if wanted.length_squared() < 1e-12 {
        return false;
    }
    // Each planted foot's hip joint must stay within its leg's reach of
    // the foot: put the moved hip joint back on that sphere, a few rounds
    // so the two feet agree.
    let mut moved = wanted;
    for _ in 0..4 {
        for foot in planted {
            let hip = place(&world, foot.hip) + moved;
            let room = foot.length * limb::SOFT_START.min(0.99);
            let off = hip - foot.at;
            if off.length() > room {
                moved += foot.at + off.normalize() * room - hip;
            }
        }
    }
    let hips = anatomy.hips;
    let into_parent = rig.bones[hips]
        .parent
        .map_or(Mat4::IDENTITY, |parent| world[parent].inverse());
    pose[hips].translation += into_parent.transform_vector3(moved);
    true
}
