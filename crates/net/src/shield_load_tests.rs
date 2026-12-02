//! Shield Phase 11, written before the code: a host times the checks
//! Shield governs (players' moves, NetworkEvent schemas, the ledger,
//! Scripts' requests and enforcement), so `axcenity-server --stats` can
//! say what Shield costs a frame; and what the measurements with bots
//! found: a device running slower than the engine's longest frame falls
//! slower than the server's clock, and was flagged for keeping its
//! character in the air. The PC run at 64 players found two more: a
//! character far below the map, knocked sideways by others falling with
//! it, and a server that stalled and took in a stall's worth of moves at
//! once.

use std::time::Duration;

use axcenity_core::{ClassName, PartType, Value, Vector3, World};

use crate::character_tests::{forward, frames, game_in, ledge, spawn_arena};
use crate::movement::{THROUGH_WALL, TOO_FAST};
use crate::movement_tests::{cheat, flagged};
use crate::replication_tests::SECONDS;

#[test]
fn a_host_times_its_shield_checks_and_hands_the_time_over_once() {
    let (mut server, mut players) = game_in(spawn_arena, 2, Duration::ZERO);
    let _ = server.network.take_shield_time();
    frames(&mut server, &mut players, 60, &[forward(), forward()]);
    let spent = server.network.take_shield_time();
    assert!(spent > Duration::ZERO, "two players walking were checked");
    assert!(
        spent < Duration::from_secs(1),
        "a second of frames, not a sum of totals: {spent:?}"
    );
    assert_eq!(
        server.network.take_shield_time(),
        Duration::ZERO,
        "taking it starts the count again"
    );
}

#[test]
fn a_joined_device_times_nothing() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    frames(&mut server, &mut players, 30, &[forward()]);
    assert_eq!(players[0].network.take_shield_time(), Duration::ZERO);
}

/// Found by the bots at 32 players on S10k (Phase 11): a device whose
/// frames take longer than the engine's longest step (0.1 s, as a player's
/// and the bots' are) runs its game slower than real time, so its
/// character falls slower than the server's clock says it could. Off the
/// edge of a map, it was flagged "kept its character in the air", and
/// moved back up each update, until it was kicked.
#[test]
fn a_slow_device_falling_off_the_map_is_never_flagged() {
    let (mut server, mut players) = game_in(ledge, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    // The device steps a third of the time the server's clock moves: a
    // game at 3 frames a second, each frame stepping 0.1 s.
    for _ in 0..600 {
        for _ in 0..3 {
            server.frame(Default::default());
        }
        players[0].frame(forward());
    }
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    let fell = server.character_at(me).expect("still in the game");
    assert!(fell.y < -300.0, "it fell on the server too: {fell:?}");
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);
}

/// Found by the bots at 64 players on the crowd scene (PC run, Phase 11):
/// characters that walked off the map fell for the rest of the run with
/// nothing to stop them, and, tens of thousands of units down, bumping
/// into each other at those speeds threw them 100 to 1,300 units sideways
/// in one update. Nothing is down there to reach, so going across is never
/// a cheat; going up still is.
#[test]
fn a_character_thrown_about_far_below_the_map_is_never_flagged() {
    let (mut server, mut players) = game_in(ledge, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    frames(&mut server, &mut players, 600, &[forward()]);
    let fell = server.character_at(me).unwrap();
    assert!(fell.y < -1000.0, "it fell off the map: {fell:?}");
    let corrected = players[0].network.corrections();
    cheat(&mut server, &mut players, 30, |at| {
        Vector3::new(at.x + 150.0, at.y - 400.0, at.z - 60.0)
    });
    assert!(!flagged(&server, TOO_FAST), "{:?}", server.log);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    assert_eq!(
        players[0].network.corrections(),
        corrected,
        "never moved back: {:?}",
        players[0].log
    );
    let thrown = server.character_at(me).unwrap();
    assert!(
        thrown.x > fell.x + 4000.0,
        "the server took the moves: {fell:?} -> {thrown:?}"
    );
}

/// Under the map, climbing faster than a jump is still refused: the way
/// back up is checked as anywhere else.
#[test]
fn a_character_far_below_the_map_still_cant_fly_back_up() {
    let (mut server, mut players) = game_in(ledge, 1, Duration::ZERO);
    frames(&mut server, &mut players, 600, &[forward()]);
    cheat(&mut server, &mut players, 120, |at| {
        Vector3::new(at.x, at.y + 50.0, at.z)
    });
    assert!(flagged(&server, TOO_FAST), "{:?}", server.log);
}

/// Found by the bots at 64 players on the crowd scene (PC run, Phase 11):
/// a server stalling for half a second and more (its p99 frame was 300 to
/// 400 ms) takes in that much of a device's moves in one frame, and the
/// walking budget only ever held a quarter second (and its tolerance), so
/// an honest walker was refused and flagged.
#[test]
fn a_server_that_stalls_takes_in_the_moves_it_missed_without_a_flag() {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    let start = server.character_at(me).unwrap();
    for _ in 0..12 {
        // The device runs 0.6 s at 60 frames a second; the server, one
        // frame of 0.6 s.
        for _ in 0..36 {
            players[0].frame(forward());
        }
        server.frame_for(Default::default(), 36.0 * SECONDS);
    }
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    assert!(!flagged(&server, TOO_FAST), "{:?}", server.log);
    let walked = server.character_at(me).unwrap();
    assert!(
        (walked.z - start.z).abs() > 30.0,
        "it walked on the server: {start:?} -> {walked:?}"
    );
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);
}

/// The arena with an anchored ball at chest height ahead of the spawn,
/// between the heights the character's walking probes look for walls at
/// (over its hips, under its head): a lamp or a sign it walks through.
fn floating_ball() -> World {
    let mut world = spawn_arena();
    let ball = world.create(ClassName::Part).unwrap();
    world.set_parent(ball, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(0.0, 3.75, -12.0))),
        ("Size", Value::Vector3(Vector3::new(2.2, 2.2, 2.2))),
        ("Shape", Value::PartType(PartType::Ball)),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(ball, name, value).unwrap();
    }
    world
}

/// Found by the bots at 64 players on the crowd scene (PC run, after
/// #745): the controller looks for walls with rays at a few heights, so
/// a small part between them (the crowd's Beacon, a ball at chest height)
/// never stops it, and an honest character walked into it. The server
/// checked only its root's path, which went deep through the ball, and
/// flagged it "through a wall" until it was kicked.
#[test]
fn walking_through_what_the_characters_probes_never_touch_is_not_a_wall() {
    let (mut server, mut players) = game_in(floating_ball, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    frames(&mut server, &mut players, 120, &[forward()]);
    let walked = server.character_at(me).unwrap();
    let on_device = players[0].character_at(me).unwrap();
    assert!(
        on_device.z < -20.0,
        "its probes let it through: {on_device:?}"
    );
    assert!(walked.z < -20.0, "the server took it: {walked:?}");
    assert!(!flagged(&server, THROUGH_WALL), "{:?}", server.log);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
    assert_eq!(players[0].network.corrections(), 0, "{:?}", players[0].log);
}

/// A wall the probes do touch is still one: the same walk through a
/// block as tall as the character is refused.
#[test]
fn walking_through_a_wall_the_probes_touch_is_still_refused() {
    let (mut server, mut players) = game_in(floating_ball, 1, Duration::ZERO);
    let ball = server
        .world
        .descendants(server.world.workspace())
        .into_iter()
        .find(|&id| {
            server.world.get(id).is_some_and(|i| {
                i.property("Shape").and_then(Value::as_part_type) == Some(PartType::Ball)
            })
        })
        .unwrap();
    for (name, value) in [
        ("Shape", Value::PartType(PartType::Block)),
        ("Size", Value::Vector3(Vector3::new(8.0, 8.0, 2.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, 4.0, -12.0))),
    ] {
        server.world.set_property(ball, name, value).unwrap();
    }
    frames(&mut server, &mut players, 30, &[]);
    // Walking pace, straight through it.
    cheat(&mut server, &mut players, 150, |at| {
        Vector3::new(at.x, at.y, at.z - 0.2)
    });
    assert!(flagged(&server, THROUGH_WALL), "{:?}", server.log);
}

/// The arena with the crowd scene's Spotlight: an anchored cylinder, its
/// bottom half a unit over a standing character's head.
fn spotlight() -> World {
    let mut world = spawn_arena();
    let lamp = world.create(ClassName::Part).unwrap();
    world.set_parent(lamp, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(1.0, 7.0, 5.0))),
        ("Size", Value::Vector3(Vector3::new(1.5, 1.2, 1.2))),
        ("Shape", Value::PartType(PartType::Cylinder)),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(lamp, name, value).unwrap();
    }
    world
}

/// Found by the bots at 64 players on the crowd scene (PC run after
/// #753): an honest character's root ended up a little way inside the
/// Spotlight, a lamp between its feet and its head. Its controller
/// doesn't care (its feet are under the lamp, so it falls), but the
/// server refused every fall, since the root's path went down through
/// the lamp, and held it there, flagged, until it was kicked.
#[test]
fn falling_out_of_a_part_between_the_feet_and_the_head_is_not_a_wall() {
    let (mut server, mut players) = game_in(spotlight, 1, Duration::ZERO);
    let me = players[0].scripts.local_player().unwrap();
    frames(&mut server, &mut players, 30, &[]);
    // Where the server had the bot's root, from the floor up as here.
    let inside = Vector3::new(0.703, 7.313, 4.75);
    let character = server.character(me).unwrap();
    let root = server.character_at(me).unwrap();
    let (dx, dy, dz) = (inside.x - root.x, inside.y - root.y, inside.z - root.z);
    let parts: Vec<_> = server
        .world
        .descendants(character)
        .into_iter()
        .filter(|&id| {
            server
                .world
                .get(id)
                .is_some_and(|i| i.class().is_base_part())
        })
        .collect();
    for part in parts {
        let p = crate::character_tests::position(&server.world, part).unwrap();
        let moved = Vector3::new(p.x + dx, p.y + dy, p.z + dz);
        server
            .world
            .set_property(part, "Position", Value::Vector3(moved))
            .unwrap();
    }
    frames(&mut server, &mut players, 120, &[]);
    let landed = server.character_at(me).unwrap();
    assert!(landed.y < 5.0, "it fell out: {landed:?}");
    assert!(!flagged(&server, THROUGH_WALL), "{:?}", server.log);
    assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
}
