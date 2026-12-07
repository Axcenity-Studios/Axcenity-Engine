//! Weapons grip finding 9: a Tool's Grip is where the wrist goes on a
//! hand as made, and it moves with the palm when the `HandSize` body
//! slider makes the hand bigger or smaller.

use std::path::Path;

use axcenity_assets::Assets;
use axcenity_core::bench::Laps;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::held_ik_tests::{child, set, world_position};
use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

const MODEL: &str = "assets/models/Humanoid/Humanoid.glb";
const STATE_MACHINE: &str = "assets/animations/Dummy/Dummy.statemachine.json";
const FRAME: f64 = 1.0 / 60.0;

struct Host(Sim);

impl HostIo for Host {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

/// The middle of the right hand's finger roots and the wrist, and the
/// Tool's Grip, for a character whose `HandSize` is `size`, holding a
/// Tool whose Grip is where the wrist goes on a hand as made.
fn palm_and_grip(size: f64) -> (glam::Vec3, glam::Vec3, glam::Vec3) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character");
    let assets = Assets::new(&folder);
    let rig = assets.model_blocking(MODEL).unwrap().rig.clone().unwrap();
    let hand = rig.bone("RightHand").unwrap();
    let roots: Vec<String> = rig
        .bones
        .iter()
        .filter(|bone| bone.parent == Some(hand))
        .map(|bone| bone.name.clone())
        .collect();
    assert!(roots.len() >= 4, "the hand carries its fingers: {roots:?}");
    let mut world = World::new();
    let workspace = world.workspace();
    let character = child(&mut world, ClassName::Model, "Character", workspace);
    let body = child(&mut world, ClassName::MeshPart, "Body", character);
    set(
        &mut world,
        body,
        vec![
            ("MeshId", Value::String(MODEL.into())),
            ("Size", Value::Vector3(Vector3::new(2.88, 3.78, 0.69))),
            ("Position", Value::Vector3(Vector3::new(0.0, 1.89, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );
    world
        .set_attribute(body, "HandSize", Some(Value::Number(size)))
        .unwrap();
    let animator = child(&mut world, ClassName::Animator, "Animator", body);
    set(
        &mut world,
        animator,
        vec![("StateMachine", Value::String(STATE_MACHINE.into()))],
    );
    let socket = |world: &mut World, bone: &str| {
        let id = child(world, ClassName::Attachment, &format!("{bone}Socket"), body);
        world
            .set_attribute(id, "Bone", Some(Value::String(bone.into())))
            .unwrap();
        id
    };
    let wrist = socket(&mut world, "RightHand");
    let fingers: Vec<InstanceId> = roots.iter().map(|root| socket(&mut world, root)).collect();
    let inventory = child(&mut world, ClassName::Inventory, "Inventory", character);
    let tool = child(&mut world, ClassName::Tool, "Pistol", inventory);
    let handle = child(&mut world, ClassName::Part, "Handle", tool);
    set(
        &mut world,
        handle,
        vec![
            ("Size", Value::Vector3(Vector3::new(0.1, 0.3, 0.5))),
            ("CanCollide", Value::Bool(false)),
            ("Anchored", Value::Bool(true)),
        ],
    );
    set(
        &mut world,
        inventory,
        vec![("Equipped", Value::Instance(Some(tool)))],
    );
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut host = Host(Sim::new(world, scripts, assets));
    let schedule = Schedule::for_host(Hosts::TEST);
    for _ in 0..3 {
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::TEST, &mut host),
            &mut Laps::start(),
        );
    }
    let world = &host.0.world;
    let wrist = world_position(world, wrist);
    let roots = fingers
        .iter()
        .map(|&id| world_position(world, id))
        .sum::<glam::Vec3>()
        / fingers.len() as f32;
    ((wrist + roots) * 0.5, world_position(world, handle), wrist)
}

#[test]
fn a_tool_is_held_at_the_palm_whatever_the_hands_size() {
    let (palm, grip, wrist) = palm_and_grip(1.0);
    assert!(
        grip.distance(wrist) < 1e-3,
        "as made, the Grip is at the wrist"
    );
    let made = palm - grip;
    for size in [0.85, 1.15] {
        let (palm, grip, wrist) = palm_and_grip(size);
        let grown = palm.distance(wrist) / made.length();
        assert!(
            (grown - size as f32).abs() < 0.02,
            "the slider makes the palm {grown} times as far from the wrist"
        );
        assert!(
            ((palm - grip).length() - made.length()).abs() < made.length() * 0.01,
            "at HandSize {size} the palm is as far from the Grip as on a hand as made: {} vs {}",
            (palm - grip).length(),
            made.length()
        );
    }
}
