//! Advanced physics AP1b: buoyancy and water drag
//! (`docs/research/advanced-physics/README.md` §8.1).

use axcenity_core::{ClassName, InstanceId, PhysicalProperties, Value, Vector3, World};

use super::*;

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

/// A WaterVolume 400 wide and 100 deep whose surface is at `surface`.
fn water(world: &mut World, surface: f32) -> InstanceId {
    let id = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Size", Value::Vector3(v(400.0, 100.0, 400.0)));
    set(
        world,
        id,
        "Position",
        Value::Vector3(v(0.0, surface - 50.0, 0.0)),
    );
    id
}

/// A loose block of `density` (the water's is 1).
fn block(world: &mut World, at: Vector3, size: Vector3, density: f32) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(at));
    set(world, id, "Size", Value::Vector3(size));
    set(world, id, "Anchored", Value::Bool(false));
    let physical = PhysicalProperties::new(density, 0.5, 0.25, 1.0, 1.0);
    set(
        world,
        id,
        "CustomPhysicalProperties",
        Value::PhysicalProperties(Some(physical)),
    );
    id
}

fn weld(world: &mut World, part0: InstanceId, part1: InstanceId) {
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(part1)).unwrap();
    set(world, weld, "Part0", Value::Instance(Some(part0)));
    set(world, weld, "Part1", Value::Instance(Some(part1)));
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, STEP_SECONDS);
    }
}

/// How far, in degrees, the part's up axis leans from the world's.
fn tilt(world: &World, id: InstanceId) -> f32 {
    let up = orientation_to_quat(vector(world, id, "Orientation")) * Vec3::Y;
    up.dot(Vec3::Y).clamp(-1.0, 1.0).acos().to_degrees()
}

/// The share of a level `height`-tall block at `y` under a surface at 0.
fn share_under(y: f32, height: f32) -> f32 {
    ((height / 2.0 - y) / height).clamp(0.0, 1.0)
}

// The blocks are wider than tall: a cube half as dense as water really does
// float on an edge, upright only below about 0.21 or above 0.79.

#[test]
fn a_block_half_as_dense_as_water_floats_half_under() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let id = block(&mut world, v(0.0, 3.0, 0.0), v(8.0, 4.0, 8.0), 0.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let share = share_under(vector(&world, id, "Position").y, 4.0);
    assert!((share - 0.5).abs() <= 0.05, "{share} under after 3 s");
    run(&mut physics, &mut world, 2.0);
    let speed = vector(&world, id, "AssemblyLinearVelocity").y.abs();
    assert!(speed < 0.05, "still bobbing at {speed} after 5 s");
    let share = share_under(vector(&world, id, "Position").y, 4.0);
    assert!((share - 0.5).abs() <= 0.02, "{share} under after 5 s");
}

#[test]
fn a_light_block_floats_by_its_share_of_the_waters_density() {
    for density in [0.25, 0.75] {
        let mut world = World::new();
        water(&mut world, 0.0);
        let id = block(&mut world, v(0.0, 0.0, 0.0), v(8.0, 4.0, 8.0), density);
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 5.0);
        let share = share_under(vector(&world, id, "Position").y, 4.0);
        assert!(
            (share - density).abs() <= 0.03,
            "density {density}: {share} under"
        );
    }
}

#[test]
fn a_block_twice_as_dense_as_water_sinks() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let id = block(&mut world, v(0.0, -5.0, 0.0), v(4.0, 4.0, 4.0), 2.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 1.0);
    let position = vector(&world, id, "Position");
    let velocity = vector(&world, id, "AssemblyLinearVelocity");
    assert!(position.y < -20.0, "only down to {}", position.y);
    assert!(velocity.y < -10.0, "sinking at only {}", velocity.y);
    // Slower than falling through air for a second.
    assert!(velocity.y > -GRAVITY, "{}", velocity.y);
}

#[test]
fn a_block_as_dense_as_water_hovers() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let id = block(&mut world, v(0.0, -20.0, 0.0), v(4.0, 4.0, 4.0), 1.0);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    // Within 5% of neutral: a 5% net force would move it 0.05 g over 3 s
    // at the most, many studs; it moves far less than one.
    let y = vector(&world, id, "Position").y;
    assert!((y + 20.0).abs() < 0.5, "drifted to {y}");
}

#[test]
fn round_parts_float_by_their_own_volume() {
    // A ball half as dense as water floats with its middle at the surface,
    // as a box does: its points stand for its own volume, not its box's.
    let mut world = World::new();
    water(&mut world, 0.0);
    let id = block(&mut world, v(0.0, 3.0, 0.0), v(4.0, 4.0, 4.0), 0.5);
    set(
        &mut world,
        id,
        "Shape",
        Value::PartType(axcenity_core::PartType::Ball),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 5.0);
    let y = vector(&world, id, "Position").y;
    assert!(y.abs() < 0.3, "the ball's middle is {y} from the surface");
}

#[test]
fn a_welded_raft_floats_as_one_part_of_its_size_does() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let single = block(&mut world, v(-50.0, 0.0, 0.0), v(4.0, 2.0, 4.0), 0.5);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let pieces: Vec<InstanceId> = corners
        .iter()
        .map(|&(x, z)| block(&mut world, v(50.0 + x, 0.0, z), v(2.0, 2.0, 2.0), 0.5))
        .collect();
    for &piece in &pieces[1..] {
        weld(&mut world, pieces[0], piece);
    }
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 5.0);
    let one = vector(&world, single, "Position").y;
    let raft = vector(&world, pieces[0], "Position").y;
    // 1% of its 2-stud height.
    assert!(
        (one - raft).abs() < 0.02,
        "one part at {one}, the raft at {raft}"
    );
}

#[test]
fn a_raft_rights_itself_and_lists_toward_a_load() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let raft = block(&mut world, v(0.0, 0.0, 0.0), v(12.0, 1.0, 12.0), 0.3);
    set(
        &mut world,
        raft,
        "Orientation",
        Value::Vector3(v(0.0, 0.0, 15.0)),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 5.0);
    let level = tilt(&world, raft);
    assert!(level < 2.0, "still {level} degrees over");

    // A heavy crate welded near its +X edge.
    let load = block(&mut world, v(5.0, 1.0, 0.0), v(1.0, 1.0, 1.0), 20.0);
    weld(&mut world, raft, load);
    run(&mut physics, &mut world, 5.0);
    let listing = tilt(&world, raft);
    assert!(listing > 2.0, "only {listing} degrees with the load");
    let right = orientation_to_quat(vector(&world, raft, "Orientation")) * Vec3::X;
    assert!(right.y < 0.0, "it lists away from the load");
}

#[test]
fn a_tall_float_capsizes_past_its_righting_moment() {
    // A floating rod upright is top-heavy: tipped a little, it rolls over
    // to lie on the water.
    let mut world = World::new();
    water(&mut world, 0.0);
    let rod = block(&mut world, v(0.0, 0.0, 0.0), v(1.0, 8.0, 1.0), 0.5);
    set(
        &mut world,
        rod,
        "Orientation",
        Value::Vector3(v(0.0, 0.0, 5.0)),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 6.0);
    let lean = tilt(&world, rod);
    assert!(lean > 60.0, "only {lean} degrees over");
}

#[test]
fn a_current_carries_what_floats_in_it() {
    let mut world = World::new();
    let id = water(&mut world, 0.0);
    set(
        &mut world,
        id,
        "WaterCurrent",
        Value::Vector3(v(10.0, 0.0, 0.0)),
    );
    let raft = block(&mut world, v(0.0, 0.0, 0.0), v(4.0, 2.0, 4.0), 0.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 8.0);
    let velocity = vector(&world, raft, "AssemblyLinearVelocity");
    assert!(
        velocity.x > 8.0 && velocity.x < 10.5,
        "drifting at {}",
        velocity.x
    );
}

#[test]
fn water_without_buoyancy_lets_things_fall_as_through_air() {
    let fall = |buoyancy: Option<bool>| {
        let mut world = World::new();
        if let Some(on) = buoyancy {
            let id = water(&mut world, 0.0);
            set(&mut world, id, "Buoyancy", Value::Bool(on));
        }
        let id = block(&mut world, v(0.0, -5.0, 0.0), v(2.0, 2.0, 2.0), 0.5);
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 1.0);
        vector(&world, id, "Position").y
    };
    assert_eq!(fall(Some(false)), fall(None));
    assert!(fall(Some(true)) > fall(None) + 10.0);
}

#[test]
fn water_far_away_changes_nothing() {
    let simulate = |with_water: bool| {
        let mut world = World::new();
        if with_water {
            water(&mut world, -500.0);
        }
        let ids: Vec<InstanceId> = (0..5)
            .map(|i| {
                block(
                    &mut world,
                    v(i as f32 * 3.0, 10.0 + i as f32, 0.0),
                    v(2.0, 2.0, 2.0),
                    0.7,
                )
            })
            .collect();
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 2.0);
        let positions: Vec<Vector3> = ids
            .iter()
            .map(|&id| vector(&world, id, "Position"))
            .collect();
        (positions, physics.floats.is_empty())
    };
    let (dry, _) = simulate(false);
    let (wet, no_samples) = simulate(true);
    assert_eq!(dry, wet);
    assert!(no_samples, "parts far from the water were sampled");
}

#[test]
fn water_poured_in_lifts_a_sleeping_part() {
    let mut world = World::new();
    let floor = block(&mut world, v(0.0, -1.0, 0.0), v(40.0, 2.0, 40.0), 1.0);
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let id = block(&mut world, v(0.0, 1.0, 0.0), v(2.0, 2.0, 2.0), 0.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let resting = vector(&world, id, "Position").y;
    water(&mut world, 10.0);
    run(&mut physics, &mut world, 4.0);
    let y = vector(&world, id, "Position").y;
    assert!(y > resting + 7.0, "rose from {resting} only to {y}");
}

#[test]
fn a_resized_part_floats_by_its_new_size() {
    let mut world = World::new();
    water(&mut world, 0.0);
    let id = block(&mut world, v(0.0, 0.0, 0.0), v(4.0, 2.0, 4.0), 0.5);
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 2.0);
    set(&mut world, id, "Size", Value::Vector3(v(12.0, 6.0, 12.0)));
    run(&mut physics, &mut world, 5.0);
    let share = share_under(vector(&world, id, "Position").y, 6.0);
    assert!((share - 0.5).abs() <= 0.03, "{share} under");
}

#[test]
fn water_changing_elsewhere_leaves_resting_parts_asleep() {
    let mut world = World::new();
    let floor = block(&mut world, v(0.0, -1.0, 0.0), v(40.0, 2.0, 40.0), 1.0);
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let id = block(&mut world, v(0.0, 1.0, 0.0), v(2.0, 2.0, 2.0), 0.5);
    let pool = water(&mut world, 0.0);
    set(
        &mut world,
        pool,
        "Position",
        Value::Vector3(v(1000.0, -50.0, 0.0)),
    );
    let mut physics = Physics::new();
    run(&mut physics, &mut world, 3.0);
    let body = physics.parts[&id].body;
    assert!(physics.rapier.bodies[body].is_sleeping());
    // A flood rising far away.
    for i in 0..30 {
        let at = v(1000.0, -50.0 + i as f32 * 0.1, 0.0);
        set(&mut world, pool, "Position", Value::Vector3(at));
        physics.step(&mut world, STEP_SECONDS);
        assert!(
            physics.rapier.bodies[body].is_sleeping(),
            "woken at frame {i}"
        );
    }
}

#[test]
fn floating_is_the_same_every_run() {
    // A server and a player stepping the same world agree to the bit.
    let simulate = || {
        let mut world = World::new();
        water(&mut world, 0.0);
        let ids: Vec<InstanceId> = (0..6)
            .map(|i| {
                let at = v(i as f32 * 2.5, 3.0 + i as f32, (i % 2) as f32);
                block(&mut world, at, v(2.0, 1.0, 2.0), 0.3 + 0.1 * i as f32)
            })
            .collect();
        let mut physics = Physics::new();
        run(&mut physics, &mut world, 3.0);
        ids.iter()
            .map(|&id| {
                (
                    vector(&world, id, "Position"),
                    vector(&world, id, "Orientation"),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(simulate(), simulate());
}

/// Steps `seconds` with the game's clock moving on, as the frame loop
/// moves it.
fn run_on_clock(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        world.set_game_clock(world.game_clock() + STEP_SECONDS);
        physics.step(world, STEP_SECONDS);
    }
}

#[test]
fn with_wave_physics_floats_ride_the_waves() {
    let ride = |waves: bool| {
        let mut world = World::new();
        let pool = water(&mut world, 0.0);
        // Drawn on a finer grid than the big pool's, so its waves show.
        set(
            &mut world,
            pool,
            "Size",
            Value::Vector3(v(96.0, 100.0, 96.0)),
        );
        set(&mut world, pool, "WaveHeight", Value::Number(1.0));
        set(&mut world, pool, "WaveLength", Value::Number(24.0));
        set(&mut world, pool, "WavePhysics", Value::Bool(waves));
        let raft = block(&mut world, v(0.0, 0.0, 0.0), v(3.0, 1.0, 3.0), 0.5);
        let mut physics = Physics::new();
        run_on_clock(&mut physics, &mut world, 2.0);
        // Where it floats against where the water's surface is under it.
        let (mut lowest, mut highest, mut worst) = (f32::MAX, f32::MIN, 0.0f32);
        let (mut s_low, mut s_high) = (f32::MAX, f32::MIN);
        for _ in 0..120 {
            run_on_clock(&mut physics, &mut world, 1.0 / 30.0);
            let at = vector(&world, raft, "Position");
            let surface = axcenity_core::water::water_at(&world, v(at.x, at.y - 5.0, at.z))
                .unwrap()
                .surface;
            lowest = lowest.min(at.y);
            highest = highest.max(at.y);
            worst = worst.max((at.y - surface).abs());
            s_low = s_low.min(surface);
            s_high = s_high.max(surface);
        }
        (highest - lowest, s_high - s_low, worst)
    };
    let (still_swing, _, _) = ride(false);
    assert!(still_swing < 0.01, "on still water it moved {still_swing}");
    let (swing, surface_swing, worst) = ride(true);
    assert!(
        surface_swing > 0.5,
        "the water rose and fell only {surface_swing}"
    );
    assert!(
        swing > 0.8 * surface_swing,
        "it rose and fell {swing} of {surface_swing}"
    );
    // Its middle (half under) stays at the surface under it.
    assert!(worst < 0.1, "{worst} from the surface");
}

#[test]
fn the_water_overlay_shows_each_point_and_its_push_without_changing_anything() {
    let float = |look: bool| {
        let mut world = World::new();
        water(&mut world, 0.0);
        let id = block(&mut world, v(0.0, 1.0, 0.0), v(8.0, 4.0, 8.0), 0.5);
        let mut physics = Physics::new();
        let mut view = DebugView::default();
        for _ in 0..(5 * 60) {
            physics.step(&mut world, STEP_SECONDS);
            if look {
                view = physics.debug_view();
            }
        }
        (vector(&world, id, "Position"), view)
    };
    let (unseen, _) = float(false);
    let (seen, view) = float(true);
    assert_eq!(unseen, seen, "looking changes nothing");
    assert!(!view.floats.is_empty() && view.floats.len() <= crate::buoyancy::MOST_SAMPLES);
    // At rest the pushes hold up its weight: 0.5 × 8 × 4 × 8 × g.
    let pushed: f32 = view.floats.iter().map(|point| point.push).sum();
    let weight = 0.5 * 8.0 * 4.0 * 8.0 * GRAVITY;
    assert!((pushed / weight - 1.0).abs() < 0.02, "{pushed} {weight}");
    // The points under push, those above don't.
    for point in &view.floats {
        if point.point.y > 0.5 {
            assert_eq!(point.push, 0.0, "{point:?}");
        }
        if point.point.y < -0.5 {
            assert!(point.push > 0.0, "{point:?}");
        }
    }
}
