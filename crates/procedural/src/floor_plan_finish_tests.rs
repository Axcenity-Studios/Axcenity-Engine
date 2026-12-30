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

/// At an open passage (an Opening: no frame, no casing) a room's
/// baseboard turns its corners and runs on into the passage's sides, to
/// the wall's middle, where the room on the other side meets it, rather
/// than stopping cut square at the wall's face.
#[test]
fn a_baseboard_turns_into_an_open_passage_s_sides() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let passage = opening(&mut world, plan, walls[0], "Opening");
    for (name, value) in [
        ("Sill", 0.0),
        ("Height", 8.0),
        ("Offset", 10.0),
        ("Width", 4.0),
    ] {
        world
            .set_property(passage, name, Value::Number(value))
            .unwrap();
    }
    let id = room(&mut world, plan, (10.0, 10.0));
    finish(&mut world, id, None);
    make(&mut world);
    let plan = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    let blocks = crate::floor_plan::room_blocks(&plan, &layout, &plan.rooms[0]);
    let boards: Vec<_> = blocks.iter().filter(|b| b.name == "Baseboard").collect();
    assert_eq!(boards.len(), 1, "one run, from side to side of the passage");
    let crate::building::Look::Swept(swept) = &boards[0].look else {
        panic!("{:?}", boards[0]);
    };
    assert!(!swept.closed);
    let path: Vec<glam::Vec3> = swept.path.iter().map(|&p| boards[0].center + p).collect();
    // Wall 0 runs along x at z 0, 1 thick: its room face is at z 0.5 and
    // the passage from x 8 to 12. The run's ends are on the wall's middle
    // line in the passage's sides, a corner at the face before each.
    let near = |p: glam::Vec3, x: f32, z: f32| (p.x - x).abs() < 1e-3 && (p.z - z).abs() < 1e-3;
    let ends = [path[0], path[path.len() - 1]];
    let turns = [path[1], path[path.len() - 2]];
    for (x, z) in [(8.0, 0.0), (12.0, 0.0)] {
        assert!(
            ends.iter().any(|&p| near(p, x, z)),
            "an end at ({x}, {z}): {path:?}"
        );
    }
    for (x, z) in [(8.0, 0.5), (12.0, 0.5)] {
        assert!(
            turns.iter().any(|&p| near(p, x, z)),
            "a corner at ({x}, {z}): {path:?}"
        );
    }
    // Round the room, less the passage, and into its two sides.
    assert!(
        (run_length(&path, false) - (4.0 * 19.0 - 4.0 + 2.0 * 0.5)).abs() < 0.01,
        "{}",
        run_length(&path, false)
    );
    // In the sides it stands out of them into the passage, never out
    // past the wall's face or into the wall.
    // A baseboard is 0.15 deep (`finish::BASEBOARD`).
    let deep = 0.15;
    for &p in &swept.body.positions {
        let p = boards[0].center + glam::Vec3::from(p);
        if p.z < 0.5 - 1e-3 {
            let left = p.x > 8.0 - 1e-3 && p.x < 8.0 + deep + 0.05;
            let right = p.x > 12.0 - deep - 0.05 && p.x < 12.0 + 1e-3;
            assert!((left || right) && p.z > -1e-3, "{p}");
        }
    }
    // The floor runs on through it to the wall's middle, a hair over the
    // wall's foot.
    let floor = blocks
        .iter()
        .find(|b| b.name == "Floor" && (b.size.z - 0.5).abs() < 1e-3)
        .expect("a floor through the passage");
    assert!((floor.size.x - 4.0).abs() < 1e-3, "{:?}", floor.size);
    assert!((floor.center.x - 10.0).abs() < 1e-3 && (floor.center.z - 0.25).abs() < 1e-3);
    assert!(floor.center.y > 0.0 && floor.center.y < 0.02);
}

/// A room's swept trims named `name`: each its path on the plan and
/// whether it goes round to its start.
fn runs(world: &World, room: InstanceId, name: &str) -> Vec<(Vec<glam::Vec3>, bool)> {
    let plan_id = world.get(room).unwrap().parent().unwrap();
    let plan = crate::floor_plan::Plan::of(world, plan_id).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    let room = plan.rooms.iter().find(|r| r.id == room).unwrap();
    crate::floor_plan::room_blocks(&plan, &layout, room)
        .into_iter()
        .filter(|block| block.name == name)
        .filter_map(|block| match &block.look {
            crate::building::Look::Swept(swept) => Some((
                swept.path.iter().map(|&p| block.center + p).collect(),
                swept.closed,
            )),
            _ => None,
        })
        .collect()
}

/// A wall standing into a room with a free end (here a stub off the
/// room's west wall, 6 long) is left out of the room's outline, so it has
/// its own ring of baseboard and crown round it, mitred at its end's
/// outside corners, and the room's paint on its faces. A half wall (4
/// high) keeps its baseboard but no crown, which would hang in the air
/// over it.
#[test]
fn a_wall_standing_into_a_room_has_its_trims_and_paint_round_it() {
    for half in [false, true] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let stub = wall(&mut world, plan, (0.0, 10.0), (6.0, 10.0));
        if half {
            world
                .set_property(stub, "Height", Value::Number(4.0))
                .unwrap();
        }
        let id = room(&mut world, plan, (12.0, 10.0));
        finish(&mut world, id, Some(Color3::new(0.2, 0.4, 0.8)));
        make(&mut world);
        let boards = runs(&world, id, "Baseboard");
        assert_eq!(
            boards.len(),
            2,
            "half {half}: round the room and round the stub"
        );
        let near = |p: glam::Vec3, x: f32, z: f32| (p.x - x).abs() < 1e-3 && (p.z - z).abs() < 1e-3;
        let (ring, closed) = boards
            .iter()
            .find(|(path, _)| path.iter().any(|&p| near(p, 6.0, 10.5)))
            .expect("a run round the stub's end");
        assert!(closed);
        for (x, z) in [(0.5, 10.5), (6.0, 10.5), (6.0, 9.5), (0.5, 9.5)] {
            assert!(
                ring.iter().any(|&p| near(p, x, z)),
                "half {half}: ({x}, {z}) in {ring:?}"
            );
        }
        let crowns = runs(&world, id, "Crown");
        assert_eq!(crowns.len(), if half { 1 } else { 2 }, "half {half}");
        // The stub's faces take the room's paint.
        // Both its sides and its end (and its foot, out of sight in the
        // wall it stands off).
        let fills = room_fills(&world, stub);
        assert_eq!(fills.len(), 4, "half {half}: {fills:?}");
    }
}

/// Where a crown has to stop (along a wall lower than it, here a half
/// wall closing the room), its ends return into the walls they run along
/// rather than ending cut square: each run stops a crown's depth short
/// and turns into the wall, its profile closing the end.
#[test]
fn a_crown_that_has_to_stop_returns_into_its_wall() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let low = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    world
        .set_property(low, "Height", Value::Number(4.0))
        .unwrap();
    let id = room(&mut world, plan, (5.0, 10.0));
    finish(&mut world, id, None);
    make(&mut world);
    let crowns = runs(&world, id, "Crown");
    assert_eq!(crowns.len(), 1);
    let (path, closed) = &crowns[0];
    assert!(!closed);
    // The half wall's face is at x 9.5: the run ends there, along the
    // front (z 0.5) and back (z 19.5) faces, and returns 0.25 (the
    // crown's depth) into them.
    let ends = [path[0], path[path.len() - 1]];
    let near = |p: glam::Vec3, x: f32, z: f32| (p.x - x).abs() < 1e-3 && (p.z - z).abs() < 1e-3;
    for (x, z) in [(9.25, 0.25), (9.25, 19.75)] {
        assert!(
            ends.iter().any(|&p| near(p, x, z)),
            "a return to ({x}, {z}): {path:?}"
        );
    }
    // Its baseboard runs round the room, the half wall too.
    let boards = runs(&world, id, "Baseboard");
    assert_eq!(boards.len(), 1);
    assert!(boards[0].1);
}

/// An open passage between two rooms painted their own colours: each
/// room's paint covers its half of the passage's two sides and of its
/// head's underside, from its face to the wall's middle, and no more.
#[test]
fn each_room_paints_its_half_of_a_passage_s_sides() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let middle = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let passage = opening(&mut world, plan, middle, "Opening");
    for (name, value) in [
        ("Sill", 0.0),
        ("Height", 8.0),
        ("Offset", 10.0),
        ("Width", 4.0),
    ] {
        world
            .set_property(passage, name, Value::Number(value))
            .unwrap();
    }
    let (red, blue) = (Color3::new(0.8, 0.2, 0.2), Color3::new(0.2, 0.2, 0.8));
    for (at, color) in [((5.0, 10.0), red), ((15.0, 10.0), blue)] {
        let id = room(&mut world, plan, at);
        finish(&mut world, id, Some(color));
    }
    make(&mut world);
    let fills = room_fills(&world, middle);
    // Each a half wall (0.5) across and the passage's height up.
    let sides: Vec<_> = fills
        .iter()
        .filter(|f| (f.max[0] - f.min[0] - 0.5).abs() < 1e-3 && f.max[1] - f.min[1] > 7.9)
        .collect();
    assert_eq!(sides.len(), 4, "{fills:#?}");
    // And each its half of the underside of the passage's head: 4 along
    // and 0.5 across, one each side of the wall's middle.
    let soffits: Vec<_> = fills
        .iter()
        .filter(|f| {
            let mut span = [f.max[0] - f.min[0], f.max[1] - f.min[1]];
            span.sort_by(f32::total_cmp);
            (span[0] - 0.5).abs() < 1e-3 && (span[1] - 4.0).abs() < 1e-3
        })
        .collect();
    assert_eq!(soffits.len(), 2, "{fills:#?}");
    assert_ne!(soffits[0].color, soffits[1].color);
    assert_eq!(fills.len(), 8, "{fills:#?}");
    for side in &sides {
        assert!((side.max[1] - side.min[1] - 8.0).abs() < 1e-3, "{side:?}");
        // Red on one side of the wall's middle, blue on the other.
        let middle = if side.color == red {
            side.min[0]
        } else {
            side.max[0]
        };
        assert!(middle.abs() < 1e-3, "{side:?}");
    }
}

/// The caps (in the plan's frame: x from, x to, z from, z to, top) on
/// the walls of the floor plan `plan`.
fn caps(world: &World, plan: InstanceId) -> Vec<(f32, f32, f32, f32, f32)> {
    let plan = crate::floor_plan::Plan::of(world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&plan);
    (0..plan.walls.len())
        .flat_map(|i| crate::floor_plan::wall_blocks(&plan, &layout, i))
        .filter(|block| block.name == "WallCap")
        .map(|block| {
            // Turned square to X or Z: its long side along the one it's
            // turned to.
            let along = block.rotation * Vec3::X;
            let (x, z) = if along.x.abs() > 0.5 {
                (block.size.x, block.size.z)
            } else {
                (block.size.z, block.size.x)
            };
            let c = block.center;
            (
                c.x - x / 2.0,
                c.x + x / 2.0,
                c.z - z / 2.0,
                c.z + z / 2.0,
                c.y + block.size.y / 2.0,
            )
        })
        .collect()
}

/// A half wall (4 high, here a stub off the room's west wall) is capped
/// with a board in the trim's look, 2 cm proud of each face and of its
/// free end, stopping at the face of the wall it stands off; full height
/// walls aren't.
#[test]
fn a_half_wall_is_capped_proud_of_its_faces_and_free_end() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let stub = wall(&mut world, plan, (0.0, 10.0), (6.0, 10.0));
    room(&mut world, plan, (12.0, 10.0));
    assert!(caps(&world, plan).is_empty(), "no half walls, no caps");
    world
        .set_property(stub, "Height", Value::Number(4.0))
        .unwrap();
    let found = caps(&world, plan);
    assert_eq!(found.len(), 1, "{found:?}");
    let (x0, x1, z0, z1, top) = found[0];
    let out = 0.06;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert!(near(x0, 0.5), "from the west wall's face: {x0}");
    assert!(near(x1, 6.0 + out), "proud of its free end: {x1}");
    assert!(near(z0, 9.5 - out) && near(z1, 10.5 + out), "{z0} {z1}");
    assert!(near(top, 4.0 + 3.0 * 0.01 / 0.35), "on its top: {top}");
}

/// Two half walls meeting at a corner: one cap runs through the corner,
/// the other butts into its side, so the corner is covered once, with no
/// two caps in the same place.
#[test]
fn half_walls_meeting_at_a_corner_share_it_without_overlapping() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let a = wall(&mut world, plan, (6.0, 6.0), (14.0, 6.0));
    let b = wall(&mut world, plan, (14.0, 6.0), (14.0, 14.0));
    for id in [a, b] {
        world
            .set_property(id, "Height", Value::Number(4.0))
            .unwrap();
    }
    room(&mut world, plan, (3.0, 3.0));
    let found = caps(&world, plan);
    assert_eq!(found.len(), 2, "{found:?}");
    let out = 0.06;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let along_x = found.iter().find(|c| c.1 - c.0 > c.3 - c.2).unwrap();
    let along_z = found.iter().find(|c| c.1 - c.0 < c.3 - c.2).unwrap();
    // The first runs past the corner to the other's far face and out.
    assert!(near(along_x.1, 14.5 + out), "{along_x:?}");
    // The second starts at the first cap's edge.
    assert!(near(along_z.2, 6.5 + out), "{along_z:?}");
    assert!(near(along_z.0, 13.5 - out) && near(along_z.1, 14.5 + out));
    // Overlap: the x one's z range and the z one's start.
    assert!(along_x.3 <= along_z.2 + 1e-4, "{along_x:?} {along_z:?}");
}
