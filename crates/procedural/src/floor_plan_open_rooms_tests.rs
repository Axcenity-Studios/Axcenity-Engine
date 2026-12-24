//! Rooms open to the sky (PlanRoom `HasRoof` false): a yard or a
//! courtyard inside the plan's walls that no roof covers.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};

use crate::floor_plan_tests::{floor_plan, make, parts, room, wall};

fn roof(world: &mut World, plan: InstanceId) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            id,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Hip".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// Where the roof's slopes are, on the plan.
fn slopes(world: &World, roof: InstanceId) -> Vec<glam::Vec2> {
    parts(world, &[roof])
        .into_iter()
        .filter(|(name, ..)| name == "Roof")
        .map(|(_, center, ..)| glam::Vec2::new(center.x, center.z))
        .collect()
}

#[test]
fn a_yard_open_to_the_sky_is_left_out_of_the_roof() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // A house 20 x 20 and a walled yard 10 deep along its front.
    for (from, to) in [
        ((0.0, 0.0), (20.0, 0.0)),
        ((20.0, 0.0), (20.0, 20.0)),
        ((20.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
        ((0.0, 0.0), (0.0, -10.0)),
        ((0.0, -10.0), (20.0, -10.0)),
        ((20.0, -10.0), (20.0, 0.0)),
    ] {
        wall(&mut world, plan, from, to);
    }
    room(&mut world, plan, (10.0, 10.0));
    let yard = room(&mut world, plan, (10.0, -5.0));
    let roof = roof(&mut world, plan);
    make(&mut world);
    // At first the roof covers both.
    assert!(slopes(&world, roof).iter().any(|p| p.y < -5.0));
    world
        .set_property(yard, "HasRoof", Value::Bool(false))
        .unwrap();
    make(&mut world);
    let over = slopes(&world, roof);
    assert!(!over.is_empty());
    for p in &over {
        // The eaves reach 1 over the yard.
        assert!(p.y > -2.0, "a slope over the yard: {p}");
    }
}

#[test]
fn a_courtyard_in_the_middle_keeps_the_rooms_round_it_roofed_and_itself_open() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    // Nine rooms 10 x 10: walls every 10 across and along.
    for k in [0.0, 10.0, 20.0, 30.0] {
        wall(&mut world, plan, (0.0, k), (30.0, k));
        wall(&mut world, plan, (k, 0.0), (k, 30.0));
    }
    let mut middle = None;
    for i in 0..3 {
        for j in 0..3 {
            let id = room(
                &mut world,
                plan,
                (5.0 + 10.0 * i as f32, 5.0 + 10.0 * j as f32),
            );
            if (i, j) == (1, 1) {
                middle = Some(id);
            }
        }
    }
    world
        .set_property(middle.unwrap(), "HasRoof", Value::Bool(false))
        .unwrap();
    let roof = roof(&mut world, plan);
    make(&mut world);
    let over = slopes(&world, roof);
    // Every room round it has slopes over it; the courtyard none but the
    // eaves of the rooms round it, 1 into it.
    for i in 0..3 {
        for j in 0..3 {
            let (x, z) = (10.0 * i as f32, 10.0 * j as f32);
            let here = over
                .iter()
                .filter(|p| p.x > x + 2.0 && p.x < x + 8.0 && p.y > z + 2.0 && p.y < z + 8.0)
                .count();
            if (i, j) == (1, 1) {
                assert_eq!(here, 0, "a slope over the courtyard");
            } else {
                assert!(here > 0, "room {i},{j} has no roof");
            }
        }
    }
}
