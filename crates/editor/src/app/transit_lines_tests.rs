//! The Lines panel: a new line opens the panel with Add stops on, each
//! click in the Scene view adds the next stop as one undo step, and the
//! Scene view draws the line's route in its colour once its stops join.

use crate::history::Place;
use crate::viewport::line_tool::LineToolAction;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::transit::{self, Mode};
use axcenity_render::glam::Vec3;

use super::*;

fn railway(app: &mut EditorApp, from: f32, to: f32, station: &str) -> InstanceId {
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for x in [from, to] {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::DoubleTrack.properties() {
        app.world.set_property(path, name, value).unwrap();
    }
    let both = Value::EnumItem(EnumItem {
        enum_name: "TerrainPathPlatforms".to_owned(),
        item: "Both".to_owned(),
    });
    app.world.set_property(path, "Platforms", both).unwrap();
    app.world
        .set_property(path, "PlatformAt", Value::Number(0.5))
        .unwrap();
    app.world
        .set_property(path, "StationName", Value::String(station.to_owned()))
        .unwrap();
    path
}

fn stop_names(app: &EditorApp, line: InstanceId) -> Vec<String> {
    transit::line_route(&app.world, line)
        .stops
        .into_iter()
        .map(|s| s.name)
        .collect()
}

#[test]
fn a_new_line_takes_its_stops_from_clicks_and_draws_its_route() {
    let mut app = EditorApp::new(None);
    railway(&mut app, 0.0, 1000.0, "Elm Park");
    railway(&mut app, 1000.0, 2000.0, "Harbor Point");
    app.insert_transit_line(Mode::Metro);
    let line = app.edited_line().expect("the new line is selected");
    // Its panel is at the top of Properties (`app/tool_panel.rs`), not a
    // tab of its own.
    assert!(app.transit_in_use());
    assert!(!app.layout.is_open(crate::layout::Pane::Lines));
    assert!(app.transit.adding, "Add stops is on");
    let settings = transit::LineSettings::of(&app.world, line).unwrap();
    assert_eq!(settings.name, "Copper Line");
    assert_eq!(settings.mode, Mode::Metro);

    app.line_tool_action(LineToolAction::AddStop(Vec3::new(500.0, 0.0, 20.0)));
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(1500.0, 0.0, -20.0)));
    assert_eq!(app.edited_line(), Some(line), "the line stays selected");
    assert_eq!(stop_names(&app, line), ["Elm Park", "Harbor Point"]);
    let view = app.transit.view.clone().expect("the route is drawn");
    assert!(view.adding);
    assert_eq!(view.stops.len(), 2);
    assert_eq!(view.legs.len(), 2, "out and back");
    assert!(view.gaps.is_empty());
    assert_eq!(
        view.stations.len(),
        2,
        "each station is ringed while adding"
    );

    // Each stop was one undo step.
    app.undo();
    assert_eq!(stop_names(&app, line), ["Elm Park"]);
    app.redo();
    assert_eq!(stop_names(&app, line), ["Elm Park", "Harbor Point"]);

    // While adding, Esc puts Add stops away before it clears the
    // selection, like any other tool; a second Esc clears it.
    assert!(app.tool_armed());
    app.line_tool_action(LineToolAction::Done);
    assert!(!app.transit.adding);
    assert!(!app.tool_armed());
    assert_eq!(app.edited_line(), Some(line));
    // A second line gets the next made-up name.
    app.insert_transit_line(Mode::Train);
    let second = app.edited_line().unwrap();
    assert_ne!(second, line);
    assert_eq!(
        transit::LineSettings::of(&app.world, second).unwrap().name,
        "Teal Line"
    );
}

#[test]
fn stops_trade_places_and_gaps_are_drawn_where_no_railway_joins() {
    let mut app = EditorApp::new(None);
    railway(&mut app, 0.0, 1000.0, "Elm Park");
    // Not joined to the first: a gap of 200 units.
    railway(&mut app, 1200.0, 2000.0, "Harbor Point");
    app.insert_transit_line(Mode::Metro);
    let line = app.edited_line().unwrap();
    let a = app.add_transit_stop(Vec3::new(500.0, 0.0, 20.0)).unwrap();
    app.add_transit_stop(Vec3::new(1600.0, 0.0, 20.0)).unwrap();
    app.refresh_transit_view();
    let view = app.transit.view.clone().unwrap();
    assert!(view.legs.is_empty());
    assert_eq!(view.gaps.len(), 1);
    assert!(view.stops[1].problem);

    app.move_transit_stop(line, a, 1);
    assert_eq!(stop_names(&app, line), ["Harbor Point", "Elm Park"]);
    assert_eq!(
        crate::history::place_of(&app.world, a),
        Some(Place {
            parent: line,
            index: 1
        })
    );
    app.undo();
    assert_eq!(stop_names(&app, line), ["Elm Park", "Harbor Point"]);
}

#[test]
fn make_voice_lines_lists_each_announcement_without_one_and_needs_a_voice() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-transit-voices-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Voice Lines Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    railway(&mut app, 0.0, 1000.0, "Elm Park");
    railway(&mut app, 1000.0, 2000.0, "Harbor Point");
    app.insert_transit_line(Mode::Metro);
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(500.0, 0.0, 20.0)));
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(1500.0, 0.0, -20.0)));

    let unvoiced = app.unvoiced_announcements();
    let words: Vec<&str> = unvoiced.iter().map(|(w, _)| w.as_str()).collect();
    assert!(
        words.contains(&"A Copper Line train to Harbor Point is arriving."),
        "{words:?}"
    );
    assert!(words.contains(&"The next stop is Harbor Point, where this train ends."));
    let (_, first) = &unvoiced[0];
    assert!(first.starts_with(folder.join("assets/voice/transit")));

    // One that's made drops out of the list.
    std::fs::create_dir_all(first.parent().unwrap()).unwrap();
    std::fs::write(first, b"RIFF").unwrap();
    assert_eq!(app.unvoiced_announcements().len(), unvoiced.len() - 1);

    // With no voice installed it says so and makes nothing.
    app.make_voice_lines();
    assert!(!app.transit.voices.busy());
    assert!(app.transit.voices.problem.is_some());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn voice_lines_are_made_by_themselves_once_editing_stops_and_a_voice_is_installed() {
    use std::time::{Duration, Instant};
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-transit-voices-due-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Voice Lines Due").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    railway(&mut app, 0.0, 1000.0, "Elm Park");
    railway(&mut app, 1000.0, 2000.0, "Harbor Point");
    app.insert_transit_line(Mode::Metro);
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(500.0, 0.0, 20.0)));
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(1500.0, 0.0, -20.0)));
    let voice = [axcenity_voice::Model::Zonos];
    let now = Instant::now();
    let later = now + Duration::from_secs(4);
    // Stations still being clicked: the words may change, so not yet.
    assert!(app.transit.adding);
    assert!(!app.voice_lines_due(&voice, now));
    assert!(!app.voice_lines_due(&voice, later));
    app.end_transit_step();
    // It waits for nothing to have been edited for a moment.
    assert!(!app.voice_lines_due(&voice, now));
    assert!(app.voice_lines_due(&voice, later), "due once still");
    // No voice installed: never by itself.
    assert!(!app.voice_lines_due(&[], later));
    // Every line made: nothing to do.
    for (_, path) in app.unvoiced_announcements() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"RIFF").unwrap();
    }
    app.transit.voices.made += 1;
    assert_eq!(app.missing_voice_lines(), 0);
    assert!(!app.voice_lines_due(&voice, later));
    let _ = std::fs::remove_dir_all(&parent);
}

/// A town street along X from `from` to `to` units.
fn street(app: &mut EditorApp, from: f32, to: f32) {
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for x in [from, to] {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::Street.properties() {
        app.world.set_property(path, name, value).unwrap();
    }
}

#[test]
fn a_new_bus_line_takes_its_stops_from_clicks_beside_a_road_and_draws_its_route() {
    let mut app = EditorApp::new(None);
    street(&mut app, 0.0, 1000.0);
    app.insert_transit_line(Mode::Bus);
    let line = app.edited_line().expect("the new line is selected");
    assert!(app.transit.adding, "Add stops is on for a bus line too");
    let settings = transit::LineSettings::of(&app.world, line).unwrap();
    assert_eq!(settings.mode, Mode::Bus);
    app.refresh_transit_view();
    let view = app.transit.view.clone().unwrap();
    assert!(view.bus && view.adding);
    assert_eq!(view.tracks.len(), 1, "the street is where stops can go");

    app.line_tool_action(LineToolAction::AddStop(Vec3::new(150.0, 0.0, 10.0)));
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(850.0, 0.0, 10.0)));
    // Each click made a stop on the pavement and its other side across the
    // street, a little further along, as one undo step each.
    let stops = transit::stops_of(&app.world, line);
    assert_eq!(stops.len(), 4);
    assert_eq!(
        transit::bus_calls(&app.world, &stops),
        [vec![0, 1], vec![2, 3]]
    );
    let z = |app: &EditorApp, k: usize| match app.world.get(stops[k]).unwrap().property("Position")
    {
        Some(Value::Vector3(v)) => v.z,
        _ => f32::NAN,
    };
    assert!(z(&app, 0) > 6.0 && z(&app, 1) < -6.0, "on the pavements");
    let found = transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let view = app.transit.view.clone().expect("the route is drawn");
    assert_eq!(view.legs.len(), 2, "out and back");
    assert_eq!(view.stops.len(), 4);
    let numbers: Vec<&str> = view.stops.iter().map(|s| s.number.as_str()).collect();
    assert_eq!(
        numbers,
        ["1", "1", "2", "2"],
        "each side has its stop's number"
    );
    // Out along +X at the +Z kerb, back at the -Z.
    let route = found.route.unwrap();
    let called: Vec<usize> = route.legs[1].stops.iter().map(|s| s.stop).collect();
    assert_eq!(called, [3, 1]);
    // A side dragged moves; taken off, buses both ways use the other.
    app.line_tool_action(LineToolAction::MoveStop(3, Vec3::new(900.0, 0.0, -12.0)));
    assert_eq!(z(&app, 3), -12.0);
    app.remove_transit_stops(line, &[stops[3]]);
    let left = transit::stops_of(&app.world, line);
    assert_eq!(transit::bus_calls(&app.world, &left), [vec![0, 1], vec![2]]);
    app.undo();
    assert_eq!(
        transit::stops_of(&app.world, line).len(),
        4,
        "undone in one step"
    );
    // Quarry Road first: both its sides move together.
    app.move_bus_call(line, 1, -1);
    let moved = transit::stops_of(&app.world, line);
    assert_eq!(moved, [stops[2], stops[3], stops[0], stops[1]]);
    app.undo();
    assert_eq!(transit::stops_of(&app.world, line), stops);
    // A stop by no road says so.
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(500.0, 0.0, 400.0)));
    let found = transit::line_route(&app.world, line);
    assert!(
        found
            .problems
            .iter()
            .any(|p| p.text.contains("isn't by a road")),
        "{:?}",
        found.problems
    );
}

#[test]
fn clicks_on_bare_track_make_stations_and_a_click_too_near_one_says_why() {
    let mut app = EditorApp::new(None);
    let track = railway(&mut app, 0.0, 3000.0, "");
    app.world
        .set_property(
            track,
            "Platforms",
            Value::EnumItem(EnumItem {
                enum_name: "TerrainPathPlatforms".to_owned(),
                item: "None".to_owned(),
            }),
        )
        .unwrap();
    app.insert_transit_line(Mode::Metro);
    let line = app.edited_line().unwrap();
    let stations = |app: &EditorApp| {
        app.world
            .all_below(app.world.workspace(), |class| class == ClassName::Station)
    };

    // Each click on the track makes a Station there, the line's next stop.
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(800.0, 0.0, 0.0)));
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(2200.0, 0.0, 0.0)));
    assert_eq!(stations(&app).len(), 2);
    assert_eq!(stop_names(&app, line), ["Station 1", "Station 2"]);
    let found = transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    let out = &found.route.unwrap().legs[0];
    // Platforms both sides of the double track: the doors open on the
    // train's own track's side.
    assert!(out.stops.iter().all(|s| s.left_doors != s.right_doors));

    // A click on a station's platforms calls there; one just past its end
    // makes nothing, and the ghost says why.
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(2200.0 + 260.0, 0.0, 0.0)));
    assert_eq!(stop_names(&app, line).len(), 2);
    let click = transit::station_click(
        &app.world,
        glam_d(2200.0 + 260.0),
        axcenity_procedural::rail::station::STATION_LENGTH,
    );
    assert!(
        matches!(click, Some(transit::StationClick::Blocked { .. })),
        "{click:?}"
    );
    // A click on Station 1 adds nothing: a turn-back line's trains call
    // there both ways already.
    app.line_tool_action(LineToolAction::AddStop(Vec3::new(810.0, 0.0, 0.0)));
    assert_eq!(stop_names(&app, line), ["Station 1", "Station 2"]);
    assert_eq!(stations(&app).len(), 2, "no new station on a station");

    // A new station and its stop are one undo step.
    app.undo();
    assert_eq!(stop_names(&app, line), ["Station 1"]);
    assert_eq!(stations(&app).len(), 1);
}

fn glam_d(x: f32) -> axcenity_render::glam::DVec3 {
    axcenity_render::glam::DVec3::new(f64::from(x), 0.0, 0.0)
}

#[test]
fn finishing_the_track_in_step_one_puts_the_tool_down_and_starts_adding_stations() {
    let mut app = EditorApp::new(None);
    app.insert_transit_line(Mode::Metro);
    app.start_drawing_track();
    assert!(app.road_tool.is_some() && app.transit.drawing_track);
    // The panel is at the top of Properties, as drawing it marks.
    app.transit.in_properties = true;
    // Double-click or Enter, as step 1's card says.
    app.road_action(crate::viewport::road::RoadAction::Finish(vec![
        Vec3::new(-300.0, 0.0, 0.0),
        Vec3::new(300.0, 0.0, 0.0),
    ]));
    assert!(app.road_tool.is_none(), "the tool is put down");
    app.follow_transit_steps();
    assert!(!app.transit.drawing_track);
    assert_eq!(transit::railways(&app.world).len(), 1);
    assert!(app.transit.adding, "step 2 starts by itself");
}
