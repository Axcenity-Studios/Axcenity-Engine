//! World building stage 3: a PlanStair's steps (straight, L, U, spiral),
//! and a level above (a FloorPlan inside another) with stairwells over
//! the stairs below.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::floor_plan_tests::{floor_plan, make, parts, room, square, volume};

fn set(world: &mut World, id: InstanceId, properties: &[(&'static str, Value)]) {
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
}

fn point(x: f32, y: f32) -> Value {
    Value::Vector2(Vector2::new(x, y))
}

fn shape(name: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: "PlanStairShape".to_owned(),
        item: name.to_owned(),
    })
}

fn stair(world: &mut World, plan: InstanceId, properties: &[(&'static str, Value)]) -> InstanceId {
    let id = world.create(ClassName::PlanStair).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    set(world, id, properties);
    id
}

fn named(made: &[(String, Vec3, Vec3, bool)], name: &str) -> Vec<(String, Vec3, Vec3, bool)> {
    made.iter().filter(|(n, ..)| n == name).cloned().collect()
}

/// The top of each of `steps`, lowest first.
fn tops(steps: &[(String, Vec3, Vec3, bool)]) -> Vec<f32> {
    let mut tops: Vec<f32> = steps.iter().map(|(_, c, s, _)| c.y + s.y / 2.0).collect();
    tops.sort_by(f32::total_cmp);
    tops
}

#[test]
fn straight_stairs_climb_to_the_floor_above_in_even_steps() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(0.0, 0.0)), ("End", point(0.0, 12.0))],
    );
    make(&mut world);
    let steps = named(&parts(&world, &[id]), "Step");
    // 10 of wall and 1 of floor in risers of at most 0.75: 15 risers, the
    // last up onto the floor above, so 14 steps.
    assert_eq!(steps.len(), 14);
    let riser = 11.0 / 15.0;
    for (k, top) in tops(&steps).into_iter().enumerate() {
        assert!((top - riser * (k + 1) as f32).abs() < 1e-3, "{k}: {top}");
    }
    // Solid, standing on the floor, 4 wide over the 12 of the run.
    let run: f32 = steps.iter().map(|(_, _, s, _)| s.x).sum();
    assert!((run - 12.0).abs() < 1e-3, "{run}");
    for (_, center, size, _) in &steps {
        assert!((center.y - size.y / 2.0).abs() < 1e-3);
        assert!((size.z - 4.0).abs() < 1e-3, "{size}");
    }
}

#[test]
fn l_and_u_stairs_turn_at_a_landing_half_way_up() {
    for (name, turn) in [("L", "Left"), ("L", "Right"), ("U", "Left")] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let turn_value = Value::EnumItem(EnumItem {
            enum_name: "PlanStairTurn".to_owned(),
            item: turn.to_owned(),
        });
        let id = stair(
            &mut world,
            plan,
            &[
                ("Start", point(0.0, 0.0)),
                ("End", point(0.0, 6.0)),
                ("Shape", shape(name)),
                ("Turn", turn_value),
            ],
        );
        make(&mut world);
        let made = parts(&world, &[id]);
        let steps = named(&made, "Step");
        let landing = named(&made, "Landing");
        // 15 risers: 13 steps, the landing, and the last riser.
        assert_eq!((steps.len(), landing.len()), (13, 1), "{name} {turn}");
        let riser = 11.0 / 15.0;
        let landing_top = landing[0].1.y + landing[0].2.y / 2.0;
        assert!((landing_top - 7.0 * riser).abs() < 1e-3, "{landing_top}");
        // Going up +Y on the plan (down the screen), a left turn heads
        // to +X.
        let upper: Vec<_> = steps
            .iter()
            .filter(|(_, c, s, _)| c.y + s.y / 2.0 > landing_top)
            .collect();
        assert_eq!(upper.len(), 7);
        let sign = if turn == "Left" { 1.0 } else { -1.0 };
        for (_, center, ..) in upper {
            assert!(center.x * sign > 1.9, "{name} {turn}: {center}");
            if name == "U" {
                // Running back down beside the first flight.
                assert!(center.z < 6.0, "{center}");
            }
        }
    }
}

#[test]
fn a_spiral_winds_once_round_its_post() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let id = stair(
        &mut world,
        plan,
        &[
            ("Start", point(0.0, 0.0)),
            ("End", point(3.0, 0.0)),
            ("Shape", shape("Spiral")),
        ],
    );
    make(&mut world);
    let made = parts(&world, &[id]);
    let steps = named(&made, "Step");
    assert_eq!(steps.len(), 14);
    let post = &named(&made, "Post")[0];
    assert!((post.2.y - 11.0).abs() < 1e-3);
    for (_, center, size, _) in &steps {
        // Thin treads, reaching from the post to 3 out.
        assert!((size.y - 0.3).abs() < 1e-3, "{size}");
        let out = (center.x * center.x + center.z * center.z).sqrt();
        assert!((out - (0.3 + 3.0) / 2.0).abs() < 1e-3, "{out}");
    }
}

/// A square house with a room and straight stairs, and the level above
/// it, with its own square and room.
fn two_levels() -> (World, InstanceId, InstanceId, InstanceId, InstanceId) {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let below = room(&mut world, plan, (10.0, 10.0));
    world
        .set_property(below, "Ceiling", Value::Bool(true))
        .unwrap();
    let id = stair(
        &mut world,
        plan,
        &[("Start", point(4.0, 4.0)), ("End", point(4.0, 16.0))],
    );
    let upper = floor_plan(&mut world);
    world.set_parent(upper, Some(plan)).unwrap();
    world
        .set_property(
            upper,
            "Position",
            Value::Vector3(Vector3::new(0.0, 11.0, 0.0)),
        )
        .unwrap();
    square(&mut world, upper);
    let above = room(&mut world, upper, (10.0, 10.0));
    make(&mut world);
    (world, below, above, id, upper)
}

#[test]
fn the_level_above_leaves_a_stairwell_over_the_stairs() {
    let (world, below, above, ..) = two_levels();
    // 19 x 19 inside the walls, less the stairs' 4 x 12, 1 thick.
    let floor = named(&parts(&world, &[above]), "Floor");
    assert!(
        (volume(&floor) - (361.0 - 48.0)).abs() < 0.05,
        "{}",
        volume(&floor)
    );
    for (_, center, ..) in &floor {
        assert!((center.y - 10.5).abs() < 1e-3, "{center}");
    }
    // The ceiling below has the same hole.
    let ceiling = named(&parts(&world, &[below]), "Ceiling");
    assert!(
        (volume(&ceiling) - (361.0 - 48.0)).abs() < 0.05,
        "{}",
        volume(&ceiling)
    );
    // The floor below has none.
    let floor = named(&parts(&world, &[below]), "Floor");
    assert!((volume(&floor) - 361.0).abs() < 0.05);
}

#[test]
fn the_walls_above_stand_on_the_walls_below() {
    let (world, ..) = two_levels();
    let plan = world.get(world.workspace()).unwrap().children()[0];
    let level = |plan: InstanceId| -> (f32, f32) {
        let walls: Vec<InstanceId> = world
            .get(plan)
            .unwrap()
            .children()
            .iter()
            .copied()
            .filter(|&id| world.get(id).unwrap().class() == ClassName::PlanWall)
            .collect();
        let made = parts(&world, &walls);
        made.iter().fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(low, high), (_, c, s, w)| {
                let tall = if *w { s.x } else { s.y };
                (low.min(c.y - tall / 2.0), high.max(c.y + tall / 2.0))
            },
        )
    };
    let upper = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().class() == ClassName::FloorPlan)
        .unwrap();
    let (low, high) = level(plan);
    let (upper_low, upper_high) = level(upper);
    assert!(
        (low + 1.0).abs() < 1e-3 && (high - 10.0).abs() < 1e-3,
        "{low} {high}"
    );
    assert!((upper_low - 10.0).abs() < 1e-3 && (upper_high - 21.0).abs() < 1e-3);
}

#[test]
fn moving_the_stairs_moves_the_stairwell_above() {
    let (mut world, _, above, id, _) = two_levels();
    let before = world.get(above).unwrap().children().to_vec();
    set(
        &mut world,
        id,
        &[("Shape", shape("Spiral")), ("End", point(6.0, 4.0))],
    );
    make(&mut world);
    assert_ne!(world.get(above).unwrap().children(), before.as_slice());
    // A spiral 2 out from its post: a 4 x 4 hole.
    let floor = named(&parts(&world, &[above]), "Floor");
    assert!(
        (volume(&floor) - (361.0 - 16.0)).abs() < 0.05,
        "{}",
        volume(&floor)
    );
}
