//! Advanced physics AP2d: a character climbs a ladder taller than a jump
//! onto a loft and drops back off under 150 ms round trips with jitter
//! and 2% loss (`--emulate 75,10,2`), with the device moving it
//! (`CharacterAuthority` Client: the server lets a character beside a
//! ladder be held up) and with the server moving it (Server, predicted).
//! Parts 2 and 3: mantles and ledge hangs, wall jumps and slope slides,
//! the same way; and (2026-12-29) a slide from a run and a vault at one.

use std::time::Duration;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::character_tests::{Device, forward, frames, game_with, spawn_arena};

/// An anchored block in the Workspace.
fn block(world: &mut World, size: Vector3, position: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Size", Value::Vector3(size)),
        ("Position", Value::Vector3(position)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

fn server_arena() -> World {
    let mut world = spawn_arena();
    let players = world.players();
    world
        .set_property(
            players,
            "CharacterAuthority",
            Value::String("Server".to_owned()),
        )
        .unwrap();
    world
}

#[test]
fn a_ladder_is_climbed_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        // A loft 12 high (far over a jump) ahead, and a ladder up its face.
        let start = server.character_at(me).unwrap();
        let face = start.z - 9.0;
        block(
            &mut server.world,
            Vector3::new(40.0, 12.0, 40.0),
            Vector3::new(start.x, 6.0, face - 20.0),
        );
        let ladder = block(
            &mut server.world,
            Vector3::new(3.0, 12.0, 0.2),
            Vector3::new(start.x, 6.0, face + 0.1),
        );
        server
            .world
            .add_tag(ladder, axcenity_character::climb::LADDER)
            .unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let back = MoveInput {
            back: true,
            ..MoveInput::default()
        };
        // Up the ladder and onto the loft.
        frames(&mut server, &mut players, 180, &[forward()]);
        let up = server.character_at(me).unwrap();
        assert!(up.y > 12.0 && up.z < face, "{authority}: {up:?}");
        frames(&mut server, &mut players, 30, &[]);
        let device = players[0].character_at(me).unwrap();
        let held = server.character_at(me).unwrap();
        let gap = ((device.x - held.x).powi(2)
            + (device.y - held.y).powi(2)
            + (device.z - held.z).powi(2))
        .sqrt();
        assert!(
            gap < 0.05,
            "{authority}: device {device:?}, server {held:?}"
        );
        // Back off the edge, down to the floor beside the ladder.
        frames(&mut server, &mut players, 90, &[back]);
        frames(&mut server, &mut players, 60, &[]);
        let down = server.character_at(me).unwrap();
        assert!(down.y < 6.0 && down.z > face, "{authority}: {down:?}");
        assert_eq!(
            server.network.flag_count(),
            0,
            "{authority}: {:?}",
            server.log
        );
        assert_eq!(
            players[0].network.corrections(),
            0,
            "{authority}: {:?}",
            players[0].log
        );
        let stats = players[0].network.prediction();
        assert_eq!(stats.snaps, 0, "{authority}: {stats:?}");
        assert!(stats.largest < 0.5, "{authority}: {stats:?}");
    }
}

/// A modified client that holds its character 20 units up beside a wall
/// is held to a jump's height and flagged, with `LedgeGrab` on too (the
/// wall's top is 10 over it); beside a ladder, it climbs. With `WallJump`
/// on, a wall holds it up too: the server can't tell a chain of wall
/// jumps from creeping up it, so a game that wants walls strict leaves
/// `WallJump` off.
#[test]
fn only_a_ladder_or_wall_jumps_hold_a_character_up_on_the_server() {
    use crate::character_tests::game_in;
    use crate::movement_tests::{cheat, flagged};
    use crate::replication_tests::SECONDS;
    for (ladder, setting) in [
        (false, None),
        (false, Some("LedgeGrab")),
        (true, None),
        (false, Some("WallJump")),
    ] {
        let (mut server, mut players) = game_in(spawn_arena, 1, Duration::ZERO);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let start = server.character_at(me).unwrap();
        let wall = block(
            &mut server.world,
            Vector3::new(6.0, 30.0, 1.0),
            Vector3::new(start.x, 15.0, start.z - 2.0),
        );
        if ladder {
            server
                .world
                .add_tag(wall, axcenity_character::climb::LADDER)
                .unwrap();
        }
        if let Some(setting) = setting {
            turn_on(&mut server, me, setting);
        }
        frames(&mut server, &mut players, 30, &[]);
        // Up the wall at ClimbSpeed to 20 units over the ground, and held.
        let top = start.y + 20.0;
        let step = (8.0 * SECONDS) as f32;
        let mut highest = start.y;
        for _ in 0..240 {
            cheat(&mut server, &mut players, 1, |at| {
                Vector3::new(at.x, (at.y + step).min(top), at.z)
            });
            highest = highest.max(server.character_at(me).unwrap().y);
        }
        if ladder || setting == Some("WallJump") {
            assert!(highest > top - 0.5, "{setting:?}: {highest}");
            assert_eq!(players[0].network.corrections(), 0, "{:?}", server.log);
            assert_eq!(server.network.flag_count(), 0, "{:?}", server.log);
        } else {
            assert!(highest < start.y + 1.5 + 7.2 * 1.15 + 2.5, "{highest}");
            assert!(players[0].network.corrections() > 0);
            assert!(
                flagged(&server, crate::movement::IN_THE_AIR),
                "{:?}",
                server.log
            );
        }
    }
}

/// Part 2: with `MantleHeight` 4 a character climbs onto a box 3.5 high,
/// and with `LedgeGrab` it jumps at a wall 12 high (far over a jump),
/// hangs from its top and pulls up onto it, under `--emulate 75,10,2`
/// with either authority.
#[test]
fn a_ledge_is_mantled_and_hung_from_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        for (height, setting) in [(3.5, "MantleHeight"), (12.0, "LedgeGrab")] {
            let (mut server, mut players) = game_with(make, 1, conditions);
            let me = players[0].scripts.local_player().unwrap();
            frames(&mut server, &mut players, 30, &[]);
            let character = server.character(me).unwrap();
            let controller = crate::ownership::controller_of(&server.world, character).unwrap();
            let value = if setting == "LedgeGrab" {
                Value::Bool(true)
            } else {
                Value::Number(4.0)
            };
            server
                .world
                .set_property(controller, setting, value)
                .unwrap();
            let start = server.character_at(me).unwrap();
            let face = start.z - 9.0;
            block(
                &mut server.world,
                Vector3::new(40.0, height, 40.0),
                Vector3::new(start.x, height * 0.5, face - 20.0),
            );
            frames(&mut server, &mut players, 30, &[]);
            let input = MoveInput {
                forward: true,
                jump: setting == "LedgeGrab",
                ..MoveInput::default()
            };
            frames(&mut server, &mut players, 150, &[input]);
            frames(&mut server, &mut players, 60, &[]);
            let up = server.character_at(me).unwrap();
            assert!(
                up.y > height + 1.0 && up.z < face,
                "{authority} {setting}: {up:?}"
            );
            let device = players[0].character_at(me).unwrap();
            let gap =
                ((device.x - up.x).powi(2) + (device.y - up.y).powi(2) + (device.z - up.z).powi(2))
                    .sqrt();
            assert!(
                gap < 0.05,
                "{authority} {setting}: device {device:?}, server {up:?}"
            );
            assert_eq!(
                server.network.flag_count(),
                0,
                "{authority} {setting}: {:?}",
                server.log
            );
            assert_eq!(
                players[0].network.corrections(),
                0,
                "{authority} {setting}: {:?}",
                players[0].log
            );
            let stats = players[0].network.prediction();
            assert_eq!(stats.snaps, 0, "{authority} {setting}: {stats:?}");
            assert!(stats.largest < 0.5, "{authority} {setting}: {stats:?}");
        }
    }
}

/// Turns `setting` on for the player's controller on the server and on
/// their device (a class default the device would otherwise only learn
/// from replication).
fn turn_on(server: &mut Device, me: InstanceId, setting: &str) {
    let character = server.character(me).unwrap();
    let controller = crate::ownership::controller_of(&server.world, character).unwrap();
    server
        .world
        .set_property(controller, setting, Value::Bool(true))
        .unwrap();
}

/// No flags, no corrections and no snaps for the one player.
fn clean(server: &Device, players: &[Device], what: &str) {
    assert_eq!(server.network.flag_count(), 0, "{what}: {:?}", server.log);
    assert_eq!(
        players[0].network.corrections(),
        0,
        "{what}: {:?}",
        players[0].log
    );
    let stats = players[0].network.prediction();
    assert_eq!(stats.snaps, 0, "{what}: {stats:?}");
    assert!(stats.largest < 0.5, "{what}: {stats:?}");
}

#[test]
fn a_wall_jump_and_a_slope_slide_pass_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        // Into a wall 4 ahead, a jump, and a second jump off the wall.
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        turn_on(&mut server, me, "WallJump");
        let start = server.character_at(me).unwrap();
        let face = start.z - 4.0;
        block(
            &mut server.world,
            Vector3::new(40.0, 40.0, 2.0),
            Vector3::new(start.x, 20.0, face - 1.0),
        );
        frames(&mut server, &mut players, 30, &[]);
        frames(&mut server, &mut players, 30, &[forward()]);
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        frames(&mut server, &mut players, 1, &[jump]);
        frames(&mut server, &mut players, 9, &[]);
        let before = server.character_at(me).unwrap();
        frames(&mut server, &mut players, 1, &[jump]);
        let mut highest = before.y;
        for _ in 0..30 {
            frames(&mut server, &mut players, 1, &[]);
            highest = highest.max(players[0].character_at(me).unwrap().y);
        }
        frames(&mut server, &mut players, 90, &[]);
        let after = server.character_at(me).unwrap();
        assert!(
            highest > before.y + 5.0,
            "{authority}: {highest} from {before:?}"
        );
        assert!(
            after.z > before.z + 1.5,
            "{authority}: {after:?} from {before:?}"
        );
        clean(&server, &players, &format!("{authority} wall jump"));

        // A jump onto a slope steeper than a walk takes (its foot on the
        // spawn pad, whose top is at 1), and a slide back down it.
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        turn_on(&mut server, me, "SlopeSlide");
        let start = server.character_at(me).unwrap();
        let foot = start.z - 3.0;
        let length = 20.0 / 50f32.to_radians().tan();
        let slope = block(
            &mut server.world,
            Vector3::new(40.0, 20.0, length),
            Vector3::new(start.x, 11.0, foot - length * 0.5),
        );
        server
            .world
            .set_property(
                slope,
                "Shape",
                Value::PartType(axcenity_core::PartType::Wedge),
            )
            .unwrap();
        server
            .world
            .set_property(
                slope,
                "Orientation",
                Value::Vector3(Vector3::new(0.0, 180.0, 0.0)),
            )
            .unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let leap = MoveInput {
            forward: true,
            jump: true,
            ..MoveInput::default()
        };
        let mut slid = false;
        let mut highest = start.y;
        for _ in 0..20 {
            frames(&mut server, &mut players, 1, &[leap]);
            highest = highest.max(players[0].character_at(me).unwrap().y);
        }
        for _ in 0..120 {
            frames(&mut server, &mut players, 1, &[]);
            let character = players[0].character(me).unwrap();
            let controller = crate::ownership::controller_of(&players[0].world, character).unwrap();
            slid |= players[0].characters.sliding(controller);
            highest = highest.max(players[0].character_at(me).unwrap().y);
        }
        let after = server.character_at(me).unwrap();
        assert!(slid, "{authority}: it slid");
        assert!(
            highest > start.y + 5.0,
            "{authority}: it leapt onto the slope"
        );
        assert!(
            (after.y - start.y).abs() < 0.05 && after.z > foot - 0.5,
            "{authority}: {after:?}"
        );
        clean(&server, &players, &format!("{authority} slide"));
    }
}

#[test]
fn a_slide_from_a_run_passes_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        turn_on(&mut server, me, "RunSlide");
        let character = server.character(me).unwrap();
        let controller = crate::ownership::controller_of(&server.world, character).unwrap();
        for (name, value) in [("WalkSpeed", 8.0), ("RunSpeed", 20.0)] {
            server
                .world
                .set_property(controller, name, Value::Number(value))
                .unwrap();
        }
        frames(&mut server, &mut players, 30, &[]);
        // A crouched walk first: the root comes down, the feet don't.
        let crouched = MoveInput {
            crouch: true,
            ..forward()
        };
        frames(&mut server, &mut players, 60, &[crouched]);
        frames(&mut server, &mut players, 30, &[]);
        clean(&server, &players, &format!("{authority} crouched walk"));
        let run = MoveInput {
            run: true,
            ..forward()
        };
        frames(&mut server, &mut players, 40, &[run]);
        let slide = MoveInput {
            crouch: true,
            ..run
        };
        frames(&mut server, &mut players, 1, &[slide]);
        // Run and Crouch let go of: it slides on, faster than its walk.
        let mut slid = 0;
        for _ in 0..60 {
            frames(&mut server, &mut players, 1, &[forward()]);
            let character = players[0].character(me).unwrap();
            let controller = crate::ownership::controller_of(&players[0].world, character).unwrap();
            slid += usize::from(players[0].characters.run_sliding(controller));
        }
        frames(&mut server, &mut players, 60, &[]);
        assert!(slid > 30, "{authority}: slid {slid} frames");
        clean(&server, &players, &format!("{authority} slide from a run"));
    }
}

/// A vault over a thin wall at a run (2026-12-29): the course rises less
/// than a jump and goes no faster than the run, so the server takes it.
#[test]
fn a_vault_at_a_run_passes_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        let (mut server, mut players) = game_with(make, 1, conditions);
        let me = players[0].scripts.local_player().unwrap();
        frames(&mut server, &mut players, 30, &[]);
        let character = server.character(me).unwrap();
        let controller = crate::ownership::controller_of(&server.world, character).unwrap();
        for (name, value) in [
            ("WalkSpeed", 8.0),
            ("RunSpeed", 20.0),
            ("MantleHeight", 4.0),
        ] {
            server
                .world
                .set_property(controller, name, Value::Number(value))
                .unwrap();
        }
        let start = server.character_at(me).unwrap();
        let face = start.z - 24.0;
        block(
            &mut server.world,
            Vector3::new(40.0, 2.4, 0.6),
            Vector3::new(start.x, 1.2, face - 0.3),
        );
        frames(&mut server, &mut players, 30, &[]);
        let run = MoveInput {
            run: true,
            ..forward()
        };
        let mut vaulted = 0;
        for _ in 0..120 {
            frames(&mut server, &mut players, 1, &[run]);
            let character = players[0].character(me).unwrap();
            let controller = crate::ownership::controller_of(&players[0].world, character).unwrap();
            vaulted += usize::from(players[0].characters.vaulting(controller));
        }
        frames(&mut server, &mut players, 60, &[]);
        assert!(vaulted > 30, "{authority}: vaulted {vaulted} frames");
        let over = server.character_at(me).unwrap();
        assert!(over.z < face - 5.0, "{authority}: {over:?}");
        clean(&server, &players, &format!("{authority} vault"));
    }
}

/// Landing from high up (2026-12-29): a jump far higher than the hard
/// landing height, run out of in a roll and walked out of hard. Neither
/// goes faster than the run nor lifts the body, so the server takes both.
#[test]
fn a_roll_and_a_hard_landing_pass_without_flags_or_corrections_with_either_authority() {
    let conditions = Conditions {
        latency: Duration::from_millis(75),
        jitter: Duration::from_millis(10),
        loss: 0.02,
    };
    for (make, authority) in [
        (spawn_arena as fn() -> World, "Client"),
        (server_arena as fn() -> World, "Server"),
    ] {
        for rolls in [true, false] {
            let (mut server, mut players) = game_with(make, 1, conditions);
            let me = players[0].scripts.local_player().unwrap();
            frames(&mut server, &mut players, 30, &[]);
            let character = server.character(me).unwrap();
            let controller = crate::ownership::controller_of(&server.world, character).unwrap();
            for (name, value) in [
                ("WalkSpeed", 8.0),
                ("RunSpeed", 20.0),
                ("JumpHeight", 20.0),
                ("HardLandingHeight", 6.0),
            ] {
                server
                    .world
                    .set_property(controller, name, Value::Number(value))
                    .unwrap();
            }
            server
                .world
                .set_property(controller, "LandingRoll", Value::Bool(true))
                .unwrap();
            frames(&mut server, &mut players, 30, &[]);
            let going = MoveInput {
                run: rolls,
                ..forward()
            };
            let jump = MoveInput {
                jump: true,
                ..going
            };
            frames(&mut server, &mut players, 1, &[jump]);
            let (mut rolled, mut hard) = (0, 0);
            for _ in 0..120 {
                frames(&mut server, &mut players, 1, &[going]);
                let character = players[0].character(me).unwrap();
                let controller =
                    crate::ownership::controller_of(&players[0].world, character).unwrap();
                match players[0].characters.landing(controller) {
                    Some(landing) if landing.roll => rolled += 1,
                    Some(_) => hard += 1,
                    None => {}
                }
            }
            frames(&mut server, &mut players, 60, &[]);
            let what = if rolls { "roll" } else { "hard landing" };
            if rolls {
                assert!(
                    rolled > 20 && hard == 0,
                    "{authority}: rolled {rolled}, hard {hard}"
                );
            } else {
                assert!(
                    hard > 15 && rolled == 0,
                    "{authority}: rolled {rolled}, hard {hard}"
                );
            }
            clean(&server, &players, &format!("{authority} {what}"));
        }
    }
}
