//! `BodyLean` (2026-12-25): the body leans the way the character moves.

use axcenity_anim::{Animators, ragdoll};
use axcenity_assets::Rig;
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use glam::Vec3;

use super::{FRAME, solid};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const HEIGHT: f32 = 3.78;

fn assets() -> axcenity_assets::Assets {
    axcenity_assets::Assets::new(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"),
    )
}

fn character(world: &mut World, lean: f64) -> InstanceId {
    solid(
        world,
        PartType::Block,
        Vector3::new(400.0, 2.0, 400.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
    let part = world.create(ClassName::MeshPart).unwrap();
    for (name, value) in [
        ("MeshId", Value::String(MODEL.into())),
        ("Size", Value::Vector3(Vector3::new(2.88, HEIGHT, 0.69))),
        (
            "Position",
            Value::Vector3(Vector3::new(0.0, HEIGHT * 0.5, 0.0)),
        ),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(part, name, value).unwrap();
    }
    world.set_parent(part, Some(world.workspace())).unwrap();
    let animator = world.create(ClassName::Animator).unwrap();
    world.set_parent(animator, Some(part)).unwrap();
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world
        .set_property(controller, "BodyLean", Value::Number(lean))
        .unwrap();
    world.set_parent(controller, Some(part)).unwrap();
    part
}

fn joint(world: &World, animators: &Animators, rig: &Rig, part: InstanceId, name: &str) -> Vec3 {
    let posed = animators.poses().get(&part).map(|posed| &**posed);
    ragdoll::bone_in_world(world, part, rig, posed, rig.bone(name).unwrap())
        .unwrap()
        .to_scale_rotation_translation()
        .2
}

/// Where the neck is from the hips, across the ground.
fn chest_from_hips(world: &World, animators: &Animators, rig: &Rig, part: InstanceId) -> Vec3 {
    let chest = joint(world, animators, rig, part, "Neck");
    let hips = joint(world, animators, rig, part, "Hips");
    Vec3::new(chest.x - hips.x, 0.0, chest.z - hips.z)
}

/// The way the character faces: where its toes point.
fn facing(world: &World, animators: &Animators, rig: &Rig, part: InstanceId) -> Vec3 {
    let foot = rig.bone("LeftFoot").unwrap();
    let toe = rig
        .bones
        .iter()
        .position(|bone| bone.parent == Some(foot))
        .unwrap();
    let toe = joint(world, animators, rig, part, &rig.bones[toe].name);
    let ankle = joint(world, animators, rig, part, "LeftFoot");
    Vec3::new(toe.x - ankle.x, 0.0, toe.z - ankle.z).normalize()
}

fn place(world: &mut World, part: InstanceId, at: Vec3) {
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(at.x, HEIGHT * 0.5, at.z)),
        )
        .unwrap();
}

/// Runs `frames` frames with the box at `path(t)` (seconds).
fn drive(
    world: &mut World,
    assets: &axcenity_assets::Assets,
    animators: &mut Animators,
    part: InstanceId,
    frames: usize,
    path: impl Fn(f32) -> Vec3,
) {
    for frame in 0..frames {
        place(world, part, path(frame as f32 * FRAME));
        animators.update(world, assets, f64::from(FRAME));
    }
    assert!(animators.take_errors().is_empty());
}

#[test]
fn setting_off_leans_the_body_forward_and_a_turn_banks_it_inward() {
    let assets = assets();
    let rig = assets.model_blocking(MODEL).unwrap().rig.clone().unwrap();
    let mut world = World::new();
    let part = character(&mut world, 1.0);
    let mut animators = Animators::default();
    drive(&mut world, &assets, &mut animators, part, 10, |_| {
        Vec3::ZERO
    });
    let ahead = facing(&world, &animators, &rig, part);
    let upright = chest_from_hips(&world, &animators, &rig, part);

    // Setting off along the way it faces at 80 units a second squared.
    drive(&mut world, &assets, &mut animators, part, 12, |t| {
        ahead * 40.0 * t * t
    });
    let leaned = chest_from_hips(&world, &animators, &rig, part) - upright;
    assert!(
        leaned.dot(ahead) > 0.04,
        "the chest leans forward over the hips: {leaned} along {ahead}"
    );

    // Running in a circle of radius 8 at 24 units a second, centre to its
    // right, a while after the start so the speed-up is gone.
    let right = ahead.cross(Vec3::Y);
    let centre = right * 8.0;
    let circle = |t: f32| {
        let angle = t * 3.0;
        centre - right * 8.0 * angle.cos() + ahead * 8.0 * angle.sin()
    };
    let mut world2 = World::new();
    let part2 = character(&mut world2, 1.0);
    let mut animators2 = Animators::default();
    drive(&mut world2, &assets, &mut animators2, part2, 40, circle);
    let banked = chest_from_hips(&world2, &animators2, &rig, part2) - upright;
    let at = circle(39.0 * FRAME);
    let inward = Vec3::new(centre.x - at.x, 0.0, centre.z - at.z).normalize();
    assert!(
        banked.dot(inward) > 0.04,
        "the chest banks toward the turn's centre: {banked}, inward {inward}"
    );

    // Standing still again, it comes back upright.
    drive(
        &mut world2,
        &assets,
        &mut animators2,
        part2,
        60,
        move |_| at,
    );
    let back = chest_from_hips(&world2, &animators2, &rig, part2) - upright;
    assert!(back.length() < 0.01, "upright again: {back}");
}

#[test]
fn with_body_lean_at_zero_moving_leans_nothing() {
    let assets = assets();
    let rig = assets.model_blocking(MODEL).unwrap().rig.clone().unwrap();
    let mut world = World::new();
    let part = character(&mut world, 0.0);
    let mut animators = Animators::default();
    drive(&mut world, &assets, &mut animators, part, 10, |_| {
        Vec3::ZERO
    });
    let upright = chest_from_hips(&world, &animators, &rig, part);
    drive(&mut world, &assets, &mut animators, part, 12, |t| {
        Vec3::new(40.0 * t * t, 0.0, 0.0)
    });
    let moved = chest_from_hips(&world, &animators, &rig, part) - upright;
    assert!(moved.length() < 1e-3, "{moved}");
}
