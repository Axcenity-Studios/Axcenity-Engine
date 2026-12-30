//! Fitting a line to its land: shorter trains (with the line's stations
//! shortened in the same undo step), a bigger baseplate, no room for the
//! next station, and longer trains back once the track is longer.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_procedural::rail::station::{STATION_LENGTH, platform_for, two_stations_need};
use axcenity_procedural::transit::Mode;

use super::transit_land::biggest_land;

/// Cars in a short train, and its speed (km/h): light rail's.
const SHORT_TRAIN: usize = 2;
const SHORT_SPEED: f64 = 40.0;
use super::*;

/// The roads sample's ground: an anchored 320-unit (112 m) baseplate.
fn baseplate(app: &mut EditorApp) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    app.world
        .set_property(
            part,
            "Size",
            Value::Vector3(Vector3::new(320.0, 1.0, 320.0)),
        )
        .unwrap();
    app.world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
        )
        .unwrap();
    app.world
        .set_property(part, "Anchored", Value::Bool(true))
        .unwrap();
    part
}

fn number(app: &EditorApp, id: InstanceId, name: &str) -> f64 {
    match app.world.get(id).unwrap().property(name) {
        Some(Value::Number(n)) => *n,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn the_biggest_land_is_measured_and_its_room_keeps_off_the_edges() {
    let mut app = EditorApp::new(None);
    baseplate(&mut app);
    let land = biggest_land(&app.world).expect("the baseplate is land");
    assert!(!land.terrain);
    assert!((land.size[0] - 112.0).abs() < 0.01, "{land:?}");
    assert!((land.room() - 92.0).abs() < 0.01);
    // Not even two short stations fit 112 m; six-car ones need 330 m.
    assert!(land.room() < two_stations_need(platform_for(SHORT_TRAIN)));
    assert!((two_stations_need(STATION_LENGTH) - 330.0).abs() < 0.01);
}

#[test]
fn shorter_trains_shorten_the_lines_stations_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    baseplate(&mut app);
    app.insert_transit_line(Mode::Metro);
    let line = app.edited_line().unwrap();
    assert_eq!(app.line_platform(), STATION_LENGTH);
    // A stop of the line at a station with today's long platforms.
    let station = app.world.create(ClassName::Station).unwrap();
    app.world
        .set_parent(station, Some(app.world.workspace()))
        .unwrap();
    let stop = app.world.create(ClassName::TransitStop).unwrap();
    app.world.set_parent(stop, Some(line)).unwrap();
    app.world
        .set_property(stop, "Station", Value::Instance(Some(station)))
        .unwrap();
    assert_eq!(number(&app, station, "PlatformLength"), STATION_LENGTH);

    app.use_trains(SHORT_TRAIN, Some(SHORT_SPEED));
    assert_eq!(number(&app, line, "Cars"), SHORT_TRAIN as f64);
    assert_eq!(number(&app, line, "Speed"), SHORT_SPEED);
    assert_eq!(number(&app, station, "PlatformLength"), platform_for(2));
    assert_eq!(app.line_platform(), platform_for(2));
    assert_eq!(app.road_options.line_speed, SHORT_SPEED);

    app.undo();
    assert_eq!(number(&app, line, "Cars"), 6.0);
    assert_eq!(number(&app, station, "PlatformLength"), STATION_LENGTH);
}

#[test]
fn a_station_another_lines_longer_trains_call_at_keeps_its_platforms() {
    let mut app = EditorApp::new(None);
    baseplate(&mut app);
    let station = app.world.create(ClassName::Station).unwrap();
    app.world
        .set_parent(station, Some(app.world.workspace()))
        .unwrap();
    let stop_at = |app: &mut EditorApp, line: InstanceId| {
        let stop = app.world.create(ClassName::TransitStop).unwrap();
        app.world.set_parent(stop, Some(line)).unwrap();
        app.world
            .set_property(stop, "Station", Value::Instance(Some(station)))
            .unwrap();
    };
    app.insert_transit_line(Mode::Metro);
    let long_line = app.edited_line().unwrap();
    stop_at(&mut app, long_line);
    app.insert_transit_line(Mode::Metro);
    let line = app.edited_line().unwrap();
    assert_ne!(line, long_line);
    stop_at(&mut app, line);

    app.use_trains(SHORT_TRAIN, Some(SHORT_SPEED));
    assert_eq!(number(&app, line, "Cars"), SHORT_TRAIN as f64);
    assert_eq!(number(&app, station, "PlatformLength"), STATION_LENGTH);
}

#[test]
fn make_the_land_bigger_grows_a_baseplate_until_two_stations_fit() {
    let mut app = EditorApp::new(None);
    let part = baseplate(&mut app);
    app.insert_transit_line(Mode::Metro);
    let need = two_stations_need(app.line_platform());
    let land = biggest_land(&app.world).unwrap();
    app.make_land_bigger(land, need);
    let grown = biggest_land(&app.world).unwrap();
    assert_eq!(grown.id, part);
    assert!(grown.room() >= need, "{grown:?} for {need} m");
    // Only along one side, its middle kept.
    assert!((grown.size[1] - 112.0).abs() < 0.01);
    app.undo();
    assert_eq!(biggest_land(&app.world).unwrap().size, land.size);
}
