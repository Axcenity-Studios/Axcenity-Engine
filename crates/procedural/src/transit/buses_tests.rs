//! A bus line's buses: City Buses made by the line, driven along the road
//! in its kerb lane by the timetable, kneeling and opening their doors at
//! each stop, saying the stops inside and where they go outside, their
//! headsigns showing the line and where each run goes.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::{DOORS_CLOSE_BEFORE, DOORS_OPEN_AFTER, KNEEL_UP_BEFORE};
use crate::Generators;
use crate::paths::PathPreset;
use crate::transit::timetable::LineTimetable;
use crate::transit::{LineSettings, line_route};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A town street along X from 0 to 1000 units.
fn street(world: &mut World) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [0.0, 1000.0] {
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
    for (key, value) in PathPreset::Street.properties() {
        set(world, path, key, value);
    }
}

/// The Fern Line, a bus line calling at Mill Lane (x 150) and Quarry
/// Road (x 850).
fn bus_line(world: &mut World) -> InstanceId {
    street(world);
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(
        world,
        line,
        "LineName",
        Value::String("Fern Line".to_owned()),
    );
    set(world, line, "Badge", Value::String("12".to_owned()));
    let bus = EnumItem {
        enum_name: "TransitMode".to_owned(),
        item: "Bus".to_owned(),
    };
    set(world, line, "Mode", Value::EnumItem(bus));
    set(world, line, "Every", Value::Number(3.0));
    set(world, line, "Speed", Value::Number(40.0));
    for (x, name) in [(150.0, "Mill Lane"), (850.0, "Quarry Road")] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 25.0)),
        );
        set(world, stop, "StopName", Value::String(name.to_owned()));
    }
    line
}

fn buses(world: &World, line: InstanceId) -> Vec<InstanceId> {
    axcenity_core::spline::made_children(world, line)
        .into_iter()
        .filter(|&id| world.get(id).unwrap().name().starts_with("Bus "))
        .collect()
}

fn table(world: &World, line: InstanceId) -> LineTimetable {
    let route = line_route(world, line)
        .route
        .expect("a route along the street");
    LineTimetable::new(&route, &LineSettings::of(world, line).unwrap()).unwrap()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn attribute(world: &World, id: InstanceId, name: &str) -> Value {
    world.get(id).unwrap().attribute(name).cloned().unwrap()
}

fn mesh(world: &World, id: InstanceId) -> String {
    match world.get(id).unwrap().property("MeshId") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

#[test]
fn a_bus_line_makes_city_buses_posed_by_the_line_with_its_headsigns() {
    let mut world = World::new();
    let line = bus_line(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let route = line_route(&world, line);
    assert!(route.problems.is_empty(), "{:?}", route.problems);
    let made = buses(&world, line);
    assert_eq!(made.len(), table(&world, line).trains);
    for &bus in &made {
        assert_eq!(world.get(bus).unwrap().class(), ClassName::Model);
        assert_eq!(
            attribute(&world, bus, "PosedBy"),
            Value::String("Fern Line".into())
        );
        assert_eq!(
            attribute(&world, bus, "DoorsOpen"),
            Value::String("None".into())
        );
        // A rider is offered a seat, never the wheel: the line drives it.
        let prompts: Vec<String> = world
            .all_below(bus, |class| class == ClassName::ProximityPrompt)
            .into_iter()
            .map(|p| world.get(p).unwrap().name().to_owned())
            .collect();
        assert!(!prompts.iter().any(|p| p == "DrivePrompt"), "{prompts:?}");
        assert!(prompts.iter().any(|p| p == "SitPrompt"), "{prompts:?}");
        let body = world.find_first_child(bus, "Body").expect("a City Bus");
        assert_eq!(
            world.get(body).unwrap().property("Anchored"),
            Some(&Value::Bool(true))
        );
        for sign in ["HeadsignFront", "HeadsignSide", "HeadsignRear"] {
            let part = world.find_first_child(bus, sign).unwrap();
            assert!(
                mesh(&world, part).starts_with(":runtime/transitheadsign"),
                "{sign}"
            );
        }
        assert!(world.find_first_child(body, "BusSpeaker").is_some());
        // Every part's model loads, kept only in memory: none needs a
        // file beside it, as the cabin's maps would.
        for part in world.all_below(bus, |c| c == ClassName::MeshPart) {
            let id = mesh(&world, part);
            assert_eq!(
                assets.request_model(&id).wait(),
                axcenity_assets::LoadStatus::Ready,
                "{id}"
            );
        }
    }
    // Made again, as many.
    generators.update(&mut world, &assets);
    set(&mut world, line, "Every", Value::Number(4.0));
    generators.update(&mut world, &assets);
    assert_eq!(buses(&world, line).len(), table(&world, line).trains);
}

#[test]
fn a_bus_drives_the_kerb_lane_kneels_and_opens_its_doors_at_each_stop() {
    let mut world = World::new();
    let line = bus_line(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let table = table(&world, line);
    let bus = buses(&world, line)[0];
    let body = world.find_first_child(bus, "Body").unwrap();
    let front = world.find_first_child(bus, "HeadsignFront").unwrap();
    let wheel = world.find_first_child(bus, "FrontRightWheel").unwrap();
    let leaves = world.all_below(bus, |class| class == ClassName::Mechanism);
    assert_eq!(leaves.len(), 4, "four door leaves, each with its Mechanism");
    let start: f64 = 1_798_000_000.0;
    // Phase 0 is bus 1 at its first stop: it stands there its wait.
    let calls: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    // A stop it waits at, after it has set off (the far end).
    let &(_, _, arrive, leave) = calls
        .iter()
        .find(|c| c.2 > 5.0 && c.3 > c.2 + 10.0)
        .expect("it waits at the far end");
    let t0 = start - f64::rem_euclid(start, table.period);
    let mut seen_kneel = None;
    let mut seen_open = None;
    let mut seen_shut = None;
    let mut seen_up = None;
    let mut signs = std::collections::BTreeSet::new();
    let (mut least_z, mut most_z) = (f32::MAX, f32::MIN);
    // The body and a wheel as it stops and once it's knelt.
    let mut stopped = None;
    let mut knelt = None;
    let mut leaves_open = None;
    let mut least_shown: f64 = 1.0;
    let mut t = t0;
    while t < t0 + table.period {
        generators.run_transit(&mut world, t, true);
        let phase = t - t0;
        let kneel = attribute(&world, bus, "Kneel") == Value::Bool(true);
        let open = attribute(&world, bus, "DoorsOpen") == Value::String("Both".into());
        if phase >= arrive && phase < leave + 1.0 {
            if kneel && seen_kneel.is_none() {
                seen_kneel = Some(phase);
            }
            if open && seen_open.is_none() {
                seen_open = Some(phase);
            }
            if seen_open.is_some() && !open && seen_shut.is_none() {
                seen_shut = Some(phase);
            }
            if seen_kneel.is_some() && !kneel && seen_up.is_none() {
                seen_up = Some(phase);
            }
        }
        let shown = match world.get(body).unwrap().property("Transparency") {
            Some(Value::Number(t)) => 1.0 - t,
            _ => 1.0,
        };
        least_shown = least_shown.min(shown);
        if phase >= arrive && phase < leave {
            assert!(shown > 0.99, "seen at its stop: {shown}");
        }
        let at = position(&world, body);
        let here = (at.y, position(&world, wheel).y);
        if phase >= arrive && stopped.is_none() {
            stopped = Some(here);
        }
        if phase >= arrive + 3.0 && knelt.is_none() {
            knelt = Some(here);
            leaves_open = Some(leaves.iter().all(|&leaf| {
                world.get(leaf).unwrap().property("IsOpen") == Some(&Value::Bool(true))
            }));
        }
        least_z = least_z.min(at.z);
        most_z = most_z.max(at.z);
        signs.insert(mesh(&world, front));
        t += 0.1;
    }
    let near = |seen: Option<f64>, want: f64| seen.is_some_and(|s| (s - want).abs() < 0.25);
    assert!(
        near(seen_kneel, arrive),
        "kneels on stopping: {seen_kneel:?} vs {arrive}"
    );
    assert!(near(seen_open, arrive + DOORS_OPEN_AFTER), "{seen_open:?}");
    assert!(near(seen_shut, leave - DOORS_CLOSE_BEFORE), "{seen_shut:?}");
    assert!(near(seen_up, leave - KNEEL_UP_BEFORE), "{seen_up:?}");
    // Knelt, the body is lower toward the kerb; the wheels stay down.
    let ((body_up, wheel_up), (body_down, wheel_down)) = (stopped.unwrap(), knelt.unwrap());
    let dropped = (body_up - body_down) / crate::street_kit::m(1.0) as f32;
    assert!(
        dropped > 0.01 && dropped < 0.09,
        "the body drops {dropped} m"
    );
    assert!((wheel_up - wheel_down).abs() < 1e-4, "the wheels stay");
    assert_eq!(
        leaves_open,
        Some(true),
        "its door leaves open with DoorsOpen"
    );
    // On this dead-end street it turns round at each end out of sight.
    assert!(least_shown < 0.01, "{least_shown}");
    // Out on one side of the street, back on the other, never its middle.
    assert!(least_z < -1.0 && most_z > 1.0, "{least_z}..{most_z}");
    assert_eq!(signs.len(), 2, "each way shows where it goes: {signs:?}");
    let said = generators.buses.said();
    assert!(
        said.iter().any(|s| s.starts_with("Next stop: ")
            || s == "Fern Line to Quarry Road."
            || s == "Fern Line to Mill Lane."),
        "{said:?}"
    );
    let words = crate::transit::announce::all_words(&world);
    for expected in [
        "Fern Line to Quarry Road.",
        "Fern Line to Mill Lane.",
        "This is the Fern Line to Quarry Road.",
        "Next stop: Quarry Road, the last stop.",
        "Doors closing.",
    ] {
        assert!(
            words.iter().any(|w| w == expected),
            "{expected:?} in {words:?}"
        );
    }
    assert!(
        !words.iter().any(|w| w.contains("Doors open on")),
        "a bus's doors are always at the kerb"
    );
}

#[test]
fn each_stop_has_its_other_side_across_the_road_and_buses_call_at_one_each_way() {
    let mut world = World::new();
    let line = bus_line(&mut world);
    // Each stop's other side, where the editor puts it.
    let stops = crate::transit::stops_of(&world, line);
    for &stop in &stops {
        let at = position(&world, stop);
        let at = glam::DVec3::new(at.x.into(), at.y.into(), at.z.into());
        let (here, there) = crate::transit::kerb_spots(&world, at).expect("by the street");
        let there = there.expect("room across the road");
        assert!(here.z > 0.0 && there.z < 0.0, "across: {here} {there}");
        assert!(
            (there.x - here.x - 20.0 / 0.35).abs() < 1.0,
            "further along"
        );
        let other = world.create(ClassName::TransitStop).unwrap();
        let v = |p: glam::DVec3| Value::Vector3(Vector3::new(p.x as f32, p.y as f32, p.z as f32));
        set(&mut world, other, "Position", v(there));
        set(&mut world, other, "Across", Value::Instance(Some(stop)));
        set(&mut world, stop, "Across", Value::Instance(Some(other)));
        set(&mut world, stop, "Position", v(here));
        world.set_parent(other, Some(line)).unwrap();
    }
    let ids = crate::transit::stops_of(&world, line);
    assert_eq!(
        crate::transit::bus_calls(&world, &ids),
        [vec![0, 2], vec![1, 3]],
        "two calls, each a stop and its other side"
    );
    let found = line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    // The other sides take their stop's name.
    let names: Vec<&str> = found.stops.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        ["Mill Lane", "Quarry Road", "Mill Lane", "Quarry Road"]
    );
    let route = found.route.unwrap();
    let called = |leg: usize| {
        route.legs[leg]
            .stops
            .iter()
            .map(|s| s.stop)
            .collect::<Vec<_>>()
    };
    assert_eq!(called(0), [0, 1], "out along +X at the +Z kerb");
    assert_eq!(called(1), [3, 2], "back at the -Z kerb");
}

/// A town street from `a` to `b` (x, z), named `name` if any.
fn named_street(world: &mut World, a: (f32, f32), b: (f32, f32), name: &str) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for (x, z) in [a, b] {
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
    for (key, value) in PathPreset::Street.properties() {
        set(world, path, key, value);
    }
    set(world, path, "StreetName", Value::String(name.to_owned()));
}

#[test]
fn a_loop_round_a_block_shows_circle_via_its_street_and_says_the_next_stop() {
    let mut world = World::new();
    named_street(&mut world, (-150.0, 0.0), (750.0, 0.0), "");
    named_street(&mut world, (600.0, -150.0), (600.0, 750.0), "Market Street");
    named_street(&mut world, (-150.0, 600.0), (750.0, 600.0), "");
    named_street(&mut world, (0.0, -150.0), (0.0, 750.0), "");
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(
        &mut world,
        line,
        "LineName",
        Value::String("Route 40".to_owned()),
    );
    set(&mut world, line, "Badge", Value::String("40".to_owned()));
    let enum_item = |enum_name: &str, item: &str| {
        Value::EnumItem(EnumItem {
            enum_name: enum_name.to_owned(),
            item: item.to_owned(),
        })
    };
    set(&mut world, line, "Mode", enum_item("TransitMode", "Bus"));
    set(
        &mut world,
        line,
        "Ends",
        enum_item("TransitLineEnds", "Loop"),
    );
    for (x, z, name) in [
        (300.0, 15.0, "Mill Lane"),
        (585.0, 300.0, "Harbor Point"),
        (300.0, 585.0, "Quarry Road"),
        (15.0, 300.0, "Fern Park"),
    ] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            &mut world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        set(&mut world, stop, "StopName", Value::String(name.to_owned()));
    }
    let found = line_route(&world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    assert_eq!(found.stops[1].street, "Market Street");
    let lines = super::all_lines(&world);
    let route = found.route.as_ref().unwrap();
    let going = super::destinations(&lines[0], route);
    assert_eq!(going, ["Circle via Market Street"], "the headsign");
    let words = crate::transit::announce::all_words(&world);
    assert!(
        words
            .iter()
            .any(|w| w == "Route 40, Circle via Market Street. Next stop: Harbor Point."),
        "{words:?}"
    );
    assert!(!words.iter().any(|w| w.contains("Loop via")), "{words:?}");
}
