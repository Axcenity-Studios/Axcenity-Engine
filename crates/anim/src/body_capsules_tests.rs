//! The human base's body capsules: fitted to its skin, and following a
//! pose.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Value, Vector3, World};
use glam::Vec3;

use crate::Animators;
use crate::body_capsules::{BodyCapsules, BodyPart, Capsule};
use crate::retarget::Side;

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
}

fn named<'a>(capsules: &'a [Capsule], bone: &str) -> &'a Capsule {
    capsules
        .iter()
        .find(|capsule| capsule.bone == bone)
        .unwrap_or_else(|| panic!("no capsule for {bone}"))
}

#[test]
fn the_human_base_is_sixteen_capsules_as_thick_as_its_skin() {
    let assets = assets();
    let model = assets.model_blocking(MODEL).unwrap();
    let rig = model.rig.as_deref().unwrap();
    let shape = BodyCapsules::of(&model).unwrap();
    assert_eq!(shape.capsules.len(), 16);
    let parts: Vec<BodyPart> = shape.capsules.iter().map(|c| c.part).collect();
    for part in [
        BodyPart::Hips,
        BodyPart::Head,
        BodyPart::Hand(Side::Left),
        BodyPart::Foot(Side::Right),
    ] {
        assert!(parts.contains(&part), "{part:?}");
    }
    // In the file's space (metres for the human base): about a person's.
    let capsules = shape.at_rest(rig);
    let radius = |bone: &str| named(&capsules, bone).radius;
    let length = |bone: &str| {
        let capsule = named(&capsules, bone);
        capsule.a.distance(capsule.b)
    };
    for (bone, low, high) in [
        ("Head", 0.07, 0.11),
        ("LeftUpperArm", 0.035, 0.065),
        ("LeftLowerArm", 0.025, 0.05),
        ("LeftHand", 0.015, 0.04),
        ("LeftUpperLeg", 0.055, 0.1),
        ("LeftLowerLeg", 0.035, 0.065),
        ("LeftFoot", 0.02, 0.05),
    ] {
        let r = radius(bone);
        assert!((low..=high).contains(&r), "{bone}'s radius {r}");
    }
    assert!(
        (0.12..0.25).contains(&length("LeftHand")),
        "hand {}",
        length("LeftHand")
    );
    assert!(
        (0.12..0.3).contains(&length("LeftFoot")),
        "foot {}",
        length("LeftFoot")
    );
    // The two sides match.
    for bone in [
        "UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot",
    ] {
        let (left, right) = (
            radius(&format!("Left{bone}")),
            radius(&format!("Right{bone}")),
        );
        assert!(
            (left - right).abs() < 0.1 * left,
            "{bone}: {left} against {right}"
        );
    }
    // The hips' and chest's capsules lie across the body.
    let across = |bone: &str| {
        let capsule = named(&capsules, bone);
        (capsule.b - capsule.a).normalize().dot(Vec3::X).abs()
    };
    assert!(across("Hips") > 0.9);
}

#[test]
fn a_posed_characters_capsules_are_where_its_bones_are_in_the_world() {
    let assets = assets();
    let mut world = World::new();
    let part = world.create(ClassName::MeshPart).unwrap();
    world
        .set_property(part, "MeshId", Value::String(MODEL.into()))
        .unwrap();
    world
        .set_property(part, "Size", Value::Vector3(Vector3::new(2.88, 3.78, 0.69)))
        .unwrap();
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(10.0, 2.0, -4.0)),
        )
        .unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world
        .set_property(
            animator,
            "StateMachine",
            Value::String("assets/animations/Dummy/Dummy.statemachine.json".into()),
        )
        .unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    let mut animators = Animators::new();
    for _ in 0..3 {
        animators.update(&mut world, &assets, 1.0 / 60.0);
    }
    let capsules = animators
        .body_capsules(&world, &assets, part)
        .expect("posed");
    assert_eq!(capsules.len(), 16);
    let head = named(&capsules, "Head");
    let foot = named(&capsules, "LeftFoot");
    // Standing at (10, 2, -4) in a 3.78 tall box: head up top, feet below.
    assert!(head.a.y > 3.0 && foot.a.y < 1.0, "{head:?} {foot:?}");
    assert!((head.a.x - 10.0).abs() < 0.5 && (head.a.z + 4.0).abs() < 0.5);
    // Each capsule starts at its bone.
    let rig = assets
        .model_blocking(MODEL)
        .unwrap()
        .rig
        .as_deref()
        .unwrap()
        .clone();
    let posed = animators.poses().get(&part).unwrap();
    let place = crate::ragdoll::placement_with(&world, part, glam::Mat4::IDENTITY).unwrap();
    let shoulder =
        place.transform_point3(posed.bones()[rig.bone("LeftUpperArm").unwrap()].position);
    assert!(named(&capsules, "LeftUpperArm").a.distance(shoulder) < 1e-4);
}

#[test]
fn a_thighs_side_narrows_to_the_knee_and_the_hips_side_is_narrower_than_the_seat() {
    let assets = assets();
    let model = assets.model_blocking(MODEL).unwrap();
    let shape = BodyCapsules::of(&model).unwrap();
    let thigh = BodyPart::Thigh(Side::Left);
    let (top, knee) = (
        shape.side_radius(thigh, 0.1).unwrap(),
        shape.side_radius(thigh, 0.9).unwrap(),
    );
    assert!(
        top > knee + 0.01,
        "the thigh's side: {top} at the top, {knee} at the knee"
    );
    // The hips' capsule runs from hip joint to hip joint: what lies out
    // past its ends is their side, the seat and belly don't count.
    let hips = shape
        .capsules
        .iter()
        .find(|c| c.part == BodyPart::Hips)
        .unwrap();
    let side = shape.side_radius(BodyPart::Hips, 1.0).unwrap();
    assert!((0.03..0.15).contains(&side), "the hips' side {side}");
    assert!(side < hips.sides.iter().copied().fold(0.0, f32::max) + 1e-6);
}

#[test]
fn an_arm_swung_into_the_thigh_turns_out_and_one_clear_of_it_stays() {
    let assets = assets();
    let model = assets.model_blocking(MODEL).unwrap();
    let rig = model.rig.as_deref().unwrap();
    let shape = BodyCapsules::of(&model).unwrap();
    let map = crate::retarget::HumanoidMap::detect(&rig.bones);
    let arms = [
        map.get(crate::retarget::HumanBone::LeftUpperArm).unwrap(),
        map.get(crate::retarget::HumanBone::RightUpperArm).unwrap(),
    ];
    let gaps = |pose: &axcenity_assets::Pose| {
        let places: Vec<Vec3> = rig
            .world(pose)
            .iter()
            .map(|m| m.w_axis.truncate())
            .collect();
        crate::arms_clear::gaps(&shape, &shape.place_parts(&places, glam::Mat4::IDENTITY))
    };
    // At rest (the A-pose) the hands hang well out: nothing turns.
    let mut pose = rig.rest_pose();
    let before = gaps(&pose);
    assert!(before.iter().all(|gap| *gap > 0.0), "{before:?}");
    assert_eq!(
        crate::arms_clear::keep_clear(rig, &shape, &mut pose, arms, None),
        [0.0; 2]
    );
    // Each arm swung down and in across the body, the hand into the
    // thigh: it turns back out until it's clear.
    for (k, arm) in arms.into_iter().enumerate() {
        let world = rig.world(&pose);
        let out = if k == 0 { 1.0 } else { -1.0 };
        let shoulder = world[arm].w_axis.truncate();
        let hand = world[map
            .get(if k == 0 {
                crate::retarget::HumanBone::LeftHand
            } else {
                crate::retarget::HumanBone::RightHand
            })
            .unwrap()]
        .w_axis
        .truncate();
        // Down past straight, a little across the middle.
        let wanted = Vec3::new(-0.02 * out, -1.0, 0.0);
        let turn = glam::Quat::from_rotation_arc((hand - shoulder).normalize(), wanted.normalize());
        crate::ik::turn_bone(rig, &mut pose, &world, arm, turn);
    }
    let swung = gaps(&pose);
    assert!(swung.iter().all(|gap| *gap < -0.02), "swung in: {swung:?}");
    let turned = crate::arms_clear::keep_clear(rig, &shape, &mut pose, arms, None);
    let after = gaps(&pose);
    assert!(
        turned.iter().all(|angle| *angle > 0.05),
        "turned {turned:?}"
    );
    assert!(after.iter().all(|gap| *gap > -0.002), "after: {after:?}");
}
