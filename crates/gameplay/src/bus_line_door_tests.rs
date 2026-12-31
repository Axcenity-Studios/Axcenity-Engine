//! A bus line's City Bus standing at a stop in a running game: the line
//! sets its door leaves' Mechanisms open, and the game's mechanism mover
//! (the server's step, here on the line's clock) swings them all the way
//! out while it stands there, and shut again before it pulls away.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_procedural::{Generators, PathPreset};
use glam::DVec3;

const FRAME: f64 = 1.0 / 60.0;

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

/// A street along X and the Fern Line calling at Mill Lane (x 200) and
/// Quarry Road (x 600), each with its other side.
fn street_and_line(world: &mut World) -> InstanceId {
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
    for (x, name) in [(200.0, "Mill Lane"), (600.0, "Quarry Road")] {
        let (here, there) =
            axcenity_procedural::transit::kerb_spots(world, DVec3::new(x, 0.0, 30.0)).unwrap();
        let v = |p: DVec3| Value::Vector3(Vector3::new(p.x as f32, p.y as f32, p.z as f32));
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

#[test]
fn a_line_buses_front_doors_swing_fully_open_while_it_stands_at_a_stop() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = street_and_line(&mut world);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let found = axcenity_procedural::transit::line_route(&world, line);
    let settings = axcenity_procedural::transit::LineSettings::of(&world, line).unwrap();
    let route = found.route.unwrap();
    let table =
        axcenity_procedural::transit::timetable::LineTimetable::new(&route, &settings).unwrap();
    let bus = axcenity_core::spline::made_children(&world, line)
        .into_iter()
        .find(|&id| world.get(id).unwrap().name() == "Bus 1")
        .expect("a bus");
    let body = world.find_first_child(bus, "Body").unwrap();
    let leaf = |world: &World, name: &str| {
        world
            .descendants_iter(bus)
            .find(|&id| {
                world
                    .get(id)
                    .is_some_and(|i| i.name() == name && i.property("Position").is_some())
            })
            .unwrap_or_else(|| panic!("no part {name}"))
    };
    let leaves = ["FrontDoorFore", "FrontDoorAft"].map(|name| leaf(&world, name));
    // Where each leaf is from the body: its swing out from shut.
    let off = |world: &World, id| {
        let (a, b) = (position(world, id), position(world, body));
        Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z)
    };
    let start: f64 = 1_798_000_000.0;
    let t0 = start - f64::rem_euclid(start, table.period);
    let calls: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    let (_, _, arrive, leave) = calls[0];
    let mut mover = crate::mechanism::mover();
    let mut t = t0 + arrive - 1.0;
    let mut run_to = |world: &mut World, t: &mut f64, until: f64| {
        while *t < until {
            *t += FRAME;
            generators.run_transit(world, *t, true);
            mover(world, *t);
        }
    };
    run_to(&mut world, &mut t, t0 + arrive + 0.5);
    let shut = leaves.map(|id| off(&world, id));
    // Open a second after it stops, swung out in 1.8 s: wide open well
    // before it shuts them, 4.5 s before it leaves.
    run_to(&mut world, &mut t, t0 + arrive + 4.0);
    for (k, &id) in leaves.iter().enumerate() {
        let mechanism = world.get(id).unwrap().children()[0];
        let openness = world
            .get(mechanism)
            .unwrap()
            .property("Openness")
            .and_then(Value::as_number)
            .unwrap();
        assert!(openness > 0.999, "leaf {k} only {openness} open");
        let now = off(&world, id);
        let swung = ((now.x - shut[k].x).powi(2) + (now.z - shut[k].z).powi(2)).sqrt();
        assert!(swung > 0.6, "leaf {k} swung only {swung} units");
    }
    run_to(&mut world, &mut t, t0 + leave - 0.1);
    for (k, &id) in leaves.iter().enumerate() {
        let now = off(&world, id);
        let back = ((now.x - shut[k].x).powi(2) + (now.z - shut[k].z).powi(2)).sqrt();
        assert!(back < 0.05, "leaf {k} still {back} units out as it leaves");
    }
}

/// At every stop of its round, the bus's front door leaf swings out
/// beside the bus: its Mechanism's hinge started where the line made the
/// bus, not where the bus was built (an open door stood about 35 m from
/// its bus, 2026-12-30).
#[test]
fn a_line_buses_door_leaves_stay_on_the_bus_at_every_stop() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let line = street_and_line(&mut world);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let found = axcenity_procedural::transit::line_route(&world, line);
    let settings = axcenity_procedural::transit::LineSettings::of(&world, line).unwrap();
    let route = found.route.unwrap();
    let table =
        axcenity_procedural::transit::timetable::LineTimetable::new(&route, &settings).unwrap();
    let bus = axcenity_core::spline::made_children(&world, line)
        .into_iter()
        .find(|&id| world.get(id).unwrap().name() == "Bus 1")
        .expect("a bus");
    let body = world.find_first_child(bus, "Body").unwrap();
    let leaf = world
        .descendants_iter(bus)
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.name() == "FrontDoorFore" && i.property("Position").is_some())
        })
        .unwrap();
    let apart = |world: &World| {
        let (a, b) = (position(world, leaf), position(world, body));
        ((a.x - b.x).powi(2) + (a.z - b.z).powi(2)).sqrt()
    };
    // The bus is 12 m long: its front door is within 8 m of its middle.
    let near = 8.0 / 0.35;
    let start: f64 = 1_798_000_000.0;
    let t0 = start - f64::rem_euclid(start, table.period);
    let calls: Vec<(usize, usize, f64, f64)> = table.stop_times().collect();
    assert!(calls.len() >= 4, "two stops each way: {calls:?}");
    let mut mover = crate::mechanism::mover();
    let mut t = t0 - 2.0;
    for (k, &(_, _, arrive, _)) in calls.iter().enumerate() {
        for (when, open) in [(0.5, "shut"), (4.0, "open")] {
            while t < t0 + arrive + when {
                t += FRAME;
                generators.run_transit(&mut world, t, true);
                mover(&mut world, t);
            }
            let d = apart(&world);
            assert!(
                d < near,
                "stop {k}, {open}: the leaf is {d} units from the bus's middle"
            );
        }
    }
}
