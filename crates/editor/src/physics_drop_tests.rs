//! Physics Drop's simulation: only the dropped parts move, they settle,
//! welds come along, Scatter spreads them, and the edit world isn't touched.

use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;

/// A world with an anchored 200×1×200 floor whose top is at Y = 0.
fn world_with_floor() -> World {
    let mut world = World::new();
    let floor = part(&mut world, Vector3::new(0.0, -0.5, 0.0), true);
    world
        .set_property(
            floor,
            "Size",
            Value::Vector3(Vector3::new(200.0, 1.0, 200.0)),
        )
        .unwrap();
    world
}

fn part(world: &mut World, at: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(at))
        .unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(anchored))
        .unwrap();
    id
}

fn weld(world: &mut World, a: InstanceId, b: InstanceId) {
    let weld = world.create(ClassName::WeldConstraint).unwrap();
    world.set_parent(weld, Some(a)).unwrap();
    world
        .set_property(weld, "Part0", Value::Instance(Some(a)))
        .unwrap();
    world
        .set_property(weld, "Part1", Value::Instance(Some(b)))
        .unwrap();
}

/// Runs the drop at 60 frames a second until it stops, at most `seconds`.
fn run(sim: &mut DropSim, seconds: f64) {
    let mut left = seconds;
    while sim.running() && left > 0.0 {
        sim.step(1.0 / 60.0);
        left -= 1.0 / 60.0;
    }
}

fn landed(sim: &DropSim, id: InstanceId) -> Vector3 {
    sim.poses()
        .find(|(part, _, _)| *part == id)
        .map(|(_, position, _)| position)
        .unwrap()
}

#[test]
fn an_anchored_part_falls_onto_the_floor_and_settles() {
    let mut world = world_with_floor();
    // Anchored in the edit world: the drop frees it in its copy only.
    let crate_part = part(&mut world, Vector3::new(0.0, 10.0, 0.0), true);
    let mut sim = DropSim::start(&world, Assets::default(), &[crate_part], 0.0, 0).unwrap();
    run(&mut sim, MAX_SECONDS);
    assert_eq!(sim.state(), DropState::Settled);
    let at = landed(&sim, crate_part);
    // The default 4×1×2 block rests with its bottom on the floor.
    assert!((at.y - 0.5).abs() < 0.1, "{at:?}");
    // The edit world is as it was: still up there, still anchored.
    let instance = world.get(crate_part).unwrap();
    assert_eq!(
        instance.property("Position"),
        Some(&Value::Vector3(Vector3::new(0.0, 10.0, 0.0)))
    );
    assert_eq!(instance.property("Anchored"), Some(&Value::Bool(true)));
}

#[test]
fn parts_not_dropped_stay_put_even_if_unanchored() {
    let mut world = world_with_floor();
    let dropped = part(&mut world, Vector3::new(0.0, 10.0, 0.0), false);
    // Unanchored, and would fall in Play, but isn't part of the drop.
    let other = part(&mut world, Vector3::new(20.0, 10.0, 0.0), false);
    let mut sim = DropSim::start(&world, Assets::default(), &[dropped], 0.0, 0).unwrap();
    assert_eq!(sim.parts(), &[dropped]);
    run(&mut sim, 3.0);
    assert!(landed(&sim, dropped).y < 1.0);
    let other_now = sim
        .world
        .get(other)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap();
    assert_eq!(other_now, Vector3::new(20.0, 10.0, 0.0));
}

#[test]
fn welded_parts_fall_with_the_dropped_one() {
    let mut world = world_with_floor();
    let top = part(&mut world, Vector3::new(0.0, 11.0, 0.0), true);
    let bottom = part(&mut world, Vector3::new(0.0, 10.0, 0.0), true);
    weld(&mut world, top, bottom);
    let mut sim = DropSim::start(&world, Assets::default(), &[top], 0.0, 0).unwrap();
    assert_eq!(sim.parts().len(), 2);
    run(&mut sim, MAX_SECONDS);
    let (top_at, bottom_at) = (landed(&sim, top), landed(&sim, bottom));
    assert!(bottom_at.y < 2.0, "{bottom_at:?}");
    // Still a unit apart: they fell as one.
    let gap = ((top_at.x - bottom_at.x).powi(2)
        + (top_at.y - bottom_at.y).powi(2)
        + (top_at.z - bottom_at.z).powi(2))
    .sqrt();
    assert!((gap - 1.0).abs() < 0.05, "{gap}");
}

#[test]
fn scatter_spreads_a_drop_sideways_and_none_keeps_it_straight() {
    let mut world = world_with_floor();
    let ids: Vec<_> = (0..6)
        .map(|i| part(&mut world, Vector3::new(i as f32 * 6.0, 8.0, 0.0), true))
        .collect();
    let spread = |scatter: f32| {
        let mut sim = DropSim::start(&world, Assets::default(), &ids, scatter, 7).unwrap();
        run(&mut sim, 2.0);
        ids.iter()
            .enumerate()
            .map(|(i, &id)| {
                let at = landed(&sim, id);
                ((at.x - i as f32 * 6.0).powi(2) + at.z.powi(2)).sqrt()
            })
            .fold(0.0f32, f32::max)
    };
    assert!(spread(0.0) < 0.5, "a straight drop moved sideways");
    assert!(spread(1.0) > 3.0, "full scatter barely moved anything");
}

#[test]
fn nothing_to_drop_starts_nothing() {
    let mut world = world_with_floor();
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    assert!(DropSim::start(&world, Assets::default(), &[model], 0.0, 0).is_none());
    assert!(!any_droppable(&world, &[model]));
    // A part outside the Workspace isn't simulated.
    let stored = world.create(ClassName::Part).unwrap();
    assert!(!any_droppable(&world, &[stored]));
}

#[test]
fn a_drop_stops_after_its_longest_time() {
    let mut world = World::new();
    // No floor: it falls forever.
    let falling = part(&mut world, Vector3::new(0.0, 10.0, 0.0), true);
    let mut sim = DropSim::start(&world, Assets::default(), &[falling], 0.0, 0).unwrap();
    run(&mut sim, MAX_SECONDS + 1.0);
    assert_eq!(sim.state(), DropState::TimedOut);
    assert!(!sim.running());
}

#[test]
fn a_paused_drop_does_not_move() {
    let mut world = world_with_floor();
    let id = part(&mut world, Vector3::new(0.0, 10.0, 0.0), true);
    let mut sim = DropSim::start(&world, Assets::default(), &[id], 0.0, 0).unwrap();
    sim.paused = true;
    sim.step(0.5);
    assert_eq!(landed(&sim, id), Vector3::new(0.0, 10.0, 0.0));
    assert_eq!(sim.elapsed(), 0.0);
}
