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

/// A street through `points` (X, Z) on a wide floor, and the Fern Line
/// calling at Mill Lane and Quarry Road by `stops` (X, Z), each with its
/// other side across the street.
fn street_and_line(world: &mut World, points: &[(f32, f32)], stops: [(f64, f64); 2]) -> InstanceId {
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    set(world, floor, "Anchored", Value::Bool(true));
    set(
        world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(1700.0, 1.0, 1700.0)),
    );
    set(
        world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(750.0, -0.5, 0.0)),
    );
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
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
    for ((x, z), name) in stops.into_iter().zip(["Mill Lane", "Quarry Road"]) {
        let at = axcenity_procedural::transit::kerb_spots(
            world,
            axcenity_render::glam::DVec3::new(x, 0.0, z),
        );
        let (here, there) = at.expect("by the street");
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
    ride_bus(
        &[(0.0, 0.0), (1500.0, 0.0)],
        [(200.0, 30.0), (600.0, 30.0)],
        false,
    );
}

/// The walk's finding: a rider left in the road soon after the bus pulled
/// away. The bus runs by the clock, so after a slow frame it's further on
/// than a part that was put somewhere; and it turns at a corner.
#[test]
fn a_player_standing_in_a_bus_stays_aboard_round_a_corner_through_slow_frames() {
    ride_bus(
        &[(0.0, 0.0), (450.0, 0.0), (450.0, 700.0)],
        [(150.0, 30.0), (480.0, 450.0)],
        true,
    );
}

/// Seconds the clock jumps on a late frame, and seconds between them.
const LATE: f64 = 2.5;
const LATE_EVERY: f64 = 7.0;

/// A player standing in Bus 1's aisle at its first stop rides it to the
/// next on a street through `points` with its stops by `stops`, with a
/// late frame as it pulls away and every few seconds after when `late`:
/// it stays on its floor where it stood, and the bus has gone on.
/// A street and its line made, and the line's first bus with what's
/// known of its round.
struct Line {
    world: World,
    assets: Assets,
    generators: Generators,
    bus: InstanceId,
    body: InstanceId,
    /// When its round begins, and when it arrives at and leaves each stop
    /// (seconds into the round).
    t0: f64,
    calls: Vec<(usize, usize, f64, f64)>,
}

fn line_through(points: &[(f32, f32)], stops: [(f64, f64); 2]) -> Line {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = street_and_line(&mut world, points, stops);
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
    let calls = table.stop_times().collect();
    Line {
        world,
        assets,
        generators,
        bus,
        body,
        t0,
        calls,
    }
}

/// Which way `bus` faces across the ground (X, Z).
fn heading(world: &World, bus: InstanceId) -> axcenity_render::glam::Vec2 {
    let (m, f) = (
        position(world, world.find_first_child(bus, "Body").unwrap()),
        position(world, world.find_first_child(bus, "HeadsignFront").unwrap()),
    );
    axcenity_render::glam::Vec2::new(f.x - m.x, f.z - m.z).normalize()
}

fn ride_bus(points: &[(f32, f32)], stops: [(f64, f64); 2], late: bool) {
    let Line {
        mut world,
        assets,
        mut generators,
        bus,
        body,
        t0,
        calls,
    } = line_through(points, stops);
    let (_, _, arrive, leave) = calls[0];
    let next = calls[1];
    let mut t = t0 + arrive + 2.0;
    generators.run_transit(&mut world, t, true);
    generators.run_transit(&mut world, t + FRAME as f64, true);
    t += FRAME as f64;
    // In the aisle a metre and a half ahead of the middle (on the low
    // floor between the doors: the front headsign is on the bus's middle
    // line), its feet a little above the floor 0.35 m up.
    let middle = position(&world, body);
    let ahead = heading(&world, bus);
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
    let mut frame = |world: &mut World, t: &mut f64, late: f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME) + late;
        generators.run_transit(world, *t, true);
    };
    while t < t0 + arrive + 4.0 {
        frame(&mut world, &mut t, 0.0);
    }
    // Where it stands in the bus's own frame (along its way, across, up).
    let heading = |world: &World| heading(world, bus);
    let in_bus = |world: &World| {
        let (r, b) = (position(world, rider), position(world, body));
        let way = heading(world);
        let (dx, dz) = (r.x - b.x, r.z - b.z);
        (dx * way.x + dz * way.y, dx * way.y - dz * way.x, r.y - b.y)
    };
    let standing = in_bus(&world);
    eprintln!(
        "settled at {:?} in the bus ({:?})",
        standing,
        position(&world, rider)
    );
    let mut furthest: f32 = 0.0;
    let (from, first_way) = (position(&world, body), heading(&world));
    let mut turned: f32 = 0.0;
    let mut late_at = t0 + leave + 0.2;
    while t < t0 + next.2 + 3.0 {
        let jump = if late && t >= late_at {
            late_at = t + LATE_EVERY;
            LATE
        } else {
            0.0
        };
        frame(&mut world, &mut t, jump);
        // After a late frame it goes with the bus at the start of the
        // next step.
        if jump > 0.0 {
            continue;
        }
        let (x, z, y) = in_bus(&world);
        furthest = furthest.max((x - standing.0).abs().max((z - standing.1).abs()));
        assert!(
            (y - standing.2).abs() < 0.5 && furthest < 1.5,
            "{:.1} s: the rider is at {:?} in the bus, not {standing:?} (at {:?}, the bus at {:?})",
            t - t0,
            (x, z, y),
            position(&world, rider),
            position(&world, body)
        );
        turned = turned.max(heading(&world).angle_to(first_way).abs().to_degrees());
    }
    let b = position(&world, body);
    let went = (b.x - from.x).hypot(b.z - from.z);
    assert!(went > 250.0, "the bus went {went}");
    if points.len() > 2 {
        assert!(turned > 45.0, "the bus turned only {turned}°");
    }
}

/// Where `bus`'s front is on the ground, its front headsign (on its
/// middle line) brought down.
fn front_of(world: &World, bus: InstanceId) -> Vector3 {
    let at = position(world, world.find_first_child(bus, "HeadsignFront").unwrap());
    Vector3::new(at.x, 0.0, at.z)
}

/// The walk's finding: a player standing in the road beside a bus at its
/// stop, its doors shut, was pushed 28 m along as it pulled away. Neither
/// side's passer-by moves with it.
#[test]
fn a_bus_pulling_away_drags_nobody_standing_beside_it() {
    for side in [1.0, -1.0] {
        let Line {
            mut world,
            assets,
            mut generators,
            bus,
            body,
            t0,
            calls,
        } = line_through(&[(0.0, 0.0), (1500.0, 0.0)], [(200.0, 30.0), (600.0, 30.0)]);
        let (_, _, _, leave) = calls[0];
        // Its doors shut, a second and a half before it leaves.
        let mut t = t0 + leave - 1.5;
        generators.run_transit(&mut world, t, true);
        t += f64::from(FRAME);
        generators.run_transit(&mut world, t, true);
        // In the road a hand's breadth out from its side by the front
        // doorway, a metre behind its front, feet on the road.
        let (front, way) = (front_of(&world, bus), heading(&world, bus));
        let right = axcenity_render::glam::Vec2::new(-way.y, way.x);
        let (back, out) = (-1.0 / 0.35, side * (1.29 + 0.1) / 0.35 + side * 0.8);
        let at = Vector3::new(
            front.x + way.x * back + right.x * out,
            2.3 + 0.05,
            front.z + way.y * back + right.y * out,
        );
        let person = character(&mut world, at);
        let mut characters = Controllers::default();
        let from = position(&world, body);
        let mut furthest: f32 = 0.0;
        while t < t0 + leave + 15.0 {
            characters.step(&mut world, &assets, MoveInput::default(), FRAME);
            t += f64::from(FRAME);
            generators.run_transit(&mut world, t, true);
            let p = position(&world, person);
            furthest = furthest.max((p.x - at.x).hypot(p.z - at.z));
        }
        let to = position(&world, body);
        let went = (to.x - from.x).hypot(to.z - from.z);
        assert!(went > 40.0, "the bus went only {went}");
        assert!(
            furthest < 1.0,
            "side {side}: the person beside it went {furthest} with the bus"
        );
    }
}

/// A line bus brakes for a person standing in the road ahead of it and
/// waits, never touching them, and goes on once they've stepped away.
#[test]
fn a_bus_stops_for_a_person_in_the_road_ahead_and_goes_on_when_they_move() {
    let Line {
        mut world,
        assets,
        mut generators,
        bus,
        body,
        t0,
        calls,
    } = line_through(&[(0.0, 0.0), (1500.0, 0.0)], [(200.0, 30.0), (600.0, 30.0)]);
    let (_, _, _, leave) = calls[0];
    let next = calls[1];
    let mut t = t0 + leave - 1.0;
    generators.run_transit(&mut world, t, true);
    t += f64::from(FRAME);
    generators.run_transit(&mut world, t, true);
    // Twenty-five metres ahead of its front, in its way.
    let (front, way) = (front_of(&world, bus), heading(&world, bus));
    let ahead = 25.0 / 0.35;
    let at = Vector3::new(front.x + way.x * ahead, 2.3 + 0.05, front.z + way.y * ahead);
    let person = character(&mut world, at);
    let mut characters = Controllers::default();
    let mut step = |world: &mut World, t: &mut f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME);
        generators.run_transit(world, *t, true);
    };
    // How far ahead of its front they stand, along its way.
    let gap = |world: &World| {
        let (f, p) = (front_of(world, bus), position(world, person));
        (p.x - f.x) * way.x + (p.z - f.z) * way.y
    };
    let from = position(&world, body);
    let mut closest = f32::MAX;
    while t < t0 + leave + 30.0 {
        step(&mut world, &mut t);
        closest = closest.min(gap(&world));
        let p = position(&world, person);
        assert!(
            (p.x - at.x).hypot(p.z - at.z) < 0.5,
            "{:.1} s: the person was pushed to {p:?} from {at:?}",
            t - t0
        );
    }
    let waiting = position(&world, body);
    let pulled = (waiting.x - from.x).hypot(waiting.z - from.z);
    assert!(pulled > 2.0, "it never pulled away ({pulled})");
    assert!(
        (0.5 / 0.35..6.0 / 0.35).contains(&closest),
        "it stopped {} m short of them",
        closest * 0.35
    );
    // They step out of the road: it goes on to its next stop.
    set(
        &mut world,
        person,
        "Position",
        Value::Vector3(Vector3::new(at.x, 2.3 + 0.05, at.z - 40.0)),
    );
    while t < t0 + leave + 30.0 + (next.2 - leave) + 5.0 {
        step(&mut world, &mut t);
    }
    let gone = position(&world, body);
    let went = (gone.x - waiting.x).hypot(gone.z - waiting.z);
    assert!(went > 200.0, "it went on only {went} after they moved");
}
