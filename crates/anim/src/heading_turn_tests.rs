//! Movement stage 4: a walk turned toward where it goes (`heading_turn.rs`),
//! on the default humanoid's skeleton.

use std::path::Path;
use std::sync::Arc;

use axcenity_assets::{Assets, Rig};
use axcenity_core::Vector3;
use axcenity_core::locomotion::{MoveFrame, MoveKind};
use glam::{Mat4, Quat};

use crate::anatomy::{Anatomy, Joint};
use crate::files::HeadingTurn;
use crate::heading_turn::{EASE, MOST, SHORTER, Turning, apply, shortening, wanted};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";

fn rig() -> Arc<Rig> {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
        .model_blocking(MODEL)
        .unwrap()
        .rig
        .clone()
        .unwrap()
}

/// Which way `bone` faces about up, radians from rest (positive left).
fn facing(anatomy: &Anatomy, world: &[Mat4], rest: &[Mat4], bone: usize) -> f32 {
    let turn = |m: &Mat4| m.to_scale_rotation_translation().1;
    let moved = turn(&world[bone]) * turn(&rest[bone]).inverse();
    let ahead = moved * anatomy.ahead;
    let ahead = (ahead - anatomy.up * ahead.dot(anatomy.up)).normalize();
    anatomy
        .ahead
        .cross(ahead)
        .dot(anatomy.up)
        .atan2(anatomy.ahead.dot(ahead))
}

fn walking(heading: f32) -> MoveFrame {
    MoveFrame {
        kind: MoveKind::Walk,
        velocity: Vector3::new(0.0, 0.0, -5.0),
        grounded: true,
        heading: Some(heading),
        ..MoveFrame::default()
    }
}

#[test]
fn a_strafe_turns_the_hips_toward_it_and_the_chest_back_ahead() {
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let rest_pose = rig.rest_pose();
    let rest = rig.world(&rest_pose);
    // Strafing right (-90°): the hips turn as far as they go, to the right.
    let angle = wanted(
        Some(HeadingTurn::Ahead),
        Some(&walking(-90f32.to_radians())),
    );
    assert!((angle + MOST).abs() < 1e-5, "{angle}");
    let mut turning = Turning::default();
    let mut turn = None;
    for _ in 0..60 {
        turn = turning.step(&rig, angle, 0.0, 1.0 / 60.0);
    }
    let mut pose = rest_pose.clone();
    apply(&rig, &mut pose, turn.as_ref().unwrap());
    let world = rig.world(&pose);
    let hips = facing(&anatomy, &world, &rest, anatomy.hips);
    assert!(
        (hips + MOST).abs() < 0.02,
        "hips face {}°",
        hips.to_degrees()
    );
    for joint in [Joint::UpperChest, Joint::Head] {
        let bone = anatomy.get(joint).unwrap().bone;
        let faces = facing(&anatomy, &world, &rest, bone);
        assert!(
            faces.abs() < 0.02,
            "{joint:?} faces {}°",
            faces.to_degrees()
        );
    }
    // The feet went round with the hips: the left foot is now further to
    // the right of where it stood than ahead of it.
    let foot = anatomy
        .get(Joint::Ankle(crate::retarget::Side::Left))
        .unwrap()
        .bone;
    let hip_at = rest[anatomy.hips].w_axis.truncate();
    let before = rest[foot].w_axis.truncate() - hip_at;
    let after = world[foot].w_axis.truncate() - world[anatomy.hips].w_axis.truncate();
    let turned = Quat::from_axis_angle(anatomy.up, -MOST) * before;
    assert!(
        after.distance(turned) < 0.02 * before.length().max(1.0),
        "{after} vs {turned}"
    );
}

#[test]
fn only_a_walk_on_the_ground_turns_and_a_backward_walk_turns_toward_behind() {
    let back = walking(170f32.to_radians());
    // A backward walk going 170° round (to the left, behind) turns 10° the
    // other way: toward the way straight behind it goes.
    let angle = wanted(Some(HeadingTurn::Back), Some(&back));
    assert!(
        (angle - (-10f32).to_radians()).abs() < 1e-4,
        "{}",
        angle.to_degrees()
    );
    // A forward walk backing away doesn't turn at all, as before.
    assert_eq!(wanted(Some(HeadingTurn::Ahead), Some(&back)), 0.0);
    // No heading set on the state, in the air, or standing: no turn.
    assert_eq!(wanted(None, Some(&walking(1.0))), 0.0);
    let jumping = MoveFrame {
        grounded: false,
        kind: MoveKind::Jump,
        ..walking(1.0)
    };
    assert_eq!(wanted(Some(HeadingTurn::Ahead), Some(&jumping)), 0.0);
    let standing = MoveFrame {
        heading: None,
        ..walking(0.0)
    };
    assert_eq!(wanted(Some(HeadingTurn::Ahead), Some(&standing)), 0.0);
    // It eases in: after one ease time it's about 63% of the way.
    let rig = rig();
    let mut turning = Turning::default();
    let mut turn = None;
    let frames = (EASE * 60.0).round() as usize;
    for _ in 0..frames {
        turn = turning.step(&rig, 0.5, 0.0, 1.0 / 60.0);
    }
    assert!(turn.is_some());
    // And lets go once it isn't wanted.
    for _ in 0..120 {
        turn = turning.step(&rig, 0.0, 0.0, 1.0 / 60.0);
    }
    assert!(turn.is_none());
}

/// Going sideways at a walk the steps are a share shorter and as much
/// quicker; going ahead, or at a jog, they are as played.
#[test]
fn a_sideways_walk_takes_shorter_quicker_steps() {
    let ahead = Some(HeadingTurn::Ahead);
    let sideways = shortening(ahead, Some(&walking(-90f32.to_radians())));
    assert!((sideways - SHORTER).abs() < 1e-5, "{sideways}");
    let half = shortening(ahead, Some(&walking(30f32.to_radians())));
    assert!((half - SHORTER / 2.0).abs() < 1e-4, "{half}");
    assert_eq!(shortening(ahead, Some(&walking(0.0))), 0.0);
    let jogging = MoveFrame {
        velocity: Vector3::new(-12.0, 0.0, 0.0),
        ..walking(-90f32.to_radians())
    };
    assert_eq!(shortening(ahead, Some(&jogging)), 0.0);
    assert_eq!(shortening(None, Some(&walking(1.5))), 0.0);
    // The legs swing in by the share; the clock runs as much faster.
    let rig = rig();
    let anatomy = Anatomy::of(&rig).unwrap();
    let mut turning = Turning::default();
    let mut turn = None;
    for _ in 0..120 {
        turn = turning.step(&rig, 0.0, SHORTER, 1.0 / 60.0);
    }
    assert!((turning.quicker() - 1.0 / f64::from(1.0 - SHORTER)).abs() < 1e-3);
    let hip = anatomy
        .get(Joint::Hip(crate::retarget::Side::Left))
        .unwrap()
        .bone;
    let mut pose = rig.rest_pose();
    let forward = Quat::from_axis_angle(anatomy.up.cross(anatomy.ahead).normalize(), 0.5);
    pose[hip].rotation = forward * pose[hip].rotation;
    let rest = rig.bones[hip].rest.rotation;
    apply(&rig, &mut pose, turn.as_ref().unwrap());
    let swung = pose[hip].rotation.angle_between(rest);
    assert!((swung - 0.5 * (1.0 - SHORTER)).abs() < 0.01, "{swung}");
}
