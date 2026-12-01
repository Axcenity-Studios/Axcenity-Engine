//! Shield Phase 2b, written before the code: a hit a player's device
//! claims is judged against where the target was as that device showed
//! it (lag compensation), and a hit where the target wasn't is refused,
//! flagged and kept as evidence.

use std::time::Duration;

use axcenity_core::{InstanceId, Vector3};

use crate::character_tests::{Device, forward, frames, game_in, spawn_arena};
use crate::ownership::root_of;

/// Two players 100 ms from the server; the second walks for a second.
fn shooting_range() -> (Device, Vec<Device>, InstanceId, InstanceId) {
    let (mut server, mut players) = game_in(spawn_arena, 2, Duration::from_millis(100));
    frames(&mut server, &mut players, 30, &[]);
    frames(
        &mut server,
        &mut players,
        60,
        &[axcenity_character::MoveInput::default(), forward()],
    );
    let shooter = players[0].scripts.local_player().unwrap();
    let target = players[1].scripts.local_player().unwrap();
    (server, players, shooter, target)
}

fn root(device: &Device, player: InstanceId) -> InstanceId {
    root_of(&device.world, device.character(player).unwrap()).unwrap()
}

#[test]
fn a_hit_where_the_shooters_device_showed_the_target_is_accepted() {
    let (mut server, players, shooter, target) = shooting_range();
    // Where the shooter's device draws the target now: behind where the
    // server has it, since it's walking.
    let shown = players[0].character_at(target).unwrap();
    let now = server.character_at(target).unwrap();
    let behind = (now.z - shown.z).abs();
    assert!(behind > 1.0, "the device shows it {behind} units behind");
    let part = root(&server, target);
    // At the edge of what's allowed around where the device showed it,
    // on the side away from where it is now: only judging it where it was
    // then accepts this.
    let character = server.character(target).unwrap();
    let allowed = crate::game::reach_of(&server.world, character, part)
        + server.network.shield().policy().hits.tolerance;
    let away = -(now.z - shown.z).signum() * (allowed - 1.0) as f32;
    let edge = Vector3::new(shown.x, shown.y, shown.z + away);
    let accepted = server
        .network
        .validate_hit(
            &mut server.world,
            &mut server.scripts,
            shooter,
            part,
            edge,
            Some(500.0),
        )
        .unwrap();
    assert!(accepted, "{:?}", server.log);
    assert_eq!(server.network.flag_count(), 0);
}

#[test]
fn a_hit_where_the_target_never_was_is_refused_flagged_and_kept() {
    let (mut server, mut players, shooter, target) = shooting_range();
    let now = server.character_at(target).unwrap();
    // Ten units to the side of where it is, and was.
    let beside = Vector3::new(now.x + 10.0, now.y, now.z);
    let part = root(&server, target);
    let accepted = server
        .network
        .validate_hit(
            &mut server.world,
            &mut server.scripts,
            shooter,
            part,
            beside,
            Some(500.0),
        )
        .unwrap();
    assert!(!accepted);
    assert_eq!(server.network.flag_count(), 1);
    let event = server
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == "net.hit.position")
        .expect("kept as evidence");
    assert_eq!(event.reason, axcenity_shield::HIT_REFUSED);
    let seen = event.observed.as_ref().unwrap();
    assert!(seen.observed > seen.expected, "{seen:?}");
    // Out of the weapon's reach, a second later (flags come at most once
    // a second).
    frames(&mut server, &mut players, 61, &[]);
    let shown = server.character_at(target).unwrap();
    let accepted = server
        .network
        .validate_hit(
            &mut server.world,
            &mut server.scripts,
            shooter,
            part,
            shown,
            Some(0.5),
        )
        .unwrap();
    assert!(!accepted);
    assert!(
        server
            .network
            .shield()
            .evidence()
            .recent()
            .any(|event| event.rule.name == "net.hit.range")
    );
}

#[test]
fn only_players_shoot() {
    let (mut server, _players, _shooter, target) = shooting_range();
    let part = root(&server, target);
    let workspace = server.world.workspace();
    assert!(
        server
            .network
            .validate_hit(
                &mut server.world,
                &mut server.scripts,
                workspace,
                part,
                Vector3::new(0.0, 0.0, 0.0),
                None,
            )
            .is_err()
    );
}
