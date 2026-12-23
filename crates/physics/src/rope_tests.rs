//! Ropes (AP6): soft-body ropes between attachments, holding parts up,
//! colliding, blown by the wind, and gone when their Rope is.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn part(world: &mut World, position: Vector3, size: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(anchored));
    id
}

fn attachment(world: &mut World, part: InstanceId, at: Vector3) -> InstanceId {
    let id = world.create(ClassName::Attachment).unwrap();
    world.set_parent(id, Some(part)).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    id
}

fn rope(world: &mut World, a0: InstanceId, a1: Option<InstanceId>, length: f64) -> InstanceId {
    let id = world.create(ClassName::Rope).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Attachment0", Value::Instance(Some(a0)));
    set(world, id, "Attachment1", Value::Instance(a1));
    set(world, id, "Length", Value::Number(length));
    id
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

fn shape(world: &World, id: InstanceId) -> Vec<Vec3> {
    world
        .soft_shape(id)
        .expect("simulated")
        .points
        .iter()
        .map(|&p| to_vec3(p))
        .collect()
}

fn measured(points: &[Vec3]) -> f32 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

/// Where the point `local` on the part `id` is in the world.
fn on_part(world: &World, id: InstanceId, local: Vec3) -> Vec3 {
    let turn = world
        .get(id)
        .unwrap()
        .property("Orientation")
        .and_then(Value::as_vector3)
        .unwrap();
    position(world, id) + orientation_to_quat(turn) * local
}

fn position(world: &World, id: InstanceId) -> Vec3 {
    to_vec3(
        world
            .get(id)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap(),
    )
}

/// Two anchored posts 8 apart with a 12 long rope between their tops.
fn between_posts(world: &mut World) -> InstanceId {
    let left = part(world, v(-4.0, 10.0, 0.0), v(1.0, 1.0, 1.0), true);
    let right = part(world, v(4.0, 10.0, 0.0), v(1.0, 1.0, 1.0), true);
    let a0 = attachment(world, left, v(0.5, 0.0, 0.0));
    let a1 = attachment(world, right, v(-0.5, 0.0, 0.0));
    rope(world, a0, Some(a1), 12.0)
}

#[test]
fn a_rope_between_two_posts_sags_and_keeps_its_length_and_its_ends() {
    let mut world = World::new();
    let id = between_posts(&mut world);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let points = shape(&world, id);
    assert_eq!(points.len(), 25);
    assert!(points.iter().all(|p| p.is_finite()));
    assert!(
        (points[0] - Vec3::new(-3.5, 10.0, 0.0)).length() < 0.05,
        "{:?}",
        points[0]
    );
    assert!((points[24] - Vec3::new(3.5, 10.0, 0.0)).length() < 0.05);
    let length = measured(&points);
    assert!((length - 12.0).abs() < 0.4, "length {length}");
    // It hangs about as low as the catenary says, and has come to rest.
    let lowest = |points: &[Vec3]| points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let rest =
        axcenity_core::rope::rest_points(v(-3.5, 10.0, 0.0), Some(v(3.5, 10.0, 0.0)), 12.0, 25);
    let rest: Vec<Vec3> = rest.into_iter().map(to_vec3).collect();
    assert!(
        (lowest(&points) - lowest(&rest)).abs() < 0.3,
        "lowest {} at rest {}",
        lowest(&points),
        lowest(&rest)
    );
    let before = shape(&world, id);
    run(&mut physics, &mut world, 0.5);
    let moved = before
        .iter()
        .zip(shape(&world, id))
        .map(|(a, b)| (*a - b).length())
        .fold(0.0, f32::max);
    assert!(moved < 0.02, "still moving {moved}");
}

#[test]
fn a_rope_holds_up_a_crate_and_pulls_it_under_its_beam() {
    let mut world = World::new();
    let beam = part(&mut world, v(0.0, 20.0, 0.0), v(4.0, 1.0, 1.0), true);
    let crate_ = part(&mut world, v(3.0, 12.0, 0.0), v(2.0, 2.0, 2.0), false);
    let top = attachment(&mut world, beam, v(0.0, -0.5, 0.0));
    let hook = attachment(&mut world, crate_, v(0.0, 1.0, 0.0));
    let id = rope(&mut world, top, Some(hook), 8.0);
    set(&mut world, id, "Mass", Value::Number(0.5));
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 8.0);
    let at = position(&world, crate_);
    // Swinging on the rope, Length from the beam (the rope stretches a
    // little under a crate ten times its weight).
    let hook_at = on_part(&world, crate_, Vec3::Y);
    let hung = (Vec3::new(0.0, 19.5, 0.0) - hook_at).length();
    assert!(
        (7.9..8.6).contains(&hung),
        "hangs {hung} from the beam, at {at:?}"
    );
    let points = shape(&world, id);
    let off = (points[points.len() - 1] - hook_at).length();
    assert!(off < 0.05, "end {off} off the hook");
}

#[test]
fn a_box_dropped_on_two_ropes_rests_on_them_unless_they_cant_collide() {
    for can_collide in [true, false] {
        let mut world = World::new();
        let left = part(&mut world, v(-4.0, 10.0, 0.0), v(1.0, 1.0, 2.0), true);
        let right = part(&mut world, v(4.0, 10.0, 0.0), v(1.0, 1.0, 2.0), true);
        for z in [-0.6, 0.6] {
            let a0 = attachment(&mut world, left, v(0.5, 0.0, z));
            let a1 = attachment(&mut world, right, v(-0.5, 0.0, z));
            let id = rope(&mut world, a0, Some(a1), 7.5);
            set(&mut world, id, "Mass", Value::Number(2.0));
            set(&mut world, id, "CanCollide", Value::Bool(can_collide));
        }
        let dropped = part(&mut world, v(0.0, 11.0, 0.0), v(1.0, 1.0, 2.0), false);
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 3.0);
        let at = position(&world, dropped);
        if can_collide {
            assert!(
                at.y > 6.0 && at.x.abs() < 1.0 && at.z.abs() < 1.0,
                "fell through: {at:?}"
            );
        } else {
            assert!(at.y < 0.0, "stopped at {at:?}");
        }
    }
}

#[test]
fn the_wind_blows_a_hanging_rope_downwind() {
    let mut world = World::new();
    let post = part(&mut world, v(0.0, 12.0, 0.0), v(1.0, 1.0, 1.0), true);
    let a0 = attachment(&mut world, post, v(0.0, -0.5, 0.0));
    let id = rope(&mut world, a0, None, 6.0);
    let workspace = world.workspace();
    set(
        &mut world,
        workspace,
        "GlobalWind",
        Value::Vector3(v(30.0, 0.0, 0.0)),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let end = *shape(&world, id).last().unwrap();
    assert!(end.x > 1.0, "{end:?}");
    // Not when it isn't wind-affected.
    set(&mut world, id, "WindAffected", Value::Bool(false));
    run(&mut physics, &mut world, 4.0);
    let end = *shape(&world, id).last().unwrap();
    assert!(end.x.abs() < 0.5, "{end:?}");
}

#[test]
fn a_disabled_or_destroyed_rope_leaves_the_simulation_and_its_shape_goes() {
    let mut world = World::new();
    let id = between_posts(&mut world);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.2);
    assert!(world.soft_shape(id).is_some());
    assert_eq!(physics.rapier.soft_bodies.len(), 1);
    set(&mut world, id, "Enabled", Value::Bool(false));
    run(&mut physics, &mut world, 0.1);
    assert!(world.soft_shape(id).is_none());
    assert_eq!(physics.rapier.soft_bodies.len(), 0);
    set(&mut world, id, "Enabled", Value::Bool(true));
    run(&mut physics, &mut world, 0.1);
    assert_eq!(physics.rapier.soft_bodies.len(), 1);
    world.destroy(id).unwrap();
    run(&mut physics, &mut world, 0.1);
    assert_eq!(physics.rapier.soft_bodies.len(), 0);
}

#[test]
fn changing_a_rope_rebuilds_it_where_it_hangs_instead_of_snapping_back() {
    let mut world = World::new();
    let id = between_posts(&mut world);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    let before = shape(&world, id);
    set(&mut world, id, "Damping", Value::Number(0.5));
    run(&mut physics, &mut world, 1.0 / 60.0);
    let after = shape(&world, id);
    let moved = before
        .iter()
        .zip(&after)
        .map(|(a, b)| (*a - *b).length())
        .fold(0.0, f32::max);
    assert!(moved < 0.05, "{moved}");
    // A longer rope has more points and hangs lower.
    set(&mut world, id, "Length", Value::Number(16.0));
    run(&mut physics, &mut world, 3.0);
    let longer = shape(&world, id);
    assert_eq!(longer.len(), 33);
    assert!((measured(&longer) - 16.0).abs() < 0.5);
}

/// The AP6.1 gate's stability half: a rope hung with a swinging part, a
/// part on a rope dragged about by script and random pushes for 1,000
/// frames never produce a non-finite point, and the ends stay on.
#[test]
fn ropes_stay_finite_and_attached_under_random_pushes() {
    let mut world = World::new();
    let beam = part(&mut world, v(0.0, 20.0, 0.0), v(4.0, 1.0, 1.0), true);
    let weight = part(&mut world, v(5.0, 14.0, 0.0), v(1.0, 1.0, 1.0), false);
    let top = attachment(&mut world, beam, v(0.0, -0.5, 0.0));
    let hook = attachment(&mut world, weight, v(0.0, 0.5, 0.0));
    let id = rope(&mut world, top, Some(hook), 6.0);
    let mut physics = Physics::new();
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    };
    for frame in 0..1000 {
        if frame % 20 == 0 {
            let push = v(random() * 80.0, random() * 80.0, random() * 80.0);
            set(
                &mut world,
                weight,
                "AssemblyLinearVelocity",
                Value::Vector3(push),
            );
        }
        if frame % 100 == 50 {
            // The beam jumps somewhere else.
            let at = v(random() * 3.0, 20.0 + random(), random() * 3.0);
            set(&mut world, beam, "Position", Value::Vector3(at));
        }
        physics.step(&mut world, 1.0 / 60.0);
        let points = shape(&world, id);
        assert!(points.iter().all(|p| p.is_finite()), "frame {frame}");
    }
    run(&mut physics, &mut world, 3.0);
    let points = shape(&world, id);
    let top_at = on_part(&world, beam, Vec3::new(0.0, -0.5, 0.0));
    assert!(
        (points[0] - top_at).length() < 0.05,
        "{:?} {top_at:?}",
        points[0]
    );
    let hook_at = on_part(&world, weight, Vec3::new(0.0, 0.5, 0.0));
    let off = (points[points.len() - 1] - hook_at).length();
    assert!(off < 0.05, "{off}");
}

/// The AP6.1 gate's cost half: what a 64-point rope between posts costs a
/// step, and a 64-point rope carrying a part.
#[test]
#[ignore]
fn ap6_rope_step_cost() {
    // `None` is the same scene with no rope: the step's cost without it.
    for (carrying, collide) in [
        (None, true),
        (Some(false), true),
        (Some(false), false),
        (Some(true), true),
    ] {
        let mut world = World::new();
        let left = part(&mut world, v(-10.0, 30.0, 0.0), v(1.0, 1.0, 1.0), true);
        let a0 = attachment(&mut world, left, v(0.0, 0.0, 0.0));
        let a1 = if carrying == Some(true) {
            let weight = part(&mut world, v(10.0, 28.0, 0.0), v(2.0, 2.0, 2.0), false);
            attachment(&mut world, weight, v(0.0, 1.0, 0.0))
        } else {
            let right = part(&mut world, v(10.0, 30.0, 0.0), v(1.0, 1.0, 1.0), true);
            attachment(&mut world, right, v(0.0, 0.0, 0.0))
        };
        if carrying.is_some() {
            let id = rope(&mut world, a0, Some(a1), 24.0);
            set(&mut world, id, "Segments", Value::Number(63.0));
            set(&mut world, id, "CanCollide", Value::Bool(collide));
        }
        let workspace = world.workspace();
        set(
            &mut world,
            workspace,
            "GlobalWind",
            Value::Vector3(v(10.0, 0.0, 5.0)),
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 1.0);
        let mut times: Vec<f64> = (0..600)
            .map(|_| {
                let started = std::time::Instant::now();
                physics.step(&mut world, 1.0 / 60.0);
                started.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "AP6 rope 64 points, carrying {carrying:?}, collide {collide}: median {:.3} ms, p99 {:.3} ms",
            times[300], times[594]
        );
    }
}
