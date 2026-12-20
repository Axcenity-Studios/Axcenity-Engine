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

/// Moves `block` by `velocity` units a second for `frames` frames, updating
/// the particles each.
fn slide(
    world: &mut World,
    particles: &mut Particles,
    block: InstanceId,
    velocity: Vector3,
    frames: usize,
) {
    for _ in 0..frames {
        let at = world
            .get(block)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let next = Vector3::new(
            at.x + velocity.x * FRAME,
            at.y + velocity.y * FRAME,
            at.z + velocity.z * FRAME,
        );
        world
            .set_property(block, "Position", Value::Vector3(next))
            .unwrap();
        particles.update(world, FRAME);
    }
}

fn place(world: &mut World, block: InstanceId, at: Vector3) {
    world
        .set_property(block, "Position", Value::Vector3(at))
        .unwrap();
}

#[test]
fn what_wades_through_the_water_leaves_rings_behind_it_on_the_surface() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    // Half in, half out: through the surface.
    place(&mut world, block, Vector3::new(-10.0, 0.0, 0.0));
    particles.update(&world, FRAME);
    // 6 units a second along X for a second: a ring every 0.8 units (0.4
    // of its 2-unit width).
    slide(
        &mut world,
        &mut particles,
        block,
        Vector3::new(6.0, 0.0, 0.0),
        60,
    );
    let rings: Vec<_> = particles.splashes.ripples().collect();
    assert!((6..=9).contains(&rings.len()), "{}", rings.len());
    for ring in &rings {
        assert!(ring.center.y.abs() < 1e-4, "on the surface: {ring:?}");
        assert!(
            (-10.1..=-3.9).contains(&ring.center.x),
            "along its way: {ring:?}"
        );
        assert!(ring.height > 0.01 && ring.height < 0.1, "{ring:?}");
        assert!((ring.size - 2.0).abs() < 1e-4);
    }
    // The oldest first, where it started.
    assert!(rings[0].age > rings[rings.len() - 1].age);
    // A list to draw gets them, and the world is still busy while they
    // spread.
    let mut list = crate::build_draw_list(
        &world,
        &axcenity_assets::Assets::new("."),
        axcenity_render::Camera {
            position: axcenity_render::glam::Vec3::new(0.0, 10.0, 20.0),
            look_at: axcenity_render::glam::Vec3::ZERO,
            fov_y_degrees: 60.0,
        },
    );
    particles.draw(&mut list, &world, &axcenity_assets::Assets::new("."));
    assert_eq!(list.water_ripples.len(), rings.len());
    assert!(particles.is_active(&world));
    // Gone in three seconds.
    for _ in 0..181 {
        particles.update(&world, FRAME);
    }
    assert_eq!(particles.splashes.ring_count(), 0);
}

#[test]
fn what_lies_still_in_the_water_or_moves_above_it_sends_no_rings() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    place(&mut world, block, Vector3::new(0.0, 0.0, 0.0));
    particles.update(&world, FRAME);
    // Nudged a hair each frame (a script touching it): no ring.
    slide(
        &mut world,
        &mut particles,
        block,
        Vector3::new(0.05, 0.0, 0.0),
        60,
    );
    assert_eq!(particles.splashes.ring_count(), 0);
    // Flying low over the water, not touching it.
    place(&mut world, block, Vector3::new(0.0, 1.5, 0.0));
    particles.update(&world, FRAME);
    slide(
        &mut world,
        &mut particles,
        block,
        Vector3::new(8.0, 0.0, 0.0),
        60,
    );
    assert_eq!(particles.splashes.ring_count(), 0);
}

#[test]
fn something_falling_in_sends_a_big_ring_from_where_it_went_in() {
    let (mut world, block) = pool(false);
    let mut particles = Particles::new();
    place(&mut world, block, Vector3::new(3.0, 3.0, -4.0));
    particles.update(&world, FRAME);
    move_by(&mut world, &mut particles, block, -30.0, 12);
    let rings: Vec<_> = particles.splashes.ripples().collect();
    assert!(!rings.is_empty());
    let first = rings[0];
    assert!((first.center.x - 3.0).abs() < 0.1 && (first.center.z + 4.0).abs() < 0.1);
    assert!(first.center.y.abs() < 1e-4);
    assert!(first.height >= 0.1, "{first:?}");
}

#[test]
fn a_dry_world_has_no_rings() {
    let (mut world, block) = pool(true);
    let mut particles = Particles::new();
    place(&mut world, block, Vector3::new(0.0, 0.0, 0.0));
    particles.update(&world, FRAME);
    slide(
        &mut world,
        &mut particles,
        block,
        Vector3::new(6.0, 0.0, 0.0),
        30,
    );
    assert_eq!(particles.splashes.ring_count(), 0);
}
