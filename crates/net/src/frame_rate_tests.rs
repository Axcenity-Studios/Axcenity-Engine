//! Players on fast screens (production readiness B1, 2026-12-22): two
//! built Arena players on a 240 Hz monitor were kicked by a dedicated
//! server within 20 seconds, "sent motion faster than a game client does",
//! because a joined device sent what it moves every frame it drew. It now
//! sends at most `ownership::OWNED_SEND_EVERY` apart, whatever its frame rate.

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, game_in, spawn_arena};

/// One server frame at 60 Hz, and `per_server_frame` frames on each
/// player's device, which together take as long.
fn frames_at(
    server: &mut Device,
    players: &mut [Device],
    per_server_frame: usize,
    input: MoveInput,
) {
    server.frame(MoveInput::default());
    for player in players.iter_mut() {
        for _ in 0..per_server_frame {
            player.frame_for(input, 1.0 / (60.0 * per_server_frame as f64));
        }
    }
}

fn back() -> MoveInput {
    MoveInput {
        back: true,
        ..MoveInput::default()
    }
}

#[test]
fn players_walking_at_240_frames_a_second_are_never_flagged_or_kicked() {
    let (mut server, mut players) = game_in(spawn_arena, 2, Duration::from_millis(20));
    // Twenty seconds of walking to and fro at 240 frames a second: past
    // the datagram budget's burst many times over before the fix.
    for second in 0..20 {
        let input = if second % 2 == 0 { forward() } else { back() };
        for _ in 0..60 {
            frames_at(&mut server, &mut players, 4, input);
        }
    }
    assert_eq!(server.network.flag_count(), 0, "{:#?}", server.log);
    let kicked = server.log.iter().any(|line| line.starts_with("Kicked"));
    assert!(!kicked, "{:#?}", server.log);
    let players_in = server
        .world
        .get(server.world.players())
        .unwrap()
        .children()
        .len();
    assert_eq!(players_in, 2, "both players are still in");
}

#[test]
fn a_device_sends_what_it_moves_at_most_sixty_times_a_second_however_fast_it_draws() {
    let mut sender = OwnedSender::default();
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    let mut sent = 0;
    // One second at 240 frames a second, the part moving every frame.
    for frame in 0..240 {
        let x = frame as f32 * 0.1;
        world
            .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
            .unwrap();
        if sender
            .frame(&world, &[part], false, None, Vec::new(), 1.0 / 240.0, 0.0)
            .is_some()
        {
            sent += 1;
        }
    }
    assert!((55..=61).contains(&sent), "{sent} packets in a second");
}
