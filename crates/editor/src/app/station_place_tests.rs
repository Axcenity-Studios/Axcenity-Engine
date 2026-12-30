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
