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
fn project() -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("axcenity-sim-following-{}", std::process::id()));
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
    let folder = project();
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
