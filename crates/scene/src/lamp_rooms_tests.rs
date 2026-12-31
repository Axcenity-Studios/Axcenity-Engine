//! The rooms lamps' light stays in (`lamp_rooms.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Highlights, Light, PointShadows};

use super::LampRooms;

/// Two rooms side by side, each 10 by 20 (walls 10 high), with the wall
/// between them (x 10) holding a door 3 wide at z 10, and a window in the
/// first room's outside wall at x 0. Gives the plan and the door.
fn two_rooms(world: &mut World, ceilings: bool) -> (InstanceId, InstanceId) {
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let wall = |world: &mut World, from: (f32, f32), to: (f32, f32)| {
        let wall = world.create(ClassName::PlanWall).unwrap();
        for (name, (x, y)) in [("Start", from), ("End", to)] {
            world
                .set_property(wall, name, Value::Vector2(Vector2::new(x, y)))
                .unwrap();
        }
        world.set_parent(wall, Some(plan)).unwrap();
        wall
    };
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
    let mut outside = Vec::new();
    for i in 0..4 {
        outside.push(wall(world, corners[i], corners[(i + 1) % 4]));
    }
    let middle = wall(world, (10.0, 0.0), (10.0, 20.0));
    let opening = |world: &mut World, wall: InstanceId, kind: &str, offset: f32| {
        let opening = world.create(ClassName::PlanOpening).unwrap();
        let kind = Value::EnumItem(EnumItem {
            enum_name: "PlanOpeningKind".to_owned(),
            item: kind.to_owned(),
        });
        for (name, value) in [
            ("Wall", Value::Instance(Some(wall))),
            ("Kind", kind),
            ("Offset", Value::Number(f64::from(offset))),
            ("Width", Value::Number(3.0)),
            ("Height", Value::Number(7.0)),
        ] {
            world.set_property(opening, name, value).unwrap();
        }
        world.set_parent(opening, Some(plan)).unwrap();
        opening
    };
    let door = opening(world, middle, "Door", 10.0);
    // The last outside wall runs from (0, 20) to (0, 0): 10 along is z 10.
    opening(world, outside[3], "Window", 10.0);
    for x in [5.0, 15.0] {
        let room = world.create(ClassName::PlanRoom).unwrap();
        world
            .set_property(room, "Point", Value::Vector2(Vector2::new(x, 10.0)))
            .unwrap();
        world
            .set_property(room, "Ceiling", Value::Bool(ceilings))
            .unwrap();
        world.set_parent(room, Some(plan)).unwrap();
    }
    (plan, door)
}

fn lamp(at: Vec3, shadows: bool) -> Light {
    Light {
        position: at,
        color: [1.0; 3],
        brightness: 1.0,
        range: 30.0,
        cone: None,
        rect: None,
        radius: 0.0,
        point_shadows: shadows.then_some(PointShadows { near: [0.05; 6] }),
        room: None,
        id: 0,
        carried: false,
        highlights: Highlights::Everywhere,
    }
}

#[test]
fn a_lamp_in_a_floor_plan_room_keeps_to_it_but_for_its_door_and_window() {
    let mut world = World::new();
    let (_, door) = two_rooms(&mut world, true);
    let mut rooms = LampRooms::default();
    rooms.refresh(&world);
    let mut lights = [
        lamp(Vec3::new(5.0, 8.5, 10.0), true),
        lamp(Vec3::new(15.0, 8.5, 10.0), true),
        // Without shadows: lit as before, through everything.
        lamp(Vec3::new(5.0, 8.5, 5.0), false),
        // Outside the house.
        lamp(Vec3::new(-6.0, 5.0, 10.0), true),
    ];
    let found = rooms.place(&mut lights);
    assert_eq!(found.len(), 3, "{found:?}");
    assert_eq!(lights[0].room, Some(0));
    assert_eq!(lights[1].room, Some(1));
    assert_eq!(lights[2].room, None);
    // The lamp outside keeps out of both rooms in its reach, the nearer
    // first: inside them it lights only what comes in by their openings.
    assert_eq!(lights[3].room, Some(2));
    assert_eq!(found[2].keeps_out_of, vec![0, 1]);
    assert!(found[2].outline.is_empty());
    let first = &found[0];
    // Its walls' middles: x 0 to 10, z 0 to 20.
    let xs: Vec<f32> = first.outline.iter().map(|c| c[0]).collect();
    assert!(xs.iter().all(|&x| (-0.01..=10.01).contains(&x)), "{xs:?}");
    // From its floor to under its ceiling (walls 10, floor 1 thick).
    assert!(first.floor.abs() < 0.01, "{}", first.floor);
    assert!((first.ceiling - 9.0).abs() < 0.01, "{}", first.ceiling);
    // Its window, open; its door, shut.
    let opens: Vec<f32> = first.openings.iter().map(|o| o.open).collect();
    assert_eq!(opens.len(), 2, "{:?}", first.openings);
    assert!(opens.contains(&1.0) && opens.contains(&0.0), "{opens:?}");
    // The door is in the wall between, 3 wide and 7 tall.
    let shut = first.openings.iter().find(|o| o.open == 0.0).unwrap();
    assert!((shut.corner.x - 10.0).abs() < 0.01, "{shut:?}");
    assert!((shut.along.length() - 3.0).abs() < 0.01, "{shut:?}");
    assert!((shut.up.y - 7.0).abs() < 0.01, "{shut:?}");

    // Opened, the door lets the lamp's light by, easing open as it swings.
    world
        .set_property(door, "IsOpen", Value::Bool(true))
        .unwrap();
    rooms.refresh(&world);
    let found = rooms.place(&mut lights);
    let doorway = |found: &[axcenity_render::LampRoom]| {
        found[0]
            .openings
            .iter()
            .find(|o| (o.corner.x - 10.0).abs() < 0.01)
            .unwrap()
            .open
    };
    let at_first = doorway(&found);
    assert!(
        at_first < 1.0,
        "a door opens over a moment, not at once: {at_first}"
    );
    std::thread::sleep(std::time::Duration::from_secs_f64(
        axcenity_procedural::DOOR_SECONDS + 0.1,
    ));
    rooms.refresh(&world);
    let open = doorway(&rooms.place(&mut lights));
    assert!(open > 0.9, "{open}");
}

#[test]
fn a_room_open_to_the_roof_lets_its_lamps_light_out_over_its_walls() {
    let mut world = World::new();
    two_rooms(&mut world, false);
    let mut rooms = LampRooms::default();
    rooms.refresh(&world);
    let mut lights = [lamp(Vec3::new(5.0, 8.5, 10.0), true)];
    let found = rooms.place(&mut lights);
    let room = &found[lights[0].room.unwrap() as usize];
    assert!(room.ceiling.is_infinite(), "{}", room.ceiling);
    // A gap over each of its four walls, from their tops (10) up.
    let over: Vec<f32> = (room.openings.iter())
        .filter(|o| (o.corner.y - 10.0).abs() < 0.01 && o.up.y > 100.0)
        .map(|o| o.along.length())
        .collect();
    assert_eq!(over.len(), 4, "{:?}", room.openings);
}
