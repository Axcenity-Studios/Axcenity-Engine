//! A dedicated server serves what joined players' devices ask of their
//! Tools and prompts, and picks up the Tools their characters touch
//! (readiness blocker B2: its schedule ran neither step, so a Tool's
//! `Activated` and a prompt's `Triggered` never fired there for anyone).

use axcenity_assets::Assets;
use axcenity_core::bench::Laps;
use axcenity_core::tool::equipped;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::{Message, MessageKind, OutputKind, RemoteValue, Side};

use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

struct Server(Sim);

impl HostIo for Server {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

fn make(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn block(world: &mut World, name: &str, parent: InstanceId, at: Vector3, size: Vector3) {
    let part = make(world, ClassName::Part, name, parent);
    for (property, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(part, property, value).unwrap();
    }
}

/// A Player who joined from another device, whose character stands at the
/// middle with an Inventory, holding nothing.
fn joined_player(world: &mut World) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let character = make(world, ClassName::Model, "Character", workspace);
    block(
        world,
        "Body",
        character,
        Vector3::new(0.0, 2.5, 0.0),
        Vector3::new(2.0, 5.0, 1.0),
    );
    make(
        world,
        ClassName::ThirdPersonController,
        "ThirdPersonController",
        character,
    );
    let inventory = make(world, ClassName::Inventory, "Inventory", character);
    let players = world.players();
    let player = make(world, ClassName::Player, "Player", players);
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    (player, inventory)
}

fn ask(player: InstanceId, target: InstanceId, name: &str, args: Vec<RemoteValue>) -> Message {
    Message {
        to: Side::Server,
        remote: target,
        player,
        kind: MessageKind::Request {
            name: name.to_owned(),
        },
        args,
    }
}

fn frames(server: &mut Server, count: usize) {
    let schedule = Schedule::for_host(Hosts::SERVER);
    for _ in 0..count {
        schedule.run(
            &mut FrameCtx::new(1.0 / 60.0, Hosts::SERVER, server),
            &mut Laps::start(),
        );
    }
}

fn printed(server: &mut Server) -> Vec<String> {
    server
        .0
        .scripts
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Error => format!("error: {}", line.text),
            _ => line.text.replace('\t', " "),
        })
        .collect()
}

#[test]
fn a_dedicated_server_picks_up_tools_and_serves_joined_players_clicks_and_prompts() {
    let mut world = World::new();
    let (player, inventory) = joined_player(&mut world);
    let workspace = world.workspace();
    // A Sword lying across the character's feet, and a prompt beside it.
    let sword = make(&mut world, ClassName::Tool, "Sword", workspace);
    block(
        &mut world,
        "Handle",
        sword,
        Vector3::new(0.5, 0.2, 0.0),
        Vector3::new(0.4, 0.4, 4.0),
    );
    block(
        &mut world,
        "Post",
        workspace,
        Vector3::new(3.0, 1.0, 0.0),
        Vector3::new(1.0, 2.0, 1.0),
    );
    let part = world.find_first_child(workspace, "Post").unwrap();
    let prompt = make(&mut world, ClassName::ProximityPrompt, "Prompt", part);
    let service = world.server_script_service();
    let script = make(&mut world, ClassName::Script, "Listen", service);
    let mut scripts = crate::script_runtime();
    scripts.set_dedicated();
    scripts.start_script(
        &mut world,
        script,
        "scripts/listen.server.lua",
        r#"
        local sword = workspace.Sword
        sword.Equipped:Connect(function() print("equipped") end)
        sword.Activated:Connect(function() print("activated") end)
        sword.Deactivated:Connect(function() print("deactivated") end)
        workspace.Post.Prompt.Triggered:Connect(function(player) print("triggered by", player.Name) end)
        "#,
    );
    let mut server = Server(Sim::new(world, scripts, Assets::default()));
    frames(&mut server, 1);
    assert_eq!(
        server.0.world.get(sword).unwrap().parent(),
        Some(inventory),
        "the server picks up what the character touches"
    );
    assert!(printed(&mut server).is_empty());

    let messages = vec![
        ask(player, sword, "Tool.Equip", Vec::new()),
        ask(player, sword, "Tool.Activate", Vec::new()),
        ask(player, sword, "Tool.Deactivate", Vec::new()),
        ask(
            player,
            prompt,
            "Prompt.Event",
            vec![RemoteValue::String(b"Triggered".to_vec())],
        ),
    ];
    server.0.scripts.receive_remote_messages(messages);
    frames(&mut server, 2);
    assert_eq!(equipped(&server.0.world, inventory), Some(sword));
    assert_eq!(
        printed(&mut server),
        // The prompts step comes before the Tools'.
        [
            "triggered by Player",
            "equipped",
            "activated",
            "deactivated"
        ]
    );
}

/// A joined player's Ability on a dedicated server: their device asks
/// (`MessageKind::Activate`) and the server activates it, once per
/// cooldown. The abilities step runs only on hosts with a player of their
/// own; the server serves the asks in its `health` step (readiness P1.3's
/// audit).
#[test]
fn a_dedicated_server_activates_a_joined_players_ability() {
    let mut world = World::new();
    let (player, _) = joined_player(&mut world);
    let fireball = make(&mut world, ClassName::Ability, "Fireball", player);
    world
        .set_property(fireball, "Cooldown", Value::Number(3.0))
        .unwrap();
    let service = world.server_script_service();
    let script = make(&mut world, ClassName::Script, "Listen", service);
    let mut scripts = crate::script_runtime();
    scripts.set_dedicated();
    scripts.start_script(
        &mut world,
        script,
        "scripts/listen.server.lua",
        r#"
        game.Players.Player.Fireball.Activated:Connect(function(by) print("fireball for", by.Name) end)
        "#,
    );
    let mut server = Server(Sim::new(world, scripts, Assets::default()));
    frames(&mut server, 1);
    let activate = || Message {
        to: Side::Server,
        remote: fireball,
        player,
        kind: MessageKind::Activate,
        args: Vec::new(),
    };
    // Twice: the second comes during the cooldown.
    server
        .0
        .scripts
        .receive_remote_messages(vec![activate(), activate()]);
    frames(&mut server, 3);
    assert_eq!(printed(&mut server), ["fireball for Player"]);
}
