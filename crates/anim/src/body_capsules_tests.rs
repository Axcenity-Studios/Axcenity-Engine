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
