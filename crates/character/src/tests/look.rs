//! `LookAround` and `LookTarget` (2026-12-25): where a character's head
//! looks while it plays.

use axcenity_anim::{Animators, ragdoll};
use axcenity_assets::{Assets, Rig};
use axcenity_core::{ClassName, InstanceId, PartType, Value, Vector3, World};
use glam::Vec3;

use super::{FRAME, solid};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const HEIGHT: f32 = 3.78;

fn assets() -> Assets {
    Assets::new(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"),
    )
}

fn floor(world: &mut World) {
    solid(
        world,
        PartType::Block,
        Vector3::new(400.0, 2.0, 400.0),
        Vector3::new(0.0, -1.0, 0.0),
    );
}

/// A skinned character standing at `at` with a controller; returns the
/// MeshPart and the controller.
fn character(world: &mut World, at: Vec3, around: bool) -> (InstanceId, InstanceId) {
    let part = world.create(ClassName::MeshPart).unwrap();
    for (name, value) in [
        ("MeshId", Value::String(MODEL.into())),
        ("Size", Value::Vector3(Vector3::new(2.88, HEIGHT, 0.69))),
        (
            "Position",
            Value::Vector3(Vector3::new(at.x, HEIGHT * 0.5, at.z)),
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
        .set_property(controller, "LookAround", Value::Bool(around))
        .unwrap();
    world.set_parent(controller, Some(part)).unwrap();
    (part, controller)
}

fn rig_of(assets: &Assets) -> std::sync::Arc<Rig> {
    assets.model_blocking(MODEL).unwrap().rig.clone().unwrap()
}

fn bone_turn(
    world: &World,
    animators: &Animators,
    rig: &Rig,
    part: InstanceId,
    posed: bool,
) -> glam::Quat {
    let pose = animators
        .poses()
        .get(&part)
        .filter(|_| posed)
        .map(|posed| &**posed);
    ragdoll::bone_in_world(world, part, rig, pose, rig.bone("Head").unwrap())
        .unwrap()
        .to_scale_rotation_translation()
        .1
}

/// The way the character faces, flat.
fn facing(world: &World, rig: &Rig, part: InstanceId) -> Vec3 {
    let at = |name: &str| {
        ragdoll::bone_in_world(world, part, rig, None, rig.bone(name).unwrap())
            .unwrap()
            .to_scale_rotation_translation()
            .2
    };
    let foot = rig.bone("LeftFoot").unwrap();
    let toe = rig
        .bones
        .iter()
        .position(|bone| bone.parent == Some(foot))
        .unwrap();
    let toward = at(&rig.bones[toe].name) - at("LeftFoot");
    Vec3::new(toward.x, 0.0, toward.z).normalize()
}

/// How far the head is turned to the character's left from how it rests,
/// in degrees, and how far up.
fn head_look(world: &World, animators: &Animators, rig: &Rig, part: InstanceId) -> (f32, f32) {
    let rest = bone_turn(world, animators, rig, part, false);
    let now = bone_turn(world, animators, rig, part, true);
    let ahead = facing(world, rig, part);
    let looking = now * rest.inverse() * ahead;
    let left = Vec3::Y.cross(ahead);
    let yaw = looking.dot(left).atan2(looking.dot(ahead)).to_degrees();
    let pitch = looking.y.asin().to_degrees();
    (yaw, pitch)
}

fn head_at(world: &World, rig: &Rig, part: InstanceId) -> Vec3 {
    ragdoll::bone_in_world(world, part, rig, None, rig.bone("Head").unwrap())
        .unwrap()
        .to_scale_rotation_translation()
        .2
}

fn run(world: &mut World, assets: &Assets, animators: &mut Animators, frames: usize) {
    for _ in 0..frames {
        animators.update(world, assets, f64::from(FRAME));
    }
    assert!(animators.take_errors().is_empty());
}

/// A marker part at `at`.
fn marker(world: &mut World, at: Vec3) -> InstanceId {
    solid(
        world,
        PartType::Block,
        Vector3::new(0.2, 0.2, 0.2),
        Vector3::new(at.x, at.y, at.z),
    )
}

#[test]
fn a_look_target_turns_the_head_toward_it_within_its_limits_and_one_behind_is_given_up() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    floor(&mut world);
    // LookAround off: a LookTarget works anyway.
    let (part, controller) = character(&mut world, Vec3::ZERO, false);
    let mut animators = Animators::default();
    run(&mut world, &assets, &mut animators, 2);
    let ahead = facing(&world, &rig, part);
    let left = Vec3::Y.cross(ahead);
    let head = head_at(&world, &rig, part);

    // 45 degrees to the left and a little up.
    let target = marker(&mut world, head + (ahead + left) * 6.0 + Vec3::Y * 1.5);
    world
        .set_property(controller, "LookTarget", Value::Instance(Some(target)))
        .unwrap();
    run(&mut world, &assets, &mut animators, 90);
    let (yaw, pitch) = head_look(&world, &animators, &rig, part);
    assert!(
        (yaw - 45.0).abs() < 4.0,
        "the head looks 45 degrees left: {yaw}"
    );
    assert!(pitch > 5.0 && pitch < 15.0, "and a little up: {pitch}");

    // Far round to the side: held at the limit.
    let side = marker(&mut world, head + (left * 3.0 - ahead * 0.6) * 3.0);
    world
        .set_property(controller, "LookTarget", Value::Instance(Some(side)))
        .unwrap();
    run(&mut world, &assets, &mut animators, 90);
    let (yaw, _) = head_look(&world, &animators, &rig, part);
    assert!((yaw - 75.0).abs() < 4.0, "held at 75 degrees: {yaw}");

    // Right behind: it gives up and faces ahead.
    let behind = marker(&mut world, head - ahead * 6.0);
    world
        .set_property(controller, "LookTarget", Value::Instance(Some(behind)))
        .unwrap();
    run(&mut world, &assets, &mut animators, 120);
    let (yaw, pitch) = head_look(&world, &animators, &rig, part);
    assert!(yaw.abs() < 1.0 && pitch.abs() < 1.0, "ahead: {yaw} {pitch}");
}

#[test]
fn looking_around_a_character_notices_someone_near_and_in_front_of_it() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    floor(&mut world);
    let (part, _) = character(&mut world, Vec3::ZERO, true);
    let ahead = facing(&world, &rig, part);
    let left = Vec3::Y.cross(ahead);
    // Someone 8 units off, to the front left.
    character(&mut world, (ahead + left).normalize() * 8.0, false);
    let mut animators = Animators::default();
    let mut most: f32 = 0.0;
    for _ in 0..(30 * 10) {
        run(&mut world, &assets, &mut animators, 6);
        most = most.max(head_look(&world, &animators, &rig, part).0);
    }
    assert!(most > 35.0, "it looked at them at some point: {most}");
}

#[test]
fn the_players_own_character_looks_where_the_camera_looks_and_others_dont() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    floor(&mut world);
    let (part, _) = character(&mut world, Vec3::ZERO, true);
    let ahead = facing(&world, &rig, part);
    let right = ahead.cross(Vec3::Y);
    let camera = |animators: &mut Animators, own: Option<InstanceId>| {
        let look = (ahead + right * 0.6).normalize();
        animators.set_viewer(
            Some(Vector3::new(0.0, 6.0, 10.0)),
            Some(Vector3::new(look.x, look.y, look.z)),
        );
        animators.set_own_character(own);
    };
    let mut animators = Animators::default();
    camera(&mut animators, Some(part));
    run(&mut world, &assets, &mut animators, 90);
    let (yaw, _) = head_look(&world, &animators, &rig, part);
    assert!(yaw < -25.0, "looks to the right with the camera: {yaw}");

    // Without LookAround it looks ahead.
    let mut world = World::new();
    floor(&mut world);
    let (part, _) = character(&mut world, Vec3::ZERO, false);
    let mut animators = Animators::default();
    camera(&mut animators, Some(part));
    run(&mut world, &assets, &mut animators, 90);
    let (yaw, pitch) = head_look(&world, &animators, &rig, part);
    assert!(yaw.abs() < 0.5 && pitch.abs() < 0.5, "{yaw} {pitch}");
}
