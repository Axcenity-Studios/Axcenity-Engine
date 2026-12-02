//! Physics baseline (advanced physics program, phase AP0): focused scenes
//! that time one kind of work each, so later phases (buoyancy, force
//! volumes, destruction, deformables) are compared against the same
//! numbers. Each scene prints one line; nothing is asserted but finite
//! results, since timings depend on the machine.
//!
//! `cargo test --release -p axcenity-physics -- --ignored --nocapture --test-threads 1 ap0_`
//!
//! The scenes: a pile of falling blocks at three sizes (awake and asleep),
//! scene queries over 10,000 anchored parts, joint chains, welded
//! assemblies and cars, and rapier's own soft bodies (rope, cloth, a
//! volume) with no Instances involved, as the deformables phase's starting
//! point. Results: `docs/research/advanced-physics/ap0-audit.md`.

use std::time::Instant;

use axcenity_assets::Assets;
use axcenity_core::{CFrame, ClassName, InstanceId, PartType, Value, Vector3, World};
use rapier3d::prelude::*;

use super::*;

/// Frames each timed run steps, at 60 a second (one fixed step a frame).
const FRAMES: usize = 600;

fn part(world: &mut World, position: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(anchored));
    id
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn floor(world: &mut World, side: f32) {
    part(world, v(0.0, -0.5, 0.0), v(side, 1.0, side), true);
}

/// A small, repeatable generator (SplitMix64), so every run asks the same
/// queries.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

/// Mean, median, 99th percentile and worst of `times` (ms).
struct Spread {
    mean: f64,
    median: f64,
    p99: f64,
    worst: f64,
}

impl Spread {
    fn of(times: &[f64]) -> Self {
        let mut sorted = times.to_vec();
        sorted.sort_by(f64::total_cmp);
        let at = |share: f64| sorted[((sorted.len() - 1) as f64 * share).round() as usize];
        Self {
            mean: sorted.iter().sum::<f64>() / sorted.len() as f64,
            median: at(0.5),
            p99: at(0.99),
            worst: *sorted.last().unwrap(),
        }
    }
}

impl std::fmt::Display for Spread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "mean {:.3} median {:.3} p99 {:.3} worst {:.3} ms",
            self.mean, self.median, self.p99, self.worst
        )
    }
}

/// Steps `frames` frames of 1/60 s; each frame's `Physics::step` time (ms).
fn time_frames(physics: &mut Physics, world: &mut World, frames: usize) -> Vec<f64> {
    (0..frames)
        .map(|_| {
            let started = Instant::now();
            physics.step(world, STEP_SECONDS);
            started.elapsed().as_secs_f64() * 1e3
        })
        .collect()
}

/// Dynamic bodies awake and asleep, colliders, and joints.
fn counts(physics: &Physics) -> String {
    let dynamic = physics.rapier.bodies.iter().filter(|(_, b)| b.is_dynamic());
    let (mut awake, mut asleep) = (0, 0);
    for (_, body) in dynamic {
        if body.is_sleeping() {
            asleep += 1;
        } else {
            awake += 1;
        }
    }
    let memory = physics.memory();
    format!(
        "bodies awake {awake} asleep {asleep}, colliders {}, joints {}, contact pairs {}, rapier memory {:.1} MB",
        physics.rapier.colliders.len(),
        physics.rapier.impulse_joints.len(),
        physics.rapier.narrow_phase.contact_pairs().count(),
        memory.bytes as f64 / 1e6
    )
}

/// `count` 2×2×2 blocks (every fifth a ball) in columns of ten, spaced so
/// they fall straight and settle as stacks on a 400-unit floor.
fn pile(count: usize) -> World {
    let mut world = World::new();
    floor(&mut world, 400.0);
    let columns = count.div_ceil(10);
    let side = (columns as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let column = i / 10;
        let x = (column % side) as f32 * 3.0 - side as f32 * 1.5;
        let z = (column / side) as f32 * 3.0 - side as f32 * 1.5;
        let y = 1.0 + (i % 10) as f32 * 2.2 + 4.0;
        let id = part(&mut world, v(x, y, z), v(2.0, 2.0, 2.0), false);
        if i % 5 == 4 {
            set(&mut world, id, "Shape", Value::PartType(PartType::Ball));
        }
    }
    world
}

#[test]
#[ignore]
fn ap0_bodies_falling_and_asleep() {
    for count in [1_000, 4_000, 10_000] {
        let mut world = pile(count);
        let mut physics = Physics::new();
        let started = Instant::now();
        physics.step(&mut world, STEP_SECONDS);
        let first = started.elapsed().as_secs_f64() * 1e3;
        let falling = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
        let after_falling = counts(&physics);
        // Settle, then time the pile at rest.
        time_frames(&mut physics, &mut world, 600);
        let resting = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
        println!(
            "AP0 pile {count}: first step {first:.1} ms; falling (10 s) {falling}; {after_falling}"
        );
        println!(
            "AP0 pile {count}: at rest after 20 s {resting}; {}",
            counts(&physics)
        );
    }
}

/// A 100×100 grid of anchored 2×2×2 parts (10,000) spaced 4 apart.
fn grid() -> World {
    let mut world = World::new();
    floor(&mut world, 420.0);
    for i in 0..100 {
        for j in 0..100 {
            let x = i as f32 * 4.0 - 200.0;
            let z = j as f32 * 4.0 - 200.0;
            part(&mut world, v(x, 1.0, z), v(2.0, 2.0, 2.0), true);
        }
    }
    world
}

#[test]
#[ignore]
fn ap0_queries_over_10000_parts() {
    let world = grid();
    let assets = Assets::default();
    let params = QueryParams::default();
    let mut random = Random(7);
    // The first queries build each thread's bounds (and after four, the tree).
    for _ in 0..8 {
        raycast(
            &world,
            &assets,
            v(0.0, 20.0, 0.0),
            v(0.0, -40.0, 0.0),
            &params,
        );
    }
    let mut time = |name: &str, count: usize, query: &mut dyn FnMut(&mut Random) -> bool| {
        let started = Instant::now();
        let mut hits = 0;
        for _ in 0..count {
            hits += usize::from(query(&mut random));
        }
        let each = started.elapsed().as_secs_f64() * 1e6 / count as f64;
        println!("AP0 query {name}: {each:.2} µs each ({hits} of {count} found something)");
    };
    time("raycast down 40", 20_000, &mut |r| {
        let at = v(r.between(-200.0, 200.0), 20.0, r.between(-200.0, 200.0));
        raycast(&world, &assets, at, v(0.0, -40.0, 0.0), &params).is_some()
    });
    time("raycast across 60", 20_000, &mut |r| {
        let at = v(r.between(-200.0, 200.0), 1.0, r.between(-200.0, 200.0));
        let angle = r.between(0.0, std::f32::consts::TAU);
        let direction = v(angle.cos() * 60.0, 0.0, angle.sin() * 60.0);
        raycast(&world, &assets, at, direction, &params).is_some()
    });
    time("spherecast r1 down 40", 5_000, &mut |r| {
        let center = v(r.between(-200.0, 200.0), 20.0, r.between(-200.0, 200.0));
        let shape = CastShape::Ball {
            center,
            radius: 1.0,
        };
        shapecast(&world, &assets, shape, v(0.0, -40.0, 0.0), &params).is_some()
    });
    time("parts_in_radius r8", 5_000, &mut |r| {
        let center = v(r.between(-200.0, 200.0), 1.0, r.between(-200.0, 200.0));
        !parts_in_radius(&world, &assets, center, 8.0, &params).is_empty()
    });
    time("parts_in_box 16", 5_000, &mut |r| {
        let center = v(r.between(-200.0, 200.0), 1.0, r.between(-200.0, 200.0));
        let cframe = CFrame {
            position: center,
            ..CFrame::IDENTITY
        };
        !parts_in_box(&world, &assets, cframe, v(16.0, 16.0, 16.0), &params).is_empty()
    });
}

/// `chains` chains of `links` 1×1×1 parts joined by ball sockets, each
/// hanging from an anchored part, started level so they swing.
fn chains(chains: usize, links: usize) -> World {
    let mut world = World::new();
    floor(&mut world, 400.0);
    for c in 0..chains {
        let x = (c % 10) as f32 * 8.0 - 40.0;
        let z = (c / 10) as f32 * 8.0 - 40.0;
        let top = links as f32 * 1.2 + 10.0;
        let mut above = part(&mut world, v(x, top, z), v(1.0, 1.0, 1.0), true);
        for l in 0..links {
            let link = part(
                &mut world,
                v(x + (l + 1) as f32 * 1.2, top, z),
                v(1.0, 1.0, 1.0),
                false,
            );
            let a0 = world.create(ClassName::Attachment).unwrap();
            world.set_parent(a0, Some(above)).unwrap();
            set(&mut world, a0, "Position", Value::Vector3(v(0.6, 0.0, 0.0)));
            let a1 = world.create(ClassName::Attachment).unwrap();
            world.set_parent(a1, Some(link)).unwrap();
            set(
                &mut world,
                a1,
                "Position",
                Value::Vector3(v(-0.6, 0.0, 0.0)),
            );
            let joint = world.create(ClassName::BallSocketConstraint).unwrap();
            world.set_parent(joint, Some(link)).unwrap();
            set(&mut world, joint, "Attachment0", Value::Instance(Some(a0)));
            set(&mut world, joint, "Attachment1", Value::Instance(Some(a1)));
            above = link;
        }
    }
    world
}

#[test]
#[ignore]
fn ap0_joint_chains() {
    let mut world = chains(100, 20);
    let mut physics = Physics::new();
    physics.step(&mut world, STEP_SECONDS);
    let swinging = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
    println!(
        "AP0 joints 100 chains × 20 ball sockets: {swinging}; {}",
        counts(&physics)
    );
}

#[test]
#[ignore]
fn ap0_welded_assemblies() {
    let mut world = World::new();
    floor(&mut world, 400.0);
    for a in 0..500 {
        let x = (a % 25) as f32 * 6.0 - 75.0;
        let z = (a / 25) as f32 * 6.0 - 60.0;
        let y = 6.0 + (a % 3) as f32 * 4.0;
        let parts: Vec<_> = (0..4)
            .map(|i| part(&mut world, v(x + i as f32, y, z), v(1.0, 1.0, 1.0), false))
            .collect();
        for pair in parts.windows(2) {
            let weld = world.create(ClassName::WeldConstraint).unwrap();
            world.set_parent(weld, Some(pair[0])).unwrap();
            set(&mut world, weld, "Part0", Value::Instance(Some(pair[0])));
            set(&mut world, weld, "Part1", Value::Instance(Some(pair[1])));
        }
    }
    let mut physics = Physics::new();
    let started = Instant::now();
    physics.step(&mut world, STEP_SECONDS);
    let first = started.elapsed().as_secs_f64() * 1e3;
    let falling = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
    println!(
        "AP0 welds 500 assemblies of 4: first step {first:.1} ms; {falling}; {}",
        counts(&physics)
    );
}

/// An empty car (as in `vehicle_tests`) at `at`, its throttle full.
fn car(world: &mut World, at: Vector3) {
    let chassis = part(world, at, v(6.0, 1.0, 10.0), false);
    let seat = world.create(ClassName::VehicleSeat).unwrap();
    world.set_parent(seat, Some(world.workspace())).unwrap();
    set(
        world,
        seat,
        "Position",
        Value::Vector3(v(at.x, at.y + 1.0, at.z + 1.0)),
    );
    set(world, seat, "Size", Value::Vector3(v(2.0, 1.0, 2.0)));
    set(world, seat, "Anchored", Value::Bool(false));
    set(world, seat, "Throttle", Value::Number(1.0));
    set(world, seat, "Steer", Value::Number(0.3));
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(chassis)).unwrap();
    set(world, weld, "Part0", Value::Instance(Some(chassis)));
    set(world, weld, "Part1", Value::Instance(Some(seat)));
    for (x, z) in [(-3.5, -3.5), (3.5, -3.5), (-3.5, 3.5), (3.5, 3.5)] {
        let wheel = world.create(ClassName::VehicleWheel).unwrap();
        world.set_parent(wheel, Some(chassis)).unwrap();
        set(world, wheel, "Position", Value::Vector3(v(x, -1.0, z)));
        set(world, wheel, "Steers", Value::Bool(z < 0.0));
        let shown = part(
            world,
            v(at.x + x, at.y - 1.0, at.z + z),
            v(0.8, 2.0, 2.0),
            true,
        );
        set(world, shown, "Shape", Value::PartType(PartType::Cylinder));
        set(world, shown, "CanCollide", Value::Bool(false));
        set(world, wheel, "WheelPart", Value::Instance(Some(shown)));
    }
}

#[test]
#[ignore]
fn ap0_cars() {
    let mut world = World::new();
    floor(&mut world, 2_000.0);
    for c in 0..32 {
        let x = (c % 8) as f32 * 40.0 - 160.0;
        let z = (c / 8) as f32 * 60.0 - 120.0;
        car(&mut world, v(x, 3.0, z));
    }
    let mut physics = Physics::new();
    physics.step(&mut world, STEP_SECONDS);
    let driving = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
    println!("AP0 cars 32 driving: {driving}; {}", counts(&physics));
}

/// rapier's soft bodies on their own (no Instances): what a rope, a cloth
/// and a jelly cost a step at the engine's gravity and scale, and whether
/// they stay finite. The starting point for the deformables phases.
#[test]
#[ignore]
fn ap0_rapier_soft_bodies() {
    type Make = Box<dyn Fn() -> SoftBodyBuilder>;
    let scenes: [(&str, Make); 4] = [
        (
            "rope 64 particles, 20 units, one end pinned",
            Box::new(|| {
                SoftBodyBuilder::rope(Vec3::new(0.0, 30.0, 0.0), Vec3::new(20.0, 30.0, 0.0), 64)
                    .particle_mass(0.05)
                    .pinned_particles([0])
            }),
        ),
        (
            "cloth 32×32 particles, 10×10 units, top row pinned",
            Box::new(|| {
                SoftBodyBuilder::cloth(
                    Vec3::new(-5.0, 30.0, 0.0),
                    Vec3::new(10.0 / 31.0, 0.0, 0.0),
                    Vec3::new(0.0, 0.0, 10.0 / 31.0),
                    32,
                    32,
                )
                .particle_mass(0.01)
                .pinned_particles(0..32)
            }),
        ),
        (
            "cloth 64×64 particles, 10×10 units, top row pinned",
            Box::new(|| {
                SoftBodyBuilder::cloth(
                    Vec3::new(-5.0, 30.0, 0.0),
                    Vec3::new(10.0 / 63.0, 0.0, 0.0),
                    Vec3::new(0.0, 0.0, 10.0 / 63.0),
                    64,
                    64,
                )
                .particle_mass(0.005)
                .pinned_particles(0..64)
            }),
        ),
        (
            "jelly cube 6×6×6 particles, 4 units, dropped",
            Box::new(|| {
                SoftBodyBuilder::cuboid(Vec3::new(0.0, 10.0, 0.0), Vec3::splat(2.0), 6, 6, 6)
                    .particle_mass(0.1)
            }),
        ),
    ];
    for (name, build) in scenes {
        let mut rapier = PhysicsWorld::new();
        rapier.gravity = Vec3::new(0.0, -GRAVITY, 0.0);
        rapier.colliders.insert(
            ColliderBuilder::cuboid(100.0, 0.5, 100.0).translation(Vec3::new(0.0, -0.5, 0.0)),
        );
        // A box for the cloth and jelly to fall onto.
        rapier
            .colliders
            .insert(ColliderBuilder::cuboid(2.0, 2.0, 2.0).translation(Vec3::new(0.0, 2.0, 5.0)));
        let started = Instant::now();
        let handle = rapier.insert_soft_body(build());
        let built = started.elapsed().as_secs_f64() * 1e3;
        let times: Vec<f64> = (0..FRAMES)
            .map(|_| {
                let started = Instant::now();
                rapier.step();
                started.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let body = &rapier.soft_bodies[handle];
        let finite = body.particle_positions().all(|p| p.is_finite());
        let lowest = body
            .particle_positions()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        println!(
            "AP0 soft {name}: built {built:.2} ms; step {}; {} particles, finite {finite}, lowest y {lowest:.2}",
            Spread::of(&times),
            body.num_particles()
        );
    }
}

/// `count` 2×2×2 parts (every fifth a ball, densities 0.3 to 0.9) dropped
/// into a 400-wide pool, in a square spaced 3 apart.
fn floating(count: usize) -> World {
    let mut world = World::new();
    let pool = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(pool, Some(world.workspace())).unwrap();
    set(
        &mut world,
        pool,
        "Size",
        Value::Vector3(v(400.0, 100.0, 400.0)),
    );
    set(
        &mut world,
        pool,
        "Position",
        Value::Vector3(v(0.0, -50.0, 0.0)),
    );
    let side = (count as f32).sqrt().ceil() as usize;
    for i in 0..count {
        let x = (i % side) as f32 * 3.0 - side as f32 * 1.5;
        let z = (i / side) as f32 * 3.0 - side as f32 * 1.5;
        let id = part(
            &mut world,
            v(x, 2.0 + (i % 3) as f32, z),
            v(2.0, 2.0, 2.0),
            false,
        );
        let density = 0.3 + 0.15 * (i % 5) as f32;
        let physical = axcenity_core::PhysicalProperties::new(density, 0.5, 0.25, 1.0, 1.0);
        set(
            &mut world,
            id,
            "CustomPhysicalProperties",
            Value::PhysicalProperties(Some(physical)),
        );
        if i % 5 == 4 {
            set(&mut world, id, "Shape", Value::PartType(PartType::Ball));
        }
    }
    world
}

/// AP1b: parts floating in a pool, the whole step and the buoyancy in it
/// (budget: 200 parts 0.3 ms, 1,000 parts 1.5 ms on the reference
/// desktop), and reading the water when the Workspace's tree changes.
#[test]
#[ignore]
fn ap1b_floating_parts() {
    for count in [200, 1_000] {
        let mut world = floating(count);
        let mut physics = Physics::new();
        // The first 2 s: dropping in and bobbing.
        let buoyancy_before = physics.buoyancy_time;
        let bobbing = Spread::of(&time_frames(&mut physics, &mut world, 120));
        let bobbing_buoyancy =
            (physics.buoyancy_time - buoyancy_before).as_secs_f64() * 1e3 / 120.0;
        time_frames(&mut physics, &mut world, 480);
        let buoyancy_before = physics.buoyancy_time;
        let floating = Spread::of(&time_frames(&mut physics, &mut world, FRAMES));
        let floating_buoyancy =
            (physics.buoyancy_time - buoyancy_before).as_secs_f64() * 1e3 / FRAMES as f64;
        println!(
            "AP1b floating {count}: bobbing (2 s) {bobbing}, buoyancy {bobbing_buoyancy:.3} ms a frame"
        );
        println!(
            "AP1b floating {count}: after 10 s {floating}, buoyancy {floating_buoyancy:.3} ms a frame; {}",
            counts(&physics)
        );
    }
    // The water is read again only when a Terrain or WaterVolume changes,
    // but any change to the tree makes the cache look through it.
    let mut world = grid();
    let mut cache = axcenity_core::water::WaterCache::default();
    cache.update(&world);
    let mut times = Vec::new();
    for i in 0..200 {
        part(
            &mut world,
            v(1000.0 + i as f32, 0.0, 0.0),
            v(1.0, 1.0, 1.0),
            true,
        );
        let started = Instant::now();
        let (_, read) = cache.update(&world);
        times.push(started.elapsed().as_secs_f64() * 1e3);
        assert!(!read);
    }
    println!(
        "AP1b water cache, 10,000 parts, a part added each frame: {}",
        Spread::of(&times)
    );
}
