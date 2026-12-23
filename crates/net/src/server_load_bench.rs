//! What a host's frame costs with many players, measured in one process so
//! that the players never starve the server of CPU (Shield Phase 11's
//! cloud runs: 64 `axcenity-bots` on two CPUs sent a fraction of their
//! moves). Each player is a whole device joined over the in-memory
//! transport; only the server's steps are timed.
//!
//! The world is like S10k: 9,000 anchored parts (a floor and a grid of
//! blocks), 100 spinners turned every frame, 1,000 drops (100 of them
//! lifted again every second, so about as many parts are always moving),
//! 20 animated figures of 15 parts each, and 97 blocks recolored a frame,
//! as S10k's scripts and animations do.
//!
//! ```text
//! cargo test -p axcenity-net --release --lib -- --ignored bench_host_frame --nocapture
//! ```
//!
//! `AXC_BENCH_PLAYERS` (64), `AXC_BENCH_FRAMES` (300 timed, after 120 to
//! settle) and `AXC_BENCH_AUTHORITY` (`Server`, the default, moves the
//! players' characters on the server as Strict does; `Client` lets their
//! devices move them as Standard does).

use std::time::Duration;
use web_time::Instant;

use axcenity_character::MoveInput;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::Conditions;
use crate::character_tests::{Device, game_with, spawn_arena};
use crate::replication_tests::SECONDS;

const GRID_SIDE: usize = 95;
const SPACING: f32 = 4.0;
const DROPS: usize = 1_000;
const SPINNERS: usize = 100;
const FIGURES: usize = 20;
const LIMBS: usize = 15;
const RECOLORED: usize = 97;

fn part(world: &mut World, name: &str, at: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(size)),
        ("Anchored", Value::Bool(anchored)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

/// S10k's shape on the spawn arena: a grid of blocks with a clearing
/// round the spawn, spinners, and drops above the grid.
fn busy_world(authority: &str) -> World {
    let mut world = spawn_arena();
    let floor = world.find_first_child(world.workspace(), "Floor").unwrap();
    world
        .set_property(
            floor,
            "Size",
            Value::Vector3(Vector3::new(400.0, 1.0, 400.0)),
        )
        .unwrap();
    let half = GRID_SIDE as f32 * SPACING / 2.0;
    let mut blocks = 0;
    'grid: for i in 0..GRID_SIDE {
        for j in 0..GRID_SIDE {
            if blocks + SPINNERS + FIGURES * LIMBS + 1 >= 9_000 {
                break 'grid;
            }
            let (x, z) = (i as f32 * SPACING - half, j as f32 * SPACING - half);
            // Room round the spawn for the players to walk out of.
            if x.abs() < 24.0 && z.abs() < 24.0 {
                continue;
            }
            part(
                &mut world,
                "Block",
                Vector3::new(x, 0.5, z),
                Vector3::new(1.0, 1.0, 1.0),
                true,
            );
            blocks += 1;
        }
    }
    for n in 0..SPINNERS {
        let (x, z) = (
            (n % 10) as f32 * 30.0 - 135.0,
            (n / 10) as f32 * 30.0 - 135.0,
        );
        part(
            &mut world,
            "Spinner",
            Vector3::new(x, 3.0, z),
            Vector3::new(6.0, 0.5, 1.0),
            true,
        );
    }
    for n in 0..FIGURES * LIMBS {
        let figure = n / LIMBS;
        let (x, z) = (
            (figure % 5) as f32 * 40.0 - 80.0,
            (figure / 5) as f32 * 40.0 - 60.0,
        );
        part(
            &mut world,
            "Limb",
            Vector3::new(x, 1.0 + (n % LIMBS) as f32 * 0.4, z + 30.0),
            Vector3::new(0.5, 0.4, 0.5),
            true,
        );
    }
    for n in 0..DROPS {
        let (x, z) = (
            (n % 32) as f32 * 11.0 - 170.0,
            (n / 32) as f32 * 11.0 - 170.0,
        );
        part(
            &mut world,
            "Drop",
            Vector3::new(x, 10.0 + (n % 7) as f32 * 3.0, z),
            Vector3::new(1.0, 1.0, 1.0),
            false,
        );
    }
    let players = world.players();
    world
        .set_property(
            players,
            "CharacterAuthority",
            Value::String(authority.into()),
        )
        .unwrap();
    world
}

fn server_world() -> World {
    busy_world(&authority())
}

fn authority() -> String {
    std::env::var("AXC_BENCH_AUTHORITY").unwrap_or_else(|_| "Server".into())
}

fn setting(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(default)
}

/// The server's frame, as `Device::frame` runs it, with the time each
/// step took: receiving (with the players' moves under server authority),
/// physics, and sending.
fn timed_server_frame(server: &mut Device) -> [Duration; 3] {
    let started = Instant::now();
    server
        .network
        .receive(&mut server.world, &mut server.scripts, SECONDS);
    server
        .network
        .step_characters(&mut server.world, &server.assets, &mut server.characters);
    let received = started.elapsed();
    server.log.extend(server.network.take_log());
    server.scripts.step_players(&mut server.world, SECONDS);
    server.scripts.step(&mut server.world, SECONDS);
    let started = Instant::now();
    let held = server.network.held_parts(&server.world, &server.scripts);
    server.physics.set_held(held);
    server.characters.keep_kinematic(&mut server.world);
    server.physics.step(&mut server.world, SECONDS);
    let physics = started.elapsed();
    server.scripts.heartbeat(&mut server.world, SECONDS);
    let started = Instant::now();
    server.network.send(&mut server.world, &mut server.scripts);
    let sent = started.elapsed();
    server.log.extend(server.network.take_log());
    [received, physics, sent]
}

/// S10k's scripts' work, done directly: every spinner turns a little and
/// every second 100 drops go back up.
fn stir(world: &mut World, frame: usize) {
    let workspace = world.workspace();
    let children: Vec<InstanceId> = world.get(workspace).unwrap().children().to_vec();
    let lift = frame.is_multiple_of(60);
    let mut drops = 0;
    let mut blocks = 0;
    let sway = (frame as f32 * 0.1).sin() * 0.5;
    for id in children {
        let name = world
            .get(id)
            .map(|i| i.name().to_owned())
            .unwrap_or_default();
        if name == "Limb" {
            if let Some(at) = world
                .get(id)
                .and_then(|i| i.property("Position")?.as_vector3())
            {
                let swayed = Vector3::new(at.x.round() + sway, at.y, at.z);
                world
                    .set_property(id, "Position", Value::Vector3(swayed))
                    .unwrap();
            }
        } else if name == "Block" {
            blocks += 1;
            if (blocks + frame * RECOLORED) % 8_000 < RECOLORED {
                let shade = (frame % 255) as f32 / 255.0;
                world
                    .set_property(
                        id,
                        "Color",
                        Value::Color3(axcenity_core::Color3::new(shade, 0.5, 0.5)),
                    )
                    .unwrap();
            }
        } else if name == "Spinner" {
            let turned = Vector3::new(0.0, (frame as f32 * 2.0) % 360.0, 0.0);
            world
                .set_property(id, "Orientation", Value::Vector3(turned))
                .unwrap();
        } else if name == "Drop" && lift {
            drops += 1;
            if (drops + frame / 60 * 100) % DROPS < 100
                && let Some(at) = world
                    .get(id)
                    .and_then(|i| i.property("Position")?.as_vector3())
            {
                world
                    .set_property(
                        id,
                        "Position",
                        Value::Vector3(Vector3::new(at.x, 20.0, at.z)),
                    )
                    .unwrap();
            }
        }
    }
}

fn input(n: usize, frame: usize) -> MoveInput {
    // Out from the spawn, each a different way, turning back now and
    // then; some running.
    let turn = (frame / 90 + n) % 4;
    MoveInput {
        forward: turn == 0 || turn == 3,
        back: turn == 1,
        left: turn == 2,
        right: n.is_multiple_of(3) && turn == 3,
        run: n.is_multiple_of(2),
        ..MoveInput::default()
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

#[test]
#[ignore = "a measurement: cargo test --release -- --ignored bench_host_frame --nocapture"]
fn bench_host_frame() {
    let players = setting("AXC_BENCH_PLAYERS", 64);
    let frames = setting("AXC_BENCH_FRAMES", 300);
    let made = Instant::now();
    let (mut server, mut devices) = game_with(server_world, players, Conditions::default());
    println!(
        "{players} players joined {} in {:.1} s",
        authority(),
        made.elapsed().as_secs_f64()
    );
    let mut timed: Vec<[Duration; 3]> = Vec::new();
    for frame in 0..120 + frames {
        stir(&mut server.world, frame);
        let steps = timed_server_frame(&mut server);
        if frame >= 120 {
            timed.push(steps);
        }
        for (n, device) in devices.iter_mut().enumerate() {
            device.frame(input(n, frame));
        }
    }
    let ms = |i: usize| median(timed.iter().map(|t| t[i].as_secs_f64() * 1e3).collect());
    let total = median(
        timed
            .iter()
            .map(|t| t.iter().map(Duration::as_secs_f64).sum::<f64>() * 1e3)
            .collect(),
    );
    let corrections: u64 = devices.iter().map(|d| d.network.corrections()).sum();
    println!(
        "host frame p50 {total:.2} ms: receive {:.2}, physics {:.2}, send {:.2}; \
         {} flags, {corrections} corrections",
        ms(0),
        ms(1),
        ms(2),
        server.network.flag_count(),
    );
}
