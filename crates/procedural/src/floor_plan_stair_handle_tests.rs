//! Stair handles and railings at creation: what the Stairs tool's ghost
//! says a flight drawn now would climb (`draw_stair_on`) is what the
//! plan then builds.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec2;

use crate::floor_plan::{Plan, draw_stair_on};
use crate::floor_plan_tests::floor_plan;

fn stair(world: &mut World, plan: InstanceId, from: Vec2, to: Vec2) -> InstanceId {
    let id = world.create(ClassName::PlanStair).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    for (name, value) in [
        ("Start", Value::Vector2(Vector2::new(from.x, from.y))),
        ("End", Value::Vector2(Vector2::new(to.x, to.y))),
        ("StepHeight", Value::Number(0.56)),
        (
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanStairShape".into(),
                item: "Straight".into(),
            }),
        ),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

#[test]
fn the_ghost_counts_the_steps_the_plan_then_builds() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let empty = Plan::of(&world, plan).unwrap();
    let (a, b) = (Vec2::new(0.0, 0.0), Vec2::new(0.0, 14.0));
    let drawn = draw_stair_on(&empty, a, b, 0.0, 0.56);
    stair(&mut world, plan, a, b);
    let built = Plan::of(&world, plan).unwrap();
    let f = &built.stairs[0].flight;
    assert_eq!(drawn.risers, f.risers);
    assert!((drawn.riser - f.riser).abs() < 1e-4);
    assert!(drawn.riser <= 0.56 + 1e-4);
    let tread = drawn.tread.unwrap();
    assert!((tread - 14.0 / (f.risers - 1) as f32).abs() < 1e-3);
}

#[test]
fn a_flight_drawn_on_from_another_shares_the_climb_round_a_landing() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let (a, b, c) = (
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 8.0),
        Vec2::new(8.0, 8.0),
    );
    stair(&mut world, plan, a, b);
    let one = Plan::of(&world, plan).unwrap();
    let drawn = draw_stair_on(&one, b, c, 0.0, 0.56);
    stair(&mut world, plan, b, c);
    let two = Plan::of(&world, plan).unwrap();
    let f = &two.stairs[1].flight;
    // Its foot is the first flight's top, not the floor.
    assert!(drawn.base > 1.0, "{drawn:?}");
    assert!((drawn.base - f.base).abs() < 1e-4);
    assert_eq!(drawn.risers, f.risers);
    // The landing takes some of its line, so its treads are shallower
    // than its whole line shared among them.
    assert!(drawn.tread.unwrap() < 8.0 / (f.risers - 1) as f32);
}
