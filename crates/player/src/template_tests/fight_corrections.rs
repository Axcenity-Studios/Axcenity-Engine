//! Players who fight hand to hand (StarterPlayer `CharacterFighting`) are
//! never moved back by the server for fighting: standing, walking or
//! trading blows, the server's ownership check (`net` `CharacterCheck`)
//! sees no move of its own on a joined player's character. The editor's
//! first-game walk (2026-12-30) saw the second player corrected 237 times
//! in 240 frames with fighting on.

use axcenity_core::ClassName;
use axcenity_core::locomotion::MoveKind;

use super::fights;

use super::*;

/// A Ground game whose players fight (`CharacterFighting` on), on a
/// dedicated server with `joined` players on their own devices.
fn fighting_game(test: &str, joined: usize) -> (Vec<App>, PathBuf, PathBuf) {
    let folder = built_game(Game::Template(Template::Ground), test);
    let world_file = folder.join("world.json");
    let mut world: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&world_file).unwrap()).unwrap();
    world["starter_player"]["properties"]["CharacterFighting"] = serde_json::Value::Bool(true);
    fs::write(&world_file, serde_json::to_string_pretty(&world).unwrap()).unwrap();
    let saves = temp(test, "saves");
    let (server, port) = App::open_game(&folder, &saves.join("server"), 1.0, Start::Dedicated);
    let address = format!("127.0.0.1:{}", port.unwrap());
    let mut devices = vec![server];
    for n in 0..joined {
        let device_saves = saves.join(format!("player-{n}"));
        let (device, _) = App::open_game(
            &folder,
            &device_saves,
            2.0 + n as f64,
            Start::Join(&address),
        );
        devices.push(device);
    }
    run_until(
        &mut devices,
        15.0,
        "everyone joined with a Fighter",
        &mut |_| Vec::new(),
        &|d| {
            d.iter().all(|device| {
                let world = &device.sim.world;
                let players = players(world);
                players.len() == joined
                    && players.iter().all(|(_, player)| {
                        character_of(world, *player).is_some_and(|character| {
                            world.find_first_child(character, "Fighter").is_some()
                        })
                    })
            })
        },
    );
    (devices, folder, saves)
}

/// How many times the server has moved each joined device's character
/// back.
fn corrections(devices: &[App]) -> Vec<u64> {
    devices[1..]
        .iter()
        .map(|device| device.network.corrections())
        .collect()
}

fn leave(mut devices: Vec<App>, folder: PathBuf, saves: PathBuf) {
    for device in &mut devices {
        device
            .network
            .disconnect(&mut device.sim.world, &mut device.sim.scripts);
    }
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}

/// Runs `script` as a ClientScript in `name`'s character on device `n`.
fn on_device(devices: &mut [App], n: usize, name: &str, script: &str) {
    let device = &mut devices[n];
    let world = &mut device.sim.world;
    let character = character_of(world, player(world, name)).unwrap();
    let instance = world.create(ClassName::LocalScript).unwrap();
    world.set_parent(instance, Some(character)).unwrap();
    device
        .sim
        .scripts
        .start_script(world, instance, "scripts/Fight.client.lua", script);
}

/// Whether `name`'s own device (`n`) has them down.
fn down_on_own_device(devices: &[App], n: usize, name: &str) -> bool {
    let world = &devices[n].sim.world;
    let mine = fights::controller(world, name);
    devices[n]
        .sim
        .characters
        .movement(mine)
        .is_some_and(|m| m.kind == MoveKind::Down)
}

/// Players who fight hand to hand (`CharacterFighting`), `joined` of them
/// on their own devices through a dedicated server, standing, walking,
/// trading jabs, knocked back and down by a Charge and knocked out: the
/// server never moves one of them back. Only the server's own teleport
/// (`stand_behind`, as a script's `PivotTo` would) is told to the device.
fn fighters_are_never_moved_back(joined: usize) {
    let (mut devices, folder, saves) = fighting_game(&format!("fight-moved-back-{joined}"), joined);
    let none = vec![0; joined];
    // Spawn ForceFields last three seconds.
    for _ in 0..240 {
        frame_all(&mut devices, &[]);
    }
    assert_eq!(corrections(&devices), none, "standing");
    // Everyone walks: forward, then to the right, then stops.
    for step in 0..120 {
        fights::frame_moving(&mut devices, &|_| Vec::new(), &|n| MoveInput {
            forward: n > 0 && step < 60,
            right: n > 0 && step >= 60,
            ..MoveInput::default()
        });
    }
    for _ in 0..60 {
        frame_all(&mut devices, &[]);
    }
    assert_eq!(corrections(&devices), none, "walking");
    // Player squares up behind Player2 (the server's own move: told once).
    fights::stand_behind(&mut devices, "Player", "Player2", 2.5);
    let squared = corrections(&devices);
    let full = fights::health(&devices[0].sim.world, "Player2");
    // A jab, a combo and a Charge that knocks Player2 back and down.
    on_device(
        &mut devices,
        1,
        "Player",
        "local fighter = script.Parent:FindFirstChildOfClass(\"Fighter\")\n\
         fighter:Attack()\n\
         task.wait(0.15)\n\
         fighter:Attack()\n\
         task.wait(1.5)\n\
         fighter:HeavyAttack()",
    );
    let mut down = false;
    for _ in 0..360 {
        fights::paced(&mut devices, &|_| Vec::new());
        down |= down_on_own_device(&devices, 2, "Player2");
    }
    assert!(
        fights::health(&devices[0].sim.world, "Player2") < full,
        "the blows landed"
    );
    assert!(down, "the Charge knocked Player2 down on their own device");
    assert_eq!(corrections(&devices), squared, "fighting and knocked down");
    // Player2 back on their feet; Player puts them out.
    for _ in 0..180 {
        frame_all(&mut devices, &[]);
    }
    fights::stand_behind(&mut devices, "Player", "Player2", 2.5);
    let squared = corrections(&devices);
    {
        let world = &mut devices[0].sim.world;
        let character = character_of(world, player(world, "Player2")).unwrap();
        let health = world.find_first_child(character, "Health").unwrap();
        world
            .set_property(health, "Health", Value::Number(3.0))
            .unwrap();
    }
    on_device(
        &mut devices,
        1,
        "Player",
        "script.Parent:FindFirstChildOfClass(\"Fighter\"):Attack()",
    );
    let mut out = false;
    for _ in 0..240 {
        fights::paced(&mut devices, &|_| Vec::new());
        out |= fights::health(&devices[0].sim.world, "Player2") <= 0.0
            && fights::health(&devices[2].sim.world, "Player2") <= 0.0;
    }
    assert!(out, "Player2 knocked out, on their own device too");
    assert_eq!(corrections(&devices), squared, "knocked out");
    leave(devices, folder, saves);
}

#[test]
fn two_fighting_players_are_never_moved_back_by_the_server() {
    fighters_are_never_moved_back(2);
}

#[test]
fn four_fighting_players_are_never_moved_back_by_the_server() {
    fighters_are_never_moved_back(4);
}
