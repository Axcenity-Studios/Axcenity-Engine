//! Production readiness P1.4: what a dedicated server's Scripts play and
//! emit reaches every player's device, every time (`effects.rs`).

use axcenity_core::sound::SoundAction;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::character_tests::{Device, device, spawn_arena};
use crate::replication_tests::{SECONDS, info};

/// Rings the Bell twice, half a second apart, with a burst of sparks each
/// time: on a dedicated server its `Playing` is still true from the first.
const SERVER: &str = r#"
local bell = workspace.Bell
task.wait(1)
for _ = 1, 2 do
    bell.Ding:Play()
    bell.Sparks:Emit(5)
    task.wait(0.5)
end
bell.Ding:Stop()
"#;

/// The spawn arena with a Bell: a part with a Sound and a ParticleEmitter.
fn belfry() -> World {
    let mut world = spawn_arena();
    let bell = world.create(ClassName::Part).unwrap();
    world.set_name(bell, "Bell").unwrap();
    world.set_parent(bell, Some(world.workspace())).unwrap();
    for (property, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 4.0, -8.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(bell, property, value).unwrap();
    }
    let ding = world.create(ClassName::Sound).unwrap();
    world.set_name(ding, "Ding").unwrap();
    world
        .set_property(
            ding,
            "SoundId",
            Value::String("assets/sounds/ding.ogg".into()),
        )
        .unwrap();
    world.set_parent(ding, Some(bell)).unwrap();
    let sparks = world.create(ClassName::ParticleEmitter).unwrap();
    world.set_name(sparks, "Sparks").unwrap();
    world.set_parent(sparks, Some(bell)).unwrap();
    world
}

fn named(world: &World, path: &[&str]) -> InstanceId {
    let mut at = world.workspace();
    for name in path {
        at = world.find_first_child(at, name).unwrap();
    }
    at
}

#[test]
fn a_dedicated_servers_sounds_and_sparks_reach_every_player_each_time() {
    let mut world = belfry();
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    scripts.start_script(&mut world, script, "scripts/bell.server.lua", SERVER);
    let mut network = Network::new(info()).with_discovery_port(0);
    let first = network.host_in_memory(&mut world, &mut scripts, false);
    let mut server = device(world, scripts, network);
    let mut players: Vec<Device> = Vec::new();
    let mut first = Some(first);
    for n in 0..2 {
        let client = match first.take() {
            Some(client) => client,
            None => server.network.connect_loopback().unwrap(),
        };
        let mut world = belfry();
        let mut scripts = ScriptRuntime::new();
        scripts.set_user_id(700.0 + n as f64);
        let mut network = Network::new(info());
        network.join_through(&mut world, &mut scripts, client, None);
        players.push(device(world, scripts, network));
    }
    let mut heard: Vec<Vec<SoundAction>> = vec![Vec::new(); players.len()];
    let mut sparks: Vec<Vec<(InstanceId, u32)>> = vec![Vec::new(); players.len()];
    for _ in 0..(2.5 / SECONDS) as usize {
        server.frame(Default::default());
        // A dedicated server has no audio: what it asked for is let go.
        let _ = server.scripts.take_sound_actions();
        let _ = server.scripts.take_particle_emits();
        for (n, player) in players.iter_mut().enumerate() {
            player.frame(Default::default());
            heard[n].extend(player.scripts.take_sound_actions());
            sparks[n].extend(player.scripts.take_particle_emits());
        }
    }
    let server_world = &server.world;
    assert_eq!(
        server_world
            .get(named(server_world, &["Bell", "Ding"]))
            .unwrap()
            .property("Playing"),
        Some(&Value::Bool(false))
    );
    for (n, player) in players.iter().enumerate() {
        let (ding, emitter) = (
            named(&player.world, &["Bell", "Ding"]),
            named(&player.world, &["Bell", "Sparks"]),
        );
        let plays = heard[n]
            .iter()
            .filter(
                |action| matches!(action, SoundAction::Play { instance, .. } if *instance == ding),
            )
            .count();
        assert_eq!(plays, 2, "player {n} heard {:?}", heard[n]);
        assert!(
            heard[n].contains(&SoundAction::Stop(ding)),
            "player {n} heard {:?}",
            heard[n]
        );
        assert_eq!(sparks[n], [(emitter, 5), (emitter, 5)], "player {n}");
    }
}

#[test]
fn every_sound_crosses_the_wire_as_it_was() {
    let id = InstanceId::from_bits(42);
    let actions = [
        SoundAction::Play {
            instance: id,
            sound_id: "a.ogg".into(),
            volume: 0.5,
            looped: true,
        },
        SoundAction::Stop(id),
        SoundAction::PlayOnce {
            sound_id: "b.ogg".into(),
        },
        SoundAction::PlayAt {
            sound_id: "c.ogg".into(),
            position: Vector3::new(1.0, 2.0, 3.0),
            volume: 0.8,
            speed: 1.2,
            min_distance: 5.0,
            max_distance: 300.0,
            group: Some(id),
            walls: 0.0,
            struck: None,
            reverb: None,
        },
    ];
    for action in actions {
        assert_eq!(crate::effects::WireSound::of(&action).action(), action);
    }
}

#[test]
fn a_player_is_sent_only_what_their_device_has_and_no_flood() {
    let (near, far) = (InstanceId::from_bits(1), InstanceId::from_bits(2));
    let mut effects = axcenity_script::ServerEffects::default();
    for _ in 0..100 {
        effects.sounds.push(SoundAction::Stop(near));
    }
    effects.sounds.push(SoundAction::Stop(far));
    effects.emits = vec![(near, 3), (far, 4)];
    let (sounds, emits) = crate::effects::for_player(&effects, |id| id == near);
    assert_eq!(sounds.len(), crate::effects::MOST_EFFECTS);
    assert_eq!(emits, [(near.to_bits(), 3)]);
}
