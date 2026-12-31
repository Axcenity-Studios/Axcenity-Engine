//! Checkpoints without a script and falls that don't end the game (the
//! obstacle course walk, 2026-12-31): walking onto a pad makes it your
//! start, a fall brings you back there, and Win or Lose can make a fall,
//! or running out of lives, lose.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, KeyCode, Value, Vector3, World};
use axcenity_script::ScriptRuntime;

use crate::checkpoints::checkpoint_of;
use crate::game_result::LIVES_STAT;
use crate::pickups::stat;
use crate::{script_runtime, step_health};

const FRAME: f64 = 1.0 / 60.0;

const PAD_COLOR: Color3 = Color3::new(0.55, 0.6, 0.7);

fn frames(runtime: &mut ScriptRuntime, world: &mut World, count: usize) {
    for _ in 0..count {
        runtime.step_prompts(world, FRAME);
        runtime.step(world, FRAME);
        step_health(runtime, world, FRAME);
    }
}

fn press_enter(runtime: &mut ScriptRuntime, world: &mut World) {
    for pressed in [true, false] {
        let key = InputKind::Key {
            key: KeyCode::Return,
            pressed,
        };
        runtime.input_events(world, &[InputEvent::new(key)]);
        frames(runtime, world, 1);
    }
    frames(runtime, world, 3);
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    let value = world.get(id).unwrap().property(name).unwrap();
    value.as_number().unwrap()
}

fn color(world: &World, id: InstanceId) -> Color3 {
    match world.get(id).unwrap().property("Color") {
        Some(Value::Color3(color)) => *color,
        other => panic!("not a color: {other:?}"),
    }
}

fn child(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A checkpoint pad as Insert > Checkpoint makes it, lying on the ground
/// at `x`, `z`: its Checkpoint.
fn pad(world: &mut World, name: &str, x: f32, z: f32) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let pad = child(world, ClassName::Part, name, workspace);
    set(
        world,
        pad,
        "Position",
        Value::Vector3(Vector3::new(x, 0.1, z)),
    );
    set(
        world,
        pad,
        "Size",
        Value::Vector3(Vector3::new(6.0, 0.2, 6.0)),
    );
    set(world, pad, "Anchored", Value::Bool(true));
    set(world, pad, "Color", Value::Color3(PAD_COLOR));
    let checkpoint = child(world, ClassName::Checkpoint, "Checkpoint", pad);
    (pad, checkpoint)
}

/// A Win or Lose screen whose GameResult never wins, losing as `lose_when`
/// says.
fn win_or_lose(world: &mut World, lose_when: &str) -> InstanceId {
    let workspace = world.workspace();
    let screen = child(world, ClassName::ScreenGui, "Win or Lose", workspace);
    let card = child(world, ClassName::Frame, "Card", screen);
    child(world, ClassName::TextLabel, "Result", card);
    child(world, ClassName::TextButton, "PlayAgain", card);
    let result = child(world, ClassName::GameResult, "GameResult", screen);
    let item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    set(world, result, "WinWhen", item("GameWinWhen", "Never"));
    set(world, result, "LoseWhen", item("GameLoseWhen", lose_when));
    result
}

/// `player`'s character: a Model with a 2-unit Body part and a Health,
/// standing at `x`, `z`.
fn character(world: &mut World, player: InstanceId, x: f32, z: f32) -> InstanceId {
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, "Character", workspace);
    let body = child(world, ClassName::Part, "Body", model);
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(x, 1.0, z)),
    );
    set(
        world,
        body,
        "Size",
        Value::Vector3(Vector3::new(2.0, 2.0, 2.0)),
    );
    set(world, body, "Anchored", Value::Bool(true));
    child(world, ClassName::Health, "Health", model);
    set(world, player, "Character", Value::Instance(Some(model)));
    model
}

fn character_of(world: &World, player: InstanceId) -> InstanceId {
    let value = world.get(player).unwrap().property("Character").unwrap();
    value.as_instance().expect("the player has a character")
}

fn parts(world: &World, model: InstanceId) -> Vec<InstanceId> {
    world.all_below(model, |class| class.is_base_part())
}

/// Moves `player`'s character so its feet are at `y`, over `x`, `z`.
fn walk_to(world: &mut World, player: InstanceId, x: f32, y: f32, z: f32) {
    let model = character_of(world, player);
    let (low, middle) = feet(world, model);
    for part in parts(world, model) {
        let at = world.get(part).unwrap().property("Position").unwrap();
        let at = at.as_vector3().unwrap();
        let moved = Vector3::new(at.x - middle.x + x, at.y - low + y, at.z - middle.z + z);
        set(world, part, "Position", Value::Vector3(moved));
    }
}

/// The bottom of `model`'s parts, and the middle of their positions.
fn feet(world: &World, model: InstanceId) -> (f32, Vector3) {
    let mut low = f32::INFINITY;
    let mut sum = Vector3::new(0.0, 0.0, 0.0);
    let parts = parts(world, model);
    for &part in &parts {
        let instance = world.get(part).unwrap();
        let at = instance.property("Position").unwrap().as_vector3().unwrap();
        let size = instance.property("Size").unwrap().as_vector3().unwrap();
        low = low.min(at.y - size.y / 2.0);
        sum = Vector3::new(sum.x + at.x, sum.y + at.y, sum.z + at.z);
    }
    let count = parts.len() as f32;
    (
        low,
        Vector3::new(sum.x / count, sum.y / count, sum.z / count),
    )
}

fn health_of(world: &World, player: InstanceId) -> InstanceId {
    let model = character_of(world, player);
    world.all_below(model, |class| class == ClassName::Health)[0]
}

fn started(world: &mut World) -> (ScriptRuntime, InstanceId) {
    let mut runtime = script_runtime();
    runtime.step(world, 0.0);
    let player = runtime.local_player().unwrap();
    character(world, player, 0.0, 50.0);
    (runtime, player)
}

#[test]
fn walking_onto_a_pad_makes_it_your_start_and_a_fall_brings_you_back_there() {
    let mut world = World::new();
    let result = win_or_lose(&mut world, "HealthRunsOut");
    let (pad, checkpoint) = pad(&mut world, "Checkpoint", 30.0, 0.0);
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(checkpoint_of(&world, player), None, "not reached yet");
    assert_eq!(color(&world, pad), PAD_COLOR);

    // Onto the pad: it's theirs, and it changes on their screen.
    walk_to(&mut world, player, 31.0, 0.2, 1.0);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(checkpoint_of(&world, player), Some(checkpoint));
    let reached = match world.get(checkpoint).unwrap().property("ReachedColor") {
        Some(Value::Color3(color)) => *color,
        _ => panic!("a Checkpoint has a ReachedColor"),
    };
    assert_eq!(color(&world, pad), reached, "the pad shows it's reached");

    // Off it, then off the world: back on the pad at once, still playing.
    walk_to(&mut world, player, 0.0, 0.0, 30.0);
    frames(&mut runtime, &mut world, 2);
    let fallen = character_of(&world, player);
    walk_to(&mut world, player, 0.0, -600.0, 30.0);
    frames(&mut runtime, &mut world, 3);
    let back = character_of(&world, player);
    assert_ne!(back, fallen, "a new character");
    assert!(!world.contains(fallen) || world.get(fallen).unwrap().parent().is_none());
    let (low, middle) = feet(&world, back);
    assert!(
        (middle.x - 30.0).abs() < 2.5 && middle.z.abs() < 2.5 && (low - 0.2).abs() < 0.3,
        "stands on the pad: feet {low} at {middle:?}"
    );
    assert!(number(&world, health_of(&world, player), "Health") > 0.0);
    assert!(!flag(&world, result, "IsShowing"), "a fall doesn't lose");

    // And only once: the respawn a death waits for doesn't come as well.
    frames(&mut runtime, &mut world, 6 * 60);
    assert_eq!(character_of(&world, player), back, "no second respawn");
    assert!(!flag(&world, result, "IsShowing"));

    // Health running out still loses with "HealthRunsOut".
    let health = health_of(&world, player);
    set(&mut world, health, "Health", Value::Number(0.0));
    frames(&mut runtime, &mut world, 3);
    assert!(flag(&world, result, "IsShowing"));
}

#[test]
fn a_fall_without_a_checkpoint_comes_back_at_once_on_a_spawn_point() {
    let mut world = World::new();
    let workspace = world.workspace();
    let spawn = child(
        &mut world,
        ClassName::SpawnLocation,
        "SpawnPoint",
        workspace,
    );
    set(
        &mut world,
        spawn,
        "Position",
        Value::Vector3(Vector3::new(-20.0, 0.5, 0.0)),
    );
    set(
        &mut world,
        spawn,
        "Size",
        Value::Vector3(Vector3::new(12.0, 1.0, 12.0)),
    );
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    let fallen = character_of(&world, player);
    walk_to(&mut world, player, 0.0, -600.0, 30.0);
    frames(&mut runtime, &mut world, 3);
    let back = character_of(&world, player);
    assert_ne!(back, fallen);
    let (low, middle) = feet(&world, back);
    assert!(
        (middle.x + 20.0).abs() < 6.0 && (low - 1.0).abs() < 0.3,
        "on the SpawnPoint: feet {low} at {middle:?}"
    );
}

#[test]
fn you_lose_when_you_fall_and_play_again_starts_from_the_start() {
    let mut world = World::new();
    let result = win_or_lose(&mut world, "Falls");
    let (_, checkpoint) = pad(&mut world, "Checkpoint", 30.0, 0.0);
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    walk_to(&mut world, player, 30.0, 0.2, 0.0);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(checkpoint_of(&world, player), Some(checkpoint));

    // Damage alone doesn't lose with "Falls".
    let health = health_of(&world, player);
    set(&mut world, health, "Health", Value::Number(10.0));
    frames(&mut runtime, &mut world, 2);
    assert!(!flag(&world, result, "IsShowing"));

    walk_to(&mut world, player, 0.0, -600.0, 30.0);
    frames(&mut runtime, &mut world, 3);
    assert!(flag(&world, result, "IsShowing"), "the fall loses");

    // Play again: from the start, not the checkpoint.
    press_enter(&mut runtime, &mut world);
    assert!(!flag(&world, result, "IsShowing"));
    assert_eq!(checkpoint_of(&world, player), None);
}

#[test]
fn running_out_of_lives_loses_on_the_last_one_and_the_lives_stat_counts_down() {
    let mut world = World::new();
    let result = win_or_lose(&mut world, "LivesRunOut");
    set(&mut world, result, "Lives", Value::Number(2.0));
    pad(&mut world, "Checkpoint", 30.0, 0.0);
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(stat(&world, player, LIVES_STAT), 2.0);

    // A fall costs one, and they're back on the pad.
    walk_to(&mut world, player, 30.0, 0.2, 0.0);
    frames(&mut runtime, &mut world, 2);
    walk_to(&mut world, player, 0.0, -600.0, 30.0);
    frames(&mut runtime, &mut world, 3);
    assert_eq!(stat(&world, player, LIVES_STAT), 1.0);
    assert!(!flag(&world, result, "IsShowing"));

    // Health running out costs the last.
    let health = health_of(&world, player);
    set(&mut world, health, "Health", Value::Number(0.0));
    frames(&mut runtime, &mut world, 3);
    assert_eq!(stat(&world, player, LIVES_STAT), 0.0);
    assert!(flag(&world, result, "IsShowing"), "out of lives loses");
}

#[test]
fn each_player_has_their_own_checkpoint_and_sees_only_theirs() {
    let mut server_world = World::new();
    let (pad_a, checkpoint_a) = pad(&mut server_world, "PadA", 30.0, 0.0);
    let (pad_b, checkpoint_b) = pad(&mut server_world, "PadB", -30.0, 0.0);
    let mut server = script_runtime();
    server.step(&mut server_world, 0.0);
    let mut players = Vec::new();
    for (name, z) in [("Ana", 40.0), ("Ben", 60.0)] {
        let player = server_world.create(ClassName::Player).unwrap();
        server_world.set_name(player, name).unwrap();
        let list = server_world.players();
        server_world.set_parent(player, Some(list)).unwrap();
        character(&mut server_world, player, 0.0, z);
        players.push(player);
    }
    let (ana, ben) = (players[0], players[1]);
    frames(&mut server, &mut server_world, 2);

    // Ben's device follows the server, and has seen the pads as they are.
    let mut device_world = World::new();
    let mut device = script_runtime();
    device.become_client(&mut device_world, server_world.clone(), ben);
    frames(&mut device, &mut device_world, 2);

    walk_to(&mut server_world, ana, 30.0, 0.2, 0.0);
    walk_to(&mut server_world, ben, -30.0, 0.2, 0.0);
    frames(&mut server, &mut server_world, 2);
    assert_eq!(checkpoint_of(&server_world, ana), Some(checkpoint_a));
    assert_eq!(checkpoint_of(&server_world, ben), Some(checkpoint_b));

    // What replication brings Ben's device: both checkpoints, and pad A
    // colored by a device that's Ana's.
    let reached = Color3::new(0.25, 0.8, 0.4);
    set(
        &mut device_world,
        ana,
        "Checkpoint",
        Value::Instance(Some(checkpoint_a)),
    );
    set(
        &mut device_world,
        ben,
        "Checkpoint",
        Value::Instance(Some(checkpoint_b)),
    );
    set(&mut device_world, pad_a, "Color", Value::Color3(reached));
    frames(&mut device, &mut device_world, 2);
    assert_eq!(color(&device_world, pad_b), reached, "Ben's own is reached");
    assert_eq!(
        color(&device_world, pad_a),
        PAD_COLOR,
        "Ana's isn't, for Ben"
    );
}
