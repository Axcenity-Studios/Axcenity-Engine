//! Hit reactions on the human base: a blow moves the body the way it's hit,
//! more for a light part than a heavy one, and the body springs back.

use std::path::Path;

use axcenity_assets::{Assets, Rig};
use glam::{Mat4, Vec3};

use crate::hit_reaction::{Blow, Flinch, HitBody};

fn rig() -> Rig {
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    let model = assets
        .model_blocking("assets/models/Humanoid/Humanoid.glb")
        .unwrap();
    model.rig.as_deref().unwrap().clone()
}

/// A body per main bone at rest, from the bone to its first child, weighing
/// what a person's part does (of 70).
fn bodies(rig: &Rig, joints: &[Mat4]) -> Vec<HitBody> {
    let parts = [
        ("Hips", 10.0),
        ("Spine", 10.0),
        ("Chest", 15.0),
        ("Head", 5.6),
        ("LeftUpperArm", 2.0),
        ("LeftLowerArm", 1.1),
        ("RightUpperArm", 2.0),
        ("RightLowerArm", 1.1),
        ("LeftUpperLeg", 7.0),
        ("RightUpperLeg", 7.0),
    ];
    parts
        .iter()
        .filter_map(|&(name, mass)| {
            let bone = rig.bone(name)?;
            let start = joints[bone].w_axis.truncate();
            let child = rig.bones.iter().position(|b| b.parent == Some(bone));
            let end = child.map_or(start + Vec3::Y * 0.2, |c| joints[c].w_axis.truncate());
            Some(HitBody {
                bone,
                centre: (start + end) / 2.0,
                mass,
                length: start.distance(end).max(0.1),
            })
        })
        .collect()
}

fn head_at(rig: &Rig, flinch: &Flinch) -> Vec3 {
    let mut pose = rig.rest_pose();
    flinch.apply(rig, Mat4::IDENTITY, &mut pose);
    rig.world(&pose)[rig.bone("Head").unwrap()]
        .w_axis
        .truncate()
}

#[test]
fn a_blow_to_the_head_jolts_it_the_way_it_was_hit_and_it_springs_back() {
    let rig = rig();
    let joints = rig.world(&rig.rest_pose());
    let bodies = bodies(&rig, &joints);
    let head = rig.bone("Head").unwrap();
    let rest = head_at(&rig, &Flinch::default());
    let top = bodies.iter().find(|b| b.bone == head).unwrap().centre;
    let blow = Vec3::new(1.0, 0.0, 0.0);
    let mut flinch = Flinch::default();
    flinch.hit(
        &rig,
        &joints,
        &bodies,
        Blow {
            bone: head,
            point: top,
            impulse: blow * 20.0,
        },
        1.0,
    );
    assert!(!flinch.is_still());
    let mut furthest = 0.0f32;
    let mut most_turn = 0.0f32;
    for frame in 0..90 {
        flinch.step(1.0 / 60.0);
        let moved = (head_at(&rig, &flinch) - rest).dot(blow);
        if frame < 20 {
            furthest = furthest.max(moved);
        }
        most_turn = flinch.angles().map(|(_, a)| a).fold(most_turn, f32::max);
    }
    assert!(furthest > 0.02, "the head goes with the blow: {furthest}");
    assert!(
        most_turn < 0.61,
        "no joint turns past the flinch's most: {most_turn}"
    );
    assert!(
        flinch.is_still(),
        "and it's back within a second and a half"
    );
    assert!(head_at(&rig, &flinch).distance(rest) < 1.0e-3);
}

#[test]
fn the_same_blow_moves_a_hand_further_than_the_chest() {
    let rig = rig();
    let joints = rig.world(&rig.rest_pose());
    let bodies = bodies(&rig, &joints);
    let blow = Vec3::new(0.0, 0.0, 5.0);
    let peak = |name: &str| {
        let bone = rig.bone(name).unwrap();
        let at = bodies.iter().find(|b| b.bone == bone).unwrap().centre;
        let mut flinch = Flinch::default();
        flinch.hit(
            &rig,
            &joints,
            &bodies,
            Blow {
                bone,
                point: at,
                impulse: blow,
            },
            1.0,
        );
        let mut most = 0.0f32;
        for _ in 0..20 {
            flinch.step(1.0 / 60.0);
            most = flinch.angles().map(|(_, a)| a).fold(most, f32::max);
        }
        most
    };
    let (forearm, chest) = (peak("LeftLowerArm"), peak("Chest"));
    assert!(forearm > 2.0 * chest, "forearm {forearm} vs chest {chest}");
}

#[test]
fn a_hit_on_the_hips_or_with_no_strength_moves_nothing() {
    let rig = rig();
    let joints = rig.world(&rig.rest_pose());
    let bodies = bodies(&rig, &joints);
    let hips = rig.bone("Hips").unwrap();
    let mut flinch = Flinch::default();
    flinch.hit(
        &rig,
        &joints,
        &bodies,
        Blow {
            bone: hips,
            point: Vec3::ZERO,
            impulse: Vec3::X * 50.0,
        },
        1.0,
    );
    let head = rig.bone("Head").unwrap();
    flinch.hit(
        &rig,
        &joints,
        &bodies,
        Blow {
            bone: head,
            point: Vec3::ZERO,
            impulse: Vec3::X * 50.0,
        },
        0.0,
    );
    flinch.hit(
        &rig,
        &joints,
        &bodies,
        Blow {
            bone: head,
            point: Vec3::ZERO,
            impulse: Vec3::NAN,
        },
        1.0,
    );
    assert!(flinch.is_still());
}

#[test]
fn a_body_turned_onto_its_front_lies_face_down_and_onto_its_back_face_up() {
    let rig = rig();
    let pose = rig.rest_pose();
    let hips = rig.bone("Hips").unwrap();
    let lying = |degrees: f32| {
        let place = Mat4::from_rotation_x(degrees.to_radians());
        crate::ragdoll::faces_down(&rig, place, &pose, hips)
    };
    assert!(lying(90.0), "on its front");
    assert!(!lying(-90.0), "on its back");
    assert!(!lying(0.0), "standing");
}
