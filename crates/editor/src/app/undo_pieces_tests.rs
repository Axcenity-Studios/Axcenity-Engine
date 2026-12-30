//! Undo and redo bring back generated pieces drawn at once (Paul
//! 2026-12-30: "when hitting undo the blockouts show briefly"): what a
//! generator made a step or two back is kept (`Generators::earlier`), its
//! models still in Assets, and taken back rather than made again.

use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::{ground_at, sloped_ground};
use super::*;
use crate::viewport::SplineAction;

/// land (level along Z).
fn road_along(
    app: &mut EditorApp,
    terrain: InstanceId,
    preset: PathPreset,
    x: f32,
    (from, to): (f32, f32),
) -> (InstanceId, InstanceId) {
    let y = ground_at(app, terrain, x, 120.0);
    let line = [Vec3::new(x, y, from), Vec3::new(x, y, to)];
    let path = app.draw_road(preset, &line).expect("a road");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    app.history.seal();
    (path, spline)
}

/// The models made in memory that the pieces under `root` are drawn with,
/// and whether each is still in Assets.
fn pieces_drawn(app: &EditorApp, root: InstanceId) -> Vec<(InstanceId, bool)> {
    app.world
        .all_below(root, |class| class == ClassName::MeshPart)
        .into_iter()
        .filter_map(|id| {
            let mesh = app.world.get(id)?.property("MeshId")?.as_str()?.to_owned();
            mesh.starts_with(":runtime/")
                .then(|| (id, app.assets.model_blocking(&mesh).is_some()))
        })
        .collect()
}

#[test]
fn undo_and_redo_show_a_roads_pieces_at_once_and_take_them_back_unmade() {
    // Paul 2026-12-30: "when hitting undo the blockouts show briefly": the
    // pieces undo brought back were drawn with models let go when the road
    // was made again, as grey boxes, till it was made again once more.
    let (mut app, terrain) = sloped_ground();
    let (path, spline) = road_along(&mut app, terrain, PathPreset::Street, 0.0, (-60.0, 0.0));
    settle(&mut app);
    let before = pieces_drawn(&app, spline);
    assert!(!before.is_empty() && before.iter().all(|(_, drawn)| *drawn));
    let end = *crate::splines::points(&app.world, spline).last().unwrap();
    app.select_from_viewport(Some(end));
    app.spline_action(SplineAction::Pick(end));
    let y = ground_at(&app, terrain, 20.0, 10.0);
    app.spline_action(SplineAction::Move {
        point: end,
        to: Vec3::new(20.0, y, 10.0),
    });
    app.spline_action(SplineAction::Moved(end));
    settle(&mut app);
    let after = pieces_drawn(&app, spline);
    let kept = after
        .iter()
        .filter(|(id, _)| before.iter().any(|(b, _)| b == id))
        .count();
    assert!(
        kept < after.len(),
        "made again: {kept} of {} kept, {} before",
        after.len(),
        before.len()
    );
    assert!(after.iter().all(|(_, drawn)| *drawn));

    app.undo();
    let undone = pieces_drawn(&app, spline);
    assert_eq!(undone, before, "the pieces from before, each drawn at once");
    settle(&mut app);
    assert_eq!(
        pieces_drawn(&app, spline),
        before,
        "taken back, not made again"
    );

    app.redo();
    assert_eq!(
        pieces_drawn(&app, spline),
        after,
        "redo's pieces, drawn at once"
    );
    settle(&mut app);
    assert_eq!(pieces_drawn(&app, spline), after);
    let _ = path;
}

fn settle(app: &mut EditorApp) {
    app.finish_ground(true);
    app.generate_frame();
    app.finish_roads();
}
