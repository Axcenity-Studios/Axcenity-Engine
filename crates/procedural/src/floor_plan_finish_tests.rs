//! World building stage 5: a room's baseboards and crown mouldings run
//! along its walls' faces, cut round doors and windows, and its paint
//! covers those faces (as the walls' lowest paint layer), so each side of
//! a wall can be its own colour.

use axcenity_core::{Color3, InstanceId, Value, World};

use crate::floor_plan_tests::{floor_plan, make, opening, parts, room, square, wall};
use crate::paint_frame::{frame_of, room_fills, room_mask};
use glam::Vec3;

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
    // The paint isn't a part: it's drawn as the walls' lowest paint layer.
    assert!(named(&made, "Paint").is_empty());
    for &wall in &walls {
        let fills = room_fills(&world, wall);
        assert_eq!(fills.len(), 1, "{fills:?}");
        assert_eq!(fills[0].color, Color3::new(0.2, 0.4, 0.8));
        // The room's faces are 19 long (the walls are 1 thick), 10 tall.
        let [w, h] = [0, 1].map(|i| fills[0].max[i] - fills[0].min[i]);
        let (along, up) = if w > h { (w, h) } else { (h, w) };
        assert!(
            (along - 19.0).abs() < 0.01 && (up - 10.0).abs() < 0.01,
            "{fills:?}"
        );
    }
    // The baseboard is one moulding from one side of the door round the
    // room to the other, stopping at the door's casing (0.26 past its
    // sides); the crown goes all the way round (the window's head and
    // the door's are 7, under it).
    let blocks = swept(&world, id);
    let baseboards: Vec<_> = blocks.iter().filter(|(n, ..)| *n == "Baseboard").collect();
    assert_eq!(baseboards.len(), 1);
    let (_, path, closed) = baseboards[0];
    assert!(!closed);
    assert!(
        (run_length(path, false) - (4.0 * 19.0 - 4.0 - 2.0 * 0.26)).abs() < 0.01,
        "{}",
        run_length(path, false)
    );
    assert!(path.iter().all(|p| p.y.abs() < 1e-4), "{path:?}");
    let crowns: Vec<_> = blocks.iter().filter(|(n, ..)| *n == "Crown").collect();
    assert_eq!(crowns.len(), 1);
    let (_, path, closed) = crowns[0];
    assert!(*closed);
    assert!((run_length(path, true) - 4.0 * 19.0).abs() < 0.01);
    assert!(path.iter().all(|p| (p.y - 10.0).abs() < 1e-4), "{path:?}");
}

/// Each swept trim `room` makes: its name, its path on the plan, whether
/// it goes round to its start; each checked to stand inside the walls'
/// faces of a square room (0.5 to 19.5 each way).
fn swept(world: &World, room: InstanceId) -> Vec<(&'static str, Vec<glam::Vec3>, bool)> {
    let plan_id = world.get(room).unwrap().parent().unwrap();
    let plan = crate::floor_plan::Plan::of(world, plan_id).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    let room = plan.rooms.iter().find(|r| r.id == room).unwrap();
    crate::floor_plan::room_blocks(&plan, &layout, room)
        .into_iter()
        .filter_map(|block| {
            let crate::building::Look::Swept(swept) = &block.look else {
                return None;
            };
            // Out of the walls into the room, never into them.
            for &p in &swept.body.positions {
                let p = block.center + glam::Vec3::from(p);
                assert!(
                    p.x > 0.5 - 1e-3 && p.x < 19.5 + 1e-3 && p.z > 0.5 - 1e-3 && p.z < 19.5 + 1e-3,
                    "{} {p}",
                    block.name
                );
            }
            let path = swept.path.iter().map(|&p| block.center + p).collect();
            Some((block.name, path, swept.closed))
        })
        .collect()
}

/// How long a path is, round to its start too if `closed`.
fn run_length(path: &[glam::Vec3], closed: bool) -> f32 {
    let open: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    open + if closed {
        path.last().unwrap().distance(path[0])
    } else {
        0.0
    }
}

#[test]
fn each_side_of_a_wall_takes_its_rooms_paint() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let (red, blue) = (Color3::new(0.8, 0.1, 0.1), Color3::new(0.1, 0.1, 0.8));
    let west = room(&mut world, plan, (5.0, 10.0));
    let east = room(&mut world, plan, (15.0, 10.0));
    finish(&mut world, west, Some(red));
    finish(&mut world, east, Some(blue));
    make(&mut world);
    // The middle wall's west face is red and its east face blue.
    let middle = world
        .get(plan)
        .unwrap()
        .children()
        .iter()
        .copied()
        .rfind(|&id| world.get(id).unwrap().class() == axcenity_core::ClassName::PlanWall)
        .unwrap();
    let fills = room_fills(&world, middle);
    let (mask, colors) = room_mask(&fills, 4.0, 7);
    let frame = frame_of(&world, middle).unwrap();
    let color_at = |x: f32, normal: Vec3| {
        let point = frame.to_local(Vec3::new(x, 5.0, 10.0)).to_array();
        let shares = mask.shares_at(point, frame.direction_to_local(normal).to_array());
        let layer = (1..=colors.len()).find(|&layer| shares[layer] > 0.99)?;
        Some(colors[layer - 1])
    };
    assert_eq!(color_at(9.5, -Vec3::X), Some(red));
    assert_eq!(color_at(10.5, Vec3::X), Some(blue));
    // An outside wall is painted only on its room's side.
    let fills = room_fills(&world, walls[0]);
    assert_eq!(fills.len(), 2, "both rooms along it: {fills:?}");
    assert_eq!(fills[0].face, fills[1].face);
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
    // One moulding round the room's faces, 19 + 9 + 10 + 10 + 9 + 19 =
    // 76, mitred at every corner, the inside one too.
    let baseboards = named(&made, "Baseboard");
    assert_eq!(baseboards.len(), 1);
    let plan =
        crate::floor_plan::Plan::of(&world, world.get(id).unwrap().parent().unwrap()).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    let blocks = crate::floor_plan::room_blocks(&plan, &layout, &plan.rooms[0]);
    let board = blocks.iter().find(|b| b.name == "Baseboard").unwrap();
    let crate::building::Look::Swept(swept) = &board.look else {
        panic!("{board:?}");
    };
    assert!(swept.closed);
    assert_eq!(swept.path.len(), 6);
    assert!((run_length(&swept.path, true) - 76.0).abs() < 0.01);
    // In the room: the L's two arms, inside the walls' faces.
    let in_room = |p: glam::Vec3| {
        let arm = |(x0, x1): (f32, f32), (z0, z1): (f32, f32)| {
            p.x > x0 - 1e-3 && p.x < x1 + 1e-3 && p.z > z0 - 1e-3 && p.z < z1 + 1e-3
        };
        arm((0.5, 19.5), (0.5, 9.5)) || arm((0.5, 9.5), (0.5, 19.5))
    };
    let bad: Vec<glam::Vec3> = swept
        .body
        .positions
        .iter()
        .map(|&p| board.center + glam::Vec3::from(p))
        .filter(|&p| !in_room(p))
        .collect();
    assert!(bad.is_empty(), "{bad:?}");
}
