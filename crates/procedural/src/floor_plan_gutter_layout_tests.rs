//! How many gutters and downspouts a roof gets (`roof_edges::GutterLayout`):
//! Automatic, the default for a new roof, as a builder would lay them out;
//! AtEveryEnd, as houses saved before the choice keep them.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};

use crate::floor_plan_roof_tests::at_every_end;
use crate::floor_plan_tests::{floor_plan, make, parts, room, wall};

fn roof(world: &mut World, plan: InstanceId, shape: &str) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    let shape = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", shape).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// A 30 by 20 house under a gable roof, a 12 by 10 wing off its back under
/// its own lower gable roof, and a 12 long porch along its front: the
/// house's roof, the wing's and the porch.
fn house_with_small_roofs(world: &mut World) -> (InstanceId, InstanceId, InstanceId) {
    let plan = floor_plan(world);
    for (a, b, height) in [
        ((0.0, 0.0), (30.0, 0.0), 0.0),
        ((30.0, 0.0), (30.0, 20.0), 0.0),
        ((30.0, 20.0), (18.0, 20.0), 0.0),
        ((18.0, 20.0), (0.0, 20.0), 0.0),
        ((0.0, 20.0), (0.0, 0.0), 0.0),
        ((18.0, 20.0), (18.0, 30.0), 7.0),
        ((18.0, 30.0), (30.0, 30.0), 7.0),
        ((30.0, 30.0), (30.0, 20.0), 7.0),
    ] {
        let id = wall(world, plan, a, b);
        if height > 0.0 {
            world
                .set_property(id, "Height", Value::Number(height))
                .unwrap();
        }
    }
    room(world, plan, (10.0, 10.0));
    let wing = room(world, plan, (24.0, 25.0));
    let main = roof(world, plan, "Gable");
    let wing_roof = roof(world, plan, "Gable");
    world
        .set_property(wing, "Roof", Value::Instance(Some(wing_roof)))
        .unwrap();
    let porch = world.create(ClassName::PlanPorch).unwrap();
    for (name, (x, y)) in [("Start", (4.0, 0.0)), ("End", (16.0, 0.0))] {
        world
            .set_property(porch, name, Value::Vector2(Vector2::new(x, y)))
            .unwrap();
    }
    world.set_parent(porch, Some(plan)).unwrap();
    (main, wing_roof, porch)
}

/// How many gutters and downspouts `item` made.
fn counted(world: &World, item: InstanceId) -> (usize, usize) {
    let made = parts(world, &[item]);
    let count = |name: &str| made.iter().filter(|(n, ..)| n == name).count();
    (count("Gutter"), count("Downspout"))
}

#[test]
fn automatic_gutters_leave_small_roofs_bare_and_drain_each_run_with_few_downspouts() {
    let mut world = World::new();
    let (main, wing, porch) = house_with_small_roofs(&mut world);
    make(&mut world);
    // The house's two eaves, 33 long (about 11.5 m): a gutter each and
    // one downspout at its far end. The wing's and the porch's eaves are
    // under 18 long: no gutters there at all.
    assert_eq!(counted(&world, main), (2, 2));
    assert_eq!(counted(&world, wing), (0, 0));
    assert_eq!(counted(&world, porch), (0, 0));

    // As houses saved before kept them: a gutter on every eave, a
    // downspout at each end of each (the porch takes the house's).
    at_every_end(&mut world, main);
    at_every_end(&mut world, wing);
    make(&mut world);
    assert_eq!(counted(&world, main), (2, 4));
    assert_eq!(counted(&world, wing), (2, 4));
    assert_eq!(counted(&world, porch), (1, 2));
}

#[test]
fn a_long_eave_gets_a_downspout_for_every_34_units_and_a_hip_roof_at_spread_corners() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (a, b) in [
        ((0.0, 0.0), (70.0, 0.0)),
        ((70.0, 0.0), (70.0, 20.0)),
        ((70.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, a, b);
    }
    // Gable: eaves 73 long, so three downspouts each, one at each end and
    // one in the middle.
    let gable = roof(&mut world, plan, "Gable");
    make(&mut world);
    assert_eq!(counted(&world, gable), (2, 6));
    // Hip: one gutter round it, 186 long, so six downspouts, but only four
    // outside corners to put them at: all four.
    world.destroy(gable).unwrap();
    let hip = roof(&mut world, plan, "Hip");
    make(&mut world);
    assert_eq!(counted(&world, hip), (1, 4));
}
