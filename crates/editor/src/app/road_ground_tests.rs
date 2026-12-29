//! The ground a road leaves when it's deleted or a point is dragged away
//! (`app/road_ground.rs`): put back between the land either side, in the
//! same undo step.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// The land of `sloped_ground` at world X: 0.1 a unit from 20 at X = 0,
/// placed by the terrain (its middle height at world 0, 100 units tall).
fn land(app: &EditorApp, terrain: InstanceId, x: f32) -> f32 {
    // Far from any road, the land's own height at this X.
    ground_at(app, terrain, x, 120.0)
}

/// The most the ground within 20 units of X = `x` (Z -30 to 30) is off the
/// land.
fn off_land(app: &EditorApp, terrain: InstanceId, x: f32) -> f32 {
    let mut most = 0.0_f32;
    for dx in (-20..=20).step_by(2) {
        for z in (-30..=30).step_by(5) {
            let at = x + dx as f32;
            let off = ground_at(app, terrain, at, z as f32) - land(app, terrain, at);
            most = most.max(off.abs());
        }
    }
    most
}

/// A Street along Z at X = 0, across the slope (the land is level along
/// it), so its Apply levels it across, cutting the uphill side and filling
/// the downhill one.
fn road_across(app: &mut EditorApp, terrain: InstanceId) -> (InstanceId, InstanceId) {
    let y = land(app, terrain, 0.0);
    let line = [
        Vec3::new(0.0, y, -60.0),
        Vec3::new(0.0, y, 0.0),
        Vec3::new(0.0, y, 60.0),
    ];
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    app.history.seal();
    (path, spline)
}

#[test]
fn deleting_a_road_lays_its_ground_back_in_the_same_step() {
    let (mut app, terrain) = sloped_ground();
    let (path, _) = road_across(&mut app, terrain);
    let applied = off_land(&app, terrain, 0.0);
    assert!(applied > 0.5, "the road levelled its strip: {applied}");
    app.select_from_viewport(Some(path));
    app.delete_selected();
    let left = off_land(&app, terrain, 0.0);
    assert!(left < 0.1, "{left} off the land after the road went");
    assert_eq!(
        app.history.undo_label().map(|l| l.starts_with("Delete")),
        Some(true)
    );
    // One undo brings back the road and its levelled strip.
    app.undo();
    assert!(app.world.get(path).and_then(|p| p.parent()).is_some());
    assert!((off_land(&app, terrain, 0.0) - applied).abs() < 1e-3);
}

/// A raised road over bumpy ground (Paul 2026-12-29: "When deleting
/// elevated roads it should also remove the terrain that it laid on. It
/// should also regrow trees if it removed any"): its embankment, its
/// ramps and the trees it cleared all go back exactly as they were, as one
/// undo step.
#[test]
fn deleting_a_raised_road_puts_back_the_ground_and_trees_it_was_laid_on() {
    use std::sync::Arc;
    let (mut app, terrain) = sloped_ground();
    // Bumps a straight line between banks couldn't give back, and two
    // painted trees: one in the road's way, one well off it.
    let mut data = axcenity_core::TerrainData::clone(app.world.terrain(terrain).unwrap());
    let all = data.bounds();
    for (i, height) in data.heights_mut_in(all).iter_mut().enumerate() {
        *height += 0.004 * ((i % 5) as f32 - 2.0);
    }
    for x in [64.0, 20.0] {
        data.foliage_mut().push(axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Model("assets/trees/Oak.glb".to_owned()),
            x,
            z: 64.0,
            yaw: 0.0,
            scale: 1.0,
            collide: true,
            lean: 0.0,
            sink: 0.0,
            shadow: true,
        });
    }
    app.world.set_terrain(terrain, Arc::new(data));
    app.history.seal();
    let before = axcenity_core::TerrainData::clone(app.world.terrain(terrain).unwrap());
    // Along Z at X = 0, raised 6 over the ground in its middle (Page Up,
    // Automatic): ramps of raised earth up from the ground at each end.
    let y = land(&app, terrain, 0.0);
    let line = [
        Vec3::new(0.0, y, -80.0),
        Vec3::new(0.0, y + 6.0, -20.0),
        Vec3::new(0.0, y + 6.0, 20.0),
        Vec3::new(0.0, y, 80.0),
    ];
    let path = app.draw_road(PathPreset::Road, &line).expect("a road");
    app.generate_frame();
    app.history.seal();
    let laid = app.world.terrain(terrain).unwrap().clone();
    let raised = laid
        .heights()
        .iter()
        .zip(before.heights())
        .map(|(a, b)| (a - b) * 100.0)
        .fold(0.0_f32, f32::max);
    assert!(raised > 3.0, "it laid raised earth: {raised}");
    assert_eq!(laid.foliage().len(), 1, "it cleared the tree in its way");

    app.select_from_viewport(Some(path));
    app.delete_selected();
    let after = app.world.terrain(terrain).unwrap();
    assert_eq!(after.heights(), before.heights(), "every bump as it was");
    assert_eq!(after.paint(), before.paint(), "and its paint");
    assert_eq!(after.foliage().len(), 2, "the tree grew back");
    assert!(after.foliage().contains(&before.foliage()[0]));
    assert!(after.kept_ground().is_empty());
    assert_eq!(
        app.history.undo_label().map(|l| l.starts_with("Delete")),
        Some(true)
    );
    // One undo brings back the road and its raised earth.
    app.undo();
    assert!(app.world.get(path).and_then(|p| p.parent()).is_some());
    assert_eq!(
        app.world.terrain(terrain).unwrap().heights(),
        laid.heights()
    );
}

#[test]
fn a_dragged_point_shows_its_road_blue_or_red_and_goes_back_from_a_shape_that_cant_be_built() {
    let (mut app, terrain) = sloped_ground();
    let (_, spline) = road_across(&mut app, terrain);
    let points = crate::splines::points(&app.world, spline);
    let middle = points[1];
    let was = app.world.get(middle).unwrap().property("Position").cloned();
    let label = app.history.undo_label().map(str::to_owned);
    let y = land(&app, terrain, 0.0);
    app.spline_action(SplineAction::Pick(middle));
    // A little to the side: it fits, drawn blue.
    app.spline_action(SplineAction::Move {
        point: middle,
        to: Vec3::new(8.0, y + 0.8, 0.0),
    });
    let fits = app
        .viewport
        .road_reshaping
        .clone()
        .expect("the road's strip");
    assert!(fits.line.len() > 100 && fits.half > 3.0);
    assert_eq!(fits.blocked, None);
    // Nearly onto the first point: the road would fold back on itself.
    app.spline_action(SplineAction::Move {
        point: middle,
        to: Vec3::new(3.0, y, -57.0),
    });
    let red = app.viewport.road_reshaping.clone().unwrap();
    assert!(red.blocked.is_some(), "{red:?}");
    // Let go there: the point goes back, and no step is kept.
    app.spline_action(SplineAction::Moved(middle));
    assert!(app.viewport.road_reshaping.is_none());
    assert_eq!(
        app.world.get(middle).unwrap().property("Position").cloned(),
        was
    );
    assert_eq!(app.history.undo_label().map(str::to_owned), label);
}

#[test]
fn a_bridge_dragged_too_low_over_another_road_says_how_much_room_it_needs() {
    let (mut app, terrain) = sloped_ground();
    // A Street on the ground along Z at X = 0.
    road_across(&mut app, terrain);
    // Another along X over it, a bridge all along at one height.
    let y = land(&app, terrain, 0.0) + 8.0;
    let line = [
        Vec3::new(-60.0, y, 0.0),
        Vec3::new(0.0, y, 0.0),
        Vec3::new(60.0, y, 0.0),
    ];
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let points = crate::splines::points(&app.world, spline);
    for (&point, at) in points.iter().zip(line) {
        let world = &mut app.world;
        world
            .set_property(
                point,
                "Position",
                Value::Vector3(Vector3::new(at.x, at.y, at.z)),
            )
            .unwrap();
        world
            .set_property(
                point,
                "Elevation",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "RoadElevation".to_owned(),
                    item: "Bridge".to_owned(),
                }),
            )
            .unwrap();
    }
    app.history.seal();
    // Dragged along itself, still 8 units over the Street: red, saying
    // how much room it has and needs.
    app.spline_action(SplineAction::Pick(points[1]));
    app.spline_action(SplineAction::Move {
        point: points[1],
        to: Vec3::new(4.0, y, 0.0),
    });
    let reshaping = app.viewport.road_reshaping.clone().expect("the strip");
    assert!(
        matches!(
            reshaping.blocked,
            Some(crate::viewport::road::Blocked::Clearance { have, need })
                if (have - 8.0).abs() < 0.5 && need > have
        ),
        "{:?}",
        reshaping.blocked
    );
}

#[test]
fn a_roads_own_pieces_are_skipped_when_its_point_is_dragged_over_them() {
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_across(&mut app, terrain);
    app.generate_frame();
    let pieces = axcenity_core::spline::made_children(&app.world, path);
    assert!(!pieces.is_empty());
    for piece in pieces {
        assert!(crate::splines::built_by_road_of(&app.world, piece, spline));
        assert!(!crate::splines::built_by_road_of(&app.world, piece, path));
    }
    assert!(!crate::splines::built_by_road_of(
        &app.world, terrain, spline
    ));
}

#[test]
fn dragging_a_roads_point_away_lays_the_old_ground_back_and_the_new_down() {
    let (mut app, terrain) = sloped_ground();
    let (_, spline) = road_across(&mut app, terrain);
    let points = crate::splines::points(&app.world, spline);
    let before = off_land(&app, terrain, 0.0);
    // The whole road dragged 70 units along X (up the slope), a point at
    // a time.
    let y = land(&app, terrain, 70.0);
    for (&point, z) in points.iter().zip([-60.0, 0.0, 60.0]) {
        app.spline_action(SplineAction::Pick(point));
        for step in 1..=5 {
            app.spline_action(SplineAction::Move {
                point,
                to: Vec3::new(step as f32 * 14.0, y, z),
            });
        }
        app.spline_action(SplineAction::Moved(point));
        app.history.seal();
    }
    app.generate_frame();
    // Each drag lays its ground back between banks that the road's earlier
    // places (bent across the slope half way through) may have eased a
    // little, so the old strip comes back within a few centimetres, smooth.
    let old = off_land(&app, terrain, 0.0);
    assert!(old < 0.4, "the old strip is {old} off the land");
    assert!(
        off_land(&app, terrain, 70.0) > 0.5,
        "the new strip is levelled"
    );
    // Each point's drag, ground and all, is one step.
    app.undo();
    app.undo();
    app.undo();
    assert!((off_land(&app, terrain, 0.0) - before).abs() < 1e-3);
    assert!(off_land(&app, terrain, 70.0) < 0.1);
}

#[test]
fn a_dragged_roads_pieces_are_made_again_once_its_point_is_let_go() {
    // Paul, 2026-12-29: "incredibly laggy". In a town each frame of a
    // drag made the road and those it meets again, seconds a frame: now
    // only its outline follows the mouse until it's let go.
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_across(&mut app, terrain);
    app.generate_frame();
    let laid = axcenity_core::spline::made_children(&app.world, path);
    let point = crate::splines::points(&app.world, spline)[1];
    app.spline_action(SplineAction::Pick(point));
    let y = land(&app, terrain, 20.0);
    app.spline_action(SplineAction::Move {
        point,
        to: Vec3::new(20.0, y, 0.0),
    });
    app.generate_frame();
    assert_eq!(
        axcenity_core::spline::made_children(&app.world, path),
        laid,
        "held while it's dragged"
    );
    assert!(app.viewport.road_reshaping.is_some(), "its outline shows");
    app.spline_action(SplineAction::Moved(point));
    app.generate_frame();
    assert_ne!(
        axcenity_core::spline::made_children(&app.world, path),
        laid,
        "made again where it was let go"
    );
}

/// Each sample's height on `terrain`.
fn heights(app: &EditorApp, terrain: InstanceId) -> Vec<f32> {
    let data = app.world.terrain(terrain).expect("a terrain");
    data.heights().to_vec()
}

/// `sloped_ground` with a road across it, its whole road dragged 70 units
/// up the slope a point at a time, laying its ground in the background
/// (as the editor does) or in the frame.
fn dragged_up_the_slope(background: bool) -> (EditorApp, InstanceId, InstanceId) {
    let (mut app, terrain) = sloped_ground();
    app.lay_roads_in_tests = background;
    let (path, spline) = road_across(&mut app, terrain);
    app.finish_roads();
    let points = crate::splines::points(&app.world, spline);
    let y = land(&app, terrain, 70.0);
    for (&point, z) in points.iter().zip([-60.0, 0.0, 60.0]) {
        app.spline_action(SplineAction::Pick(point));
        app.spline_action(SplineAction::Move {
            point,
            to: Vec3::new(70.0, y, z),
        });
        app.spline_action(SplineAction::Moved(point));
        app.history.seal();
    }
    (app, terrain, path)
}

#[test]
fn a_let_go_road_point_returns_before_its_ground_is_back_which_comes_out_as_in_the_frame() {
    // Coordinator, 2026-12-29: a release must return at once (a let go
    // took 2.6 s in a town, putting the ground back).
    let (mut app, terrain, path) = dragged_up_the_slope(true);
    assert!(app.ground_job.is_some(), "the ground is put back meanwhile");
    assert_eq!(app.roads_with_ground_coming(), vec![path]);
    app.update_roads_being_made();
    assert!(
        app.viewport.roads_being_made.iter().any(|b| b.path == path),
        "its outline shows till then"
    );
    let made = axcenity_core::spline::made_children(&app.world, path);
    app.generate_frame();
    assert_eq!(
        axcenity_core::spline::made_children(&app.world, path),
        made,
        "its pieces wait for the ground"
    );
    // Saving (or Play) waits for the ground, then the road on it.
    app.finish_roads();
    assert!(app.ground_job.is_none());
    assert!(app.generators.roads_being_made().is_empty());
    let (mut inline, inline_terrain, inline_path) = dragged_up_the_slope(false);
    inline.generate_frame();
    assert_eq!(heights(&app, terrain), heights(&inline, inline_terrain));
    assert_eq!(
        axcenity_core::spline::made_children(&app.world, path).len(),
        axcenity_core::spline::made_children(&inline.world, inline_path).len()
    );
}

#[test]
fn undoing_a_let_go_whose_ground_is_still_coming_puts_back_the_ground_too() {
    let (mut app, terrain, _) = dragged_up_the_slope(true);
    let (mut inline, inline_terrain, _) = dragged_up_the_slope(false);
    // Straight away, before the ground is in: undo waits for it, so the
    // step it's of is undone whole (and redone whole).
    app.undo();
    inline.undo();
    assert!(app.ground_job.is_none());
    assert_eq!(heights(&app, terrain), heights(&inline, inline_terrain));
    app.redo();
    inline.redo();
    assert_eq!(heights(&app, terrain), heights(&inline, inline_terrain));
    // And a frame with a key pressed (a shortcut, or typing) waits for it.
    let ctx = egui::Context::default();
    let press = egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Z,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::COMMAND,
        }],
        ..Default::default()
    };
    let (mut again, ..) = dragged_up_the_slope(true);
    let mut out = ctx.run_ui(press, |ui| again.ground_frame(ui.ctx()));
    out.textures_delta.clear();
    assert!(again.ground_job.is_none(), "a key waits for the ground");
}
