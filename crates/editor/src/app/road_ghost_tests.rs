//! The Draw Road tool's ghost (`app/road_ghost.rs`): the whole road a
//! click would lay, at its real height, blue or red.

use std::collections::HashSet;

use axcenity_core::spline::Elevation;
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::sloped_ground;
use super::*;
use crate::viewport::road::Blocked;

/// The sloped ground's height at `x`.
fn ground(x: f32) -> f32 {
    20.0 + x * 0.1
}

/// The draw items of what the road `path` laid, in the real world.
fn laid_items(app: &EditorApp, path: InstanceId) -> usize {
    let ids: HashSet<u64> = std::iter::once(path)
        .chain(app.world.descendants_iter(path))
        .flat_map(axcenity_scene::item_ids)
        .collect();
    let list =
        axcenity_scene::build_draw_list(&app.world, &app.assets, app.viewport.render_camera());
    list.items
        .iter()
        .filter(|item| item.id != 0 && ids.contains(&item.id))
        .count()
}

/// The ghost worked out now, in the frame (as in every test but the one
/// that makes it on its own thread).
fn update(app: &mut EditorApp) {
    app.update_road_ghost();
}

/// Draws with the Road tool from the ground at x -100 towards `hover`.
fn drawing_to(app: &mut EditorApp, hover: Vec3) {
    app.road_tool = Some(PathPreset::Road);
    let input = &mut app.viewport.road_tool;
    input.points = vec![Vec3::new(-100.0, ground(-100.0), 0.0)];
    input.hover = Some(hover);
}

#[test]
fn the_next_leg_of_a_raised_road_shows_as_a_ghost_of_what_it_lays_at_its_height() {
    let (mut app, _) = sloped_ground();
    assert_eq!(app.road_draw.elevation, Elevation::Automatic);
    // Nothing drawn yet: no ghost.
    app.road_tool = Some(PathPreset::Road);
    update(&mut app);
    assert!(app.viewport.road_ghost.ghost().is_none());

    // The next leg ends 10 over the ground (Page Up): the ghost is what
    // the click lays there, its bridge and all, blue.
    let hover = Vec3::new(0.0, ground(0.0) + 10.0, 0.0);
    drawing_to(&mut app, hover);
    update(&mut app);
    let ghost = app.viewport.road_ghost.ghost().expect("a ghost").clone();
    assert!(ghost.verdict.fits());
    assert!(ghost.hides.is_empty(), "nothing laid yet to hide");
    assert!(!ghost.pieces.is_empty());
    let shown = ghost.pieces.len();

    // It's what the click lays, piece for piece: its bridge and all.
    let start = app.viewport.road_tool.points[0];
    let path = app.draw_road(PathPreset::Road, &[start, hover]).unwrap();
    app.generate_frame();
    let names: Vec<String> = app
        .world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| app.world.get(id).unwrap().name().to_owned())
        .collect();
    assert!(names.iter().any(|n| n == "BridgeDeck"), "{names:?}");
    assert_eq!(shown, laid_items(&app, path));
}

#[test]
fn a_leg_that_cant_go_turns_the_whole_ghost_red_and_the_laid_road_hides_under_it() {
    let (mut app, _) = sloped_ground();
    let hover = Vec3::new(0.0, ground(0.0), 0.0);
    drawing_to(&mut app, hover);
    app.viewport.road_tool.blocked = Some(Blocked::Clearance {
        have: 3.0,
        need: 6.4,
    });
    update(&mut app);
    let ghost = app.viewport.road_ghost.ghost().expect("a ghost");
    assert!(!ghost.verdict.fits());
    assert!(!ghost.pieces.is_empty());

    // Laying as it's drawn: the road laid so far is drawn by the ghost,
    // which carries it on to the mouse.
    app.viewport.road_tool.blocked = None;
    let a = Vec3::new(-100.0, ground(-100.0), 0.0);
    app.road_action(crate::viewport::road::RoadAction::Lay(vec![a, hover]));
    let path = app.laying_road.expect("laying");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    app.viewport.road_tool.points = vec![a, hover];
    app.viewport.road_tool.hover = Some(Vec3::new(60.0, ground(60.0), 30.0));
    update(&mut app);
    let ghost = app.viewport.road_ghost.ghost().expect("a ghost");
    assert!(ghost.verdict.fits());
    assert_eq!(ghost.hides, vec![spline]);
    assert!(ghost.pieces.len() >= laid_items(&app, path));
    // The real road is as it was laid.
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);

    // The tool put away: no ghost.
    app.road_action(crate::viewport::road::RoadAction::Stop);
    update(&mut app);
    assert!(app.viewport.road_ghost.ghost().is_none());
}

#[test]
fn a_road_whose_point_is_dragged_is_drawn_as_its_ghost() {
    let (mut app, _) = sloped_ground();
    let points = [
        Vec3::new(-100.0, ground(-100.0), 0.0),
        Vec3::new(0.0, ground(0.0), 0.0),
        Vec3::new(100.0, ground(100.0), 0.0),
    ];
    let path = app.draw_road(PathPreset::Road, &points).unwrap();
    app.generate_frame();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let middle = crate::splines::points(&app.world, spline)[1];
    app.start_road_drag(middle);
    app.drag_road_point(middle, Vector3::new(0.0, ground(0.0), 20.0));
    update(&mut app);
    let ghost = app.viewport.road_ghost.ghost().expect("a ghost");
    assert_eq!(ghost.tints, vec![spline]);
    assert!(ghost.verdict.fits());
    assert!(ghost.pieces.is_empty(), "the road's own pieces are tinted");
    app.end_road_drag(middle);
    update(&mut app);
    assert!(app.viewport.road_ghost.ghost().is_none());
}

#[test]
fn the_ghost_is_made_on_a_thread_of_its_own_and_the_last_stays_till_its_ready() {
    // Paul, 2026-12-29: "the road tools are incredibly laggy". A road's
    // ghost takes about a third of a second in a town: no frame waits for
    // it.
    let (mut app, _) = sloped_ground();
    app.road_ghost_job.threaded_in_tests = true;
    let until_ready = |app: &mut EditorApp| {
        let began = std::time::Instant::now();
        while app.update_road_ghost().is_some() {
            assert!(began.elapsed().as_secs() < 300, "the ghost never came");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    };
    drawing_to(&mut app, Vec3::new(0.0, ground(0.0), 0.0));
    assert!(
        app.update_road_ghost().is_some(),
        "look again: it's being made"
    );
    assert!(app.viewport.road_ghost.ghost().is_none(), "not ready yet");
    until_ready(&mut app);
    let first = app
        .viewport
        .road_ghost
        .ghost()
        .expect("a ghost")
        .pieces
        .len();
    assert!(first > 0);
    let key = app.viewport.road_ghost.key();
    // The mouse moves on: the ghost before stays while the next is made.
    app.viewport.road_tool.hover = Some(Vec3::new(40.0, ground(40.0), 10.0));
    assert!(app.update_road_ghost().is_some());
    assert_eq!(app.viewport.road_ghost.key(), key);
    assert_eq!(
        app.viewport.road_ghost.ghost().map(|g| g.pieces.len()),
        Some(first)
    );
    until_ready(&mut app);
    assert_ne!(app.viewport.road_ghost.key(), key, "the next one came");
    assert!(
        app.viewport
            .road_ghost
            .ghost()
            .is_some_and(|g| !g.pieces.is_empty())
    );
    // Put away, nothing is shown or made.
    app.road_tool = None;
    assert!(app.update_road_ghost().is_none());
    assert!(app.viewport.road_ghost.ghost().is_none());
}
