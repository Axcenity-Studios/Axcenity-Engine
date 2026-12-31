//! A player riding a bus of a bus line (transit lines L4): standing in
//! the aisle at a stop, the bus pulls away, drives to the next stop and
//! stops there, and the character is carried with it on its floor, in the
//! player's frame order (characters, then the line's buses on the shared
//! clock).

use axcenity_core::{EnumItem, InstanceId, Value, Vector3};
use axcenity_procedural::{Generators, PathPreset};

use super::*;

const FRAME: f32 = 1.0 / 60.0;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

/// A street along X from 0 to 1500 on a wide floor, and the Fern Line
/// calling at Mill Lane (x 200) and Quarry Road (x 600), each with its
/// other side across the street.
fn street_and_line(world: &mut World) -> InstanceId {
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    set(world, floor, "Anchored", Value::Bool(true));
    set(
        world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(1700.0, 1.0, 300.0)),
    );
    set(
        world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(750.0, -0.5, 0.0)),
    );
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [0.0, 1500.0] {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 0.0)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::Street.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(world, line, "LineName", Value::String("Fern Line".into()));
    let bus = EnumItem {
        enum_name: "TransitMode".into(),
        item: "Bus".into(),
    };
    set(world, line, "Mode", Value::EnumItem(bus));
    set(world, line, "Every", Value::Number(30.0));
    set(world, line, "StopTime", Value::Number(20.0));
    set(world, line, "Speed", Value::Number(40.0));
    for (x, name) in [(200.0, "Mill Lane"), (600.0, "Quarry Road")] {
        let at = axcenity_procedural::transit::kerb_spots(
            world,
            axcenity_render::glam::DVec3::new(x, 0.0, 30.0),
        );
        let (here, there) = at.expect("by the street");
        let there = there.expect("room across the road");
        let v = |p: axcenity_render::glam::DVec3| {
            Value::Vector3(Vector3::new(p.x as f32, p.y as f32, p.z as f32))
        };
        let stop = world.create(ClassName::TransitStop).unwrap();
        let other = world.create(ClassName::TransitStop).unwrap();
        set(world, stop, "Position", v(here));
        set(world, stop, "StopName", Value::String(name.into()));
        set(world, stop, "Across", Value::Instance(Some(other)));
        set(world, other, "Position", v(there));
        set(world, other, "Across", Value::Instance(Some(stop)));
        world.set_parent(stop, Some(line)).unwrap();
        world.set_parent(other, Some(line)).unwrap();
    }
    line
}

/// A character standing where it's put: a Model with a 2×2×2 body and a
/// third-person controller.
fn character(world: &mut World, at: Vector3) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Character").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = world.create(ClassName::Part).unwrap();
    world.set_name(body, "Body").unwrap();
    world.set_parent(body, Some(model)).unwrap();
    set(
        world,
        body,
        "Size",
        Value::Vector3(Vector3::new(1.6, 4.6, 1.6)),
    );
    set(world, body, "Position", Value::Vector3(at));
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

#[test]
fn a_player_standing_in_a_bus_rides_it_from_one_stop_to_the_next() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = street_and_line(&mut world);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let found = axcenity_procedural::transit::line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let settings = axcenity_procedural::transit::LineSettings::of(&world, line).unwrap();
    let route = found.route.unwrap();
    let table =
        axcenity_procedural::transit::timetable::LineTimetable::new(&route, &settings).unwrap();
    let bus = axcenity_core::spline::made_children(&world, line)
        .into_iter()
        .find(|&id| world.get(id).unwrap().name() == "Bus 1")
        .expect("a bus");
    let body = world.find_first_child(bus, "Body").unwrap();
    // Bus 1 at Mill Lane, its doors open: the clock's round begins there.
    let start: f64 = 1_798_000_000.0;
    let t0 = start - f64::rem_euclid(start, table.period);
    let calls: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    let (_, _, arrive, _) = calls[0];
    let next = calls[1];
    let mut t = t0 + arrive + 2.0;
    generators.run_transit(&mut world, t, true);
    generators.run_transit(&mut world, t + FRAME as f64, true);
    t += FRAME as f64;
    // In the aisle a metre and a half ahead of the middle (on the low
    // floor between the doors: the front headsign is on the bus's middle
    // line), its feet a little above the floor 0.35 m up.
    let middle = position(&world, body);
    let front = position(
        &world,
        world.find_first_child(bus, "HeadsignFront").unwrap(),
    );
    let ahead =
        axcenity_render::glam::Vec2::new(front.x - middle.x, front.z - middle.z).normalize();
    let aisle = 1.5 / 0.35;
    let rider = character(
        &mut world,
        Vector3::new(
            middle.x + ahead.x * aisle,
            1.0 + 2.3 + 0.2,
            middle.z + ahead.y * aisle,
        ),
    );
    let mut characters = Controllers::default();
    let mut frame = |world: &mut World, t: &mut f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME);
        generators.run_transit(world, *t, true);
    };
    while t < t0 + arrive + 4.0 {
        frame(&mut world, &mut t);
    }
    let offset = |world: &World| {
        let (r, b) = (position(world, rider), position(world, body));
        (r.x - b.x, r.y - b.y, r.z - b.z)
    };
    let standing = offset(&world);
    eprintln!(
        "settled at {:?} from the body ({:?})",
        standing,
        position(&world, rider)
    );
    let mut furthest: f32 = 0.0;
    let from = position(&world, body).x;
    while t < t0 + next.2 + 3.0 {
        frame(&mut world, &mut t);
        let (x, y, z) = offset(&world);
        furthest = furthest.max((x - standing.0).abs().max((z - standing.2).abs()));
        assert!(
            (y - standing.1).abs() < 0.5,
            "{:.1} s: fell from its floor: {y} vs {}",
            t - t0,
            standing.1
        );
    }
    let went = position(&world, body).x - from;
    assert!(went > 300.0, "the bus went {went}");
    assert!(furthest < 1.5, "slid {furthest} along the bus");
}
