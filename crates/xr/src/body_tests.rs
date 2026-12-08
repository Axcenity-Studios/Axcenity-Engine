//! Whole-body tracking: torso, elbows and legs solved from body joints,
//! raw rows, mirroring and limb locks.

use axcenity_anim::HumanBone;
use axcenity_assets::BoneTransform;
use glam::{EulerRot, Quat};

use crate::body::synth_frame;
use crate::frame::{RAW_LAYOUT, pack_all, unpack_all};
use crate::solve::{position, rotation};
use crate::tests::{busy_pose, degrees, solver, turn};
use crate::*;

/// The busy pose, also bent at the waist, the shoulders shrugged, one knee
/// raised and the other foot turned out.
fn whole_body(solver: &Solver) -> Vec<BoneTransform> {
    let mut pose = busy_pose(solver, 1.0);
    turn(
        solver,
        &mut pose,
        HumanBone::Spine,
        Quat::from_rotation_x(0.35),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::Chest,
        Quat::from_euler(EulerRot::YXZ, 0.3, 0.1, 0.0),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::LeftShoulder,
        Quat::from_rotation_z(0.2),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::LeftUpperLeg,
        Quat::from_rotation_x(-1.1),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::LeftLowerLeg,
        Quat::from_rotation_x(1.2),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::RightUpperLeg,
        Quat::from_rotation_z(-0.3),
    );
    turn(
        solver,
        &mut pose,
        HumanBone::RightFoot,
        Quat::from_rotation_y(0.5),
    );
    pose
}

#[test]
fn a_tracked_body_solves_back_with_its_spine_elbows_and_legs() {
    let solver = solver();
    let posed = whole_body(&solver);
    let frame = synth_frame(&solver, &posed, 0.0);
    assert!(frame.body.unwrap().has_legs());
    let mut pose = solver.rest_pose();
    solver.solve(&frame, &Calibration::IDENTITY, &mut pose);
    let (want, got) = (solver.rig.world(&posed), solver.rig.world(&pose));
    let rest = solver.rig.world(&solver.rest_pose());
    let mut checked = 0;
    for role in [
        HumanBone::Hips,
        HumanBone::Chest,
        HumanBone::Neck,
        HumanBone::Head,
        HumanBone::LeftUpperArm,
        HumanBone::LeftLowerArm,
        HumanBone::RightLowerArm,
        HumanBone::LeftHand,
        HumanBone::LeftLowerLeg,
        HumanBone::LeftFoot,
        HumanBone::RightLowerLeg,
        HumanBone::RightFoot,
        HumanBone::RightToes,
    ] {
        let Some(bone) = solver.bone(role) else {
            continue;
        };
        let off = position(&want, bone).distance(position(&got, bone));
        assert!(off < 0.02, "{role:?} is {off} m off");
        checked += 1;
    }
    assert!(checked >= 12, "the human has these bones");
    // The knee and foot really moved, and landed.
    let knee = solver.bone(HumanBone::LeftLowerLeg).unwrap();
    assert!(position(&want, knee).distance(position(&rest, knee)) > 0.15);
    let spine = solver.bone(HumanBone::Spine).unwrap();
    assert!(degrees(rotation(&want[spine]), rotation(&got[spine])) < 3.0);
}

#[test]
fn a_body_survives_a_raw_row_and_mirrors_left_for_right() {
    let solver = solver();
    let frame = synth_frame(&solver, &whole_body(&solver), 0.5);
    let read = unpack_all(RAW_LAYOUT, &pack_all(std::slice::from_ref(&frame))).unwrap();
    let (a, b) = (read[0].body.unwrap(), frame.body.unwrap());
    assert_eq!((a.valid, a.tracked), (b.valid, b.tracked));
    for (a, b) in a.joints.iter().zip(&b.joints) {
        assert!(a.position.distance(b.position) < 1e-6);
    }
    // Mirrored, the left knee is where the right one was reflected.
    let mirror = Mirror::facing(&frame).unwrap();
    let flipped = mirror.frame(&frame).body.unwrap();
    let left = flipped.position(BodyJoint::LeftLowerLeg);
    let right = mirror.point(b.position(BodyJoint::RightLowerLeg));
    assert!(left.distance(right) < 1e-5);
    assert_eq!(flipped.valid, b.valid);
}

#[test]
fn a_take_keys_legs_only_with_full_body_tracking_and_only_when_asked() {
    let solver = solver();
    let legs = solver.leg_bone_names();
    assert_eq!(legs.len(), 8);
    let keyed = |frames: &[TrackedFrame], parts: Parts| {
        let options = SolveOptions {
            parts,
            ..SolveOptions::default()
        };
        let (take, _) = solve(&solver, "Walk", frames, &options, 30.0).unwrap();
        take.tracks
            .iter()
            .filter(|track| legs.contains(&track.bone.as_str()))
            .count()
    };
    let posed = whole_body(&solver);
    let with_body: Vec<TrackedFrame> = (0..5)
        .map(|i| synth_frame(&solver, &posed, f64::from(i) * 0.1))
        .collect();
    let without: Vec<TrackedFrame> = (0..5)
        .map(|i| synth::frame(&solver, &posed, f64::from(i) * 0.1))
        .collect();
    assert_eq!(keyed(&with_body, Parts::default()), 8);
    assert_eq!(keyed(&without, Parts::default()), 0, "no body, no leg keys");
    let no_legs = Parts {
        legs: false,
        ..Parts::default()
    };
    assert_eq!(keyed(&with_body, no_legs), 0);
}

#[test]
fn a_locked_leg_keeps_its_shape_on_the_moving_hips() {
    let solver = solver();
    let raised = whole_body(&solver);
    let shape = BodyShape::of(&synth_frame(&solver, &raised, 0.0).body.unwrap());
    // Standing at rest, the hips moving 1 cm a frame.
    let frames: Vec<TrackedFrame> = (0..10)
        .map(|i| {
            let mut frame = synth_frame(&solver, &solver.rest_pose(), f64::from(i) * 0.1);
            let body = frame.body.as_mut().unwrap();
            for joint in &mut body.joints {
                joint.position.x += i as f32 * 0.01;
            }
            frame
        })
        .collect();
    let lock = LimbLock {
        limb: Limb::LeftLeg,
        from: 0.0,
        to: 1.0,
        shape,
    };
    let mut locked = frames.clone();
    apply_limb_locks(&mut locked, std::slice::from_ref(&lock));
    for (i, frame) in locked.iter().enumerate() {
        let body = frame.body.unwrap();
        let hips = *body.joint(BodyJoint::Hips);
        let knee = hips.then(&shape.joints[BodyJoint::LeftLowerLeg as usize]);
        assert!(
            body.position(BodyJoint::LeftLowerLeg)
                .distance(knee.position)
                < 1e-5
        );
        // The other leg is as tracked.
        assert_eq!(
            body.joint(BodyJoint::RightLowerLeg),
            frames[i].body.unwrap().joint(BodyJoint::RightLowerLeg)
        );
    }
}
