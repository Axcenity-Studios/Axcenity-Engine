//! World building stage 5: a room's paint, baseboards and crown
//! mouldings run along its walls' faces, cut round doors and windows, so
//! each side of a wall can be its own colour.

use axcenity_core::{Color3, InstanceId, Value, World};

use crate::floor_plan_tests::{floor_plan, make, opening, parts, room, square, wall};

type Made = Vec<(String, glam::Vec3, glam::Vec3, bool)>;

fn named(made: &Made, name: &str) -> Made {
    made.iter().filter(|(n, ..)| n == name).cloned().collect()
}

fn finish(world: &mut World, room: InstanceId, paint: Option<Color3>) {
    for (name, on) in [
        ("PaintWalls", paint.is_some()),
        ("Baseboard", true),
        ("Crown", true),
    ] {
        world.set_property(room, name, Value::Bool(on)).unwrap();
    }
    if let Some(color) = paint {
        world
            .set_property(room, "WallPaint", Value::Color3(color))
            .unwrap();
    }
}

/// How long `pieces` are along their walls, added up.
fn length(pieces: &Made) -> f32 {
    pieces.iter().map(|(_, _, size, _)| size.x).sum()
}

#[test]
fn paint_and_trims_line_a_square_room_round_its_door_and_window() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [("Sill", 0.0), ("Height", 7.0), ("Offset", 6.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    let window = opening(&mut world, plan, walls[0], "Window");
    world
        .set_property(window, "Offset", Value::Number(14.0))
        .unwrap();
    let id = room(&mut world, plan, (10.0, 10.0));
    finish(&mut world, id, Some(Color3::new(0.2, 0.4, 0.8)));
    make(&mut world);
    let made = parts(&world, &[id]);
    // The room's faces are 19 long (the walls are 1 thick), 10 tall.
    let paint = named(&made, "Paint");
    let area: f32 = paint.iter().map(|(_, _, s, _)| s.x * s.y).sum();
    assert!(
        (area - (4.0 * 19.0 * 10.0 - 4.0 * 7.0 - 4.0 * 4.0)).abs() < 0.01,
        "{area}"
    );
    for (_, center, size, _) in &paint {
        assert!((size.z - 0.04).abs() < 1e-4, "{size}");
        // On the room's side of the walls, inside their faces.
        assert!(center.x > 0.49 && center.x < 19.51, "{center}");
        assert!(center.z > 0.49 && center.z < 19.51, "{center}");
    }
    // Baseboards run round all but the door; crowns round all but the
    // top of the door (the window's head is 7, under the crown).
    let baseboards = named(&made, "Baseboard");
    assert!((length(&baseboards) - (4.0 * 19.0 - 4.0)).abs() < 0.01);
    for (_, center, size, _) in &baseboards {
        assert!((center.y - 0.3).abs() < 1e-4 && (size.y - 0.6).abs() < 1e-4);
    }
    let crowns = named(&made, "Crown");
    assert!((length(&crowns) - 4.0 * 19.0).abs() < 0.01);
    assert!(crowns.iter().all(|(_, c, ..)| (c.y - 9.8).abs() < 1e-4));
}

#[test]
fn each_side_of_a_wall_takes_its_rooms_paint() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let (red, blue) = (Color3::new(0.8, 0.1, 0.1), Color3::new(0.1, 0.1, 0.8));
    let west = room(&mut world, plan, (5.0, 10.0));
    let east = room(&mut world, plan, (15.0, 10.0));
    finish(&mut world, west, Some(red));
    finish(&mut world, east, Some(blue));
    make(&mut world);
    // The middle wall's west face is red and its east face blue.
    let painted = |id| -> Vec<f32> {
        named(&parts(&world, &[id]), "Paint")
            .iter()
            .filter(|(_, _, size, _)| (size.x - 19.0).abs() < 0.01)
            .map(|(_, center, ..)| center.x)
            .collect()
    };
    assert!(painted(west).iter().any(|x| (x - 9.48).abs() < 1e-3));
    assert!(painted(east).iter().any(|x| (x - 10.52).abs() < 1e-3));
    let colors: Vec<Value> = world
        .get(west)
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().name() == "Paint")
        .map(|&id| world.get(id).unwrap().property("Color").unwrap().clone())
        .collect();
    assert!(
        colors.iter().all(|c| *c == Value::Color3(red)),
        "{colors:?}"
    );
}

#[test]
fn trims_run_on_round_an_l_shaped_rooms_inside_corner() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    for (from, to) in [
        ((0.0, 0.0), (20.0, 0.0)),
        ((20.0, 0.0), (20.0, 10.0)),
        ((20.0, 10.0), (10.0, 10.0)),
        ((10.0, 10.0), (10.0, 20.0)),
        ((10.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(&mut world, plan, from, to);
    }
    let id = room(&mut world, plan, (5.0, 5.0));
    finish(&mut world, id, None);
    make(&mut world);
    let made = parts(&world, &[id]);
    assert!(named(&made, "Paint").is_empty());
    // Faces 19 + 9 + 10 + 10 + 9 + 19 = 76 round, and each piece meeting
    // the inside corner runs on past it by its depth (0.15).
    let baseboards = named(&made, "Baseboard");
    assert_eq!(baseboards.len(), 6);
    assert!(
        (length(&baseboards) - (76.0 + 0.3)).abs() < 0.01,
        "{}",
        length(&baseboards)
    );
}
