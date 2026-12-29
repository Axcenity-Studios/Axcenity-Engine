//! A line's trains: a Model for each train its timetable runs, never
//! saved, whose speakers ride along the route in a game and say the
//! line's announcements as the train reaches each stop.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::super::signs::{line_round, rail_lines};
use crate::Generators;
use crate::paths::PathPreset;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// A double-track railway along X from `a` to `b` units with a station
/// named `name` `at` along it, platforms both sides.
fn railway(world: &mut World, a: f32, b: f32, name: &str, at: f64) {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [a, b] {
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
    for (key, value) in PathPreset::DoubleTrack.properties() {
        set(world, path, key, value);
    }
    let both = axcenity_core::EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "Both".to_owned(),
    };
    set(world, path, "Platforms", Value::EnumItem(both));
    set(world, path, "PlatformAt", Value::Number(at));
    set(world, path, "StationName", Value::String(name.to_owned()));
}

/// Elm Park and Harbor Point, and the Copper Line between them.
fn copper_line(world: &mut World) -> InstanceId {
    railway(world, 0.0, 1000.0, "Elm Park", 0.2);
    railway(world, 1000.0, 2000.0, "Harbor Point", 0.8);
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(
        world,
        line,
        "LineName",
        Value::String("Copper Line".to_owned()),
    );
    set(world, line, "Every", Value::Number(2.0));
    for x in [210.0, 1790.0] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 20.0)),
        );
    }
    line
}

fn trains(world: &World, line: InstanceId) -> Vec<InstanceId> {
    axcenity_core::spline::made_children(world, line)
        .into_iter()
        .filter(|&id| world.get(id).unwrap().class() == ClassName::Model)
        .collect()
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_line_makes_a_model_for_each_train_its_timetable_runs_with_speakers() {
    let mut world = World::new();
    let line = copper_line(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let lines = rail_lines(&world);
    let (table, _) = line_round(&lines, 0).unwrap();
    let made = trains(&world, line);
    assert!(table.trains >= 2, "{} trains", table.trains);
    assert_eq!(made.len(), table.trains);
    let names: Vec<String> = made
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect();
    assert_eq!(names[..2], ["Train 1".to_owned(), "Train 2".to_owned()]);
    for &train in &made {
        let point = world.find_first_child(train, "TrainSpeakers").unwrap();
        let part = world.get(point).unwrap();
        assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
        assert_eq!(part.property("Transparency"), Some(&Value::Number(1.0)));
        for name in ["TrainSpeaker", "TrainVoice"] {
            let sound = world.find_first_child(point, name).unwrap();
            let spatial = world.get(sound).unwrap().property("Spatial").cloned();
            assert_eq!(
                spatial,
                Some(Value::Bool(true)),
                "{name} is heard from the train"
            );
        }
    }
    // Made again, there are as many, not twice as many.
    set(&mut world, line, "Every", Value::Number(3.0));
    generators.update(&mut world, &assets);
    let lines = rail_lines(&world);
    let (table, _) = line_round(&lines, 0).unwrap();
    assert_eq!(trains(&world, line).len(), table.trains);
}

#[test]
fn in_a_game_each_trains_speakers_ride_the_route_and_say_its_stops() {
    let mut world = World::new();
    let line = copper_line(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let lines = rail_lines(&world);
    let (table, _) = line_round(&lines, 0).unwrap();
    let first = trains(&world, line)[0];
    let point = world.find_first_child(first, "TrainSpeakers").unwrap();
    let speaker = world.find_first_child(point, "TrainSpeaker").unwrap();

    // While editing they stay put and say nothing.
    let start = 1_798_000_000.0;
    let before = position(&world, point);
    generators.run_transit(&mut world, start, false);
    generators.run_transit(&mut world, start + 5.0, false);
    assert_eq!(position(&world, point), before);
    assert_eq!(
        world.get(speaker).unwrap().property("Playing"),
        Some(&Value::Bool(false))
    );

    // A game, once round: the speakers go the whole way and back, and
    // every caption it shows is the train's.
    let mut captions: Vec<String> = Vec::new();
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    let mut t = start;
    while t < start + table.period + 1.0 {
        generators.run_transit(&mut world, t, true);
        let at = position(&world, point);
        least = least.min(at.x);
        most = most.max(at.x);
        let sound = world.get(speaker).unwrap();
        if let Some(Value::String(words)) = sound.property("Caption")
            && sound.property("Playing") == Some(&Value::Bool(true))
            && captions.last() != Some(words)
        {
            captions.push(words.clone());
            // The host ends a chime; here it's ended at once.
            let _ = world.set_property(speaker, "Playing", Value::Bool(false));
        }
        t += 0.5;
    }
    assert!(least < 300.0 && most > 1700.0, "rode {least}..{most}");
    for words in [
        "This is a Copper Line train to Harbor Point.",
        "The next stop is Harbor Point, where this train ends.",
        "Please stand clear, the doors are closing.",
        "This is a Copper Line train to Elm Park.",
    ] {
        assert!(
            captions.iter().any(|c| c == words),
            "{words:?} in {captions:?}"
        );
    }
    assert!(
        captions
            .iter()
            .any(|c| c.starts_with("Harbor Point.") && c.contains("This train ends here")),
        "{captions:?}"
    );
    assert!(generators.services.said().len() >= table.trains);
}

#[test]
fn a_metro_lines_trains_have_cars_that_ride_its_route_open_their_doors_at_stops_and_turn_back() {
    let mut world = World::new();
    let line = copper_line(&mut world);
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    let lines = rail_lines(&world);
    let (table, _) = line_round(&lines, 0).unwrap();
    let first = trains(&world, line)[0];
    let cars = generators.trains.cars_of(first);
    assert_eq!(cars.len(), lines[0].settings.cars, "a car each");
    let front = cars[0];
    let back = *cars.last().unwrap();
    assert_eq!(world.get(front).unwrap().name(), "Car1");
    let door = world.find_first_child(first, "Car1Door").unwrap();
    let point = world.find_first_child(first, "TrainSpeakers").unwrap();

    // While editing they stand still once shown.
    let start = 1_798_000_000.0;
    generators.run_trains(&mut world, start, false, true);
    let shown = position(&world, front);
    generators.run_trains(&mut world, start + 20.0, false, true);
    assert_eq!(position(&world, front), shown);

    // A game, once round: the cars keep with the speakers, the doors
    // open at the stops, and Car1 stays at the Harbor Point end both ways.
    let (mut least, mut most) = (f32::MAX, f32::MIN);
    let mut opened = false;
    // The speakers move from the second frame of a game.
    generators.run_transit(&mut world, start - 0.5, true);
    let mut t = start;
    while t < start + table.period + 1.0 {
        generators.run_trains(&mut world, t, true, true);
        generators.run_transit(&mut world, t, true);
        let (a, z, p) = (
            position(&world, front),
            position(&world, back),
            position(&world, point),
        );
        let middle = (a.x + z.x) / 2.0;
        least = least.min(middle);
        most = most.max(middle);
        assert!(
            (middle - p.x).abs() < 3.0,
            "cars at {middle}, speakers at {}",
            p.x
        );
        assert!(a.x > z.x, "Car1 ahead toward Harbor Point at {t}");
        // A door leaf off its car's side: open.
        let car = position(&world, front);
        let leaf = position(&world, door);
        let shut = (leaf.z - car.z).abs();
        opened |= shut > 7.0;
        t += 0.5;
    }
    assert!(least < 300.0 && most > 1700.0, "rode {least}..{most}");
    assert!(opened, "the doors never opened");
}
