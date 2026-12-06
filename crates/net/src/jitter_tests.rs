//! Roblox parity RP-01's cross-computer runs: under `--emulate 120,30,5`
//! (120 ms each way, ±30 ms jitter, 5% loss) Shield's movement check
//! flagged and kicked every honest player. Jitter reorders the device's
//! updates; an older one taken after a newer one moved the character back,
//! and the next forward again, spending its distance twice.

use std::time::Duration;

use axcenity_character::MoveInput;

use super::*;
use crate::character_tests::{forward, frames, game_with, spawn_arena};
use crate::movement::TOO_FAST;
use crate::movement_tests::flagged;

fn jittery() -> Conditions {
    Conditions {
        latency: Duration::from_millis(120),
        jitter: Duration::from_millis(30),
        loss: 0.05,
    }
}

#[test]
fn honest_players_on_a_jittery_connection_are_never_flagged_for_speed() {
    let (mut server, mut players) = game_with(spawn_arena, 3, jittery());
    let back = MoveInput {
        back: true,
        ..MoveInput::default()
    };
    let left = MoveInput {
        left: true,
        ..MoveInput::default()
    };
    let start: Vec<_> = players
        .iter()
        .map(|player| {
            let me = player.scripts.local_player().unwrap();
            server.character_at(me).unwrap()
        })
        .collect();
    // Ten seconds of running back and forth and sideways.
    for round in 0..10 {
        let input = match round % 3 {
            0 => forward(),
            1 => back,
            _ => left,
        };
        frames(&mut server, &mut players, 60, &[input, input, input]);
    }
    assert!(
        !flagged(&server, TOO_FAST) && !server.log.iter().any(|line| line.contains("was flagged")),
        "an honest player was flagged: {:#?}",
        server.log
    );
    assert!(
        !server.log.iter().any(|line| line.contains("Kicked")),
        "{:#?}",
        server.log
    );
    // They really moved, on the server too.
    for (player, start) in players.iter().zip(start) {
        let me = player.scripts.local_player().unwrap();
        let at = server.character_at(me).unwrap();
        let moved = ((at.x - start.x).powi(2) + (at.z - start.z).powi(2)).sqrt();
        assert!(moved > 10.0, "the server has it {moved} from its start");
    }
}

#[test]
fn an_update_older_than_one_taken_is_dropped() {
    // A device's clock only goes forward, so an update stamped earlier
    // than one already taken came late: it never moves the character.
    let mut check = CharacterCheck::default();
    assert!(check.fresh(1.0));
    assert!(check.fresh(1.1));
    assert!(!check.fresh(1.05), "reordered");
    assert!(!check.fresh(1.1), "a duplicate");
    assert!(check.fresh(1.2));
    // A device whose clock started again (a new session on the same
    // check) isn't shut out.
    assert!(check.fresh(30.0));
    assert!(check.fresh(0.1));
    assert!(check.fresh(0.2));
}
