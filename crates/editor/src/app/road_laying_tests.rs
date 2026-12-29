//! Roads laid in the background (`app/road_laying.rs`, Paul 2026-12-29:
//! each click froze the editor for seconds in a town): a leg's click
//! returns before its road is made, and undo, a second edit, Play and
//! saving while it's being made all end with the road as its points say.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axcenity_core::TerrainData;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::*;

/// An editor with a project open, a flat terrain at Y 10 and roads laid
/// in the background as the editor lays them.
fn app_laying(name: &str) -> (EditorApp, PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-road-laying-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Road Laying").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    assert!(app.project.is_some(), "the project opens");
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    let _ = app
        .world
        .set_property(terrain, "Position", Value::Vector3(Vector3::default()));
    let _ = app.world.set_property(
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    app.world
        .set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.6).unwrap()));
    app.history.seal();
    app.lay_roads_in_tests = true;
    (app, parent)
}

fn at(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, 10.0, z)
}

fn pieces(app: &EditorApp, path: InstanceId) -> Vec<InstanceId> {
    axcenity_core::spline::made_children(&app.world, path)
}

/// Where each piece `path` made in `world` is, in order.
fn places(world: &World, path: InstanceId) -> Vec<String> {
    axcenity_core::spline::made_children(world, path)
        .into_iter()
        .map(|piece| {
            let piece = world.get(piece).unwrap();
            format!("{} {:?}", piece.name(), piece.property("Position"))
        })
        .collect()
}

/// Frames till no road is being made (a minute at most).
fn wait_till_made(app: &mut EditorApp) {
    let began = Instant::now();
    while !app.generators.roads_being_made().is_empty() {
        assert!(began.elapsed() < Duration::from_secs(60), "never made");
        std::thread::sleep(Duration::from_millis(10));
        app.generate_frame();
    }
}

/// What the roads in `app` would be made as from nothing, in the frame.
fn made_from_nothing(app: &EditorApp, path: InstanceId) -> Vec<String> {
    let mut world = app.world.clone();
    let mut generators = axcenity_procedural::Generators::default();
    generators.update(&mut world, &app.assets);
    places(&world, path)
}

#[test]
fn a_laid_leg_returns_before_its_road_is_made_and_shows_its_outline_till_then() {
    let (mut app, folder) = app_laying("click");
    let path = app
        .lay_more(PathPreset::Street, &[at(-60.0, 0.0), at(0.0, 0.0)], false)
        .expect("a road");
    assert_eq!(app.generators.roads_being_made(), vec![path]);
    assert!(pieces(&app, path).is_empty(), "the click didn't wait");
    assert!(app.update_roads_being_made().is_some(), "looked at again");
    let outline = &app.viewport.roads_being_made;
    assert_eq!(outline.len(), 1);
    assert_eq!(outline[0].path, path);
    assert!(
        outline[0].outline.line.len() > 10,
        "outlined along its length"
    );
    wait_till_made(&mut app);
    assert!(!pieces(&app, path).is_empty(), "made");
    assert!(app.update_roads_being_made().is_none());
    assert!(app.viewport.roads_being_made.is_empty(), "the outline goes");
    assert_eq!(places(&app.world, path), made_from_nothing(&app, path));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn undoing_a_leg_still_being_made_leaves_the_road_as_it_was() {
    let (mut app, folder) = app_laying("undo");
    let legs = [at(-60.0, 0.0), at(0.0, 0.0), at(40.0, 40.0)];
    let path = app.lay_more(PathPreset::Street, &legs[..2], false).unwrap();
    wait_till_made(&mut app);
    app.history.seal();
    let was = pieces(&app, path);
    let places_were = places(&app.world, path);
    app.lay_more(PathPreset::Street, &legs, false);
    assert_eq!(app.generators.roads_being_made(), vec![path]);
    assert_eq!(pieces(&app, path), was, "its pieces stay while it's made");
    app.undo();
    app.generate_frame();
    assert!(
        app.generators.roads_being_made().is_empty(),
        "nothing more to make"
    );
    wait_till_made(&mut app);
    assert_eq!(places(&app.world, path), places_were);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_second_leg_laid_while_the_first_is_made_ends_with_both() {
    let (mut app, folder) = app_laying("second");
    let legs = [at(-60.0, 0.0), at(0.0, 0.0), at(40.0, 40.0)];
    let path = app.lay_more(PathPreset::Street, &legs[..2], false).unwrap();
    assert_eq!(app.generators.roads_being_made(), vec![path]);
    app.lay_more(PathPreset::Street, &legs, false);
    wait_till_made(&mut app);
    assert_eq!(
        crate::splines::points(&app.world, app.world.get(path).unwrap().parent().unwrap()).len(),
        3
    );
    assert_eq!(places(&app.world, path), made_from_nothing(&app, path));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn play_and_saving_wait_for_a_road_being_made() {
    let (mut app, folder) = app_laying("play");
    let path = app
        .lay_more(PathPreset::Street, &[at(-60.0, 0.0), at(0.0, 0.0)], false)
        .unwrap();
    assert_eq!(app.generators.roads_being_made(), vec![path]);
    assert!(app.save(), "saved");
    assert!(app.generators.roads_being_made().is_empty(), "made first");
    let saved = places(&app.world, path);
    assert!(!saved.is_empty());
    assert_eq!(saved, made_from_nothing(&app, path));

    app.lay_more(
        PathPreset::Street,
        &[at(-60.0, 0.0), at(0.0, 0.0), at(40.0, 40.0)],
        false,
    );
    assert_eq!(app.generators.roads_being_made(), vec![path]);
    let editing = places(&app.world, path);
    app.play();
    assert!(app.play.is_some(), "Play started");
    let game = shown(&app.world, &app.play);
    let played = places(game, path);
    assert_ne!(
        played, editing,
        "the game has the road as laid, not as it was"
    );
    app.stop();
    assert_eq!(places(&app.world, path), played);
    let _ = std::fs::remove_dir_all(&folder);
}
