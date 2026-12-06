//! Shield Phase 2a, written before the code: the server's movement checks
//! take their numbers from the game's Shield policy, a game's exceptions
//! (a jetpack, an expected teleport, passing through walls) let a
//! character do more for a while, owned parts may be kept out of walls,
//! and every flag's evidence says what was seen and what was allowed.

use std::collections::BTreeSet;
use std::time::Duration;

use axcenity_assets::Assets;
use axcenity_core::{Value, Vector3, World};
use axcenity_shield::{MovementAllowance, MovementPolicy, Policy, SecurityEvent};

use super::*;
use crate::character_tests::{Device, frames, game_in, position, spawn_arena};
use crate::motion::{Motion, PartState};
use crate::movement::PART_THROUGH_WALL;
use crate::movement_tests::{cheat, part, walled};
use crate::replication_tests::SECONDS;

/// The newest event the server's Shield kept under `rule`.
fn newest(server: &Device, rule: &str) -> Option<SecurityEvent> {
    server
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == rule)
        .cloned()
}

/// A game whose policy flags a player's first refused move.
fn one_strike(make: fn() -> World, change: impl Fn(&mut MovementPolicy)) -> (Device, Vec<Device>) {
    let (mut server, players) = game_in(make, 1, Duration::ZERO);
    let mut policy = Policy::standard();
    policy.movement.strikes = 1;
    change(&mut policy.movement);
    server.network.set_shield_policy(policy);
    (server, players)
}

#[test]
fn a_games_teleport_distance_decides_and_the_evidence_says_what_was_seen() {
    let (mut server, mut players) = one_strike(spawn_arena, |_| {});
    // 40 units across in one update: further than a teleport.
    cheat(&mut server, &mut players, 1, |at| {
        Vector3::new(at.x + 40.0, at.y, at.z)
    });
    frames(&mut server, &mut players, 2, &[]);
    let event = newest(&server, "net.movement.speed").expect("flagged at the first strike");
    let seen = event.observed.expect("what it measured");
    assert_eq!(seen.quantity, "distance in one update");
    assert_eq!(seen.expected, 30.0);
    assert!((seen.observed - 40.0).abs() < 0.5, "{seen:?}");
    assert_eq!(seen.unit, "units");
    for key in ["from", "to"] {
        assert!(event.context.contains_key(key), "{:?}", event.context);
    }

    // A game whose teleports are 100 units: the same jump is only too fast
    // for its WalkSpeed.
    let (mut server, mut players) = one_strike(spawn_arena, |movement| {
        movement.teleport_distance = 100.0;
    });
    cheat(&mut server, &mut players, 1, |at| {
        Vector3::new(at.x + 40.0, at.y, at.z)
    });
    frames(&mut server, &mut players, 2, &[]);
    let seen = newest(&server, "net.movement.speed")
        .and_then(|event| event.observed)
        .expect("flagged");
    assert_eq!(seen.quantity, "distance");
    assert!(
        seen.expected < 10.0,
        "a quarter second at WalkSpeed: {seen:?}"
    );
}

#[test]
fn a_games_speed_tolerance_lets_a_little_more_through() {
    // 24 units a second against a WalkSpeed of 16: 50% over, refused with
    // Standard's 15%, allowed with 60%.
    let run = |tolerance: f64| {
        let (mut server, mut players) = one_strike(spawn_arena, |movement| {
            movement.speed_tolerance = tolerance;
        });
        let step = (24.0 * SECONDS) as f32;
        cheat(&mut server, &mut players, 240, |at| {
            Vector3::new(at.x + step, at.y, at.z)
        });
        players[0].network.corrections()
    };
    assert!(run(1.15) > 0);
    assert_eq!(run(1.6), 0);
}

#[test]
fn a_jetpack_exception_lets_a_character_fly_fast_until_it_runs_out() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let start = server.character_at(me).unwrap();
    server
        .network
        .allow_movement(
            &server.world,
            me,
            MovementAllowance {
                speed: Some(40.0),
                fly: true,
                through_walls: false,
            },
            3.0,
        )
        .unwrap();
    // Up at 24 units a second to 30 over the ground, and across at 30 (its
    // WalkSpeed is 16): two seconds, inside the exception.
    let top = start.y + 30.0;
    let (up, across) = ((24.0 * SECONDS) as f32, (30.0 * SECONDS) as f32);
    cheat(&mut server, &mut players, 120, |at| {
        Vector3::new(at.x + across, (at.y + up).min(top), at.z)
    });
    let high = server.character_at(me).unwrap();
    assert!(high.y > start.y + 25.0, "the server let it fly: {high:?}");
    assert!(high.x > start.x + 50.0, "and go fast: {high:?}");
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    let granted = newest(&server, "shield.allow-movement").expect("kept as evidence");
    assert_eq!(granted.player.name, server.world.get(me).unwrap().name());

    // It runs out: hovering is refused again.
    cheat(&mut server, &mut players, 240, |at| at);
    assert!(players[0].network.corrections() > 0);
}

#[test]
fn an_expected_teleport_is_let_through_once() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let start = server.character_at(me).unwrap();
    server
        .network
        .expect_teleport(&server.world, me, 2.0)
        .unwrap();
    cheat(&mut server, &mut players, 1, |at| {
        Vector3::new(at.x + 60.0, at.y, at.z)
    });
    frames(&mut server, &mut players, 2, &[]);
    let there = server.character_at(me).unwrap();
    assert!(
        (there.x - start.x - 60.0).abs() < 0.5,
        "the server has it where it teleported: {there:?}"
    );
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);

    // The next one wasn't expected.
    cheat(&mut server, &mut players, 1, |at| {
        Vector3::new(at.x + 60.0, at.y, at.z)
    });
    frames(&mut server, &mut players, 2, &[]);
    let still = server.character_at(me).unwrap();
    assert!((still.x - there.x).abs() < 1.0, "{still:?}");
    assert!(players[0].network.corrections() > 0);
}

#[test]
fn a_ghost_exception_lets_a_character_through_a_wall() {
    let (mut server, mut players) = game_in(walled, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    server
        .network
        .allow_movement(
            &server.world,
            me,
            MovementAllowance {
                through_walls: true,
                ..MovementAllowance::NONE
            },
            10.0,
        )
        .unwrap();
    let step = (16.0 * SECONDS) as f32;
    cheat(&mut server, &mut players, 120, |at| {
        Vector3::new(at.x, at.y, at.z - step)
    });
    let at = server.character_at(me).unwrap();
    assert!(at.z < -11.0, "past the wall at z = -10: {at:?}");
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
}

#[test]
fn exceptions_are_for_players_on_other_devices_and_checked() {
    let (mut server, players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let error = server
        .network
        .allow_movement(&server.world, me, MovementAllowance::NONE, -1.0)
        .expect_err("a negative time");
    assert!(error.to_string().contains("seconds"), "{error}");
    // Not a player: nothing to allow.
    let workspace = server.world.workspace();
    assert!(
        server
            .network
            .allow_movement(&server.world, workspace, MovementAllowance::NONE, 1.0)
            .is_err()
    );
}

/// A car a device owns, driven 5 units an update (300 units a second)
/// from x = 0 to x = 10 through an anchored wall a unit thick at x = 6.
/// Returns where the server has it, and why the player is flagged.
fn drive_through_wall(
    movement: MovementPolicy,
    allowance: MovementAllowance,
) -> (f64, Option<&'static str>) {
    let mut world = World::new();
    let car = part(
        &mut world,
        "Car",
        Vector3::new(0.0, 2.0, 0.0),
        Vector3::new(2.0, 1.0, 2.0),
        false,
    );
    part(
        &mut world,
        "Wall",
        Vector3::new(6.0, 2.0, 0.0),
        Vector3::new(1.0, 10.0, 20.0),
        true,
    );
    let assemblies = BTreeSet::from([car]);
    let assets = Assets::default();
    let sender = Sender {
        player: world.players(),
        assemblies: &assemblies,
        characters: &[],
        movement: &movement,
        allowance,
        teleport: false,
        flag_every: &|_| 1.0,
        frame: 0.0,
    };
    let mut check = CharacterCheck::default();
    let mut flag = None;
    for (n, x) in [5.0, 10.0].into_iter().enumerate() {
        let mut moved = world.clone();
        moved
            .set_property(car, "Position", Value::Vector3(Vector3::new(x, 2.0, 0.0)))
            .unwrap();
        let owned = Owned {
            motion: Motion {
                time: (n + 1) as f64 / 60.0,
                parts: vec![(car.to_bits(), PartState::of(&moved, car).unwrap())],
            },
            ..Owned::default()
        };
        let received = check.receive(&mut world, &assets, &sender, &owned, (n + 1) as f64 / 60.0);
        flag = flag.or(received.flag.map(|refusal| refusal.reason));
    }
    (f64::from(position(&world, car).unwrap().x), flag)
}

#[test]
fn owned_parts_are_kept_out_of_walls_when_the_policy_says() {
    let one_strike = MovementPolicy {
        strikes: 1,
        ..MovementPolicy::STANDARD
    };
    // Standard: today's behaviour, speed only.
    assert_eq!(
        drive_through_wall(one_strike, MovementAllowance::NONE),
        (10.0, None)
    );
    let walls = MovementPolicy {
        owned_part_walls: true,
        ..one_strike
    };
    assert_eq!(
        drive_through_wall(walls, MovementAllowance::NONE),
        (5.0, Some(PART_THROUGH_WALL))
    );
    // A game that lets this player through walls.
    let ghost = MovementAllowance {
        through_walls: true,
        ..MovementAllowance::NONE
    };
    assert_eq!(drive_through_wall(walls, ghost), (10.0, None));
}

#[test]
fn a_games_owned_part_speed_decides() {
    // 300 units a second, 30 units each tenth of a second: a fast car in
    // Standard (400), too fast for a game that says 200.
    let slow = MovementPolicy {
        owned_part_speed: 200.0,
        strikes: 1,
        ..MovementPolicy::STANDARD
    };
    let mut world = World::new();
    let car = part(
        &mut world,
        "Car",
        Vector3::new(0.0, 2.0, 0.0),
        Vector3::new(2.0, 1.0, 2.0),
        false,
    );
    let assemblies = BTreeSet::from([car]);
    let sender = Sender {
        player: world.players(),
        assemblies: &assemblies,
        characters: &[],
        movement: &slow,
        allowance: MovementAllowance::NONE,
        teleport: false,
        flag_every: &|_| 1.0,
        frame: 0.0,
    };
    let mut check = CharacterCheck::default();
    let mut refusals = Vec::new();
    for (n, x) in [30.0_f32, 60.0, 90.0].into_iter().enumerate() {
        let mut moved = world.clone();
        moved
            .set_property(car, "Position", Value::Vector3(Vector3::new(x, 2.0, 0.0)))
            .unwrap();
        let owned = Owned {
            motion: Motion {
                time: (n + 1) as f64 / 10.0,
                parts: vec![(car.to_bits(), PartState::of(&moved, car).unwrap())],
            },
            ..Owned::default()
        };
        let received = check.receive(
            &mut world,
            &Assets::default(),
            &sender,
            &owned,
            (n + 1) as f64 / 10.0,
        );
        refusals.extend(received.flag);
    }
    assert!(position(&world, car).unwrap().x < 90.0);
    let refusal = refusals.first().expect("flagged");
    assert_eq!(refusal.reason, crate::movement::PART_TOO_FAST);
    let seen = refusal.observed.as_ref().unwrap();
    assert_eq!(seen.quantity, "distance");
    assert!(seen.observed > seen.expected, "{seen:?}");
}
