//! A device following a server animates the characters it sees (Paul's
//! draft 6 review, 2026-12-21): the server's Humanoids ask for Walk and
//! Idle, but those requests aren't sent, so a joined device played Idle
//! for good and its characters slid along the ground in it.

use std::path::{Path, PathBuf};

use axcenity_assets::Assets;
use axcenity_character::MoveInput;
use axcenity_core::bench::Laps;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

const STATE_MACHINE: &str = "assets/animations/Character/Character.statemachine.json";
const FRAME: f64 = 1.0 / 60.0;

/// A device that has joined a server, where `.1` is another player's
/// character (which its device moves, so this one's controllers leave it
/// alone, as `net`'s `other_characters` says).
struct Joined(Sim, InstanceId);

impl HostIo for Joined {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }

    fn following(&self) -> bool {
        true
    }

    fn character_motion(&mut self, _seconds: f32) -> MoveInput {
        self.0
            .characters
            .set_players(None, std::collections::BTreeSet::from([self.1]));
        MoveInput::default()
    }
}

/// A project folder with Insert > Character's state machine: its states,
/// each an empty clip.
fn project(tag: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-sim-following-{}-{tag}",
        axcenity_platform::process_id()
    ));
    let animations = folder.join("assets/animations/Character");
    std::fs::create_dir_all(&animations).unwrap();
    let mut states = Vec::new();
    for name in axcenity_character::rig::CHARACTER_STATES {
        let clip = format!("assets/animations/Character/{name}.anim.json");
        let text =
            r#"{ "format_version": 2, "duration": 1.0, "loop": true, "tracks": [], "events": [] }"#;
        std::fs::write(folder.join(&clip), text).unwrap();
        states.push(format!(
            r#"{{ "name": "{name}", "motion": {{ "clip": "{clip}" }}, "speed": 1.0, "position": [0, 0] }}"#
        ));
    }
    let machine = format!(
        r#"{{ "format_version": 2, "parameters": [{{ "type": "Number", "name": "Speed", "default": 0.0 }}], "default_state": "Idle", "states": [{}], "transitions": [] }}"#,
        states.join(", ")
    );
    std::fs::write(Path::new(&folder).join(STATE_MACHINE), machine).unwrap();
    folder
}

fn moved(world: &mut World, parts: &[InstanceId], by: Vector3) {
    for &part in parts {
        let at = world
            .get(part)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(Vector3::new(at.x + by.x, at.y + by.y, at.z + by.z)),
            )
            .unwrap();
    }
}

/// Another player's character, as the server's updates move it on this
/// device, walks while it goes and stands when it stops; and the device
/// makes nothing in it (the pieces a Humanoid lacks are the server's to
/// make).
#[test]
fn a_joined_device_plays_walk_and_idle_for_the_characters_it_sees() {
    let folder = project("walk-idle");
    let mut world = World::new();
    let character =
        axcenity_character::rig::character(&mut world, Vector3::new(0.0, 0.0, 0.0), STATE_MACHINE);
    let health = world.find_first_child(character, "Health").unwrap();
    world.destroy(health).unwrap();
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let animator = world.find_first_child(character, "Animator").unwrap();
    let parts: Vec<InstanceId> = world
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::Part)
        .collect();

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut device = Joined(Sim::new(world, scripts, assets), character);
    // The player's frame: its network receive is where a frame learns that
    // the device follows a server.
    let schedule = Schedule::for_host(Hosts::PLAYER);
    let frame = |device: &mut Joined, by: Vector3| {
        moved(&mut device.0.world, &parts, by);
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::PLAYER, device),
            &mut Laps::start(),
        );
    };
    let state = |device: &Joined| {
        device
            .0
            .world
            .animator(animator)
            .unwrap()
            .current_state
            .clone()
    };
    for _ in 0..10 {
        frame(&mut device, Vector3::new(0.0, 0.0, 0.0));
    }
    assert_eq!(state(&device), "Idle");
    // 16 units a second, the controller's WalkSpeed.
    for _ in 0..30 {
        frame(&mut device, Vector3::new(0.0, 0.0, -16.0 / 60.0));
    }
    assert_eq!(state(&device), "Walk", "before: Idle, sliding");
    let speed = match device
        .0
        .world
        .animator(animator)
        .unwrap()
        .parameters
        .get("Speed")
    {
        Some(axcenity_core::Parameter::Number(speed)) => *speed,
        other => panic!("{other:?}"),
    };
    assert!(speed > 12.0, "the walk's Speed: {speed}");
    for _ in 0..20 {
        frame(&mut device, Vector3::new(0.0, 0.0, 0.0));
    }
    assert_eq!(state(&device), "Idle");
    let world = &device.0.world;
    assert!(
        world.find_first_child(character, "Health").is_none(),
        "a joined device makes nothing in a replica"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// A remote character gets a synthesized `TrajectoryIntent` from its
/// replicated motion (instead of zero velocity) and stays smoothly in Walk
/// across brief 1-2 frame network packet stalls without flickering to Idle.
#[test]
fn a_joined_device_synthesizes_remote_intent_and_resists_packet_stalls() {
    let folder = project("intent-stall");
    let mut world = World::new();
    let character =
        axcenity_character::rig::character(&mut world, Vector3::new(0.0, 0.0, 0.0), STATE_MACHINE);
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let animator = world.find_first_child(character, "Animator").unwrap();
    let parts: Vec<InstanceId> = world
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::Part)
        .collect();

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut device = Joined(Sim::new(world, scripts, assets), character);
    let schedule = Schedule::for_host(Hosts::PLAYER);
    let frame = |device: &mut Joined, by: Vector3| {
        moved(&mut device.0.world, &parts, by);
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::PLAYER, device),
            &mut Laps::start(),
        );
    };

    for _ in 0..30 {
        frame(&mut device, Vector3::new(0.0, 0.0, -16.0 / 60.0));
    }
    let intent = device
        .0
        .world
        .animator(animator)
        .unwrap()
        .intent
        .expect("remote character should receive a synthesized trajectory intent");
    assert!(
        intent.velocity.z < -12.0,
        "expected remote intent velocity along -Z, got {:?}",
        intent.velocity
    );
    assert!(
        intent.facing.is_some(),
        "moving remote character should provide facing for trajectory matching"
    );

    // Two consecutive zero-delta frames (network packet jitter) must not snap back to Idle.
    for _ in 0..2 {
        frame(&mut device, Vector3::new(0.0, 0.0, 0.0));
        assert_eq!(
            device.0.world.animator(animator).unwrap().current_state,
            "Walk",
            "brief network stall should not flicker remote character back to Idle"
        );
    }

    let _ = std::fs::remove_dir_all(&folder);
}

/// A remote character that jumps on the server plays Jump while rising,
/// Fall while descending, and returns to ground locomotion on landing,
/// while walking up a normal slope stays in Walk.
#[test]
fn a_joined_device_plays_jump_and_fall_for_remote_characters() {
    let folder = project("jump-fall");
    let mut world = World::new();
    let character =
        axcenity_character::rig::character(&mut world, Vector3::new(0.0, 0.0, 0.0), STATE_MACHINE);
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    let animator = world.find_first_child(character, "Animator").unwrap();
    let parts: Vec<InstanceId> = world
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::Part)
        .collect();

    let assets = Assets::new(&folder);
    let mut scripts = crate::script_runtime();
    scripts.set_assets(assets.clone());
    let mut device = Joined(Sim::new(world, scripts, assets), character);
    let schedule = Schedule::for_host(Hosts::PLAYER);
    let frame = |device: &mut Joined, by: Vector3| {
        moved(&mut device.0.world, &parts, by);
        schedule.run(
            &mut FrameCtx::new(FRAME, Hosts::PLAYER, device),
            &mut Laps::start(),
        );
    };
    let state = |device: &Joined| {
        device
            .0
            .world
            .animator(animator)
            .unwrap()
            .current_state
            .clone()
    };

    // Walking up a 30-degree slope (horiz 14 u/s, vy 8 u/s) stays in Walk.
    for _ in 0..20 {
        frame(&mut device, Vector3::new(0.0, 8.0 / 60.0, -14.0 / 60.0));
    }
    assert_eq!(state(&device), "Walk");

    // Jump takeoff (vy 22 u/s) enters Jump.
    for _ in 0..5 {
        frame(&mut device, Vector3::new(0.0, 22.0 / 60.0, -12.0 / 60.0));
    }
    assert_eq!(state(&device), "Jump");

    // Descending enters Fall.
    for _ in 0..5 {
        frame(&mut device, Vector3::new(0.0, -14.0 / 60.0, -12.0 / 60.0));
    }
    assert_eq!(state(&device), "Fall");

    // Landing while moving returns to Walk.
    for _ in 0..5 {
        frame(&mut device, Vector3::new(0.0, 0.0, -12.0 / 60.0));
    }
    assert_eq!(state(&device), "Walk");

    let _ = std::fs::remove_dir_all(&folder);
}
