//! Shield Phase 5's replay harness, written before it: a recorded game run
//! through the movement checks under another policy says what that policy
//! would have refused, flagged and kicked, and leaves an honest player
//! alone.

use std::time::Duration;

use axcenity_assets::Assets;
use axcenity_core::{Vector3, World};
use axcenity_shield::Policy;

use crate::character_tests::{Device, forward, frames, game_in, spawn_arena};
use crate::movement::TOO_FAST;
use crate::movement_tests::cheat;
use crate::replay::{Recorder, Replay};
use crate::replay_check::check_replay;
use crate::replication_tests::{SECONDS, info};

/// Records a game whose server lets characters go `tolerance` times as
/// fast as they may: an honest player walks for 2 seconds, then (when
/// `cheats`) moves at 60 units a second for a second and a half more:
/// almost twice its RunSpeed (32), so its burst runs out within half a
/// second.
fn recorded(tolerance: f64, cheats: bool) -> Replay {
    let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
    let mut policy = Policy::standard();
    policy.movement.speed_tolerance = tolerance;
    server.network.set_shield_policy(policy);
    let mut recorder = Recorder::new();
    let record = |server: &Device, recorder: &mut Recorder| {
        recorder.frame(&server.world, SECONDS);
    };
    record(&server, &mut recorder);
    for _ in 0..120 {
        frames(&mut server, &mut players, 1, &[forward()]);
        record(&server, &mut recorder);
    }
    if cheats {
        let step = (60.0 * SECONDS) as f32;
        for _ in 0..90 {
            cheat(&mut server, &mut players, 1, |at| {
                Vector3::new(at.x + step, at.y, at.z)
            });
            record(&server, &mut recorder);
        }
    }
    recorder.replay(&info())
}

fn loose() -> Policy {
    let mut policy = Policy::standard();
    policy.movement.speed_tolerance = 4.0;
    policy
}

#[test]
fn an_honest_player_in_a_replay_is_never_refused() {
    let replay = recorded(1.15, false);
    let check = check_replay(
        replay,
        &spawn_arena(),
        &Assets::default(),
        &Policy::standard(),
    )
    .unwrap();
    assert_eq!(check.players.len(), 1, "{check:?}");
    let player = &check.players[0];
    assert!(player.moves >= 100, "{player:?}");
    assert_eq!(player.refused(), 0, "{player:?}");
    assert!(player.flags.is_empty());
    assert_eq!(player.score, 0.0);
}

#[test]
fn a_stricter_policy_shows_what_it_would_have_flagged_in_a_recorded_game() {
    // Recorded under a loose policy, which let the cheat through.
    let replay = recorded(4.0, true);
    let check = check_replay(
        replay.clone(),
        &spawn_arena(),
        &Assets::default(),
        &Policy::standard(),
    )
    .unwrap();
    // Standard refuses its moves once its burst runs out, and forgives
    // them: 40 strikes is more than a second and a half of cheating earns.
    let player = &check.players[0];
    let refused = player.refused.get(TOO_FAST).copied().unwrap_or(0);
    assert!(refused > 10, "{player:?}");
    assert!(player.flags.is_empty(), "{player:?}");
    // A policy with 10 strikes would have flagged it.
    let mut fewer = Policy::standard();
    fewer.movement.strikes = 10;
    let strict = check_replay(replay.clone(), &spawn_arena(), &Assets::default(), &fewer).unwrap();
    let flagged = &strict.players[0];
    assert!(!flagged.flags.is_empty(), "{flagged:?}");
    assert!(flagged.score > 0.0);
    assert_eq!(flagged.kicked_at, None, "one or two flags, not five");
    // Every refusal came while it cheated, after the 2 honest seconds.
    let start = check.start;
    assert!(
        player
            .examples
            .iter()
            .all(|example| example.at - start > 1.9),
        "{:?}",
        player.examples
    );
    // The policy it was recorded under lets it all through.
    let same = check_replay(replay, &spawn_arena(), &Assets::default(), &loose()).unwrap();
    assert_eq!(same.players[0].refused(), 0, "{:?}", same.players[0]);
    // The report says it in words.
    let lines = check.lines();
    assert!(
        lines.iter().any(|line| line.contains("Player")
            && line.contains("refused")
            && line.contains(TOO_FAST)),
        "{lines:#?}"
    );
}

#[test]
fn a_policy_that_kicks_sooner_says_when_the_kick_would_have_come() {
    let replay = recorded(4.0, true);
    let mut policy = Policy::standard();
    policy.movement.strikes = 1;
    policy.enforcement.kick_after_flags = 1;
    let check = check_replay(replay, &spawn_arena(), &Assets::default(), &policy).unwrap();
    let player = &check.players[0];
    let kicked = player.kicked_at.expect("kicked at the first flag");
    assert_eq!(player.flags.len(), 1, "checking stops at the kick");
    assert!(kicked - check.start > 1.9, "{kicked}");
    assert!(
        check.lines().iter().any(|line| line.contains("kicked at")),
        "{:#?}",
        check.lines()
    );
}

#[test]
fn a_replay_with_no_frames_is_an_error() {
    let empty = Replay {
        game: "Game".to_owned(),
        game_version: "1.0".to_owned(),
        protocol: crate::PROTOCOL_VERSION,
        frames: Vec::new(),
    };
    assert!(
        check_replay(
            empty,
            &World::new(),
            &Assets::default(),
            &Policy::standard()
        )
        .is_err()
    );
}
