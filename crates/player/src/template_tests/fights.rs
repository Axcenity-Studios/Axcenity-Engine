//! Hand combat C5: players on their own devices fight each other through
//! a dedicated server, each device's mouse its own player's punches.

use std::time::Duration;

use axcenity_core::ClassName;
use axcenity_core::locomotion::MoveKind;
use axcenity_net::Conditions;

use super::*;

/// Gives every character that spawns a Fighter.
const FIGHTERS: &str = r#"
local function arm(character)
    if not character:FindFirstChildOfClass("Fighter") then
        local fighter = Instance.new("Fighter")
        fighter.Parent = character
    end
end
game.Players.PlayerAdded:Connect(function(player)
    player.CharacterAdded:Connect(arm)
    if player.Character then
        arm(player.Character)
    end
end)
"#;

/// A Ground game on a dedicated server whose characters fight, and two
/// players joined to it (`Player` and `Player2`), `latency` from it each
/// way, standing where they spawned.
fn fight_night(test: &str, latency: Duration) -> (Vec<App>, PathBuf, PathBuf) {
    let folder = built_game(Game::Template(Template::Ground), test);
    let saves = temp(test, "saves");
    let (mut server, port) = App::open_game(&folder, &saves.join("server"), 1.0, Start::Dedicated);
    let world = &mut server.sim.world;
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    server
        .sim
        .scripts
        .start_script(world, script, "scripts/Fighters.server.lua", FIGHTERS);
    server.network.emulate(Conditions {
        latency,
        ..Conditions::default()
    });
    let address = format!("127.0.0.1:{}", port.unwrap());
    let mut devices = vec![server];
    for user in [2.0, 3.0] {
        let device_saves = saves.join(format!("player-{user}"));
        let (joined, _) = App::open_game(&folder, &device_saves, user, Start::Join(&address));
        devices.push(joined);
    }
    let no_input = &mut |_| Vec::new();
    run_until(
        &mut devices,
        10.0,
        "both joined with Fighters",
        no_input,
        &|d| {
            d.iter().all(|device| {
                let world = &device.sim.world;
                players(world).len() == 2
                    && ["Player", "Player2"].iter().all(|name| {
                        character_of(world, player(world, name)).is_some_and(|character| {
                            world.find_first_child(character, "Fighter").is_some()
                        })
                    })
            })
        },
    );
    // Spawn ForceFields last three seconds.
    for _ in 0..240 {
        frame_all(&mut devices, &[]);
    }
    (devices, folder, saves)
}

/// The Health of `name`'s character, as `world` has it.
fn health(world: &World, name: &str) -> f64 {
    let character = character_of(world, player(world, name)).unwrap();
    let health = world.find_first_child(character, "Health").unwrap();
    world
        .get(health)
        .unwrap()
        .property("Health")
        .and_then(Value::as_number)
        .unwrap()
}

/// The server puts `attacker` `gap` units behind `target`, facing the
/// way it does, as a teleport would; every device takes it.
fn stand_behind(devices: &mut [App], attacker: &str, target: &str, gap: f32) {
    let world = &mut devices[0].sim.world;
    let (mine, theirs) = (
        character_of(world, player(world, attacker)).unwrap(),
        character_of(world, player(world, target)).unwrap(),
    );
    let (to, from) = (character_at(world, theirs), character_at(world, mine));
    move_character(
        world,
        mine,
        Vector3::new(to.x - from.x, to.y - from.y, to.z + gap - from.z),
    );
    run_until(
        devices,
        3.0,
        "the attacker's device took the move",
        &mut |_| Vec::new(),
        &|d| {
            d.iter().all(|device| {
                let world = &device.sim.world;
                let (mine, theirs) = (
                    character_of(world, player(world, attacker)).unwrap(),
                    character_of(world, player(world, target)).unwrap(),
                );
                let (a, b) = (character_at(world, mine), character_at(world, theirs));
                (a.x - b.x).hypot(a.z - b.z) < gap + 0.5
            })
        },
    );
    for _ in 0..30 {
        frame_all(devices, &[]);
    }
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

/// A joined player's click is their own character's jab: the server
/// judges it and the other player is hurt, on every device.
#[test]
fn a_joined_players_click_jabs_the_player_ahead_through_a_dedicated_server() {
    let (mut devices, folder, saves) = fight_night("fights-jab", Duration::ZERO);
    stand_behind(&mut devices, "Player", "Player2", 2.5);
    let full = health(&devices[0].sim.world, "Player2");
    let jab = |n: usize| match n {
        1 => vec![click(true)],
        _ => Vec::new(),
    };
    frame_each(&mut devices, &jab);
    frame_each(&mut devices, &|n| match n {
        1 => vec![click(false)],
        _ => Vec::new(),
    });
    run_until(
        &mut devices,
        3.0,
        "Player2 hurt on every device",
        &mut |_| Vec::new(),
        &|d| {
            d.iter()
                .all(|device| health(&device.sim.world, "Player2") < full)
        },
    );
    leave(devices, folder, saves);
}

/// How many times the server moved each joined device's character back.
fn corrections(devices: &[App]) -> Vec<u64> {
    devices[1..]
        .iter()
        .map(|device| device.network.corrections())
        .collect()
}

/// The controller in `name`'s character, as `world` has it.
fn controller(world: &World, name: &str) -> InstanceId {
    let character = character_of(world, player(world, name)).unwrap();
    world
        .get(character)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|child| child.class().is_character_controller())
        })
        .unwrap()
}

/// Every device one frame, `events(n)` and `motion(n)` for device `n`.
fn frame_moving(
    devices: &mut [App],
    events: &dyn Fn(usize) -> Vec<InputEvent>,
    motion: &dyn Fn(usize) -> MoveInput,
) {
    for (n, device) in devices.iter_mut().enumerate() {
        let problems = device.game_frame(&events(n), motion(n));
        assert!(problems.is_empty(), "device {n}: {problems:#?}");
    }
    std::thread::sleep(std::time::Duration::from_millis(1));
}

/// Over 100 ms each way, the player struck walks across in front of the
/// jab: it lands where the attacker saw them (lag compensation), and
/// neither player's device is moved back by the server.
#[test]
fn over_a_slow_connection_a_jab_lands_on_a_player_walking_past_as_the_attacker_saw_them() {
    let (mut devices, folder, saves) = fight_night("fights-lag", Duration::from_millis(100));
    stand_behind(&mut devices, "Player", "Player2", 2.5);
    let corrections = corrections(&devices);
    let full = health(&devices[0].sim.world, "Player2");
    let walk = |n: usize| MoveInput {
        right: n == 2,
        ..MoveInput::default()
    };
    // Player2 sets off; Player jabs as they see them start to go.
    for _ in 0..6 {
        frame_moving(&mut devices, &|_| Vec::new(), &walk);
    }
    frame_moving(
        &mut devices,
        &|n| {
            if n == 1 {
                vec![click(true)]
            } else {
                Vec::new()
            }
        },
        &walk,
    );
    frame_moving(
        &mut devices,
        &|n| {
            if n == 1 {
                vec![click(false)]
            } else {
                Vec::new()
            }
        },
        &walk,
    );
    let mut hurt = false;
    for _ in 0..120 {
        frame_moving(&mut devices, &|_| Vec::new(), &walk);
        if health(&devices[0].sim.world, "Player2") < full {
            hurt = true;
            break;
        }
    }
    assert!(hurt, "the jab landed");
    assert_eq!(
        self::corrections(&devices),
        corrections,
        "no device moved back by the server"
    );
    leave(devices, folder, saves);
}

/// A held click is the combo's heavy blow: it staggers the other player
/// on their own device, which moves their character, and pushes them
/// back, with no device moved back by the server's checks.
#[test]
fn a_joined_players_heavy_blow_staggers_the_other_on_their_own_device() {
    let (mut devices, folder, saves) = fight_night("fights-stagger", Duration::from_millis(50));
    stand_behind(&mut devices, "Player", "Player2", 2.5);
    let corrections = corrections(&devices);
    let full = health(&devices[0].sim.world, "Player2");
    let before = {
        let world = &devices[2].sim.world;
        character_at(
            world,
            character_of(world, player(world, "Player2")).unwrap(),
        )
    };
    frame_each(&mut devices, &|n| {
        if n == 1 {
            vec![click(true)]
        } else {
            Vec::new()
        }
    });
    for _ in 0..40 {
        frame_all(&mut devices, &[]);
    }
    frame_each(&mut devices, &|n| {
        if n == 1 {
            vec![click(false)]
        } else {
            Vec::new()
        }
    });
    let mut staggered = false;
    let mut furthest: f32 = 0.0;
    for _ in 0..180 {
        frame_all(&mut devices, &[]);
        let world = &devices[2].sim.world;
        let at = character_at(
            world,
            character_of(world, player(world, "Player2")).unwrap(),
        );
        furthest = furthest.max((at.x - before.x).hypot(at.z - before.z));
        let mine = controller(world, "Player2");
        staggered |= devices[2]
            .sim
            .characters
            .movement(mine)
            .is_some_and(|m| m.kind == MoveKind::Stagger);
    }
    assert!(
        health(&devices[0].sim.world, "Player2") < full,
        "the blow landed"
    );
    assert!(staggered, "Player2's own device staggered them");
    assert!(furthest > 1.0, "and pushed them back: {furthest:.2} units");
    assert_eq!(
        self::corrections(&devices),
        corrections,
        "no device moved back by the server"
    );
    leave(devices, folder, saves);
}
