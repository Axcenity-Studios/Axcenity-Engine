//! Drawing onto roads already there (`app/roads.rs` `lay_more`): a
//! drawing begun at a road's end, or finished on one, carries that road
//! on as one road (no junction between); and a new drawing never takes
//! the place of a road drawn before.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::road::RoadAction;

fn on_ground(app: &EditorApp, terrain: InstanceId, x: f32, z: f32) -> Vec3 {
    Vec3::new(x, ground_at(app, terrain, x, z), z)
}

/// Every road (TerrainPath) in the place.
fn roads(app: &EditorApp) -> Vec<InstanceId> {
    app.world.all_below(app.world.workspace(), |class| {
        class == ClassName::TerrainPath
    })
}

/// Where the points of `path`'s Spline are, in order.
fn line_of(app: &EditorApp, path: InstanceId) -> Vec<Vec3> {
    let spline = app.world.get(path).unwrap().parent().unwrap();
    crate::splines::points(&app.world, spline)
        .into_iter()
        .map(|id| {
            let at = app
                .world
                .get(id)
                .unwrap()
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap();
            Vec3::new(at.x, at.y, at.z)
        })
        .collect()
}

fn near(a: Vec3, b: Vec3) -> bool {
    Vec2::new(a.x - b.x, a.z - b.z).length() < 0.05
}

use axcenity_render::glam::Vec2;

#[test]
fn a_road_drawn_on_from_another_roads_end_carries_it_on_as_one_road() {
    let (mut app, terrain) = sloped_ground();
    let b = app
        .draw_road(
            PathPreset::Street,
            &[
                on_ground(&app, terrain, 0.0, -90.0),
                on_ground(&app, terrain, 0.0, -20.0),
            ],
        )
        .unwrap();
    app.history.seal();
    app.road_tool = Some(PathPreset::Street);
    // On from its last point at a slight angle, a leg at a time (as Paul
    // joined two road ends, 2026-12-29).
    let start = line_of(&app, b)[1];
    let next = on_ground(&app, terrain, 12.0, 40.0);
    app.road_action(RoadAction::Lay(vec![start, next]));
    assert_eq!(
        roads(&app),
        vec![b],
        "one road, not a second one meeting it"
    );
    let further = on_ground(&app, terrain, 30.0, 90.0);
    app.road_action(RoadAction::Finish(vec![start, next, further]));
    app.history.seal();
    assert_eq!(roads(&app), vec![b]);
    let line = line_of(&app, b);
    assert_eq!(line.len(), 4, "{line:?}");
    assert!(near(line[1], start) && near(line[2], next) && near(line[3], further));
    assert_eq!(app.history.undo_label(), Some("Extend Street"));
    // On from its first point: the new points go before it, outward.
    let first = line[0];
    let out = on_ground(&app, terrain, -10.0, -110.0);
    app.road_action(RoadAction::Finish(vec![first, out]));
    let line = line_of(&app, b);
    assert_eq!(roads(&app), vec![b]);
    assert_eq!(line.len(), 5, "{line:?}");
    assert!(near(line[0], out) && near(line[1], first));
    // One undo puts it back as it was.
    app.undo();
    assert_eq!(line_of(&app, b).len(), 4);
}

#[test]
fn a_road_drawn_to_another_roads_end_takes_it_in_as_one_road() {
    let (mut app, terrain) = sloped_ground();
    let a = app
        .draw_road(
            PathPreset::Street,
            &[
                on_ground(&app, terrain, 0.0, -90.0),
                on_ground(&app, terrain, 0.0, -20.0),
            ],
        )
        .unwrap();
    let c = app
        .draw_road(
            PathPreset::Street,
            &[
                on_ground(&app, terrain, 40.0, 90.0),
                on_ground(&app, terrain, 20.0, 30.0),
            ],
        )
        .unwrap();
    app.history.seal();
    let c_spline = app.world.get(c).unwrap().parent().unwrap();
    app.road_tool = Some(PathPreset::Street);
    let start = line_of(&app, a)[1];
    let mid = on_ground(&app, terrain, 10.0, 5.0);
    let end = line_of(&app, c)[1];
    app.road_action(RoadAction::Lay(vec![start, mid]));
    app.road_action(RoadAction::Finish(vec![start, mid, end]));
    assert_eq!(roads(&app), vec![a], "one road from end to end");
    assert!(
        app.world.get(c_spline).is_none(),
        "the other's Spline is gone"
    );
    let line = line_of(&app, a);
    assert_eq!(line.len(), 5, "{line:?}");
    assert!(near(line[3], end) && near(line[4], on_ground(&app, terrain, 40.0, 90.0)));
}

#[test]
fn a_road_drawn_after_the_last_was_put_away_never_takes_another_roads_place() {
    let (mut app, terrain) = sloped_ground();
    app.road_tool = Some(PathPreset::Street);
    let a: Vec<Vec3> = [-90.0, -40.0, 10.0]
        .iter()
        .map(|&z| on_ground(&app, terrain, -40.0, z))
        .collect();
    app.road_action(RoadAction::Lay(a[..2].to_vec()));
    app.road_action(RoadAction::Lay(a.clone()));
    let first = roads(&app);
    assert_eq!(first.len(), 1);
    let was = line_of(&app, first[0]);
    // Put away without finishing (Backspace to nothing, or another mode):
    // the next drawing, elsewhere, is a road of its own.
    app.viewport.road_tool.stop();
    let b = [
        on_ground(&app, terrain, 50.0, -60.0),
        on_ground(&app, terrain, 60.0, 40.0),
    ];
    app.road_action(RoadAction::Lay(b.to_vec()));
    let now = roads(&app);
    assert_eq!(now.len(), 2, "the road drawn before is still there");
    assert_eq!(line_of(&app, first[0]), was);
}

#[test]
fn a_leg_taken_back_while_laying_gives_back_its_ground() {
    let (mut app, terrain) = sloped_ground();
    app.road_tool = Some(PathPreset::Street);
    let a: Vec<Vec3> = [-90.0, -20.0, 60.0]
        .iter()
        .map(|&z| on_ground(&app, terrain, 30.0, z))
        .collect();
    app.road_action(RoadAction::Lay(a[..2].to_vec()));
    app.road_action(RoadAction::Lay(a.clone()));
    let land = ground_at(&app, terrain, 36.0, 100.0);
    let laid = ground_at(&app, terrain, 36.0, 60.0);
    assert!((laid - land).abs() > 0.1, "the last leg levelled its strip");
    // Backspace takes the last leg back: the road ends where it did.
    app.road_action(RoadAction::Lay(a[..2].to_vec()));
    let path = roads(&app)[0];
    assert_eq!(line_of(&app, path).len(), 2);
    let back = ground_at(&app, terrain, 36.0, 60.0);
    assert!(
        (back - land).abs() < 0.05,
        "the ground under the leg taken back is the land again: {back}"
    );
}

#[test]
fn the_ghost_of_a_road_drawn_on_from_an_end_shows_the_road_it_carries_on() {
    let (mut app, terrain) = sloped_ground();
    let b = app
        .draw_road(
            PathPreset::Street,
            &[
                on_ground(&app, terrain, 0.0, -90.0),
                on_ground(&app, terrain, 0.0, -20.0),
            ],
        )
        .unwrap();
    app.generate_frame();
    let spline = app.world.get(b).unwrap().parent().unwrap();
    app.road_tool = Some(PathPreset::Street);
    app.viewport.road_tool.points = vec![line_of(&app, b)[1]];
    let hover = on_ground(&app, terrain, 12.0, 40.0);
    app.viewport.road_tool.hover = Some(hover);
    app.road_ghost_pace = Default::default();
    app.update_road_ghost();
    let ghost = app.viewport.road_ghost.ghost().expect("a ghost");
    assert!(!ghost.pieces.is_empty());
    assert_eq!(
        ghost.hides,
        vec![spline],
        "it shows the whole road carried on"
    );
}
