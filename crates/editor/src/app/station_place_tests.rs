//! Insert ▸ Station placed with a click (`station_place.rs`).

use axcenity_core::{ClassName, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_procedural::rail::station::{STATION_GAP, stations_on};
use axcenity_render::glam::Vec3;

use super::super::*;
use super::StationPlan;

/// A double track through `points` (x, z), its TerrainPath.
fn track(app: &mut EditorApp, points: &[(f32, f32)]) -> InstanceId {
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let path = app.world.create(ClassName::TerrainPath).unwrap();
    app.world.set_parent(path, Some(spline)).unwrap();
    for (name, value) in PathPreset::DoubleTrack.properties() {
        app.world.set_property(path, name, value).unwrap();
    }
    path
}

fn stations(app: &EditorApp) -> Vec<InstanceId> {
    let workspace = app.world.workspace();
    app.world
        .all_below(workspace, |class| class == ClassName::Station)
}

/// What a click at (x, z) places, and places it.
fn click(app: &mut EditorApp, x: f32, z: f32) -> Option<StationPlan> {
    let plan = app.station_plan(Vec3::new(x, 0.0, z));
    app.transit.placing_station.as_mut().unwrap().plan = plan.clone();
    app.place_station();
    plan
}

/// Paul (2026-12-30): a station inserted on a track overlapped the one
/// already there. Now it's placed with a click, never on top of another.
#[test]
fn a_station_placed_on_another_goes_beside_it_on_the_track_picked_and_one_undo_takes_it() {
    let mut app = EditorApp::new(None);
    let main = track(&mut app, &[(0.0, 0.0), (3000.0, 0.0)]);
    let side = track(&mut app, &[(0.0, 500.0), (3000.0, 500.0)]);
    app.history.seal();
    app.arm_station(PathPreset::Railway);
    assert!(app.transit.placing_station.is_some());
    // The first where it's clicked.
    assert!(
        matches!(click(&mut app, 1000.0, 5.0), Some(StationPlan::On { railway, .. }) if railway == main)
    );
    assert_eq!(stations(&app).len(), 1);
    // A second clicked on the first: beside it, clear by the gap.
    app.arm_station(PathPreset::Railway);
    click(&mut app, 1010.0, 0.0);
    assert_eq!(stations(&app).len(), 2);
    app.generate_frame();
    let on = stations_on(&app.world, main);
    assert_eq!(on.len(), 2, "{on:?}");
    let apart = (on[1].from - on[0].to).max(on[0].from - on[1].to);
    assert!(apart >= STATION_GAP / 0.35 - 0.1, "{apart} units apart");
    // One undo takes the second away.
    app.undo();
    assert_eq!(stations(&app).len(), 1);
    // With the side track selected, a click by the main one goes on it.
    app.select_from_viewport(Some(side));
    app.arm_station(PathPreset::Railway);
    assert!(
        matches!(click(&mut app, 2000.0, 0.0), Some(StationPlan::On { railway, .. }) if railway == side)
    );
}

/// The 2026-12-31 walk: Insert ▸ Station clicked on Station 1, with
/// stations either side of it, said "no room… Draw more track" on a
/// track with room further along. It says Station 1 is already there.
#[test]
fn a_station_clicked_on_one_with_no_room_beside_it_says_its_already_there() {
    let mut app = EditorApp::new(None);
    track(&mut app, &[(0.0, 0.0), (6000.0, 0.0)]);
    app.history.seal();
    for _ in 0..3 {
        app.arm_station(PathPreset::Railway);
        click(&mut app, 3000.0, 0.0);
    }
    assert_eq!(stations(&app).len(), 3);
    app.generate_frame();
    // Both sides of Station 1 are taken: nowhere beside it.
    app.arm_station(PathPreset::Railway);
    match click(&mut app, 3000.0, 0.0) {
        Some(StationPlan::Blocked { why, .. }) => {
            assert!(why.contains("Station 1 is already here"), "{why}");
            assert!(why.contains("further along"), "{why}");
            assert!(!why.contains("Draw more track"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(stations(&app).len(), 3);
}

#[test]
fn away_from_every_track_a_station_comes_with_a_track_of_its_own() {
    let mut app = EditorApp::new(None);
    track(&mut app, &[(0.0, -3000.0), (0.0, 3000.0)]);
    app.history.seal();
    // The camera looks along -Z, so its own track runs along X.
    app.viewport
        .look_at(Vec3::new(2000.0, 300.0, 400.0), Vec3::new(2000.0, 0.0, 0.0));
    app.arm_station(PathPreset::DoubleTrack);
    let tracks = |app: &EditorApp| {
        let workspace = app.world.workspace();
        app.world
            .all_below(workspace, |class| class == ClassName::TerrainPath)
            .len()
    };
    match click(&mut app, 2000.0, 0.0) {
        Some(StationPlan::OwnTrack { ends, .. }) => {
            assert!((ends[0].z - ends[1].z).abs() < 1e-3, "{ends:?}");
            assert!((ends[0].x - ends[1].x).abs() > 400.0, "{ends:?}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(tracks(&app), 2);
    assert_eq!(stations(&app).len(), 1);
    // Its own track and the station, one undo step.
    app.undo();
    assert_eq!((tracks(&app), stations(&app).len()), (1, 0));
    // Where its own track would cross another: refused, and why.
    app.arm_station(PathPreset::DoubleTrack);
    match click(&mut app, 150.0, 0.0) {
        Some(StationPlan::Blocked { why, .. }) => assert!(why.contains("another track"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(stations(&app).len(), 0);
}

/// The 2026-12-30 walk: in Add stations, a click on Station 1 after
/// Station 2 added it again as stop 3, and the line then said "No
/// railway joins Station 2 to Station 1". A turn-back line calls at
/// each station both ways, so it adds nothing and says why.
#[test]
fn add_stations_doesnt_add_a_station_the_line_already_calls_at() {
    let end = 1600.0 / 0.35;
    let mut app = crate::app::transit_pill_tests::adding_on_a_track(end, "station-again");
    let line = app.edited_line().unwrap();
    let first = Vec3::new(end * 0.2, 0.0, 0.0);
    app.add_transit_stop(first).expect("station 1");
    app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
        .expect("station 2");
    app.refresh_transit_view();
    // The pointer on Station 1: the ghost says it's already stop 1.
    app.viewport.line_tool.point_at_track(first);
    app.follow_station_ghost();
    let ghost = app.transit.view.as_ref().unwrap().ghost.clone().unwrap();
    assert!(!ghost.fits, "{}", ghost.words);
    assert!(ghost.words.contains("already stop 1"), "{}", ghost.words);
    // A click adds nothing, and the line still finds its route.
    assert!(app.add_transit_stop(first).is_none());
    assert_eq!(
        axcenity_procedural::transit::stops_of(&app.world, line).len(),
        2
    );
    let found = axcenity_procedural::transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
}

/// The 2026-12-31 walk: a station placed between two of a line's said
/// "No line stops here yet. Pick a line, then click this station", a step
/// to find. Its card offers the line on its track, and one click adds
/// it between the two, as one undo step.
#[test]
fn a_placed_stations_card_adds_it_to_the_line_on_its_track_in_its_place() {
    let end = 1600.0 / 0.35;
    let mut app = crate::app::transit_pill_tests::adding_on_a_track(end, "station-add-to-line");
    let line = app.edited_line().unwrap();
    app.add_transit_stop(Vec3::new(end * 0.2, 0.0, 0.0))
        .expect("station 1");
    app.add_transit_stop(Vec3::new(end * 0.8, 0.0, 0.0))
        .expect("station 2");
    let at_stops = |app: &EditorApp| -> Vec<InstanceId> {
        axcenity_procedural::transit::stops_of(&app.world, line)
            .into_iter()
            .filter_map(|stop| match app.world.get(stop)?.property("Station") {
                Some(Value::Instance(Some(at))) => Some(*at),
                _ => None,
            })
            .collect()
    };
    let ends = at_stops(&app);
    assert_eq!(ends.len(), 2);
    // Insert ▸ Station between them: no line stops there yet.
    app.select_from_viewport(None);
    app.arm_station(PathPreset::Railway);
    assert!(matches!(
        click(&mut app, end * 0.5, 0.0),
        Some(StationPlan::On { .. })
    ));
    let middle = app.picked_station().expect("the new station is picked");
    assert!(app.stop_lines(middle).is_empty());
    assert_eq!(app.lines_on_its_track(middle), vec![line]);
    // Its card's button: between the two, and the line still runs.
    app.history.seal();
    app.add_station_to_line(middle, line).expect("added");
    assert_eq!(at_stops(&app), vec![ends[0], middle, ends[1]]);
    assert_eq!(app.stop_lines(middle).len(), 1);
    assert!(app.lines_on_its_track(middle).is_empty());
    let found = axcenity_procedural::transit::line_route(&app.world, line);
    assert!(found.problems.is_empty(), "{:?}", found.problems);
    app.undo();
    assert_eq!(at_stops(&app), ends);
}

/// Past the line's last station, it goes after it; before its first,
/// before it.
#[test]
fn a_station_added_from_its_card_goes_where_the_line_grows_least() {
    assert_eq!(super::super::transit_station_card::best_place(&[], 5.0), 0);
    let alongs = [100.0, 500.0, 900.0];
    assert_eq!(super::super::transit_station_card::best_place(&alongs, 0.0), 0);
    assert_eq!(super::super::transit_station_card::best_place(&alongs, 300.0), 1);
    assert_eq!(super::super::transit_station_card::best_place(&alongs, 700.0), 2);
    assert_eq!(super::super::transit_station_card::best_place(&alongs, 1200.0), 3);
}
