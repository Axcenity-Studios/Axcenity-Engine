//! E1: a Tool's hold pose (its HoldAnimation over the arms) and its
//! support grip, on the default humanoid (the `character` example's).

use std::path::Path;

use axcenity_assets::{Assets, Rig};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::{Animators, ragdoll};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const STATE_MACHINE: &str = "assets/animations/Dummy/Dummy.statemachine.json";
const HOLD: &str = "assets/animations/Pistol/PistolHold.anim.json";
const FRAME: f64 = 1.0 / 60.0;

fn assets() -> Assets {
    Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"))
}

fn rig_of(assets: &Assets) -> std::sync::Arc<Rig> {
    assets.model_blocking(MODEL).unwrap().rig.clone().unwrap()
}

fn child(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A character Model at `x` with a skinned Body playing the example's idle
/// and an empty Inventory. Returns the Body and the Inventory.
fn character(world: &mut World, x: f32) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, "Character", workspace);
    let body = child(world, ClassName::MeshPart, "Body", model);
    for (name, value) in [
        ("MeshId", Value::String(MODEL.into())),
        ("Size", Value::Vector3(Vector3::new(2.88, 3.78, 0.69))),
        ("Position", Value::Vector3(Vector3::new(x, 0.0, 0.0))),
    ] {
        world.set_property(body, name, value).unwrap();
    }
    let animator = child(world, ClassName::Animator, "Animator", body);
    world
        .set_property(
            animator,
            "StateMachine",
            Value::String(STATE_MACHINE.into()),
        )
        .unwrap();
    let inventory = child(world, ClassName::Inventory, "Inventory", model);
    (body, inventory)
}

/// A Tool with a Handle, holding with the example's pistol hold, in
/// `inventory` and in hand.
fn pistol(world: &mut World, inventory: InstanceId) -> (InstanceId, InstanceId) {
    let tool = child(world, ClassName::Tool, "Pistol", inventory);
    let handle = child(world, ClassName::Part, "Handle", tool);
    world
        .set_property(tool, "HoldAnimation", Value::String(HOLD.into()))
        .unwrap();
    world
        .set_property(tool, "HoldBlendTime", Value::Number(0.0))
        .unwrap();
    world
        .set_property(inventory, "Equipped", Value::Instance(Some(tool)))
        .unwrap();
    (tool, handle)
}

fn bone_at(world: &World, animators: &Animators, rig: &Rig, part: InstanceId, name: &str) -> Vec3 {
    let posed = animators.poses().get(&part).expect("posed");
    let index = rig.bone(name).unwrap_or_else(|| panic!("no bone {name}"));
    let matrix = ragdoll::bone_in_world(world, part, rig, Some(posed), index).unwrap();
    matrix.to_scale_rotation_translation().2
}

fn step(animators: &mut Animators, world: &mut World, assets: &Assets, frames: usize) {
    for _ in 0..frames {
        animators.update(world, assets, FRAME);
    }
}

#[test]
fn a_held_tools_hold_animation_poses_the_arms_and_leaves_the_rest_to_the_body() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    // Two characters side by side, 10 units apart, both idle; one holds
    // the pistol.
    let (plain, _) = character(&mut world, 0.0);
    let (holder, inventory) = character(&mut world, 10.0);
    pistol(&mut world, inventory);
    let mut animators = Animators::new();
    step(&mut animators, &mut world, &assets, 3);
    assert!(animators.take_errors().is_empty());
    let apart = |name: &str| {
        let a = bone_at(&world, &animators, &rig, plain, name);
        let b = bone_at(&world, &animators, &rig, holder, name);
        (b - Vec3::new(10.0, 0.0, 0.0)).distance(a)
    };
    for arm in ["RightLowerArm", "RightHand", "LeftHand"] {
        assert!(apart(arm) > 0.1, "the hold moves the {arm}: {}", apart(arm));
    }
    for rest in ["Hips", "Head", "LeftFoot", "RightLowerLeg"] {
        assert!(
            apart(rest) < 1e-4,
            "the body keeps its {rest}: {}",
            apart(rest)
        );
    }
}

#[test]
fn upper_body_holds_move_the_spine_and_leave_the_legs() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let (plain, _) = character(&mut world, 0.0);
    let (holder, inventory) = character(&mut world, 10.0);
    let (tool, _) = pistol(&mut world, inventory);
    let mut animators = Animators::new();
    let apart = |world: &World, animators: &Animators, name: &str| {
        let a = bone_at(world, animators, &rig, plain, name);
        let b = bone_at(world, animators, &rig, holder, name);
        (b - Vec3::new(10.0, 0.0, 0.0)).distance(a)
    };
    world
        .set_property(tool, "HoldBones", Value::String("UpperBody".into()))
        .unwrap();
    step(&mut animators, &mut world, &assets, 2);
    assert!(
        apart(&world, &animators, "Head") > 1e-3,
        "the head leans with the stance"
    );
    assert!(
        apart(&world, &animators, "LeftFoot") < 1e-4,
        "the legs stay the body's"
    );
}

#[test]
fn the_hold_fades_in_over_its_blend_time_and_out_when_the_tool_is_put_away() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let (plain, _) = character(&mut world, 0.0);
    let (holder, inventory) = character(&mut world, 10.0);
    let (tool, _) = pistol(&mut world, inventory);
    world
        .set_property(tool, "HoldBlendTime", Value::Number(0.2))
        .unwrap();
    let mut animators = Animators::new();
    let off = |world: &World, animators: &Animators| {
        let a = bone_at(world, animators, &rig, plain, "RightHand");
        let b = bone_at(world, animators, &rig, holder, "RightHand");
        (b - Vec3::new(10.0, 0.0, 0.0)).distance(a)
    };
    step(&mut animators, &mut world, &assets, 6);
    let partway = off(&world, &animators);
    step(&mut animators, &mut world, &assets, 10);
    let full = off(&world, &animators);
    assert!(
        partway > 0.01 && partway < full * 0.9,
        "{partway} of {full}"
    );
    world
        .set_property(inventory, "Equipped", Value::Instance(None))
        .unwrap();
    step(&mut animators, &mut world, &assets, 6);
    let leaving = off(&world, &animators);
    assert!(
        leaving > 0.01 && leaving < full,
        "it fades out: {leaving} of {full}"
    );
    step(&mut animators, &mut world, &assets, 10);
    assert!(off(&world, &animators) < 1e-4, "the body's own arms again");
}

#[test]
fn the_left_hand_reaches_the_tools_support_grip_and_lets_go_by_support_hand() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    let (body, inventory) = character(&mut world, 0.0);
    let (tool, handle) = pistol(&mut world, inventory);
    world
        .set_property(tool, "HoldAnimation", Value::String(String::new()))
        .unwrap();
    // Where the handle is doesn't matter here: nothing places it.
    world
        .set_property(
            handle,
            "Position",
            Value::Vector3(Vector3::new(0.8, 1.2, 0.8)),
        )
        .unwrap();
    child(&mut world, ClassName::Attachment, "SupportGrip", handle);
    let mut animators = Animators::new();
    step(&mut animators, &mut world, &assets, 2);
    assert!(animators.take_errors().is_empty());
    let hand = bone_at(&world, &animators, &rig, body, "LeftHand");
    assert!(
        hand.distance(Vec3::new(0.8, 1.2, 0.8)) < 0.02,
        "on the grip: {hand}"
    );
    world
        .set_property(tool, "SupportHand", Value::Number(0.0))
        .unwrap();
    step(&mut animators, &mut world, &assets, 2);
    let free = bone_at(&world, &animators, &rig, body, "LeftHand");
    assert!(
        free.distance(Vec3::new(0.8, 1.2, 0.8)) > 0.2,
        "let go: {free}"
    );
}

#[test]
fn hold_masks_find_the_arms_and_spine_by_name() {
    let assets = assets();
    let rig = rig_of(&assets);
    let names = |mask: &[bool]| -> Vec<String> {
        rig.bones
            .iter()
            .zip(mask)
            .filter(|(_, on)| **on)
            .map(|(bone, _)| bone.name.clone())
            .collect()
    };
    let arms = names(&crate::animators::hold_mask_for_test(&rig, "Arms"));
    for bone in ["LeftUpperArm", "RightHand", "LeftHand"] {
        assert!(arms.iter().any(|name| name == bone), "{bone} in {arms:?}");
    }
    assert!(
        !arms.iter().any(|name| name == "Head" || name == "Hips"),
        "{arms:?}"
    );
    let upper = names(&crate::animators::hold_mask_for_test(&rig, "UpperBody"));
    assert!(upper.iter().any(|name| name == "Head"), "{upper:?}");
    assert!(
        !upper
            .iter()
            .any(|name| name.contains("Leg") || name == "Hips"),
        "{upper:?}"
    );
}

/// Where the bone `name` is in the frame of the bone `of`.
fn bone_in(
    world: &World,
    animators: &Animators,
    rig: &Rig,
    part: InstanceId,
    name: &str,
    of: &str,
) -> Vec3 {
    let posed = animators.poses().get(&part).expect("posed");
    let at = |name: &str| {
        let index = rig.bone(name).unwrap_or_else(|| panic!("no bone {name}"));
        ragdoll::bone_in_world(world, part, rig, Some(posed), index).unwrap()
    };
    (at(of).inverse() * at(name))
        .to_scale_rotation_translation()
        .2
}

#[test]
fn the_fingers_close_round_the_tool_before_the_arm_comes_up_and_the_blend_eases() {
    let assets = assets();
    let rig = rig_of(&assets);
    let tip = rig
        .bones
        .iter()
        .map(|bone| bone.name.as_str())
        .rfind(|name| name.starts_with("RightIndex"))
        .expect("the right index finger's last bone")
        .to_owned();
    let mut world = World::new();
    let (plain, _) = character(&mut world, 0.0);
    let (holder, inventory) = character(&mut world, 10.0);
    let (tool, _) = pistol(&mut world, inventory);
    world
        .set_property(tool, "HoldBlendTime", Value::Number(0.5))
        .unwrap();
    let mut animators = Animators::new();
    // How far the hand (in the world) and the fingertip (in the hand) are
    // from where the plain character has them.
    let off =
        |world: &World, animators: &Animators| {
            let hand = (bone_at(world, animators, &rig, holder, "RightHand")
                - Vec3::new(10.0, 0.0, 0.0))
            .distance(bone_at(world, animators, &rig, plain, "RightHand"));
            let finger = bone_in(world, animators, &rig, holder, &tip, "RightHand")
                .distance(bone_in(world, animators, &rig, plain, &tip, "RightHand"));
            (hand, finger)
        };
    // 3 frames: 10% of the way, eased, so the arm has hardly moved.
    step(&mut animators, &mut world, &assets, 3);
    let early = off(&world, &animators);
    // 9 frames: 30% of the way.
    step(&mut animators, &mut world, &assets, 6);
    let partway = off(&world, &animators);
    step(&mut animators, &mut world, &assets, 30);
    let full = off(&world, &animators);
    assert!(
        full.0 > 0.05 && full.1 > 1e-3,
        "the hold moves the arm and the finger: {full:?}"
    );
    assert!(
        early.0 < full.0 * 0.05,
        "the arm starts gently (eased): {} of {}",
        early.0,
        full.0
    );
    assert!(
        partway.0 < full.0 * 0.4,
        "the arm is partway: {} of {}",
        partway.0,
        full.0
    );
    assert!(
        partway.1 > full.1 * 0.75,
        "the finger is nearly closed: {} of {}",
        partway.1,
        full.1
    );

    // Putting it away: the arm goes first, the fingers stay closed.
    world
        .set_property(inventory, "Equipped", Value::Instance(None))
        .unwrap();
    step(&mut animators, &mut world, &assets, 9);
    let leaving = off(&world, &animators);
    assert!(
        leaving.0 > full.0 * 0.6 && leaving.0 < full.0,
        "the arm is on its way down: {} of {}",
        leaving.0,
        full.0
    );
    assert!(
        leaving.1 > full.1 * 0.95,
        "the finger is still closed: {} of {}",
        leaving.1,
        full.1
    );
    step(&mut animators, &mut world, &assets, 30);
    let gone = off(&world, &animators);
    assert!(
        gone.0 < 1e-4 && gone.1 < 1e-4,
        "the body's own hand again: {gone:?}"
    );
}

/// Plays the example's walk as a track over the idle of the character
/// whose Body is `body`, with `lower_body` (`LowerBodyWeight`).
fn walk_over(world: &mut World, body: InstanceId, lower_body: f64) {
    let animator = world.find_first_child(body, "Animator").unwrap();
    let animation = child(world, ClassName::Animation, "Walk", animator);
    world
        .set_property(
            animation,
            "Clip",
            Value::String("assets/animations/Walking/Walking.anim.json".into()),
        )
        .unwrap();
    let track = world.load_animation(animator, animation).unwrap();
    let order = world.animator_mut(animator).unwrap().start_order();
    let state = world.animation_track_mut(track).unwrap();
    state.playing = true;
    state.time = 0.3;
    state.weight = 1.0;
    state.target_weight = 1.0;
    state.order = order;
    state.lower_body = lower_body;
}

#[test]
fn a_tracks_lower_body_weight_leaves_the_legs_to_what_plays_under_it() {
    let assets = assets();
    let rig = rig_of(&assets);
    let mut world = World::new();
    // Three idle characters 10 units apart: one alone, one with the walk
    // over the whole body, one with it over the upper body only.
    let (plain, _) = character(&mut world, 0.0);
    let (whole, _) = character(&mut world, 10.0);
    let (upper, _) = character(&mut world, 20.0);
    walk_over(&mut world, whole, 1.0);
    walk_over(&mut world, upper, 0.0);
    let mut animators = Animators::new();
    step(&mut animators, &mut world, &assets, 2);
    assert!(animators.take_errors().is_empty());
    let apart = |body: InstanceId, x: f32, name: &str| {
        let a = bone_at(&world, &animators, &rig, plain, name);
        let b = bone_at(&world, &animators, &rig, body, name);
        (b - Vec3::new(x, 0.0, 0.0)).distance(a)
    };
    for leg in ["LeftFoot", "RightLowerLeg"] {
        assert!(apart(whole, 10.0, leg) > 0.05, "the walk moves the {leg}");
        assert!(
            apart(upper, 20.0, leg) < 1e-4,
            "the idle keeps the {leg}: {}",
            apart(upper, 20.0, leg)
        );
    }
    for arm in ["RightHand", "LeftHand"] {
        assert!(apart(upper, 20.0, arm) > 0.02, "the walk swings the {arm}");
    }
}
