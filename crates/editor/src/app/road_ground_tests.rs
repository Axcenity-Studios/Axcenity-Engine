//! The ground a road leaves when it's deleted or a point is dragged away
//! (`app/road_ground.rs`): put back between the land either side, in the
//! same undo step.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{add_slope, ground_at, sloped_ground};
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
fn a_dragged_point_shows_its_road_blue_or_red_and_stops_where_the_road_still_fits() {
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
    // Let go there: the point stops on its way, at the farthest place the
    // road still fits, as one step, and the status line says so.
    app.spline_action(SplineAction::Moved(middle));
    assert!(app.viewport.road_reshaping.is_none());
    let now = app
        .world
        .get(middle)
        .unwrap()
        .property("Position")
        .and_then(|p| p.as_vector3())
        .unwrap();
    let start = was.as_ref().and_then(|p| p.as_vector3()).unwrap();
    assert!(now.z < start.z - 5.0 && now.z > -57.0 + 5.0, "{now:?}");
    let check =
        super::road_reshape::ReshapeCheck::of(&app.world, app.roads_changed_by(middle)[0]).unwrap();
    assert!(
        check
            .reshaping(&app.world, middle)
            .is_none_or(|r| r.blocked.is_none()),
        "it fits where it stopped"
    );
    assert_ne!(app.history.undo_label().map(str::to_owned), label);
    assert!(
        app.toasts
            .texts()
            .iter()
            .any(|t| t.starts_with("The point stopped where the road still fits")),
        "{:?}",
        app.toasts.texts()
    );
    // Undone, it's back where it was pressed.
    app.undo();
    assert_eq!(
        app.world.get(middle).unwrap().property("Position").cloned(),
        was
    );
}

/// The walk's street (2026-12-29): 90 units to a bend of 40 degrees, a
/// straight stretch after it, and a point added in the middle of the first
/// stretch. Pulled 10 m sideways, toward the inside of the bend, the bend
/// was too tight and the point stopped after 1.8 m. Now the bend spreads
/// along the road: the curve rounds out farther round the point and the
/// bend, and the bend's point slides along its straight, so the point
/// goes where it's pulled. Pulled back, the spread goes again; undone,
/// all of it is as it was.
#[test]
fn a_bend_too_tight_spreads_along_the_road_so_the_point_goes_where_it_is_pulled() {
    use axcenity_core::units::UNITS_PER_METRE;
    let metre = UNITS_PER_METRE as f32;
    let mut app = EditorApp::new(None);
    let terrain = super::road_edit_buttons_tests::ground(&mut app);
    app.history.seal();
    let y = ground_at(&app, terrain, 0.0, 0.0);
    let turn = 40f32.to_radians();
    let bend = Vec3::new(10.0, y, 0.0);
    let end = bend + Vec3::new(turn.cos(), 0.0, turn.sin()) * 60.0;
    let line = [Vec3::new(-80.0, y, 0.0), bend, end];
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let points = crate::splines::points(&app.world, spline);
    assert_eq!(points.len(), 3);
    app.world
        .set_property(points[1], "Straight", Value::Bool(true))
        .unwrap();
    app.history.seal();
    app.add_spline_point(points[0], Vec3::new(-35.0, y, 0.0));
    app.history.seal();
    let points = crate::splines::points(&app.world, spline);
    let (added, bend_point) = (points[1], points[2]);
    let position = |app: &EditorApp, id| {
        let p = app
            .world
            .get(id)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        Vec3::new(p.x, p.y, p.z)
    };
    let smoothing = |app: &EditorApp, id| {
        app.world
            .get(id)
            .unwrap()
            .property("Smoothing")
            .and_then(Value::as_number)
            .unwrap_or(1.0)
    };
    let before: Vec<Vec3> = points.iter().map(|&p| position(&app, p)).collect();
    // Without spreading, this pull was too tight for the bend.
    let mouse = Vec3::new(-35.0, y, 10.0 * metre);
    {
        let mut plain = app.world.clone();
        plain
            .set_property(
                added,
                "Position",
                Value::Vector3(Vector3::new(mouse.x, mouse.y, mouse.z)),
            )
            .unwrap();
        let check = super::road_reshape::ReshapeCheck::of(&plain, path).unwrap();
        let blocked = check.reshaping(&plain, added).unwrap().blocked;
        assert!(
            matches!(blocked, Some(crate::viewport::road::Blocked::Tight { .. })),
            "{blocked:?}"
        );
    }
    app.spline_action(SplineAction::Pick(added));
    app.spline_action(SplineAction::Move {
        point: added,
        to: mouse,
    });
    let drawn = app.viewport.road_reshaping.clone().unwrap();
    assert_eq!(drawn.blocked, None, "the bend spread, so it fits");
    // The bend's point slid along its straight, toward its far end.
    let slid = position(&app, bend_point);
    let along = (slid - before[2]).dot((end - bend).normalize());
    let across = (slid - before[2]).cross((end - bend).normalize()).length();
    assert!(along > 1.0 && across < 0.01, "{slid}");
    assert_eq!(position(&app, points[0]), before[0]);
    assert_eq!(position(&app, points[3]), before[3]);
    // Pulled back onto the line, it needs no spread.
    app.spline_action(SplineAction::Move {
        point: added,
        to: Vec3::new(-35.0, y, 0.0),
    });
    assert_eq!(position(&app, bend_point), before[2]);
    assert_eq!(smoothing(&app, added), 1.0);
    // Pulled again and let go: it's where it was pulled.
    app.spline_action(SplineAction::Move {
        point: added,
        to: mouse,
    });
    app.spline_action(SplineAction::Moved(added));
    let now = position(&app, added);
    assert!(
        now.distance(mouse) < 0.5 * metre,
        "{now}; said {:?}",
        app.toasts.texts()
    );
    assert!(
        points.iter().any(|&p| smoothing(&app, p) > 1.0),
        "the curve rounds out farther"
    );
    assert!(app.toasts.texts().is_empty(), "{:?}", app.toasts.texts());
    let check = super::road_reshape::ReshapeCheck::of(&app.world, path).unwrap();
    assert_eq!(check.problem(&app.world), None, "the road can be built");
    // One undo: the point, the bend and the curve as they were.
    app.undo();
    let back: Vec<Vec3> = points.iter().map(|&p| position(&app, p)).collect();
    assert_eq!(back, before);
    assert!(points.iter().all(|&p| smoothing(&app, p) == 1.0));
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

/// What `dragged_up_the_slope` owes once its ground is in, after its
/// first `moved` drags: those points moved in one drag, laid in the
/// frame. Drags let go before the ground of the one before is in put it
/// back once, joined, from the ground as it was before any of them (as
/// one drag of them all would), not once a drag: a drag laid in between
/// would leave the falloff of the road's shape in between, which isn't
/// kept.
fn moved_at_once(moved: usize) -> (EditorApp, InstanceId) {
    let (mut app, terrain) = sloped_ground();
    let (_, spline) = road_across(&mut app, terrain);
    app.finish_roads();
    let points = crate::splines::points(&app.world, spline);
    let y = land(&app, terrain, 70.0);
    let to = |z: f32| Value::Vector3(Vector3::new(70.0, y, z));
    if moved > 0 {
        app.spline_action(SplineAction::Pick(points[0]));
        // The other points moved too, as if they'd been there when it was
        // pressed (a drag puts a dragged point's neighbours back as they
        // were then, `ReshapeCheck::spread`), but with the ground under
        // the road as it was.
        let drag = app.road_drag.as_mut().expect("a road drag");
        for (&point, z) in points.iter().zip([-60.0, 0.0, 60.0]).take(moved).skip(1) {
            drag.before_mut()
                .set_property(point, "Position", to(z))
                .unwrap();
            app.world.set_property(point, "Position", to(z)).unwrap();
        }
        app.spline_action(SplineAction::Move {
            point: points[0],
            to: Vec3::new(70.0, y, -60.0),
        });
        app.spline_action(SplineAction::Moved(points[0]));
        app.history.seal();
    }
    settle(&mut app);
    (app, terrain)
}

/// Whether two terrains' heights are the same to a thousandth of a unit
/// (the ground put back on another thread rounds a little differently).
fn alike(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() * 100.0 < 1e-3)
}

/// Every ground job landed and every road made.
fn settle(app: &mut EditorApp) {
    app.finish_ground(true);
    app.generate_frame();
    app.finish_roads();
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
    // Each point ends where it was dragged, on the ground. The last two
    // were pressed before the ground of the drag before was in: read in
    // the world as it was, the third took itself for a point a unit under
    // the ground and stayed there (2026-12-30).
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let y = land(&app, terrain, 70.0);
    for point in crate::splines::points(&app.world, spline) {
        let at = app.world.get(point).unwrap().property("Position");
        let at = at.and_then(Value::as_vector3).unwrap();
        assert!((at.y - y).abs() < 1e-3, "{at:?} on the ground at {y}");
    }
    // As one drag of all three points laid in the frame.
    let (inline, inline_terrain) = moved_at_once(3);
    assert_eq!(heights(&app, terrain), heights(&inline, inline_terrain));
    let inline_path = inline.world.all_below(inline.world.workspace(), |class| {
        class == ClassName::TerrainPath
    })[0];
    assert_eq!(
        axcenity_core::spline::made_children(&app.world, path).len(),
        axcenity_core::spline::made_children(&inline.world, inline_path).len()
    );
}

#[test]
fn undoing_a_let_go_whose_ground_is_still_coming_puts_back_the_ground_too() {
    // Three drags let go one after another, each before the ground of the
    // one before was in: they put it back once, joined, but are still
    // three steps, each undone and redone with its own ground.
    let (mut app, terrain, _) = dragged_up_the_slope(true);
    let owed: Vec<Vec<f32>> = (0..=3)
        .map(|moved| {
            let (inline, inline_terrain) = moved_at_once(moved);
            heights(&inline, inline_terrain)
        })
        .collect();
    for moved in (0..3).rev() {
        app.undo();
        settle(&mut app);
        assert!(app.ground_job.is_none());
        assert!(
            alike(&heights(&app, terrain), &owed[moved]),
            "undone to {moved} moved"
        );
    }
    for (moved, owed) in owed.iter().enumerate().skip(1) {
        app.redo();
        settle(&mut app);
        assert!(
            alike(&heights(&app, terrain), owed),
            "redone to {moved} moved"
        );
    }
}

#[test]
fn a_click_a_key_or_another_drag_goes_on_while_the_ground_is_put_back() {
    // Coordinator, 2026-12-29: a drag let go, and another point grabbed
    // straight away, mustn't wait for the first one's ground. The gate
    // keeps the ground job under way: anything that waited for it would
    // never return.
    let (mut app, terrain) = sloped_ground();
    app.lay_roads_in_tests = true;
    let (path, spline) = road_across(&mut app, terrain);
    app.finish_roads();
    let before = heights(&app, terrain);
    let points = crate::splines::points(&app.world, spline);
    let y = land(&app, terrain, 40.0);
    let gate = super::road_ground::GROUND_GATE.lock().unwrap();
    app.spline_action(SplineAction::Pick(points[0]));
    app.spline_action(SplineAction::Move {
        point: points[0],
        to: Vec3::new(40.0, y, -60.0),
    });
    app.spline_action(SplineAction::Moved(points[0]));
    assert!(app.ground_job.is_some());
    // A frame with a click and a key in it doesn't wait.
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        events: vec![
            egui::Event::PointerButton {
                pos: egui::pos2(10.0, 10.0),
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            },
        ],
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.ground_frame(ui.ctx()));
    out.textures_delta.clear();
    assert!(app.ground_job.is_some(), "the frame didn't wait");
    // The next point grabbed and dragged at once: no wait either, and its
    // let go joins the ground still coming.
    app.spline_action(SplineAction::Pick(points[1]));
    app.spline_action(SplineAction::Move {
        point: points[1],
        to: Vec3::new(40.0, y, 0.0),
    });
    app.spline_action(SplineAction::Moved(points[1]));
    assert!(app.ground_job.is_some());
    assert_eq!(app.roads_with_ground_coming(), vec![path]);
    assert_eq!(heights(&app, terrain), before, "nothing landed yet");
    // Undone while it's still coming: it stops, and the world goes back
    // to before that drag, whose ground the first drag still owes.
    app.undo();
    drop(gate);
    app.finish_ground(true);
    // Both undone: the ground from before either.
    app.undo();
    app.finish_ground(true);
    assert!(app.ground_job.is_none());
    assert_eq!(heights(&app, terrain), before);
}

#[test]
fn the_moved_roads_own_ground_lands_first_then_the_roads_near_it() {
    let (mut app, terrain, _) = dragged_up_the_slope(true);
    let (inline, inline_terrain) = moved_at_once(3);
    // Every stage lands as it comes, and the last leaves it as laid in
    // the frame.
    let mut stages = 0;
    while app.ground_job.is_some() {
        if app.finish_ground(false) {
            stages += 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(stages >= 1);
    app.generate_frame();
    app.finish_roads();
    assert!(heights(&app, terrain) == heights(&inline, inline_terrain));
}

/// A new project with `sloped_ground`'s Terrain and a road across it,
/// whose ground goes back on its own thread (`background`) or in the
/// frame; and the folder it's in.
fn sloped_project(name: &str, background: bool) -> (EditorApp, PathBuf, InstanceId, InstanceId) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-road-ground-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Road Ground").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    assert!(app.project.is_some(), "the project opens");
    let terrain = add_slope(&mut app);
    let (_, spline) = road_across(&mut app, terrain);
    app.finish_roads();
    app.lay_roads_in_tests = background;
    (app, parent, terrain, spline)
}

/// Drags `spline`'s first point 70 units up the slope and lets it go.
fn drag_first_point(app: &mut EditorApp, terrain: InstanceId, spline: InstanceId) {
    let point = crate::splines::points(&app.world, spline)[0];
    let y = land(app, terrain, 70.0);
    app.spline_action(SplineAction::Pick(point));
    app.spline_action(SplineAction::Move {
        point,
        to: Vec3::new(70.0, y, -60.0),
    });
    app.spline_action(SplineAction::Moved(point));
    app.history.seal();
}

/// The ground `sloped_project` has once its first point is dragged and
/// everything is in, laid in the frame.
fn dragged_in_the_frame(name: &str) -> Vec<f32> {
    let (mut app, parent, terrain, spline) = sloped_project(name, false);
    drag_first_point(&mut app, terrain, spline);
    assert!(app.ground_job.is_none());
    settle(&mut app);
    let _ = std::fs::remove_dir_all(&parent);
    heights(&app, terrain)
}

/// The heights of the only Terrain in `world`.
fn only_terrain(world: &World) -> Vec<f32> {
    let terrains = super::terrain_paths::terrains_in(world);
    assert_eq!(terrains.len(), 1, "one terrain");
    world.terrain(terrains[0].0).unwrap().heights().to_vec()
}

#[test]
fn closing_while_the_ground_is_put_back_asks_and_saving_waits_for_it() {
    // Coordinator, 2026-12-29: Save or close during the work finishes it
    // first or keeps it safe.
    let owed = dragged_in_the_frame("save-owed");
    let (mut app, parent, terrain, spline) = sloped_project("save", true);
    drag_first_point(&mut app, terrain, spline);
    assert!(app.ground_job.is_some(), "the ground is put back meanwhile");
    assert_eq!(app.request(Discard::Quit), None, "closing asks first");
    assert_eq!(
        app.answer(Answer::Save),
        Some(Discard::Quit),
        "saved, so it closes"
    );
    assert!(app.ground_job.is_none(), "the ground went in first");
    assert!(alike(&heights(&app, terrain), &owed));
    let folder = app.project.as_ref().unwrap().folder.clone();
    let opened = EditorApp::new(Some(&folder));
    assert!(alike(&only_terrain(&opened.world), &owed), "and was saved");
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn play_waits_for_the_ground_being_put_back() {
    let owed = dragged_in_the_frame("play-owed");
    let (mut app, parent, terrain, spline) = sloped_project("play", true);
    drag_first_point(&mut app, terrain, spline);
    assert!(app.ground_job.is_some(), "the ground is put back meanwhile");
    app.play();
    assert!(app.play.is_some(), "Play started");
    assert!(app.ground_job.is_none(), "the ground went in first");
    assert!(
        alike(&only_terrain(shown(&app.world, &app.play)), &owed),
        "the game has it"
    );
    app.stop();
    assert!(alike(&heights(&app, terrain), &owed));
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn autorecover_waits_for_the_ground_being_put_back_and_opening_another_project_drops_it() {
    let owed = dragged_in_the_frame("recover-owed");
    let (mut app, parent, terrain, spline) = sloped_project("recover", true);
    let folder = app.project.as_ref().unwrap().folder.clone();
    drag_first_point(&mut app, terrain, spline);
    assert!(app.ground_job.is_some(), "the ground is put back meanwhile");
    // The interval has passed, but the copy waits for the ground.
    app.autorecover.last = None;
    app.autorecover_frame();
    assert!(
        app.autorecover.writing.is_none(),
        "no copy without the ground"
    );
    assert!(axcenity_project::recovery_info(&folder).is_none());
    settle(&mut app);
    app.autorecover_frame();
    app.autorecover
        .writing
        .take()
        .expect("a copy now")
        .join()
        .unwrap()
        .unwrap();
    assert!(axcenity_project::recovery_info(&folder).is_some());
    assert!(alike(&heights(&app, terrain), &owed));

    // Another world: the ground still coming was the old one's.
    let point = crate::splines::points(&app.world, spline)[0];
    let y = land(&app, terrain, 40.0);
    app.spline_action(SplineAction::Pick(point));
    app.spline_action(SplineAction::Move {
        point,
        to: Vec3::new(40.0, y, -60.0),
    });
    app.spline_action(SplineAction::Moved(point));
    assert!(app.ground_job.is_some());
    app.replace_world(World::new());
    assert!(app.ground_job.is_none(), "dropped with its world");
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_road_point_dragged_over_its_own_levelled_ground_reads_on_the_ground() {
    // The layout walk's picture, 2026-12-30: a point of a road on the
    // ground, dragged across its own strip, read "-0.38 under the ground".
    let (mut app, terrain) = sloped_ground();
    let (_, spline) = road_across(&mut app, terrain);
    app.finish_roads();
    let point = crate::splines::points(&app.world, spline)[1];
    app.select_from_viewport(Some(point));
    app.spline_action(SplineAction::Pick(point));
    for x in [1.0, 2.0, 3.0] {
        let y = land(&app, terrain, x);
        app.spline_action(SplineAction::Move {
            point,
            to: Vec3::new(x, y - 0.3, 0.0),
        });
        let handle = app.road_lift_handle().expect("its height handle");
        assert_eq!(handle.label, "On the ground", "at {x}");
    }
    app.spline_action(SplineAction::Moved(point));
}
