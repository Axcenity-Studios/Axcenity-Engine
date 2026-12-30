//! Title screens (the game jobs walk, 2026-12-30): each player sees the
//! title until they press Start (a click or tap on the button, Enter, a
//! controller's A or Start), is held still and kept from harm until then,
//! and the server hears Started.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, InstanceId, KeyCode, Value, World};
use axcenity_script::ScriptRuntime;

use crate::title_screen::start_button;
use crate::{script_runtime, step_health};

const FRAME: f64 = 1.0 / 60.0;

fn frame(runtime: &mut ScriptRuntime, world: &mut World, events: &[InputEvent]) {
    runtime.input_events(world, events);
    runtime.step_prompts(world, FRAME);
    runtime.step(world, FRAME);
    step_health(runtime, world, FRAME);
}

fn frames(runtime: &mut ScriptRuntime, world: &mut World, count: usize) {
    for _ in 0..count {
        frame(runtime, world, &[]);
    }
}

fn tap(runtime: &mut ScriptRuntime, world: &mut World, kind: impl Fn(bool) -> InputKind) {
    frame(runtime, world, &[InputEvent::new(kind(true))]);
    frame(runtime, world, &[InputEvent::new(kind(false))]);
    frames(runtime, world, 2);
}

fn key(key: KeyCode) -> impl Fn(bool) -> InputKind {
    move |pressed| InputKind::Key { key, pressed }
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

fn text(world: &World, id: InstanceId) -> String {
    world
        .get(id)
        .unwrap()
        .property("Text")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned()
}

fn child(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

/// A Screen made a title screen, as the editor inserts it: a panel with
/// the Title and Subtitle labels and the Start button, and the TitleScreen.
struct Title {
    screen: InstanceId,
    title: InstanceId,
    heading: InstanceId,
    subtitle: InstanceId,
}

fn title_screen(world: &mut World) -> Title {
    let root = world.root();
    let screen = child(world, ClassName::ScreenGui, "Title Screen", root);
    let panel = child(world, ClassName::Frame, "Panel", screen);
    let heading = child(world, ClassName::TextLabel, "Title", panel);
    let subtitle = child(world, ClassName::TextLabel, "Subtitle", panel);
    child(world, ClassName::TextButton, "Start", panel);
    let title = child(world, ClassName::TitleScreen, "TitleScreen", screen);
    world
        .set_property(title, "Title", Value::String("Coin Run".to_owned()))
        .unwrap();
    Title {
        screen,
        title,
        heading,
        subtitle,
    }
}

/// The local player, with a character Model that has a Health.
fn started(world: &mut World) -> (ScriptRuntime, InstanceId, InstanceId) {
    let mut runtime = script_runtime();
    runtime.step(world, 0.0);
    let player = runtime.local_player().unwrap();
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, "Character", workspace);
    child(world, ClassName::Part, "Body", model);
    let health = child(world, ClassName::Health, "Health", model);
    world
        .set_property(player, "Character", Value::Instance(Some(model)))
        .unwrap();
    (runtime, player, health)
}

/// A Script that says who pressed Start and tries to hurt the character.
fn listen(runtime: &mut ScriptRuntime, world: &mut World) {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        world,
        script,
        "scripts/title.server.lua",
        r#"
local title = game:FindFirstChild("Title Screen").TitleScreen
title.Started:Connect(function(player)
    print("started by", player.Name)
end)
"#,
    );
}

fn hurt(world: &mut World, runtime: &mut ScriptRuntime) {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        world,
        script,
        "scripts/hurt.server.lua",
        "world.Character.Health:TakeDamage(30)",
    );
}

fn health(world: &World, health: InstanceId) -> f64 {
    world
        .get(health)
        .unwrap()
        .property("Health")
        .and_then(Value::as_number)
        .unwrap()
}

fn said(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| line.text.replace('\t', " "))
        .collect()
}

#[test]
fn the_title_holds_the_player_safe_until_enter_then_lets_them_go() {
    let mut world = World::new();
    let shown = title_screen(&mut world);
    let (mut runtime, player, life) = started(&mut world);
    listen(&mut runtime, &mut world);
    frames(&mut runtime, &mut world, 3);

    assert!(flag(&world, shown.screen, "Enabled"));
    assert!(flag(&world, shown.title, "IsShowing"));
    assert_eq!(text(&world, shown.heading), "Coin Run");
    assert!(!flag(&world, shown.subtitle, "Visible"), "no subtitle set");
    let button = start_button(&world, shown.title).unwrap();
    assert_eq!(text(&world, button), "Start");
    assert!(runtime.movement_locked(&world), "held still");
    assert!(flag(&world, life, "Invulnerable"), "kept from harm");
    hurt(&mut world, &mut runtime);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(health(&world, life), 100.0, "nothing hurts before Start");

    tap(&mut runtime, &mut world, key(KeyCode::Return));
    assert!(!flag(&world, shown.screen, "Enabled"));
    assert!(!flag(&world, shown.title, "IsShowing"));
    assert!(!runtime.movement_locked(&world));
    assert!(!flag(&world, life, "Invulnerable"));
    let name = world.get(player).unwrap().name().to_owned();
    let lines = said(&mut runtime);
    assert!(lines.contains(&format!("started by {name}")), "{lines:?}");
    hurt(&mut world, &mut runtime);
    frames(&mut runtime, &mut world, 2);
    assert_eq!(health(&world, life), 70.0, "after Start it's a game");

    // Enter again does nothing more.
    tap(&mut runtime, &mut world, key(KeyCode::Return));
    assert!(!said(&mut runtime).iter().any(|l| l.starts_with("started")));
}

/// One way of pressing Start, given the Start button.
type Press = dyn Fn(&mut ScriptRuntime, &mut World, InstanceId);

#[test]
fn a_click_or_tap_on_start_a_controllers_a_or_start_each_start_it() {
    let presses: [&Press; 3] = [
        &|runtime, world, button| {
            // A click and a tap both activate the button.
            runtime.activate_ui_button(world, button);
            frames(runtime, world, 2);
        },
        &|runtime, world, _| tap(runtime, world, key(KeyCode::ButtonA)),
        &|runtime, world, _| tap(runtime, world, key(KeyCode::ButtonStart)),
    ];
    for (which, press) in presses.into_iter().enumerate() {
        let mut world = World::new();
        let shown = title_screen(&mut world);
        let (mut runtime, _, life) = started(&mut world);
        frames(&mut runtime, &mut world, 3);
        assert!(flag(&world, shown.title, "IsShowing"), "press {which}");
        let button = start_button(&world, shown.title).unwrap();
        press(&mut runtime, &mut world, button);
        assert!(!flag(&world, shown.title, "IsShowing"), "press {which}");
        assert!(!flag(&world, life, "Invulnerable"), "press {which}");
    }
}

#[test]
fn without_hold_the_player_moves_and_a_health_kept_safe_by_a_script_stays_so() {
    let mut world = World::new();
    let shown = title_screen(&mut world);
    world
        .set_property(shown.title, "HoldPlayer", Value::Bool(false))
        .unwrap();
    let (mut runtime, _, life) = started(&mut world);
    frames(&mut runtime, &mut world, 3);
    assert!(flag(&world, shown.title, "IsShowing"));
    assert!(!runtime.movement_locked(&world));
    assert!(!flag(&world, life, "Invulnerable"));

    // Held again, with the Health already Invulnerable from the game's own
    // script: Start leaves it as the game set it.
    world
        .set_property(shown.title, "HoldPlayer", Value::Bool(true))
        .unwrap();
    world
        .set_property(life, "Invulnerable", Value::Bool(true))
        .unwrap();
    frames(&mut runtime, &mut world, 2);
    tap(&mut runtime, &mut world, key(KeyCode::Return));
    assert!(!flag(&world, shown.title, "IsShowing"));
    assert!(flag(&world, life, "Invulnerable"));
}

#[test]
fn scripts_show_and_hide_it_on_the_players_device_only() {
    let mut world = World::new();
    let shown = title_screen(&mut world);
    let (mut runtime, _, _) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/show.server.lua",
        r#"
local title = game:FindFirstChild("Title Screen").TitleScreen
print(pcall(function() title:Hide() end))
print(pcall(function() title.IsShowing = false end))
"#,
    );
    let lines = said(&mut runtime);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("only be called from a LocalScript")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains("IsShowing is read-only")),
        "{lines:?}"
    );
    assert!(flag(&world, shown.title, "IsShowing"));
}

#[test]
fn on_a_server_each_player_is_safe_until_their_own_device_says_start() {
    // The server, with two players (each with a Health) and the title.
    let mut server_world = World::new();
    let shown = title_screen(&mut server_world);
    let mut server = script_runtime();
    server.step(&mut server_world, 0.0);
    let mut lives = Vec::new();
    let mut players = Vec::new();
    for name in ["Ana", "Ben"] {
        let player = server_world.create(ClassName::Player).unwrap();
        server_world.set_name(player, name).unwrap();
        let list = server_world.players();
        server_world.set_parent(player, Some(list)).unwrap();
        let workspace = server_world.workspace();
        let model = child(&mut server_world, ClassName::Model, name, workspace);
        lives.push(child(&mut server_world, ClassName::Health, "Health", model));
        server_world
            .set_property(player, "Character", Value::Instance(Some(model)))
            .unwrap();
        players.push(player);
    }
    listen(&mut server, &mut server_world);
    frames(&mut server, &mut server_world, 2);
    assert!(
        lives
            .iter()
            .all(|&life| flag(&server_world, life, "Invulnerable"))
    );

    // Ana's device follows the server and presses Enter.
    let mut device_world = World::new();
    let mut device = script_runtime();
    device.become_client(&mut device_world, server_world.clone(), players[0]);
    frames(&mut device, &mut device_world, 2);
    assert!(flag(&device_world, shown.title, "IsShowing"));
    assert!(device.movement_locked(&device_world));
    tap(&mut device, &mut device_world, key(KeyCode::Return));
    assert!(!flag(&device_world, shown.title, "IsShowing"));
    let asks = device.take_remote_messages();
    assert!(!asks.is_empty(), "the device tells the server");
    server.receive_remote_messages(asks);
    frames(&mut server, &mut server_world, 2);

    assert!(!flag(&server_world, lives[0], "Invulnerable"), "Ana plays");
    assert!(
        flag(&server_world, lives[1], "Invulnerable"),
        "Ben still waits"
    );
    assert!(said(&mut server).contains(&"started by Ana".to_owned()));
}
