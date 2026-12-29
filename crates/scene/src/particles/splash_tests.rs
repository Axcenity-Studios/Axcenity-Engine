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

/// A hull 40 long and 10 wide, half under the pool's surface.
fn boat(world: &mut World, at: Vector3, yaw: f32) -> InstanceId {
    let hull = world.create(ClassName::Part).unwrap();
    world.set_parent(hull, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Vector3::new(40.0, 6.0, 10.0)),
        ("Position", at),
        ("Orientation", Vector3::new(0.0, yaw, 0.0)),
    ] {
        world
            .set_property(hull, name, Value::Vector3(value))
            .unwrap();
    }
    hull
}

/// A big pool for a boat: 2000 square, its surface at 0.
fn sea() -> World {
    let mut world = World::new();
    let water = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(water, Some(world.workspace())).unwrap();
    for (name, value) in [
        ("Size", Vector3::new(2000.0, 20.0, 2000.0)),
        ("Position", Vector3::new(0.0, -10.0, 0.0)),
    ] {
        world
            .set_property(water, name, Value::Vector3(value))
            .unwrap();
    }
    world
}

#[test]
fn a_boat_leaves_a_wake_from_its_bow_back_and_sends_no_rings() {
    let mut world = sea();
    // Turned a quarter, its length lies along Z.
    let hull = boat(&mut world, Vector3::new(0.0, 0.0, 100.0), 90.0);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    // 15 units a second along -Z for 8 seconds.
    slide(
        &mut world,
        &mut particles,
        hull,
        Vector3::new(0.0, 0.0, -15.0),
        480,
    );
    assert_eq!(
        particles.splashes.ring_count(),
        0,
        "a boat's wake, not rings"
    );
    let wakes: Vec<_> = particles.splashes.wakes().collect();
    assert_eq!(wakes.len(), 1);
    let wake = &wakes[0];
    assert!(
        (wake.length - 40.0).abs() < 0.1 && (wake.beam - 10.0).abs() < 0.1,
        "{wake:?}"
    );
    assert!((wake.speed - 15.0).abs() < 0.5, "{wake:?}");
    assert!((wake.heading[1] + 1.0).abs() < 1e-3, "heading -Z: {wake:?}");
    // Its bow is its leading end, on the surface.
    assert!(
        (wake.bow.z - (100.0 - 120.0 - 20.0)).abs() < 1.0 && wake.bow.y.abs() < 1e-4,
        "{wake:?}"
    );
    // Its trail runs back from the bow, newest first, a point every 10
    // units (a quarter of its length, more than 0.6 of its beam): 120
    // units in 8 s.
    assert!(
        (11..=13).contains(&wake.trail.len()),
        "{}",
        wake.trail.len()
    );
    assert!(
        wake.trail
            .windows(2)
            .all(|w| w[0].age <= w[1].age && w[0].at.z < w[1].at.z)
    );
    assert!(
        wake.trail
            .iter()
            .all(|p| (p.speed - 15.0).abs() < 4.0 || p.age > 7.5)
    );
    // Steady along (after setting off at once), it stirs nothing.
    assert!(wake.churn < 0.2, "{wake:?}");
    let mut list = crate::build_draw_list(
        &world,
        &axcenity_assets::Assets::new("."),
        axcenity_render::Camera {
            position: axcenity_render::glam::Vec3::new(0.0, 100.0, 100.0),
            look_at: axcenity_render::glam::Vec3::ZERO,
            fov_y_degrees: 60.0,
        },
    );
    particles.draw(&mut list, &world, &axcenity_assets::Assets::new("."));
    assert_eq!(list.water_wakes.len(), 1);
    // Stopped, it stands still and its wake ages on; long after, gone.
    for _ in 0..60 {
        particles.update(&world, FRAME);
    }
    let stopped = particles.splashes.wakes().next().unwrap();
    assert_eq!(stopped.speed, 0.0);
    assert!(stopped.trail[0].age >= 1.0);
    assert!(particles.is_active(&world));
    for _ in 0..(60 * (axcenity_render::WATER_WAKE_LIFE as usize + 1)) {
        particles.update(&world, FRAME);
    }
    assert_eq!(particles.splashes.wake_count(), 0);
}

#[test]
fn a_boat_speeding_up_or_slowing_down_churns_the_water_and_a_short_part_is_no_boat() {
    let mut world = sea();
    let hull = boat(&mut world, Vector3::new(0.0, 0.0, 0.0), 0.0);
    let mut particles = Particles::new();
    particles.update(&world, FRAME);
    // From still, along +X, speeding up by 1 unit a second each second.
    for k in 0..180 {
        let speed = k as f32 / 60.0;
        slide(
            &mut world,
            &mut particles,
            hull,
            Vector3::new(speed, 0.0, 0.0),
            1,
        );
    }
    let wake = particles.splashes.wakes().next().unwrap();
    assert!(wake.churn > 0.5, "{wake:?}");
    assert!(wake.heading[0] > 0.99);
    // A 2-unit block wading only rings.
    let (mut pond, block) = pool(false);
    let mut particles = Particles::new();
    place(&mut pond, block, Vector3::new(-10.0, 0.0, 0.0));
    particles.update(&pond, FRAME);
    slide(
        &mut pond,
        &mut particles,
        block,
        Vector3::new(6.0, 0.0, 0.0),
        60,
    );
    assert_eq!(particles.splashes.wake_count(), 0);
    assert!(particles.splashes.ring_count() > 0);
}
