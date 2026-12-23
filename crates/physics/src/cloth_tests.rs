//! Cloth (AP6): soft-body sheets hung by their top edge between two
//! attachments, held there as their parts move, sagging between corners,
//! blown by the wind, draping against parts, and gone when their Cloth is.

use axcenity_core::cloth::Grid;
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

fn cloth(world: &mut World, a0: InstanceId, a1: InstanceId, height: f64) -> InstanceId {
    let id = world.create(ClassName::Cloth).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Attachment0", Value::Instance(Some(a0)));
    set(world, id, "Attachment1", Value::Instance(Some(a1)));
    set(world, id, "Height", Value::Number(height));
    id
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

/// The cloth's points and its grid.
fn shape(world: &World, id: InstanceId) -> (Vec<Vec3>, Grid) {
    let shape = world.soft_shape(id).expect("simulated");
    let points: Vec<Vec3> = shape.points.iter().map(|&p| to_vec3(p)).collect();
    let grid = Grid {
        across: shape.columns,
        down: points.len() / shape.columns.max(1),
    };
    assert_eq!(grid.len(), points.len());
    (points, grid)
}

/// A rail from (-2, 10, 0) to (2, 10, 0): an anchored bar with an
/// attachment at each end of its underside, and a Cloth `height` long
/// between them.
fn on_rail(world: &mut World, height: f64) -> (InstanceId, InstanceId) {
    let rail = part(world, v(0.0, 10.25, 0.0), v(5.0, 0.5, 0.5), true);
    let a0 = attachment(world, rail, v(-2.0, -0.25, 0.0));
    let a1 = attachment(world, rail, v(2.0, -0.25, 0.0));
    (cloth(world, a0, a1, height), rail)
}

#[test]
fn a_banner_hangs_its_height_below_its_rail_with_its_top_edge_held() {
    let mut world = World::new();
    let (id, _) = on_rail(&mut world, 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let (points, grid) = shape(&world, id);
    assert!(points.iter().all(|p| p.is_finite()));
    // 4 across: 9 points across, about 0.5 apart, 7 down.
    assert_eq!((grid.across, grid.down), (9, 7));
    for i in 0..grid.across {
        let top = points[grid.index(i, 0)];
        let on_rail = Vec3::new(-2.0 + 4.0 * i as f32 / 8.0, 10.0, 0.0);
        assert!((top - on_rail).length() < 0.05, "top {i}: {top}");
        // Straight below it, about its height down: it hardly stretches.
        let bottom = points[grid.index(i, grid.down - 1)];
        assert!((bottom.x - on_rail.x).abs() < 0.1, "{bottom}");
        assert!((bottom.y - 7.0).abs() < 0.15, "bottom {i}: {bottom}");
        assert!(bottom.z.abs() < 0.1, "{bottom}");
    }
}

#[test]
fn a_cloth_held_at_its_corners_sags_between_them() {
    let mut world = World::new();
    let (id, _) = on_rail(&mut world, 2.0);
    set(&mut world, id, "Pinned", Value::String("Corners".into()));
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 4.0);
    let (points, grid) = shape(&world, id);
    let corners = [
        points[grid.index(0, 0)],
        points[grid.index(grid.across - 1, 0)],
    ];
    assert!((corners[0] - Vec3::new(-2.0, 10.0, 0.0)).length() < 0.05);
    assert!((corners[1] - Vec3::new(2.0, 10.0, 0.0)).length() < 0.05);
    let middle = points[grid.index(grid.across / 2, 0)];
    assert!(middle.y < 9.5, "the top edge sags: {middle}");
    assert!(points.iter().all(|p| p.is_finite()));
}

#[test]
fn a_flag_on_a_pole_streams_downwind_and_keeps_flapping() {
    let mut world = World::new();
    let pole = part(&mut world, v(0.0, 5.0, 0.0), v(0.3, 10.0, 0.3), true);
    // Down the pole's side, facing +X (Attachment0's X axis).
    let a0 = attachment(&mut world, pole, v(0.15, 4.5, 0.0));
    let a1 = attachment(&mut world, pole, v(0.15, 2.5, 0.0));
    let id = cloth(&mut world, a0, a1, 3.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    // Still air: it hangs down along the pole, from where it first flew out.
    let (calm, _) = shape(&world, id);
    let calm_x = calm.iter().map(|p| p.x).sum::<f32>() / calm.len() as f32;
    let workspace = world.workspace();
    set(
        &mut world,
        workspace,
        "GlobalWind",
        Value::Vector3(v(0.0, 0.0, 30.0)),
    );
    run(&mut physics, &mut world, 4.0);
    let (blown, grid) = shape(&world, id);
    let middle = |points: &[Vec3]| points.iter().sum::<Vec3>() / points.len() as f32;
    let downwind = middle(&blown).z;
    assert!(
        downwind > 1.0,
        "streams out downwind: {downwind} (calm x {calm_x})"
    );
    // Its free edge is downwind of the pole.
    let free = blown[grid.index(0, grid.down - 1)];
    assert!(free.z > 1.5, "{free}");
    // It flaps: its free corner keeps moving.
    let before = free;
    run(&mut physics, &mut world, 0.5);
    let (later, _) = shape(&world, id);
    let after = later[grid.index(0, grid.down - 1)];
    assert!((after - before).length() > 0.02, "still flapping");
    assert!(later.iter().all(|p| p.is_finite()));
}

#[test]
fn wind_presses_a_curtain_against_a_wall_unless_it_cant_collide() {
    for can_collide in [true, false] {
        let mut world = World::new();
        let (id, _) = on_rail(&mut world, 3.0);
        set(&mut world, id, "CanCollide", Value::Bool(can_collide));
        // A wall just behind the curtain's lower half, its face at z = 0.5.
        part(&mut world, v(0.0, 7.5, 1.0), v(8.0, 3.0, 1.0), true);
        let workspace = world.workspace();
        set(
            &mut world,
            workspace,
            "GlobalWind",
            Value::Vector3(v(0.0, 0.0, 25.0)),
        );
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 3.0);
        let (points, _) = shape(&world, id);
        let inside_wall =
            |p: &&Vec3| p.z > 0.65 && p.z < 1.35 && p.y > 6.15 && p.y < 8.85 && p.x.abs() < 3.85;
        let inside = points.iter().filter(inside_wall).count();
        let farthest = points.iter().map(|p| p.z).fold(f32::NEG_INFINITY, f32::max);
        if can_collide {
            assert_eq!(inside, 0, "nothing goes into the wall");
            assert!(farthest > 0.3, "pressed against it: {farthest}");
        } else {
            assert!(farthest > 1.6, "blown through the wall: {farthest}");
        }
        assert!(points.iter().all(|p| p.is_finite()));
    }
}

#[test]
fn a_cape_follows_the_part_it_hangs_from() {
    let mut world = World::new();
    // An anchored "back" a script moves, like a character's.
    let back = part(&mut world, v(0.0, 5.0, 0.0), v(2.0, 2.0, 0.5), true);
    let a0 = attachment(&mut world, back, v(-0.8, 1.0, 0.3));
    let a1 = attachment(&mut world, back, v(0.8, 1.0, 0.3));
    let id = cloth(&mut world, a0, a1, 2.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.5);
    for frame in 1..=120 {
        let x = frame as f32 * 0.05;
        set(&mut world, back, "Position", Value::Vector3(v(x, 5.0, 0.0)));
        physics.step(&mut world, 1.0 / 60.0);
    }
    let (points, grid) = shape(&world, id);
    let left = points[grid.index(0, 0)];
    let right = points[grid.index(grid.across - 1, 0)];
    assert!(
        (left - Vec3::new(6.0 - 0.8, 6.0, 0.3)).length() < 0.05,
        "{left}"
    );
    assert!(
        (right - Vec3::new(6.0 + 0.8, 6.0, 0.3)).length() < 0.05,
        "{right}"
    );
    // Dragged along, its hem trails behind.
    let hem = points[grid.index(grid.across / 2, grid.down - 1)];
    assert!(hem.x < 6.0, "trails: {hem}");
    assert!(points.iter().all(|p| p.is_finite()));
}

#[test]
fn a_cloth_on_an_unanchored_part_goes_with_it() {
    let mut world = World::new();
    // A loose bar with a cloth hung from its underside: they fall together,
    // the cloth's top edge staying on the bar.
    let bar = part(&mut world, v(0.0, 12.0, 0.0), v(4.0, 0.4, 0.4), false);
    let a0 = attachment(&mut world, bar, v(-2.0, -0.2, 0.0));
    let a1 = attachment(&mut world, bar, v(2.0, -0.2, 0.0));
    let id = cloth(&mut world, a0, a1, 1.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.5);
    let at = on_part(&world, bar, Vec3::ZERO);
    assert!(at.y < 11.0, "the bar falls with its cloth: {at}");
    let (points, grid) = shape(&world, id);
    let left = points[grid.index(0, 0)];
    let right = points[grid.index(grid.across - 1, 0)];
    assert!(
        (left - on_part(&world, bar, Vec3::new(-2.0, -0.2, 0.0))).length() < 0.1,
        "{left}"
    );
    assert!(
        (right - on_part(&world, bar, Vec3::new(2.0, -0.2, 0.0))).length() < 0.1,
        "{right}"
    );
}

/// Where the point `local` on the part `id` is in the world.
fn on_part(world: &World, id: InstanceId, local: Vec3) -> Vec3 {
    let instance = world.get(id).unwrap();
    let vector = |name| to_vec3(instance.property(name).and_then(Value::as_vector3).unwrap());
    vector("Position") + orientation_to_quat(to_vector3(vector("Orientation"))) * local
}

#[test]
fn a_disabled_or_destroyed_cloth_leaves_the_simulation_and_its_shape_goes() {
    let mut world = World::new();
    let (id, _) = on_rail(&mut world, 2.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 0.2);
    assert!(world.soft_shape(id).is_some());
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
fn cloth_stays_finite_and_held_under_gusts() {
    let mut world = World::new();
    let (id, _) = on_rail(&mut world, 4.0);
    set(&mut world, id, "Resolution", Value::Number(16.0));
    let workspace = world.workspace();
    let mut physics = Physics::new();
    let mut seed = 7u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0
    };
    for frame in 0..1000 {
        if frame % 10 == 0 {
            let gust = v(random() * 60.0, random() * 20.0, random() * 60.0);
            set(&mut world, workspace, "GlobalWind", Value::Vector3(gust));
        }
        physics.step(&mut world, 1.0 / 60.0);
    }
    let (points, grid) = shape(&world, id);
    assert!(points.iter().all(|p| p.is_finite()));
    for i in 0..grid.across {
        let top = points[grid.index(i, 0)];
        let on_rail = Vec3::new(-2.0 + 4.0 * i as f32 / (grid.across - 1) as f32, 10.0, 0.0);
        assert!((top - on_rail).length() < 0.05, "{top}");
    }
}

/// Release-build cost of a cloth's step: `cargo test --release -p
/// axcenity-physics ap6_cloth_step_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn ap6_cloth_step_cost() {
    for resolution in [None, Some(16.0), Some(32.0)] {
        let mut world = World::new();
        let (id, _) = on_rail(&mut world, 4.0);
        match resolution {
            Some(resolution) => set(&mut world, id, "Resolution", Value::Number(resolution)),
            None => world.destroy(id).unwrap(),
        }
        let workspace = world.workspace();
        set(
            &mut world,
            workspace,
            "GlobalWind",
            Value::Vector3(v(5.0, 0.0, 12.0)),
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
            "AP6 cloth {resolution:?} across: median {:.3} ms, p99 {:.3} ms",
            times[300], times[594]
        );
    }
}
