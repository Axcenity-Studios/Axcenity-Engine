//! Level crossings near stations: a line's train stopped just before a
//! road waits until its gates are down, the gates start a game as they'd
//! be had it been running, and stay down between two trains close
//! together.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use crate::Generators;
use crate::crossing_gates::{GATE_DELAY, GATE_LOWERS, GATE_RISES, KEEP_DOWN, WARNING};
use crate::paths::{PathPreset, PathSettings};
use crate::rail;
use crate::transit::route::point_at;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A TerrainPath through `points` (x, y, z), set up as `preset`, on the
/// ground; a railway with a station `name` at `at` of the way along.
fn path(
    world: &mut World,
    preset: PathPreset,
    points: &[(f32, f32, f32)],
    station: Option<(&str, f64)>,
) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        set(world, point, "Elevation", item("RoadElevation", "Ground"));
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    set(world, path, "FollowGround", Value::Bool(false));
    if let Some((name, at)) = station {
        set(
            world,
            path,
            "Platforms",
            item("TerrainPathPlatforms", "Both"),
        );
        set(world, path, "PlatformAt", Value::Number(at));
        set(world, path, "StationName", Value::String(name.to_owned()));
    }
    path
}

fn settings(world: &World, id: InstanceId) -> PathSettings {
    PathSettings::of(world.get(id).unwrap()).unwrap()
}

/// How far each gate arm of the road `road` is turned down, 0 to 1.
fn arms_down(world: &World, road: InstanceId) -> Vec<f32> {
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id))
        .filter(|part| part.name() == "CrossingGateRed")
        .map(|part| {
            let o = crate::v3(part.property("Orientation").unwrap().as_vector3().unwrap());
            crate::rotation_from_orientation(o)
                .angle_between(glam::Quat::IDENTITY)
                .to_degrees()
                / 90.0
        })
        .collect()
}

/// Whether the road `road`'s crossing says it's closed (its lamps lit).
fn closed(world: &World, road: InstanceId) -> bool {
    world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| world.get(id)?.attribute("CrossingClosed")?.as_bool())
        .any(|c| c)
}

/// How far either side of its middle the road `road`'s crossing counts a
/// train as on it (units): out to its gates, and a little past.
fn crossing_reach(world: &World, road: InstanceId) -> f64 {
    let clear = world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .find_map(|&id| world.get(id)?.attribute("CrossingClear")?.as_number())
        .unwrap();
    clear + crate::crossing_gates::ON_PAST
}

/// Seconds a train stands at each station (the timetable's own).
const STOP_TIME: f64 = 10.0;

/// A double-track line of three stations, Elm Park at x 300, Mill Lane at
/// x 1000 and Harbor Point at x 1700, three-car trains every two minutes
/// stopping [`STOP_TIME`] seconds,
/// and a street across the tracks `metres` past the front of a train
/// stopped at Mill Lane each way. With the streets.
fn line_by_streets(world: &mut World, metres: f64) -> [InstanceId; 2] {
    let tracks = [
        path(
            world,
            PathPreset::DoubleTrack,
            &[(0.0, 0.0, 0.0), (500.0, 0.0, 0.0)],
            Some(("Elm Park", 0.6)),
        ),
        path(
            world,
            PathPreset::DoubleTrack,
            &[(500.0, 0.0, 0.0), (1500.0, 0.0, 0.0)],
            Some(("Mill Lane", 0.5)),
        ),
        path(
            world,
            PathPreset::DoubleTrack,
            &[(1500.0, 0.0, 0.0), (2000.0, 0.0, 0.0)],
            Some(("Harbor Point", 0.4)),
        ),
    ];
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(world.workspace())).unwrap();
    set(world, line, "LineName", Value::String("Copper Line".into()));
    set(world, line, "Mode", item("TransitMode", "Train"));
    set(world, line, "Cars", Value::Number(3.0));
    set(world, line, "Every", Value::Number(2.0));
    // Too short a stop for the gates to come down in, from a stand.
    set(world, line, "StopTime", Value::Number(STOP_TIME));
    for x in [300.0, 1000.0, 1700.0] {
        let stop = world.create(ClassName::TransitStop).unwrap();
        world.set_parent(stop, Some(line)).unwrap();
        set(
            world,
            stop,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, 20.0)),
        );
    }
    // Where a train stopped at Mill Lane has its front, each way.
    let route = crate::transit::line_route(world, line).route.unwrap();
    let half = 3.0 * rail::stock::CAR_SPACING / 0.35 / 2.0;
    let fronts: Vec<f64> = route
        .legs
        .iter()
        .map(|leg| {
            let stop = leg.stops.iter().find(|s| s.stop == 1).unwrap();
            point_at(&leg.line, &leg.alongs, stop.along + half).x
        })
        .collect();
    assert_eq!(fronts.len(), 2);
    let rail_top = rail::rail_top(&settings(world, tracks[1])) as f32;
    let y = rail_top - crate::paths::SURFACE_RISE - crate::rail_crossings::UNDER_PANELS;
    let street_half = {
        let mut apart = World::new();
        let street = path(
            &mut apart,
            PathPreset::Street,
            &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)],
            None,
        );
        settings(&apart, street).width / 2.0
    };
    fronts
        .iter()
        .map(|&front| {
            let way = if front > 1000.0 { 1.0 } else { -1.0 };
            let x = (front + way * (metres / 0.35 + f64::from(street_half))) as f32;
            path(
                world,
                PathPreset::Street,
                &[(x, y, -90.0), (x, y, 90.0)],
                None,
            )
        })
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

/// Paul's walk (2026-12-31): a train leaving a station 20 m short of a
/// road was on it 6.5 s after it set off, its gates still coming down.
/// At 12, 20, 46 and 100 m, leaving and coming in each way on a double
/// track, the gates are down well before any train is on the road, they
/// don't bob up between two trains, and a game started at any moment
/// finds them as they'd be.
#[test]
fn the_gates_are_down_before_a_train_leaving_a_station_near_the_road_gets_there() {
    // US rules: the gates down at least 5 s before the train comes.
    const DOWN_AHEAD: f64 = 5.0;
    // Up and dark long enough to cross between two trains, or down
    // all along.
    const DARK_AT_LEAST: f64 = KEEP_DOWN - GATE_RISES - 0.5;
    for metres in [12.0, 20.0, 46.0, 100.0] {
        let case = format!("{metres} m");
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let streets = line_by_streets(&mut world, metres);
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        eprintln!("{case}: {problems:?}");
        for &street in &streets {
            assert_eq!(
                arms_down(&world, street).len(),
                2,
                "{case}: a gate each way"
            );
        }
        let xs: Vec<f32> = streets
            .iter()
            .map(|&s| crate::paths::road_line(&world, s, crate::roads::SPACING).unwrap()[0].x)
            .collect();
        let street_half = settings(&world, streets[0]).width as f64 / 2.0;
        // At Mill Lane, just before each street, a train stands until the
        // lamps have lit (the times after it later with it); elsewhere
        // just its stop.
        let line = world
            .all_below(world.workspace(), |c| c == ClassName::TransitLine)
            .into_iter()
            .next()
            .unwrap();
        let route = crate::transit::line_route(&world, line).route.unwrap();
        let line_settings = crate::transit::LineSettings::of(&world, line).unwrap();
        let table = crate::transit::timetable::LineTimetable::new(&route, &line_settings).unwrap();
        for (leg, stop, arrives, leaves) in table.stop_times() {
            let at = route.legs[leg].stops[stop].stop;
            let stood = leaves - arrives;
            eprintln!("{case}: leg {leg} stop {at} stands {stood:.1} s");
            match at {
                1 => assert!(stood > STOP_TIME + 1.0, "{case}: Mill Lane {stood} s"),
                // The line's ends (where it turns back, its wait the next
                // leg's).
                _ if stood < 1e-6 => {}
                // (Or longer, the next street its own station's too.)
                _ => assert!(stood > STOP_TIME - 1e-6, "{case}: {at} {stood} s"),
            }
        }
        let start = 1_798_000_000.0;
        let step = 0.25;
        // For each street: since when its gates are down, since when its
        // lamps are dark, whether a train was on it, and what was seen.
        let mut down_since = [None; 2];
        let mut dark_since = [None; 2];
        let mut was_on = [false; 2];
        let mut gaps: [Vec<f64>; 2] = Default::default();
        let mut darks: [Vec<f64>; 2] = Default::default();
        let mut t = start;
        while t < start + 900.0 {
            generators.run_trains(&mut world, t, true, true);
            let trains = generators.trains.whereabouts(&world);
            for (k, &street) in streets.iter().enumerate() {
                let x = f64::from(xs[k]);
                let on = trains.iter().any(|(_, middles, reach)| {
                    middles
                        .iter()
                        .any(|m| (m.x - x).abs() < street_half + reach + 0.5)
                });
                let arms = arms_down(&world, street);
                let down = arms.iter().all(|&a| a > 0.995);
                match (down, down_since[k]) {
                    (true, None) => down_since[k] = Some(t),
                    (false, _) => down_since[k] = None,
                    _ => {}
                }
                let lit = closed(&world, street);
                // (Not counting the dark from the game's start.)
                match (lit, dark_since[k]) {
                    (false, None) => dark_since[k] = Some(t),
                    (true, Some(since)) => {
                        if since > start {
                            darks[k].push(t - since);
                        }
                        dark_since[k] = None;
                    }
                    _ => {}
                }
                if on {
                    assert!(
                        lit,
                        "{case}: street {k} dark with a train on it at {}",
                        t - start
                    );
                }
                if on && !was_on[k] {
                    let gap = down_since[k].map_or(f64::NEG_INFINITY, |since| t - since);
                    if t > start {
                        gaps[k].push(gap);
                    } else {
                        // The game started with a train on the road: its
                        // gates are down already.
                        assert!(down, "{case}: street {k} open as the game starts on it");
                    }
                }
                was_on[k] = on;
            }
            t += step;
        }
        eprintln!("{case}: down ahead of a train {gaps:?}, dark between {darks:?}");
        for k in 0..2 {
            // A train leaving the station toward it, and one coming in
            // past it, more than once each.
            assert!(gaps[k].len() >= 4, "{case}: street {k} saw {:?}", gaps[k]);
            for &gap in &gaps[k] {
                assert!(
                    gap >= DOWN_AHEAD,
                    "{case}: street {k}'s gates down only {gap} s before a train: {:?}",
                    gaps[k]
                );
            }
            for &dark in &darks[k] {
                assert!(
                    dark >= DARK_AT_LEAST,
                    "{case}: street {k}'s gates up only {dark} s between trains: {darks:?}"
                );
            }
        }
        // A game started at any moment: a train on the road finds its
        // gates down, and one coming finds them as far down as they'd be.
        let reaches: Vec<f64> = streets.iter().map(|&s| crossing_reach(&world, s)).collect();
        let mut t = start + 1000.0;
        while t < start + 1240.0 {
            generators.run_trains(&mut world, t - step, false, true);
            generators.run_trains(&mut world, t, true, true);
            let trains = generators.trains.ahead(&world, t, true);
            for (k, &street) in streets.iter().enumerate() {
                let x = f64::from(xs[k]);
                let comes_in = trains
                    .iter()
                    .filter_map(|(_, samples, reach)| {
                        samples.iter().position(|middles| {
                            middles
                                .iter()
                                .any(|m| ((m.x - x).abs() - reach).max(0.0).hypot(m.z) < reaches[k])
                        })
                    })
                    .min()
                    .map(|n| n as f64 * rail::train::AHEAD_STEP);
                // How far down they'd be with the train `c` s off, eased
                // in and out as they turn (within a second: this measures
                // the cars as straight boxes).
                let should = |c: f64| {
                    let d = ((WARNING - c - GATE_DELAY) / GATE_LOWERS).clamp(0.0, 1.0);
                    d * d * (3.0 - 2.0 * d)
                };
                let (least, most) = comes_in
                    .filter(|&c| c <= WARNING)
                    .map_or((0.0, 0.0), |c| (should(c + 1.0), should(c - 1.0)));
                let arms = arms_down(&world, street);
                assert!(
                    arms.iter()
                        .all(|&a| f64::from(a) > least - 0.02 && f64::from(a) < most + 0.02),
                    "{case}: street {k} at {:.1} s ({comes_in:?} s off): {arms:?}, not {least}..{most}",
                    t - start
                );
                // Lit for a train coming within the warning's time.
                let lit = closed(&world, street);
                match comes_in {
                    Some(c) if c <= WARNING - 1.0 => {
                        assert!(lit, "{case}: street {k} at {:.1} s", t - start)
                    }
                    Some(c) if c <= WARNING + 1.0 => {}
                    _ => assert!(!lit, "{case}: street {k} at {:.1} s", t - start),
                }
            }
            t += 7.0;
        }
    }
}
