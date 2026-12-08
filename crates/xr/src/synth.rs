//! Tracked frames made from a posed rig: what a headset would report if the
//! wearer were the character. Tests solve these back and compare, and a
//! demo can play a take through the whole recording path without a
//! headset. Frames are in the rig's file space ([`Calibration::IDENTITY`]).
//!
//! [`Calibration::IDENTITY`]: crate::Calibration::IDENTITY

use axcenity_anim::{Digit, HumanBone, Segment, Side};
use axcenity_assets::BoneTransform;
use glam::{Mat4, Quat, Vec3};

use crate::frame::{HAND_JOINTS, Hand, HandJoint, HandSide, Pose, TrackedFrame};
use crate::solve::{Solver, finger_joints, frame_match, position, rotation, segment_direction};

/// What a headset would track at `time` if the wearer stood in `pose` (the
/// solver's rig, bone by bone): the head between the eyes, and both hands'
/// 26 joints (a hand whose index, middle and little fingers have no bones
/// isn't tracked).
pub fn frame(solver: &Solver, pose: &[BoneTransform], time: f64) -> TrackedFrame {
    let world = solver.rig.world(pose);
    let head = solver.bone(HumanBone::Head).map(|head| {
        let turn = rotation(&world[head]) * rotation(&solver.rest_world[head]).inverse();
        let eye = position(&world, head) + turn * (solver.eye - position(&solver.rest_world, head));
        // OpenXR looks along -Z with +Y up.
        let looking =
            frame_match(Vec3::NEG_Z, Vec3::Y, solver.forward, Vec3::Y).unwrap_or(Quat::IDENTITY);
        Pose::new(eye, (turn * looking).normalize())
    });
    TrackedFrame {
        time,
        head,
        hands: HandSide::BOTH.map(|side| hand(solver, &world, side)),
        controllers: [None, None],
        body: None,
    }
}

fn hand(solver: &Solver, world: &[Mat4], side: HandSide) -> Option<Hand> {
    let (hand_role, side_role) = match side {
        HandSide::Left => (HumanBone::LeftHand, Side::Left),
        HandSide::Right => (HumanBone::RightHand, Side::Right),
    };
    let wrist_bone = solver.bone(hand_role)?;
    let (along, back) = solver.rig_hand_frame(world, side)?;
    let wrist = position(world, wrist_bone);
    let mut joints = [Pose::IDENTITY; HAND_JOINTS];
    let mut place = |joint: HandJoint, at: Vec3, direction: Vec3| {
        let orientation =
            frame_match(Vec3::NEG_Z, Vec3::Y, direction, back).unwrap_or(Quat::IDENTITY);
        joints[joint as usize] = Pose::new(at, orientation);
    };
    place(HandJoint::Wrist, wrist, along);
    place(HandJoint::Palm, wrist + along * 0.5, along);
    for (finger, digit) in Digit::ALL.into_iter().enumerate() {
        let chain = &solver.fingers[side.index()][finger];
        let tracked = finger_joints(digit);
        // The joints at the start of each segment, then the tip.
        let mut points = Vec::with_capacity(4);
        for segment in 0..3 {
            let Some(bone) = chain.bones[segment] else {
                break;
            };
            points.push((
                position(world, bone),
                segment_direction(world, chain, segment),
            ));
        }
        if points.len() < 3 {
            continue;
        }
        let distal = chain.bones[2]
            .map(|bone| position(world, bone))
            .unwrap_or(wrist);
        let tip = match (chain.ends[2], segment_direction(world, chain, 2)) {
            (Some(end), _) => position(world, end),
            (None, Some(direction)) => {
                let length =
                    segment_direction(&solver.rest_world, chain, 1).map_or(0.02, Vec3::length);
                distal + direction.normalize_or_zero() * length
            }
            (None, None) => distal,
        };
        for (index, (at, direction)) in points.iter().enumerate() {
            place(tracked[index], *at, direction.unwrap_or(along));
        }
        place(tracked[3], tip, points[2].1.unwrap_or(along));
        // The other fingers' metacarpals: their bone if the rig has one
        // between the hand and the knuckle, else part way along the palm.
        if digit != Digit::Thumb {
            let knuckle = points[0].0;
            let metacarpal = chain.bones[0]
                .and_then(|bone| solver.rig.bones[bone].parent)
                .filter(|&parent| parent != wrist_bone)
                .map_or(wrist.lerp(knuckle, 0.35), |parent| position(world, parent));
            let joint = match digit {
                Digit::Index => HandJoint::IndexMetacarpal,
                Digit::Middle => HandJoint::MiddleMetacarpal,
                Digit::Ring => HandJoint::RingMetacarpal,
                _ => HandJoint::LittleMetacarpal,
            };
            place(joint, metacarpal, knuckle - metacarpal);
        }
    }
    // A finger the rig doesn't have can't be tracked: leave the hand out
    // rather than report joints at the origin.
    let has = |digit| {
        solver
            .bone(HumanBone::Finger(side_role, digit, Segment::Proximal))
            .is_some()
    };
    (has(Digit::Index) && has(Digit::Middle) && has(Digit::Little)).then_some(Hand::new(joints))
}
