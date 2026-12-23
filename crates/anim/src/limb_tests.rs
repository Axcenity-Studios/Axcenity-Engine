//! The anatomical limits and the limb solver on the human base's skeleton
//! (the default humanoid's, built from `HumanParts.glb`).

use std::path::Path;

use axcenity_assets::{Assets, BoneTransform, Rig};
use glam::{Mat4, Quat, Vec3};

use crate::anatomy::{Anatomy, Joint, Range};
use crate::limb::{Limb, Reach, SOFT_START, bones, reach_limb};
use crate::retarget::Side;

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";

fn rig() -> Rig {
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    assets
        .model_blocking(MODEL)
        .unwrap()
        .rig
        .as_deref()
        .unwrap()
        .clone()
}

fn place(world: &[Mat4], bone: usize) -> Vec3 {
    world[bone].w_axis.truncate()
}

/// The bend (degrees) of the hinge at `bone`: its turn from rest about its
/// own axis.
fn bend(anatomy: &Anatomy, rig: &Rig, pose: &[BoneTransform], bone: usize) -> f32 {
    let found = anatomy.at_bone(bone).unwrap();
    let turn = pose[bone].rotation * rig.bones[bone].rest.rotation.inverse();
    crate::twist::twist_angle(turn.normalize(), found.neutral).to_degrees()
}

/// How far (degrees) a limb is folded at `lower`: the angle between its
/// two bones, 0 when straight.
fn fold(world: &[Mat4], [upper, lower, end]: [usize; 3]) -> f32 {
    let thigh = place(world, lower) - place(world, upper);
    let shin = place(world, end) - place(world, lower);
    thigh.angle_between(shin).to_degrees()
}

#[test]
fn the_human_bases_joints_are_all_found_and_its_rest_pose_is_within_them() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    for joint in Joint::ALL {
        if joint == Joint::UpperChest {
            continue;
        }
        assert!(anatomy.get(joint).is_some(), "{joint:?} wasn't found");
    }
    // The body's axes: up +Y, ahead +Z (the file faces +Z), left +X.
    assert!(anatomy.up.dot(Vec3::Y) > 0.99, "{:?}", anatomy.up);
    assert!(anatomy.ahead.dot(Vec3::Z) > 0.99, "{:?}", anatomy.ahead);
    assert!(anatomy.left.dot(Vec3::X) > 0.99, "{:?}", anatomy.left);
    let rest = rig.rest_pose();
    assert_eq!(anatomy.violations(&rig, &rest), vec![]);
}

#[test]
fn joints_turned_past_what_a_body_can_are_brought_back() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest = rig.rest_pose();
    for side in [Side::Left, Side::Right] {
        // A knee bent 40° the wrong way stops 3° past straight.
        let knee = anatomy.get(Joint::Knee(side)).unwrap();
        let mut pose = rest.clone();
        pose[knee.bone].rotation =
            Quat::from_axis_angle(knee.neutral, (-40.0f32).to_radians()) * rest[knee.bone].rotation;
        anatomy.clamp_bone(&rig, &mut pose, knee.bone);
        let bent = bend(&anatomy, &rig, &pose, knee.bone);
        assert!((bent + 3.0).abs() < 0.5, "{side:?} knee at {bent}°");
        // A forearm swung sideways off its hinge goes back onto it.
        let elbow = anatomy.get(Joint::Elbow(side)).unwrap();
        let mut pose = rest.clone();
        let off = elbow.neutral.cross(elbow.rest_dir).normalize();
        pose[elbow.bone].rotation = Quat::from_axis_angle(off, 0.5)
            * Quat::from_axis_angle(elbow.neutral, 1.0)
            * rest[elbow.bone].rotation;
        anatomy.clamp_bone(&rig, &mut pose, elbow.bone);
        assert_eq!(anatomy.violations(&rig, &pose), vec![]);
        let bent = bend(&anatomy, &rig, &pose, elbow.bone);
        assert!((bent - 57.3).abs() < 1.0, "{side:?} elbow at {bent}°");
        // A thigh swung 60° back stops at 20°.
        let hip = anatomy.get(Joint::Hip(side)).unwrap();
        let mut pose = rest.clone();
        let axis = hip.neutral.cross(hip.forward).normalize();
        pose[hip.bone].rotation =
            Quat::from_axis_angle(axis, (-60.0f32).to_radians()) * rest[hip.bone].rotation;
        anatomy.clamp_bone(&rig, &mut pose, hip.bone);
        let dir = pose[hip.bone].rotation * rest[hip.bone].rotation.inverse() * hip.rest_dir;
        let back = (-dir.dot(hip.forward))
            .atan2(dir.dot(hip.neutral))
            .to_degrees();
        assert!((back - 20.0).abs() < 1.0, "{side:?} thigh {back}° back");
    }
    // Both sides hold the same numbers.
    let Range::Swing { out, .. } = Joint::Hip(Side::Left).range() else {
        panic!("a hip swings");
    };
    assert_eq!(
        Joint::Hip(Side::Right).range(),
        Joint::Hip(Side::Left).range()
    );
    assert_eq!(out, 45.0);
}

#[test]
fn an_arm_reaches_with_its_elbow_down_and_on_its_hinge_everywhere_it_can() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest = rig.rest_pose();
    let rest_world = rig.world(&rest);
    for side in [Side::Left, Side::Right] {
        let [upper, lower, end] = bones(&anatomy, Limb::Arm(side)).unwrap();
        let top = place(&rest_world, upper);
        let length = top.distance(place(&rest_world, lower))
            + place(&rest_world, lower).distance(place(&rest_world, end));
        let out = if side == Side::Left {
            Vec3::X
        } else {
            Vec3::NEG_X
        };
        let mut checked = 0;
        // Targets in front of the body and to its side, from the hip to
        // overhead, at 40% to 90% of the arm's length.
        for reach_share in [0.4, 0.6, 0.75, 0.9] {
            for up in [-0.8f32, -0.4, 0.0, 0.4, 0.8] {
                for around in [-0.3f32, 0.0, 0.5, 1.0] {
                    let way =
                        (Vec3::Z * (1.0 - around.abs()) + out * around + Vec3::Y * up).normalize();
                    let target = top + way * length * reach_share;
                    let mut pose = rest.clone();
                    let reached = reach_limb(
                        &anatomy,
                        &rig,
                        &mut pose,
                        Limb::Arm(side),
                        Reach::to(target),
                    );
                    let world = rig.world(&pose);
                    let elbow = place(&world, lower);
                    let hand = place(&world, end);
                    assert_eq!(anatomy.violations(&rig, &pose), vec![], "{side:?} to {way}");
                    assert!(
                        reached,
                        "{side:?} missed {way} at {reach_share} by {}",
                        hand.distance(target)
                    );
                    // The elbow sits below the line from shoulder to hand,
                    // or behind it when the hand is low.
                    let line = (hand - top).normalize();
                    let off = (elbow - top) - line * (elbow - top).dot(line);
                    assert!(
                        off.dot(Vec3::NEG_Y) > -0.2 * off.length() || off.dot(Vec3::NEG_Z) > 0.0,
                        "{side:?} elbow points {off} for {way}"
                    );
                    let bent = bend(&anatomy, &rig, &pose, lower);
                    assert!(bent >= -5.01, "{side:?} elbow bent back {bent}°");
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 80);
    }
}

#[test]
fn a_knee_points_the_way_its_foot_does() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest = rig.rest_pose();
    let rest_world = rig.world(&rest);
    for side in [Side::Left, Side::Right] {
        let [upper, lower, end] = bones(&anatomy, Limb::Leg(side)).unwrap();
        let ankle = place(&rest_world, end);
        // A crouch: the foot lifted toward the hip and a little ahead.
        for (lift, ahead) in [(0.1, 0.0), (0.25, 0.1), (0.4, 0.2), (0.2, -0.15)] {
            let target = ankle + Vec3::Y * lift + Vec3::Z * ahead;
            let mut pose = rest.clone();
            assert!(reach_limb(
                &anatomy,
                &rig,
                &mut pose,
                Limb::Leg(side),
                Reach::to(target)
            ));
            let world = rig.world(&pose);
            let (hip, knee, foot) = (
                place(&world, upper),
                place(&world, lower),
                place(&world, end),
            );
            let line = (foot - hip).normalize();
            let off = (knee - hip) - line * (knee - hip).dot(line);
            assert!(
                off.z > 0.0,
                "{side:?} knee points {off} for a lift of {lift}"
            );
            assert!(bend(&anatomy, &rig, &pose, lower) > 0.0);
            assert_eq!(anatomy.violations(&rig, &pose), vec![]);
        }
    }
}

#[test]
fn a_limb_straightens_smoothly_as_its_target_moves_past_its_reach() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest = rig.rest_pose();
    let rest_world = rig.world(&rest);
    let [upper, lower, end] = bones(&anatomy, Limb::Leg(Side::Left)).unwrap();
    let hip = place(&rest_world, upper);
    let length = hip.distance(place(&rest_world, lower))
        + place(&rest_world, lower).distance(place(&rest_world, end));
    let way = (Vec3::NEG_Y + Vec3::Z * 0.2).normalize();
    let mut last: Option<f32> = None;
    let mut share = 0.85;
    while share < 1.15 {
        let mut pose = rest.clone();
        reach_limb(
            &anatomy,
            &rig,
            &mut pose,
            Limb::Leg(Side::Left),
            Reach::to(hip + way * length * share),
        );
        let bent = fold(&rig.world(&pose), [upper, lower, end]);
        if let Some(last) = last {
            assert!(
                bent <= last + 1e-3,
                "the knee bent again ({last}° to {bent}°) at {share}"
            );
            assert!(
                last - bent < 2.5,
                "the knee snapped {last}° to {bent}° at {share}"
            );
        }
        if share > 1.1 {
            // Still a little bent: never locked straight.
            assert!(bent > 0.2, "{bent}° at {share}");
        }
        if share < SOFT_START - 0.01 {
            let world = rig.world(&pose);
            assert!(place(&world, end).distance(hip + way * length * share) < 1e-3);
        }
        last = Some(bent);
        share += 0.002;
    }
}

#[test]
fn a_turned_hand_turns_the_elbow_instead_of_wringing_the_wrist() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest = rig.rest_pose();
    let rest_world = rig.world(&rest);
    let [upper, lower, end] = bones(&anatomy, Limb::Arm(Side::Right)).unwrap();
    let top = place(&rest_world, upper);
    let target = top + Vec3::new(-0.1, -0.15, 0.4);
    // The hand as the arm leaves it, then turned palm up by 80° about the
    // forearm.
    let mut plain = rest.clone();
    assert!(reach_limb(
        &anatomy,
        &rig,
        &mut plain,
        Limb::Arm(Side::Right),
        Reach::to(target)
    ));
    let world = rig.world(&plain);
    let forearm = (place(&world, end) - place(&world, lower)).normalize();
    let hand_then = world[end].to_scale_rotation_translation().1;
    let wanted = Quat::from_axis_angle(forearm, 80f32.to_radians()) * hand_then;
    let mut pose = rest.clone();
    let reach = Reach {
        end_turn: Some(wanted),
        ..Reach::to(target)
    };
    assert!(reach_limb(
        &anatomy,
        &rig,
        &mut pose,
        Limb::Arm(Side::Right),
        reach
    ));
    let world = rig.world(&pose);
    let hand = world[end].to_scale_rotation_translation().1;
    assert!(hand.angle_between(wanted).to_degrees() < 1.0);
    assert_eq!(anatomy.violations(&rig, &pose), vec![]);
    // The elbow swung round to take some of the turn.
    let swung = place(&world, lower).distance(place(&rig.world(&plain), lower));
    assert!(swung > 0.02, "the elbow moved {swung}");
}
