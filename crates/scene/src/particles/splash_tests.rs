//! Splashes (advanced physics AP1e).

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::Particles;

const FRAME: f32 = 1.0 / 60.0;

/// A world with a pool whose surface is at 0 (unless `dry`), and a 2-unit
/// block over it at y = 20.
fn pool(dry: bool) -> (World, InstanceId) {
    let mut world = World::new();
    if !dry {
        let water = world.create(ClassName::WaterVolume).unwrap();
        world.set_parent(water, Some(world.workspace())).unwrap();
        for (name, value) in [
            ("Size", Vector3::new(100.0, 20.0, 100.0)),
            ("Position", Vector3::new(0.0, -10.0, 0.0)),
        ] {
            world
                .set_property(water, name, Value::Vector3(value))
                .unwrap();
        }
    }
    let block = world.create(ClassName::Part).unwrap();
    world.set_parent(block, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Vector3::new(2.0, 2.0, 2.0)),
        ("Position", Vector3::new(3.0, 20.0, -4.0)),
    ] {
        world
            .set_property(block, name, Value::Vector3(value))
            .unwrap();
    }
    (world, block)
}

/// Moves `block` by `speed` units a second up (down when negative) for
/// `frames` frames, updating the particles each.
fn move_by(
    world: &mut World,
    particles: &mut Particles,
    block: InstanceId,
    speed: f32,
    frames: usize,
) {
    for _ in 0..frames {
        let at = world
            .get(block)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let next = Vector3::new(at.x, at.y + speed * FRAME, at.z);
        world
            .set_property(block, "Position", Value::Vector3(next))
            .unwrap();
        particles.update(world, FRAME);
    }
}

#[test]
fn a_part_that_drops_into_water_splashes_where_it_went_in() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    // 21 units down at 60 a second: its bottom passes the surface.
    move_by(&mut world, &mut particles, block, -60.0, 21);
    let splashed = particles.splashes.count();
    assert!(splashed >= 6, "{splashed}");
    for drop in &particles.splashes.sprites().collect::<Vec<_>>() {
        let p = drop.position;
        assert!(
            (p.x - 3.0).hypot(p.z + 4.0) < 4.0,
            "near where it went in: {p:?}"
        );
        assert!(p.y > -0.5 && p.y < 3.0, "at the surface, thrown up: {p:?}");
    }
    // The droplets fall back and are gone within a second and a half.
    for _ in 0..90 {
        particles.update(&world, FRAME);
    }
    assert_eq!(particles.splashes.count(), 0);
}

#[test]
fn a_slow_part_and_a_teleport_dont_splash() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    world
        .set_property(
            block,
            "Position",
            Value::Vector3(Vector3::new(3.0, 1.5, -4.0)),
        )
        .unwrap();
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, -6.0, 30);
    assert_eq!(particles.splashes.count(), 0, "sank in slowly");
    // Put somewhere else under the water in one frame.
    world
        .set_property(
            block,
            "Position",
            Value::Vector3(Vector3::new(3.0, 30.0, -4.0)),
        )
        .unwrap();
    particles.update(&world, FRAME);
    world
        .set_property(
            block,
            "Position",
            Value::Vector3(Vector3::new(3.0, -5.0, -4.0)),
        )
        .unwrap();
    particles.update(&world, FRAME);
    assert_eq!(particles.splashes.count(), 0, "teleported in");
}

#[test]
fn leaping_out_splashes_less_than_diving_in() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, -60.0, 21);
    let dive = particles.splashes.count();
    particles.clear();
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, 60.0, 10);
    let leap = particles.splashes.count();
    assert!(leap > 0 && leap < dive, "{leap} {dive}");
}

#[test]
fn without_water_or_with_splashes_off_nothing_splashes() {
    let (mut world, block) = pool(true);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, -60.0, 30);
    assert_eq!(particles.splashes.count(), 0);
    assert!(
        particles.splashes.is_idle(),
        "nothing tracked without water"
    );

    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    particles.set_splashes(false);
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, -60.0, 21);
    assert_eq!(particles.splashes.count(), 0);
}
