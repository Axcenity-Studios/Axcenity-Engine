//! Shield Phase 11, written before the code: a host times the checks
//! Shield governs (players' moves, NetworkEvent schemas, the ledger,
//! Scripts' requests and enforcement), so `axcenity-server --stats` can
//! say what Shield costs a frame; and what the measurements with bots
//! found: a device running slower than the engine's longest frame falls
//! slower than the server's clock, and was flagged for keeping its
//! character in the air.

use std::time::Duration;

use super::*;
use crate::character_tests::{forward, frames, game_in, ledge, spawn_arena};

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
