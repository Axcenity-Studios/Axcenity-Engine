//! A player riding a Train (trains stage R8): standing in a car's saloon
//! as it speeds up, stops at the station and goes on, the character is
//! carried with it, on its floor, without sliding along it or falling
//! through, in the player's frame order (characters, then the trains on
//! the shared clock).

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

/// A straight railway along X from -1500 to 1500 with a station in its
/// middle, on a wide floor.
fn railway(world: &mut World) -> InstanceId {
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    set(world, floor, "Anchored", Value::Bool(true));
    set(
        world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(3200.0, 1.0, 200.0)),
    );
    set(
        world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for x in [-1500.0, 1500.0] {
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
    for (name, value) in PathPreset::Railway.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    let both = EnumItem {
        enum_name: "TerrainPathPlatforms".into(),
        item: "Both".into(),
    };
    set(world, path, "Platforms", Value::EnumItem(both));
    path
}

/// A character standing where it's put: a Model with a 2×2×2 body and a
/// third-person controller.
fn character(world: &mut World, at: Vector3) -> InstanceId {
    character_of(world, at, Vector3::new(2.0, 2.0, 2.0))
}

/// [`character`] with a body of `size`.
fn character_of(world: &mut World, at: Vector3, size: Vector3) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Character").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = world.create(ClassName::Part).unwrap();
    world.set_name(body, "Body").unwrap();
    world.set_parent(body, Some(model)).unwrap();
    set(world, body, "Size", Value::Vector3(size));
    set(world, body, "Position", Value::Vector3(at));
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

#[test]
fn a_player_standing_in_a_moving_train_rides_along_on_its_floor() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world);
    let train = world.create(ClassName::Train).unwrap();
    world.set_parent(train, Some(world.workspace())).unwrap();
    set(
        &mut world,
        train,
        "Position",
        Value::Vector3(Vector3::new(-1200.0, 0.0, 0.0)),
    );
    set(&mut world, train, "Speed", Value::Number(100.0));
    set(&mut world, train, "StopTime", Value::Number(10.0));
    set(&mut world, train, "StartDelay", Value::Number(2.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let start = 5000.0;
    generators.run_trains(&mut world, start, true, true);
    let car = world.find_first_child(train, "Car1").unwrap();
    // Its saloon's floor is 1.15 m over the rails, between the doorways.
    let settings = axcenity_procedural::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let floor = (axcenity_procedural::rail::rail_top(&settings) + 1.15 / 0.35) as f32;
    let middle = position(&world, car);
    let body = character(
        &mut world,
        Vector3::new(middle.x + 3.0, floor + 1.5, middle.z + 1.0),
    );
    let mut characters = Controllers::default();
    let mut t = 0.0f64;
    let mut frame = |world: &mut World, t: &mut f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME);
        generators.run_trains(world, start + *t, true, true);
    };
    // Settled on the floor before it sets off.
    while t < 1.5 {
        frame(&mut world, &mut t);
    }
    let feet = |world: &World| position(world, body).y - 1.0;
    assert!(
        (feet(&world) - floor).abs() < 0.1,
        "{} {floor}",
        feet(&world)
    );
    let offset = |world: &World| {
        let (b, c) = (position(world, body), position(world, car));
        (b.x - c.x, b.z - c.z)
    };
    let standing = offset(&world);
    // Through the run to the station (speeding up to 100 km/h and
    // braking), the wait and away again: it keeps its place in the car to
    // within a frame of the train's travel, and stays on its floor.
    let mut furthest: f32 = 0.0;
    let mut car_went: f32 = 0.0;
    let car_from = position(&world, car).x;
    while t < 90.0 {
        frame(&mut world, &mut t);
        let (x, z) = offset(&world);
        furthest = furthest.max((x - standing.0).abs().max((z - standing.1).abs()));
        assert!(
            (feet(&world) - floor).abs() < 0.3,
            "{t:.2}: feet at {} over a floor at {floor}",
            feet(&world)
        );
        car_went = car_went.max(position(&world, car).x - car_from);
    }
    // 100 km/h is 79 units a second: about 1.3 a frame.
    assert!(furthest < 1.5, "slid {furthest} along the car");
    assert!(car_went > 1000.0, "the train went only {car_went}");
}

/// A train on [`railway`] from -1200, its doors open 20 s at the station,
/// with what's needed to run it: the railway, the train and its first car,
/// the rails' top, and the generators.
struct Line {
    world: World,
    assets: Assets,
    generators: Generators,
    car: InstanceId,
    rail_top: f32,
}

const START: f64 = 5000.0;

impl Line {
    fn new() -> Line {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let path = railway(&mut world);
        let train = world.create(ClassName::Train).unwrap();
        world.set_parent(train, Some(world.workspace())).unwrap();
        set(
            &mut world,
            train,
            "Position",
            Value::Vector3(Vector3::new(-1200.0, 0.0, 0.0)),
        );
        set(&mut world, train, "StopTime", Value::Number(20.0));
        let mut generators = Generators::default();
        assert!(generators.update(&mut world, &assets).is_empty());
        generators.run_trains(&mut world, START, true, true);
        let car = world.find_first_child(train, "Car1").unwrap();
        let settings =
            axcenity_procedural::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
        let rail_top = axcenity_procedural::rail::rail_top(&settings) as f32;
        Line {
            world,
            assets,
            generators,
            car,
            rail_top,
        }
    }

    /// The seconds after `after` at which it next stands at the station
    /// with its doors wide open, and where its first car is then.
    fn next_open_stop(&mut self, after: f64) -> (f64, Vector3) {
        let mut t = after;
        let mut last = f32::NAN;
        let mut still = 0.0;
        while t < after + 600.0 {
            t += 0.25;
            self.generators
                .run_trains(&mut self.world, START + t, true, true);
            let x = position(&self.world, self.car).x;
            still = if (x - last).abs() < 1e-4 {
                still + 0.25
            } else {
                0.0
            };
            last = x;
            // Stopped near the line's middle, and 3.5 s on, wide open.
            if still >= 3.5 && x.abs() < 100.0 {
                return (t, position(&self.world, self.car));
            }
        }
        panic!("it never stood at the station after {after}");
    }

    fn floor(&self) -> f32 {
        self.rail_top + 1.15 / 0.35
    }

    fn platform(&self) -> f32 {
        self.rail_top + 0.76 / 0.35
    }
}

/// A person's height (1.75 m) and a little under a shoulder's width.
fn person() -> Vector3 {
    Vector3::new(2.0, 5.0, 2.0)
}

fn walking(toward_z: f32) -> MoveInput {
    MoveInput {
        forward: toward_z < 0.0,
        back: toward_z > 0.0,
        ..MoveInput::default()
    }
}

#[test]
fn a_person_walks_in_through_an_open_door_rides_back_to_the_station_and_walks_out() {
    let mut line = Line::new();
    let (open, car) = line.next_open_stop(0.0);
    // The second time it stands there: on to the end, back, and in again.
    let (again, _) = line.next_open_stop(open + 30.0);
    // Waiting under the canopy on the platform (+Z, the line's right),
    // about a metre back from its edge, in front of the first car's
    // middle doorway, 8 m behind its middle.
    let door_x = car.x - 8.0 / 0.35;
    let edge = 1.65 / 0.35;
    let waiting = Vector3::new(door_x, line.platform() + 2.6, edge + 3.0);
    let body = character_of(&mut line.world, waiting, person());
    let mut characters = Controllers::default();
    let mut t = 0.0f64;
    let mut frame = |line: &mut Line, t: &mut f64, input: MoveInput| {
        characters.step(&mut line.world, &line.assets, input, FRAME);
        *t += f64::from(FRAME);
        line.generators
            .run_trains(&mut line.world, START + *t, true, true);
    };
    let feet = |line: &Line| position(&line.world, body).y - 2.5;
    while t < open {
        frame(&mut line, &mut t, MoveInput::default());
    }
    assert!(
        (feet(&line) - line.platform()).abs() < 0.2,
        "waiting on the platform: {} {}",
        feet(&line),
        line.platform()
    );
    // In through the door, up its step, into the car.
    let until = t + 4.0;
    while t < until && position(&line.world, body).z > 0.5 {
        frame(&mut line, &mut t, walking(-1.0));
    }
    let inside = position(&line.world, body);
    assert!(inside.z < 1.0, "didn't get in: {inside:?}");
    assert!(
        (feet(&line) - line.floor()).abs() < 0.2,
        "{} {}",
        feet(&line),
        line.floor()
    );
    // Rides to the end of the line and back, the doors shut, on the floor.
    let mut rode: f32 = 0.0;
    while t < again {
        frame(&mut line, &mut t, MoveInput::default());
        let (b, c) = (position(&line.world, body), position(&line.world, line.car));
        assert!(
            (feet(&line) - line.floor()).abs() < 0.3 && (b.z - c.z).abs() < 3.5,
            "{t:.1}: {b:?} in a car at {c:?}"
        );
        rode = rode.max((c.x - car.x).abs());
    }
    assert!(rode > 1000.0, "rode only {rode}");
    // Out the same doorway onto the platform.
    let until = t + 4.0;
    while t < until && position(&line.world, body).z < edge + 2.0 {
        frame(&mut line, &mut t, walking(1.0));
    }
    for _ in 0..30 {
        frame(&mut line, &mut t, MoveInput::default());
    }
    let out = position(&line.world, body);
    assert!(out.z > edge + 1.0, "didn't get out: {out:?}");
    assert!(
        (feet(&line) - line.platform()).abs() < 0.2,
        "{}",
        feet(&line)
    );
    // And stays there as the train leaves.
    while t < again + 40.0 {
        frame(&mut line, &mut t, MoveInput::default());
    }
    let after = position(&line.world, body);
    assert!(
        (after.x - out.x).abs() < 0.5 && (feet(&line) - line.platform()).abs() < 0.2,
        "{after:?} from {out:?}"
    );
}

#[test]
fn closing_doors_put_anyone_standing_in_the_doorway_clear_never_shut_in() {
    // Standing in the doorway as the doors close: more out than in, and
    // more in than out (metres out from the car's middle; its side is at
    // 1.35 m, its step reaches 1.52 m).
    for (out, ends_inside) in [(1.45, false), (1.25, true)] {
        let mut line = Line::new();
        let (open, car) = line.next_open_stop(0.0);
        let door_x = car.x - 8.0 / 0.35;
        let mut characters = Controllers::default();
        let mut t = 0.0f64;
        while t < open {
            t += f64::from(FRAME);
        }
        line.generators
            .run_trains(&mut line.world, START + t, true, true);
        let standing = if ends_inside {
            line.floor()
        } else {
            line.rail_top + 0.95 / 0.35
        };
        let at = Vector3::new(door_x, standing + 2.55, out / 0.35);
        let body = character_of(&mut line.world, at, person());
        while t < open + 40.0 {
            characters.step(&mut line.world, &line.assets, MoveInput::default(), FRAME);
            t += f64::from(FRAME);
            line.generators
                .run_trains(&mut line.world, START + t, true, true);
        }
        let at = position(&line.world, body);
        let feet = at.y - 2.5;
        let car_now = position(&line.world, line.car);
        if ends_inside {
            // Inside, riding with the train on its floor.
            assert!(at.z < 1.0 / 0.35, "{out}: {at:?}");
            assert!((feet - line.floor()).abs() < 0.3, "{out}: feet {feet}");
            assert!(
                (at.x - car_now.x).abs() < 40.0,
                "{out}: left behind at {at:?}"
            );
        } else {
            // Out on the platform, left there as the train went.
            assert!(at.z > 1.65 / 0.35, "{out}: {at:?}");
            assert!((feet - line.platform()).abs() < 0.2, "{out}: feet {feet}");
            assert!((at.x - door_x).abs() < 1.0, "{out}: carried to {at:?}");
            assert!((car_now.x - car.x).abs() > 100.0, "the train hasn't left");
        }
    }
}

#[test]
fn the_saloon_lights_and_the_leading_headlights_shine_from_inside_the_moving_train() {
    let mut line = Line::new();
    // Under way, toward the line's end (+X).
    line.generators
        .run_trains(&mut line.world, START + 40.0, true, true);
    let car = position(&line.world, line.car);
    let size = line
        .world
        .get(line.car)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    let camera = axcenity_render::Camera {
        position: axcenity_render::glam::Vec3::new(car.x, car.y + 30.0, car.z + 60.0),
        look_at: axcenity_render::glam::Vec3::new(car.x, car.y, car.z),
        fov_y_degrees: 60.0,
    };
    let list = axcenity_scene::build_draw_list(&line.world, &line.assets, camera);
    let inside = |p: axcenity_render::glam::Vec3| {
        (p.x - car.x).abs() < size.x / 2.0
            && (p.y - car.y).abs() < size.y / 2.0
            && (p.z - car.z).abs() < size.z / 2.0
    };
    // Three lights in the first car's saloon, under its ceiling.
    let saloon: Vec<_> = list
        .lights
        .iter()
        .filter(|l| l.cone.is_none() && inside(l.position))
        .collect();
    assert_eq!(saloon.len(), 3, "{:?}", list.lights.len());
    for light in &saloon {
        let over_floor = (light.position.y - line.floor()) * 0.35;
        assert!((1.8..2.3).contains(&over_floor), "{over_floor} m up");
    }
    // One headlight beam, at the leading cab's front, down the track.
    let beams: Vec<_> = list.lights.iter().filter(|l| l.cone.is_some()).collect();
    assert_eq!(beams.len(), 1, "{beams:?}");
    let beam = beams[0];
    assert!(
        beam.position.x > car.x + size.x / 2.0 - 3.0,
        "{beam:?} {car:?}"
    );
    let way = beam.cone.as_ref().unwrap().direction.normalize();
    assert!(way.x > 0.95 && way.y < 0.0, "{way:?}");
}

#[test]
fn a_person_walks_up_a_platforms_end_ramp_from_the_ground() {
    // The rider walk, 2026-12-30: from street level there was no way onto
    // a platform. From the ground past each end, along the platform, a
    // person walks up its ramp and onto it.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let settings = axcenity_procedural::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let rail_top = axcenity_procedural::rail::rail_top(&settings) as f32;
    let platform = rail_top + 0.76 / 0.35;
    // 100 m long in the line's middle, its ramps 1 in 8.
    let end = 50.0 / 0.35 + platform * 8.0;
    for (side, way) in [(1.0f32, -1.0f32), (-1.0, 1.0)] {
        // Two metres back from the edge, on the ground 5 m past the ramp's foot.
        let z = side * (1.65 + 2.0) / 0.35;
        let start = Vector3::new(-way * (end + 5.0 / 0.35), 2.6, z);
        let mut world = world.clone();
        let body = character_of(&mut world, start, person());
        let mut characters = Controllers::default();
        let walk = MoveInput {
            left: way < 0.0,
            right: way > 0.0,
            ..MoveInput::default()
        };
        for _ in 0..(60 * 12) {
            characters.step(&mut world, &assets, walk, FRAME);
        }
        let at = position(&world, body);
        let feet = at.y - 2.5;
        assert!(
            (feet - platform).abs() < 0.3 && at.x.abs() < 50.0 / 0.35,
            "side {side}: walked from {start:?} to {at:?}, feet {feet} (the platform's at {platform})"
        );
    }
}

#[test]
fn a_person_walks_up_a_platforms_steps_from_the_street_behind_it() {
    // The rider walk, 2026-12-30: walking straight at a platform from the
    // street behind it, the platform's back wall stopped them. Each
    // platform has steps up through a gap in its back fence.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = railway(&mut world);
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let settings = axcenity_procedural::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    let line = [
        axcenity_render::glam::DVec3::new(-1500.0, 0.0, 0.0),
        axcenity_render::glam::DVec3::new(1500.0, 0.0, 0.0),
    ];
    let ways = axcenity_procedural::rail::station_ways_in(&settings, &line, false);
    assert_eq!(ways.len(), 2, "{ways:?}");
    for way in ways {
        // From the ground 5 m out from the steps' foot, straight at them.
        let foot = way.foot + way.down * (5.0 / 0.35);
        let start = Vector3::new(foot.x as f32, 2.6, foot.z as f32);
        let mut world = world.clone();
        let body = character_of(&mut world, start, person());
        let mut characters = Controllers::default();
        let walk = walking(-way.top.z as f32);
        // Until they're 2 m in from the platform's back.
        let inside = way.top.z.abs() as f32 - 2.0 / 0.35;
        for _ in 0..(60 * 8) {
            characters.step(&mut world, &assets, walk, FRAME);
            if position(&world, body).z.abs() < inside {
                break;
            }
        }
        let at = position(&world, body);
        let feet = at.y - 2.5;
        let platform = way.top.y as f32;
        assert!(
            (feet - platform).abs() < 0.3 && at.z.abs() < inside,
            "platform {}: walked from {start:?} to {at:?}, feet {feet} (the platform's at {platform})",
            way.platform
        );
    }
}

/// A railway along `points`, set up as `preset`.
fn track(world: &mut World, preset: PathPreset, points: &[(f32, f32, f32)]) -> InstanceId {
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    path
}

/// Tracks that already crossed in a saved project (as Paul's did, its
/// single track's ballast over the double one's rails) make a diamond
/// when it's opened: the crossing is worked out from the tracks, not
/// saved.
#[test]
fn tracks_crossing_in_a_saved_project_make_a_diamond_when_it_opens() {
    use axcenity_procedural::rail_crossings;
    let parent = std::env::temp_dir().join("axcenity-saved-diamond");
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project_from(
        &parent,
        "Crossing",
        axcenity_project::Template::Ground,
    )
    .unwrap();
    let mut world = axcenity_project::load(&folder).unwrap().world;
    track(
        &mut world,
        PathPreset::DoubleTrack,
        &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)],
    );
    track(
        &mut world,
        PathPreset::Railway,
        &[(-20.0, 0.6, -55.0), (20.0, 0.6, 55.0)],
    );
    axcenity_project::save_world(&folder, &world).unwrap();

    let mut world = axcenity_project::load(&folder).unwrap().world;
    let assets = Assets::new(&folder);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let paths: Vec<InstanceId> = world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .collect();
    assert_eq!(paths.len(), 2);
    let crossed = |id: InstanceId| {
        let settings = axcenity_procedural::PathSettings::of(world.get(id).unwrap()).unwrap();
        let line = axcenity_procedural::road_line(&world, id, 1.0).unwrap();
        rail_crossings::crossed(&world, id, &settings, &line, |other| {
            axcenity_procedural::road_line(&world, other, 1.0)
        })
    };
    let (double, single) = (crossed(paths[0]), crossed(paths[1]));
    assert!(!double.timbers.is_empty(), "{double:?}");
    assert_eq!(single.bed.len(), 1, "{single:?}");
    let _ = std::fs::remove_dir_all(&parent);
}
