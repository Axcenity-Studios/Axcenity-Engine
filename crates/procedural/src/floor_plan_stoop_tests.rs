//! Stoops (`floor_plan/stoops.rs`): a landing and steps from an outside
//! door down to the ground.

use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};

use crate::floor_plan_foundation_tests::{terrain, terrain_data};
use crate::floor_plan_tests::{floor_plan, make, opening, parts, room, wall};

/// A 30 by 20 house, its floor `up` over flat ground, with a door with a
/// stoop in the middle of its front wall (along Y 0, outdoors towards
/// -Y) and one in a wall across the inside.
fn house(world: &mut World, up: f32) -> (InstanceId, InstanceId, InstanceId) {
    let plan = floor_plan(world);
    let front = wall(world, plan, (0.0, 0.0), (30.0, 0.0));
    wall(world, plan, (30.0, 0.0), (30.0, 20.0));
    wall(world, plan, (30.0, 20.0), (0.0, 20.0));
    wall(world, plan, (0.0, 20.0), (0.0, 0.0));
    let inside = wall(world, plan, (15.0, 0.0), (15.0, 20.0));
    room(world, plan, (7.0, 10.0));
    room(world, plan, (22.0, 10.0));
    terrain(world, terrain_data(move |_| -up));
    let door = |world: &mut World, on, offset: f64| {
        let id = opening(world, plan, on, "Door");
        world
            .set_property(id, "Offset", Value::Number(offset))
            .unwrap();
        world.set_property(id, "Sill", Value::Number(0.0)).unwrap();
        world.set_property(id, "Stoop", Value::Bool(true)).unwrap();
        id
    };
    (plan, door(world, front, 7.0), door(world, inside, 10.0))
}

type Made = Vec<(String, glam::Vec3, glam::Vec3, bool)>;

fn named(made: &Made, name: &str) -> Made {
    made.iter().filter(|(n, ..)| n == name).cloned().collect()
}

#[test]
fn an_outside_door_over_the_ground_steps_down_onto_a_landing_and_steps_to_the_ground() {
    let mut world = World::new();
    let (_, front, inside) = house(&mut world, 1.6);
    make(&mut world);
    let made = parts(&world, &[front]);
    let landing = named(&made, "Stoop");
    assert_eq!(landing.len(), 1, "{made:?}");
    let (_, at, size, _) = &landing[0];
    // Under the threshold, in front of the door, out from the wall
    // towards the street, wider than the door and reaching into the
    // ground.
    assert!((at.y + size.y / 2.0 + 0.1).abs() < 1e-3, "{at} {size}");
    assert!(at.y - size.y / 2.0 < -1.6 - 0.4, "{at} {size}");
    assert!((at.x - 7.0).abs() < 1e-3 && at.z < 0.0, "{at}");
    assert!(size.z > 4.0 && size.x > 2.5, "{size}");
    // Steps of one height down its front to the ground, each further out.
    let steps = named(&made, "StoopStep");
    assert_eq!(steps.len(), 2, "{made:?}");
    let mut tops = vec![at.y + size.y / 2.0];
    let mut outs = vec![at.z];
    for (_, at, size, _) in &steps {
        tops.push(at.y + size.y / 2.0);
        outs.push(at.z);
        assert!(at.y - size.y / 2.0 < -1.6, "{at} {size}");
    }
    tops.push(-1.6);
    let rises: Vec<f32> = tops.windows(2).map(|p| p[0] - p[1]).collect();
    for rise in &rises {
        assert!(
            (rise - rises[0]).abs() < 1e-3 && *rise <= 0.55 + 1e-3,
            "{rises:?}"
        );
    }
    assert!(outs.windows(2).all(|p| p[1] < p[0]), "{outs:?}");
    // A door between rooms has none.
    assert!(
        parts(&world, &[inside])
            .iter()
            .all(|(n, ..)| !n.starts_with("Stoop")),
        "{:?}",
        parts(&world, &[inside])
    );
}

#[test]
fn no_stoop_unless_asked_at_the_ground_or_onto_a_porch() {
    let stoops = |up: f32, stoop: bool, porch: bool| {
        let mut world = World::new();
        let (plan, front, _) = house(&mut world, up);
        world
            .set_property(front, "Stoop", Value::Bool(stoop))
            .unwrap();
        if porch {
            let id = world.create(ClassName::PlanPorch).unwrap();
            for (name, x) in [("Start", 12.0), ("End", 2.0)] {
                world
                    .set_property(id, name, Value::Vector2(Vector2::new(x, 0.0)))
                    .unwrap();
            }
            world.set_parent(id, Some(plan)).unwrap();
        }
        make(&mut world);
        parts(&world, &[front])
            .iter()
            .filter(|(n, ..)| n.starts_with("Stoop"))
            .count()
    };
    assert_eq!(stoops(1.6, true, false), 3);
    assert_eq!(stoops(1.6, false, false), 0);
    // Within a step of the ground: nothing to step down.
    assert_eq!(stoops(0.1, true, false), 0);
    // A landing alone, a step up.
    assert_eq!(stoops(0.5, true, false), 1);
    // The porch's deck is its landing.
    assert_eq!(stoops(1.6, true, true), 0);
}
