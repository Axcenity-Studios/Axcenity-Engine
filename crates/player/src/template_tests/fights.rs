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
pub(super) fn health(world: &World, name: &str) -> f64 {
    let character = character_of(world, player(world, name)).unwrap();
    let health = world.find_first_child(character, "Health").unwrap();
    world
        .get(health)
        .unwrap()
        .property("Health")
        .and_then(Value::as_number)
        .unwrap()
}

/// Where `stand_behind` puts the target: on the Ground template's open
/// ground, clear of the SpawnPoint and of where players spawn round it.
const OPEN: Vector3 = Vector3::new(10.0, 0.0, 10.0);

/// The server puts `attacker` `gap` units behind `target`, facing the
/// way it does, as a teleport would; every device takes it.
pub(super) fn stand_behind(devices: &mut [App], attacker: &str, target: &str, gap: f32) {
    // Both on open ground first: players spawn round the SpawnPoint, so a
    // target could stand on the pad's edge, a unit over an attacker put
    // beside it on the ground, and a heavy blow went over its head.
    let world = &mut devices[0].sim.world;
    let theirs = character_of(world, player(world, target)).unwrap();
    let to = character_at(world, theirs);
    move_character(
        world,
        theirs,
        Vector3::new(OPEN.x - to.x, 0.0, OPEN.z - to.z),
    );
    run_until(
        devices,
        3.0,
        "the target's device took the move",
        &mut |_| Vec::new(),
        &|d| {
            d.iter().all(|device| {
                let world = &device.sim.world;
                let at = character_at(world, character_of(world, player(world, target)).unwrap());
                (at.x - OPEN.x).hypot(at.z - OPEN.z) < 0.5
            })
        },
    );
    for _ in 0..30 {
        frame_all(devices, &[]);
    }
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
pub(super) fn controller(world: &World, name: &str) -> InstanceId {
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
pub(super) fn frame_moving(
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
/// neither player's device is moved back by the server. They stand 2.3
/// units (0.8 m) apart, a little inside the jab's reach: at 2.5 the fist
/// only just met the head, by about 0.4 cm, and the struck one's stance
/// bounce (2.8 cm since FightStance version 3) can take a head that far
/// out of the way.
#[test]
fn over_a_slow_connection_a_jab_lands_on_a_player_walking_past_as_the_attacker_saw_them() {
    let (mut devices, folder, saves) = fight_night("fights-lag", Duration::from_millis(100));
    stand_behind(&mut devices, "Player", "Player2", 2.3);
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

/// A fight track on a character's Animator, as a device has it.
#[derive(Debug)]
struct Shown {
    /// The device's own (its guess), not the server's.
    own: bool,
    clip: String,
    playing: bool,
    weight: f64,
    time: f64,
}

/// The AnimationTracks on `name`'s character's Animator, as `world` has
/// them, but the stance and guard a Fighter loops under its blows.
fn tracks_of(world: &World, name: &str) -> Vec<Shown> {
    let character = character_of(world, player(world, name)).unwrap();
    let animator = world
        .all_below(character, |class| class == ClassName::Animator)
        .into_iter()
        .next()
        .unwrap();
    world
        .animator(animator)
        .unwrap()
        .tracks
        .iter()
        .filter_map(|&track| {
            let state = world.animation_track(track)?;
            let clip = world
                .get(state.animation)?
                .property("Clip")?
                .as_str()?
                .to_owned();
            Some(Shown {
                own: track.is_local(),
                clip,
                playing: state.playing && !state.stopping,
                weight: state.weight,
                time: state.time,
            })
        })
        .filter(|shown| {
            !matches!(
                shown.clip.rsplit('/').next(),
                Some("FightStance.anim.json" | "FightStanceEasy.anim.json" | "Guard.anim.json")
            )
        })
        .collect()
}

/// One frame on every device, taking at least a frame's real time, so
/// the emulated latency is as long in the game as on the clock.
pub(super) fn paced(devices: &mut [App], events: &dyn Fn(usize) -> Vec<InputEvent>) {
    let start = std::time::Instant::now();
    frame_each(devices, events);
    let frame = Duration::from_secs_f32(FRAME);
    if let Some(left) = frame.checked_sub(start.elapsed()) {
        std::thread::sleep(left);
    }
}

/// Presses Player's mouse button on their own device, and lets go.
fn press(devices: &mut [App]) {
    paced(devices, &|n| {
        if n == 1 {
            vec![click(true)]
        } else {
            Vec::new()
        }
    });
}

fn let_go(devices: &mut [App]) {
    paced(devices, &|n| {
        if n == 1 {
            vec![click(false)]
        } else {
            Vec::new()
        }
    });
}

/// Over 100 ms each way, a joined player's jab starts on their own
/// screen the frame after the click (C5 part 2), and when the server's
/// jab arrives it carries on from where the device's had got to: never
/// two jabs at once, never back to the start.
#[test]
fn over_a_slow_connection_a_joined_players_jab_starts_on_their_screen_at_once() {
    let (mut devices, folder, saves) = fight_night("fights-predict", Duration::from_millis(100));
    stand_behind(&mut devices, "Player", "Player2", 2.5);
    assert!(
        tracks_of(&devices[1].sim.world, "Player")
            .iter()
            .all(|t| !t.playing),
        "nothing playing before the click"
    );
    // The frame of the click: the server hasn't heard of it yet.
    press(&mut devices);
    let shown = tracks_of(&devices[1].sim.world, "Player");
    let ours: Vec<&Shown> = shown.iter().filter(|t| t.playing).collect();
    assert!(
        ours.len() == 1 && ours[0].own && ours[0].weight > 0.0,
        "the device's own jab plays at once: {shown:#?}"
    );
    let clip = ours[0].clip.clone();
    let mut reached = ours[0].time;
    let_go(&mut devices);
    let mut handed_over = false;
    let mut most: f64 = 0.0;
    for _ in 0..240 {
        let shown = tracks_of(&devices[1].sim.world, "Player");
        let jabs: Vec<&Shown> = shown.iter().filter(|t| t.clip == clip).collect();
        most = most.max(jabs.iter().map(|t| t.weight).sum());
        if let Some(server) = jabs.iter().find(|t| !t.own && t.playing) {
            assert!(
                jabs.iter().all(|t| !t.own || !t.playing),
                "the device's own jab gave way: {jabs:#?}"
            );
            assert!(
                server.time + 1e-6 >= reached,
                "the server's jab carried on from {reached:.3} s, not {:.3} s",
                server.time
            );
            handed_over = true;
            break;
        }
        let own = jabs.iter().find(|t| t.own && t.playing);
        assert!(
            own.is_some(),
            "the device's own jab kept playing: {jabs:#?}"
        );
        reached = own.map_or(reached, |t| t.time);
        paced(&mut devices, &|_| Vec::new());
    }
    assert!(handed_over, "the server's jab arrived and took over");
    assert!(most <= 1.0 + 1e-6, "never two jabs at once: {most:.2}");
    leave(devices, folder, saves);
}

/// A jab the server doesn't start (here its Fighter is off there) is
/// taken back on the device: it fades out instead of playing to the end.
#[test]
fn a_guessed_jab_the_server_never_starts_fades_out_on_the_device() {
    let (mut devices, folder, saves) = fight_night("fights-refused", Duration::from_millis(20));
    let off = |world: &mut World, enabled: bool| {
        let character = character_of(world, player(world, "Player")).unwrap();
        let fighter = world.find_first_child(character, "Fighter").unwrap();
        world
            .set_property(fighter, "Enabled", Value::Bool(enabled))
            .unwrap();
    };
    off(&mut devices[0].sim.world, false);
    for _ in 0..30 {
        frame_all(&mut devices, &[]);
    }
    // The device still has it on (as if the server's change were late).
    off(&mut devices[1].sim.world, true);
    press(&mut devices);
    let_go(&mut devices);
    assert!(
        tracks_of(&devices[1].sim.world, "Player")
            .iter()
            .any(|t| t.own && t.playing),
        "the device guessed at the jab"
    );
    run_until(
        &mut devices,
        5.0,
        "the guess taken back",
        &mut |_| Vec::new(),
        &|d| {
            tracks_of(&d[1].sim.world, "Player")
                .iter()
                .all(|t| !t.playing && t.weight == 0.0)
        },
    );
    assert!(
        tracks_of(&devices[1].sim.world, "Player")
            .iter()
            .all(|t| t.own),
        "the server never played one"
    );
    leave(devices, folder, saves);
}

/// A second click during the jab chains the cross on the device at once,
/// as the server will: the server's cross then takes over from the
/// device's, and no clip ever plays twice over.
#[test]
fn a_joined_players_combo_chains_on_their_screen_as_on_the_server() {
    let (mut devices, folder, saves) = fight_night("fights-combo", Duration::from_millis(100));
    stand_behind(&mut devices, "Player", "Player2", 2.5);
    press(&mut devices);
    let_go(&mut devices);
    for _ in 0..12 {
        paced(&mut devices, &|_| Vec::new());
    }
    let cross = "BoxingCross";
    // The frame of the second click: the server hasn't heard of it yet.
    press(&mut devices);
    let guessed = tracks_of(&devices[1].sim.world, "Player")
        .iter()
        .any(|t| t.clip.contains(cross) && t.own && t.playing);
    let_go(&mut devices);
    let mut handed_over = false;
    for _ in 0..240 {
        let shown = tracks_of(&devices[1].sim.world, "Player");
        let mut clips: Vec<&str> = shown.iter().map(|t| t.clip.as_str()).collect();
        clips.dedup();
        for clip in clips {
            let weight: f64 = shown
                .iter()
                .filter(|t| t.clip == clip)
                .map(|t| t.weight)
                .sum();
            assert!(weight <= 1.0 + 1e-6, "{clip} twice over: {shown:#?}");
        }
        let crosses = |own: bool| {
            shown
                .iter()
                .any(|t| t.clip.contains(cross) && t.own == own && t.playing)
        };
        if crosses(false) {
            handed_over = !crosses(true);
            break;
        }
        paced(&mut devices, &|_| Vec::new());
    }
    assert!(guessed, "the device chained the cross itself");
    assert!(
        handed_over,
        "the server's cross took over from the device's"
    );
    leave(devices, folder, saves);
}

/// The sound files the server's scripts and systems played since the
/// last call, by name without folder or number (`fall`, `heavy`...).
fn thuds(server: &mut App) -> Vec<String> {
    server
        .sim
        .scripts
        .take_sound_actions()
        .into_iter()
        .filter_map(|action| match action {
            axcenity_core::sound::SoundAction::PlayAt { sound_id, .. } => Some(sound_id),
            _ => None,
        })
        .map(|id| {
            let name = id.rsplit('/').next().unwrap_or(&id).to_owned();
            name.split(['_', '.']).next().unwrap_or_default().to_owned()
        })
        .collect()
}

/// The heavy Charge from a joined player knocks the other down on their
/// own device: its lunge stops where its forearm reaches into them, so
/// it lands as the server judges it, from where the lunge took the
/// attacker. As the one knocked down meets the ground, everyone hears
/// it: their device says when, and the server plays the thud.
#[test]
fn a_joined_players_charge_knocks_the_other_down_and_the_fall_thuds() {
    let (mut devices, folder, saves) = fight_night("fights-charge", Duration::from_millis(50));
    stand_behind(&mut devices, "Player", "Player2", 4.0);
    let full = health(&devices[0].sim.world, "Player2");
    let _ = thuds(&mut devices[0]);
    {
        let device = &mut devices[1];
        let world = &mut device.sim.world;
        let character = character_of(world, player(world, "Player")).unwrap();
        let script = world.create(ClassName::LocalScript).unwrap();
        world.set_parent(script, Some(character)).unwrap();
        device.sim.scripts.start_script(
            world,
            script,
            "scripts/Charge.client.lua",
            "script.Parent:FindFirstChildOfClass(\"Fighter\"):HeavyAttack()",
        );
    }
    let mut down = false;
    for _ in 0..300 {
        paced(&mut devices, &|_| Vec::new());
        let world = &devices[2].sim.world;
        let mine = controller(world, "Player2");
        down |= devices[2]
            .sim
            .characters
            .movement(mine)
            .is_some_and(|m| m.kind == MoveKind::Down);
    }
    assert_eq!(
        full - health(&devices[0].sim.world, "Player2"),
        12.0,
        "the Charge landed"
    );
    assert!(down, "Player2's own device knocked them down");
    let heard = thuds(&mut devices[0]);
    assert!(heard.iter().any(|name| name == "fall"), "{heard:?}");
    leave(devices, folder, saves);
}
