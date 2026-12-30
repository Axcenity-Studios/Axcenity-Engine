//! World building: a FloorPlan's walls join cleanly at corners, T-joins
//! and crossings (no part overlaps another, none is missing), openings
//! cut their holes, and rooms find the space their walls close round.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector2, Vector3, World};
use glam::Vec3;

use crate::Generators;
use crate::v3;

pub(crate) fn assets() -> Assets {
    Assets::new(std::env::temp_dir())
}

pub(crate) fn floor_plan(world: &mut World) -> InstanceId {
    let id = world.create(ClassName::FloorPlan).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    id
}

pub(crate) fn wall(
    world: &mut World,
    plan: InstanceId,
    from: (f32, f32),
    to: (f32, f32),
) -> InstanceId {
    let id = world.create(ClassName::PlanWall).unwrap();
    world
        .set_property(id, "Start", Value::Vector2(Vector2::new(from.0, from.1)))
        .unwrap();
    world
        .set_property(id, "End", Value::Vector2(Vector2::new(to.0, to.1)))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

pub(crate) fn room(world: &mut World, plan: InstanceId, at: (f32, f32)) -> InstanceId {
    let id = world.create(ClassName::PlanRoom).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

pub(crate) fn opening(
    world: &mut World,
    plan: InstanceId,
    wall: InstanceId,
    kind: &str,
) -> InstanceId {
    let id = world.create(ClassName::PlanOpening).unwrap();
    world
        .set_property(id, "Wall", Value::Instance(Some(wall)))
        .unwrap();
    world
        .set_property(
            id,
            "Kind",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "PlanOpeningKind".to_owned(),
                item: kind.to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

pub(crate) fn make(world: &mut World) {
    let problems = Generators::default().update(world, &assets());
    assert!(problems.is_empty(), "{problems:?}");
}

/// Every part `ids` made: its size and whether it's a wedge.
pub(crate) fn parts(world: &World, ids: &[InstanceId]) -> Vec<(String, Vec3, Vec3, bool)> {
    ids.iter()
        .flat_map(|&id| world.get(id).unwrap().children().to_vec())
        .map(|id| {
            let part = world.get(id).unwrap();
            let vector = |name| v3(part.property(name).unwrap().as_vector3().unwrap());
            let wedge = matches!(
                part.property("Shape"),
                Some(Value::PartType(axcenity_core::PartType::Wedge))
            );
            (
                part.name().to_owned(),
                vector("Position"),
                vector("Size"),
                wedge,
            )
        })
        .collect()
}

pub(crate) fn volume(parts: &[(String, Vec3, Vec3, bool)]) -> f32 {
    parts
        .iter()
        .map(|(_, _, size, wedge)| size.x * size.y * size.z * if *wedge { 0.5 } else { 1.0 })
        .sum()
}

pub(crate) fn square(world: &mut World, plan: InstanceId) -> Vec<InstanceId> {
    vec![
        wall(world, plan, (0.0, 0.0), (20.0, 0.0)),
        wall(world, plan, (20.0, 0.0), (20.0, 20.0)),
        wall(world, plan, (20.0, 20.0), (0.0, 20.0)),
        wall(world, plan, (0.0, 20.0), (0.0, 0.0)),
    ]
}

#[test]
fn four_walls_close_a_square_with_clean_corners() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    make(&mut world);
    let made = parts(&world, &walls);
    // 21 x 21 outside, 19 x 19 inside, 11 tall: nothing overlaps.
    assert!((volume(&made) - 880.0).abs() < 0.5, "{}", volume(&made));
    // Every wall is 10 tall above the plan's ground, and runs down
    // through its floor (1 thick).
    for (_, center, size, wedge) in &made {
        let tall = if *wedge { size.x } else { size.y };
        assert!((tall - 11.0).abs() < 1e-3, "{size}");
        assert!((center.y - 4.5).abs() < 1e-3, "{center}");
    }
}

#[test]
fn square_corners_are_butt_joints_of_plain_boxes_even_round_a_door_and_window() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [("Sill", 0.0), ("Height", 7.5), ("Offset", 10.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    opening(&mut world, plan, walls[1], "Window");
    make(&mut world);
    let made = parts(&world, &walls);
    assert!(
        made.iter().all(|(_, _, _, wedge)| !wedge),
        "no wedge pieces"
    );
    // A wall round a hole is four pieces, a plain wall one:
    // 4 + 4 + 1 + 1, with no slivers.
    assert_eq!(made.len(), 10, "{made:?}");
    for (_, _, size, _) in &made {
        assert!(size.x.min(size.z) > 0.9, "no thin piece: {size}");
    }
}

#[test]
fn a_mitred_corner_at_any_angle_neither_overlaps_nor_leaves_a_gap() {
    for degrees in [30.0_f32, 60.0, 90.0, 120.0, 150.0] {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let turn = degrees.to_radians();
        let far = (10.0 * turn.cos(), 10.0 * turn.sin());
        let walls = vec![
            wall(&mut world, plan, (10.0, 0.0), (0.0, 0.0)),
            wall(&mut world, plan, (0.0, 0.0), far),
        ];
        make(&mut world);
        // Mitred, each wall covers its middle line's length times its
        // thickness exactly.
        let made = parts(&world, &walls);
        assert!(
            (volume(&made) - 220.0).abs() < 0.5,
            "{degrees}: {}",
            volume(&made)
        );
    }
}

#[test]
fn an_interior_wall_ending_on_another_makes_a_t_and_two_rooms() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let mut walls = square(&mut world, plan);
    walls.push(wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0)));
    let left = room(&mut world, plan, (5.0, 10.0));
    let right = room(&mut world, plan, (15.0, 10.0));
    make(&mut world);
    // The square's 80 square units plus the inside wall's 19 between the
    // outer walls' faces, 11 tall.
    let made = parts(&world, &walls);
    assert!((volume(&made) - 1089.0).abs() < 0.5, "{}", volume(&made));
    // Each room's floor covers its half, up to the walls' faces.
    for room in [left, right] {
        let floor = parts(&world, &[room]);
        assert_eq!(floor.len(), 1, "{floor:?}");
        let (name, center, size, _) = &floor[0];
        assert_eq!(name, "Floor");
        assert!((size.x * size.z - 9.0 * 19.0).abs() < 0.01, "{size}");
        assert!((size.y - 1.0).abs() < 1e-3);
        // Its top is the plan's ground.
        assert!((center.y + 0.5).abs() < 1e-3, "{center}");
    }
}

#[test]
fn crossing_walls_join_in_the_middle_without_overlapping() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = vec![
        wall(&mut world, plan, (-10.0, 0.0), (10.0, 0.0)),
        wall(&mut world, plan, (0.0, -10.0), (0.0, 10.0)),
    ];
    make(&mut world);
    // 20 + 20 less the 1 x 1 they share, 11 tall.
    let made = parts(&world, &walls);
    assert!((volume(&made) - 429.0).abs() < 0.5, "{}", volume(&made));
}

#[test]
fn a_window_cuts_its_hole_and_fills_it_with_a_frame_and_glass() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let window = opening(&mut world, plan, walls[0], "Window");
    make(&mut world);
    // 4 wide, 4 tall, through a wall 1 thick.
    let made = parts(&world, &walls);
    assert!((volume(&made) - 864.0).abs() < 0.5, "{}", volume(&made));
    let frame = parts(&world, &[window]);
    assert!(frame.iter().any(|(name, ..)| name == "Glass"));
    assert_eq!(frame.iter().filter(|(name, ..)| name == "Frame").count(), 4);
    // The glass sits in the hole: 8 along the first wall, 3 + 2 up.
    let glass = frame.iter().find(|(name, ..)| name == "Glass").unwrap();
    assert!(
        glass.1.distance(Vec3::new(8.0, 5.0, 0.0)) < 1e-3,
        "{}",
        glass.1
    );
}

#[test]
fn a_door_reaches_the_floor_and_a_plain_opening_makes_no_frame() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [("Sill", 0.0), ("Height", 7.0), ("Offset", 10.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    let hole = opening(&mut world, plan, walls[2], "Opening");
    make(&mut world);
    // The door's 4 x 7 and the opening's 4 x 4 go through walls 1 thick.
    let made = parts(&world, &walls);
    assert!(
        (volume(&made) - (880.0 - 28.0 - 16.0)).abs() < 0.5,
        "{}",
        volume(&made)
    );
    assert!(parts(&world, &[hole]).is_empty());
    let frame = parts(&world, &[door]);
    let count = |name: &str| frame.iter().filter(|(n, ..)| n == name).count();
    assert_eq!(count("Frame"), 3, "{frame:?}");
    assert_eq!(count("Leaf"), 7, "{frame:?}");
}

#[test]
fn a_room_no_walls_close_round_makes_nothing() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    wall(&mut world, plan, (0.0, 0.0), (20.0, 0.0));
    wall(&mut world, plan, (20.0, 0.0), (20.0, 20.0));
    let open = room(&mut world, plan, (10.0, 10.0));
    let outside = room(&mut world, plan, (50.0, 50.0));
    make(&mut world);
    assert!(parts(&world, &[open, outside]).is_empty());
}

#[test]
fn an_l_shaped_room_gets_a_floor_of_its_own_shape_and_a_ceiling() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let corners = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 10.0),
        (10.0, 10.0),
        (10.0, 20.0),
        (0.0, 20.0),
    ];
    for i in 0..corners.len() {
        wall(
            &mut world,
            plan,
            corners[i],
            corners[(i + 1) % corners.len()],
        );
    }
    let l = room(&mut world, plan, (5.0, 15.0));
    world.set_property(l, "Ceiling", Value::Bool(true)).unwrap();
    make(&mut world);
    let made = parts(&world, &[l]);
    let floors: Vec<_> = made
        .iter()
        .filter(|(n, ..)| n == "Floor")
        .cloned()
        .collect();
    let ceilings: Vec<_> = made
        .iter()
        .filter(|(n, ..)| n == "Ceiling")
        .cloned()
        .collect();
    // Wedge pairs 1 thick over its 300 square units, less the half wall
    // round it (19 x 9 and 9 x 10).
    assert!((volume(&floors) - 261.0).abs() < 0.5, "{}", volume(&floors));
    // The ceiling stops at the walls' faces, under their tops.
    assert!(volume(&ceilings) < 300.0 && volume(&ceilings) > 250.0);
    for (_, center, ..) in &ceilings {
        assert!((center.y - 9.5).abs() < 1e-3, "{center}");
    }
}

#[test]
fn the_plan_stands_where_its_position_and_turn_put_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    world
        .set_property(
            plan,
            "Position",
            Value::Vector3(Vector3::new(100.0, 5.0, 0.0)),
        )
        .unwrap();
    world
        .set_property(
            plan,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    let only = wall(&mut world, plan, (0.0, 0.0), (10.0, 0.0));
    make(&mut world);
    let made = parts(&world, &[only]);
    assert_eq!(made.len(), 1);
    // Turned a quarter round Y: +X on the plan is -Z in the world.
    assert!(
        made[0].1.distance(Vec3::new(100.0, 9.5, -5.0)) < 1e-3,
        "{}",
        made[0].1
    );
}

#[test]
fn walls_are_made_again_when_a_corner_moves_and_kept_when_nothing_changed() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets());
    let first = parts(&world, &walls);
    let ids: Vec<InstanceId> = world.get(walls[1]).unwrap().children().to_vec();
    generators.update(&mut world, &assets());
    assert_eq!(world.get(walls[1]).unwrap().children(), &ids[..]);
    // Moving the corner the first two walls share remakes the third's
    // mitre too: the whole plan is one input.
    world
        .set_property(walls[0], "End", Value::Vector2(Vector2::new(30.0, 0.0)))
        .unwrap();
    world
        .set_property(walls[1], "Start", Value::Vector2(Vector2::new(30.0, 0.0)))
        .unwrap();
    generators.update(&mut world, &assets());
    assert_ne!(parts(&world, &walls), first);
    assert_ne!(world.get(walls[3]).unwrap().children(), &[][..]);
}

/// How many of `parts` hold `point` (a wedge holds the half under its
/// slope, from its top back edge to its bottom front edge).
fn holding(world: &World, ids: &[InstanceId], point: Vec3) -> usize {
    ids.iter()
        .flat_map(|&id| world.get(id).unwrap().children().to_vec())
        .filter(|&id| {
            let part = world.get(id).unwrap();
            let vector = |name| v3(part.property(name).unwrap().as_vector3().unwrap());
            let rotation = crate::rotation_from_orientation(vector("Orientation"));
            let size = vector("Size");
            let local = rotation.inverse() * (point - vector("Position")) / (size / 2.0);
            let wedge = matches!(
                part.property("Shape"),
                Some(Value::PartType(axcenity_core::PartType::Wedge))
            );
            local.abs().max_element() < 1.0 && (!wedge || local.y < local.z)
        })
        .count()
}

/// A wall as its two end points.
type Line = ((f32, f32), (f32, f32));

#[test]
fn no_point_of_a_wall_is_inside_two_parts() {
    let plans: Vec<Vec<Line>> = vec![
        // A T, a cross, and corners at awkward angles.
        vec![((0.0, 0.0), (20.0, 0.0)), ((10.0, 0.0), (10.0, 12.0))],
        vec![((-10.0, 0.0), (10.0, 0.0)), ((-7.0, -7.0), (7.0, 7.0))],
        vec![
            ((0.0, 0.0), (12.0, 0.0)),
            ((0.0, 0.0), (6.0, 9.0)),
            ((0.0, 0.0), (-8.0, 3.0)),
        ],
        vec![((10.0, 0.0), (0.0, 0.0)), ((0.0, 0.0), (8.66, 5.0))],
    ];
    for walls in plans {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        let ids: Vec<InstanceId> = walls
            .iter()
            .map(|&(a, b)| wall(&mut world, plan, a, b))
            .collect();
        make(&mut world);
        for i in 0..120 {
            for j in 0..120 {
                let point = Vec3::new(-12.0137 + i as f32 * 0.2, 5.0, -12.0071 + j as f32 * 0.2);
                let count = holding(&world, &ids, point);
                assert!(count <= 1, "{walls:?}: {point} is in {count} parts");
            }
        }
    }
}

/// A Vector3 property of `part`.
pub(crate) fn v3_of(part: &axcenity_core::Instance, name: &str) -> Vec3 {
    v3(part.property(name).unwrap().as_vector3().unwrap())
}

#[test]
fn a_wall_with_a_rise_slopes_its_top_and_keeps_its_openings_under_it() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    // The first wall's top climbs 4 from its Start (x 0) to its End (x 20).
    world
        .set_property(walls[0], "Rise", Value::Number(4.0))
        .unwrap();
    let window = opening(&mut world, plan, walls[0], "Window");
    for (name, value) in [("Sill", 8.0), ("Height", 5.0), ("Offset", 3.0)] {
        world
            .set_property(window, name, Value::Number(value))
            .unwrap();
    }
    make(&mut world);
    let made = parts(&world, &[walls[0]]);
    let wedges: Vec<_> = made.iter().filter(|(_, _, _, wedge)| *wedge).collect();
    assert!(!wedges.is_empty(), "{made:?}");
    // Its top: 10 at the Start, 14 at the End.
    let top = made
        .iter()
        .map(|(_, at, size, _)| at.y + size.y / 2.0)
        .fold(f32::MIN, f32::max);
    assert!((top - 14.0).abs() < 0.05, "{top}");
    // The window 3 along (the top there just over 10.5) is cut short to
    // stay under it.
    let read = crate::floor_plan::Plan::of(&world, plan).unwrap();
    let hole = read.hole(&read.openings[0]).unwrap();
    assert!(
        hole.top <= read.walls[0].top_at(hole.from) + 1e-3,
        "{hole:?}"
    );
    assert!(hole.top < 13.0, "{hole:?}");
}

/// Swept `name` rails' paths in `blocks` (in the world), the pieces a rail
/// is cut into where it turns (`sweeps::straight_pieces`) joined back
/// into the runs they were cut from where one ends at the next's start.
pub(crate) fn rail_runs(blocks: &[crate::building::Block], name: &str) -> Vec<Vec<Vec3>> {
    let mut runs: Vec<Vec<Vec3>> = blocks
        .iter()
        .filter(|b| b.name == name)
        .filter_map(|b| match &b.look {
            crate::building::Look::Swept(swept) => {
                Some(swept.path.iter().map(|&p| b.center + p).collect())
            }
            _ => None,
        })
        .collect();
    let meets = |a: &Vec<Vec3>, b: &Vec<Vec3>| {
        a.last()
            .zip(b.first())
            .is_some_and(|(p, q)| p.distance(*q) < 1e-3)
            && a != b
    };
    while let Some((i, j)) = (0..runs.len())
        .flat_map(|i| (0..runs.len()).map(move |j| (i, j)))
        .find(|&(i, j)| i != j && meets(&runs[i], &runs[j]))
    {
        let next = runs.remove(j);
        let i = if j < i { i - 1 } else { i };
        runs[i].extend(next.into_iter().skip(1));
    }
    runs
}
