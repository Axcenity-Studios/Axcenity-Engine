//! Boxes and clicks round the trees of a tree line (the layout thread's
//! walk in the roads sample, 2026-12-29): a Ctrl+Alt box round a few trees
//! took the whole tree line, the road and the ground, and Delete removed
//! all three. Now the box takes those trees, one by one, and the ground
//! and the road only when it holds all of them; a single tree is moved
//! and deleted without baking the line, and stays so when the line is
//! made again.

use axcenity_core::{ClassName, Value, Vector3};
use axcenity_render::glam::Vec3;

use super::tests::copy_of_example;
use super::*;
use crate::viewport::{BoxMode, BoxSelected, PieceDrag};

fn view() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0))
}

fn find(app: &EditorApp, path: &[&str]) -> InstanceId {
    path.iter().fold(app.world.workspace(), |at, name| {
        app.world.find_first_child(at, name).unwrap()
    })
}

fn position(app: &EditorApp, id: InstanceId) -> Vector3 {
    app.world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

fn on_view(app: &EditorApp, at: Vec3) -> egui::Pos2 {
    app.viewport
        .editing_screen(view())
        .point(at)
        .expect("in front of the camera")
}

/// The trees of `scatter` standing with Z between `z0` and `z1`.
fn trees_between(app: &EditorApp, scatter: InstanceId, z0: f32, z1: f32) -> Vec<InstanceId> {
    app.world
        .get(scatter)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&tree| (z0..z1).contains(&position(app, tree).z))
        .collect()
}

/// A box from `from` to `to` (world points, seen from above), let go as
/// the app takes it, replacing the selection.
fn box_select(app: &mut EditorApp, from: Vec3, to: Vec3) -> (Vec<InstanceId>, Vec<InstanceId>) {
    let (a, b) = (on_view(app, from), on_view(app, to));
    let (ids, pieces) = app.viewport.box_pick_pieces(&app.world, view(), a, b);
    app.select_boxed(BoxSelected {
        ids: ids.clone(),
        plants: Vec::new(),
        grass: Vec::new(),
        pieces: pieces.clone(),
        mode: BoxMode::Replace,
    });
    app.select_boxed_plants(Vec::new(), BoxMode::Replace);
    app.select_boxed_pieces(&pieces, BoxMode::Replace);
    (ids, pieces)
}

#[test]
fn a_box_round_a_few_trees_of_a_line_takes_those_trees_not_the_line_road_or_ground() {
    let folder = copy_of_example("roads", "box-tree-line");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let ground = find(&app, &["Grass"]);
    let road = find(&app, &["Road"]);
    let asphalt = find(&app, &["Road", "Asphalt"]);
    let line = find(&app, &["Treeline"]);
    let trees = find(&app, &["Treeline", "Trees"]);
    let all = app.world.get(trees).unwrap().children().len();
    assert!(all >= 8, "{all}");
    // Seen from above, the line runs down X = -14 and the road down X = 0.
    app.viewport
        .look_at(Vec3::new(-7.0, 90.0, 31.0), Vec3::new(-7.0, 0.0, 30.0));
    app.select_many(Vec::new());

    // A box round a few trees that reaches over the road and lies on the
    // ground, as in the walk.
    let (ids, pieces) = box_select(
        &mut app,
        Vec3::new(-18.0, 0.0, 10.0),
        Vec3::new(3.0, 0.0, 43.0),
    );
    let named: Vec<_> = ids
        .iter()
        .map(|&id| {
            let i = app.world.get(id).unwrap();
            format!("{:?} {}", i.class(), i.name())
        })
        .collect();
    for whole in [ground, road, asphalt, line, trees] {
        assert!(!ids.contains(&whole), "{named:?}");
    }
    let near = trees_between(&app, trees, 12.0, 41.0);
    assert!(near.len() >= 2, "{near:?}");
    assert!(near.iter().all(|tree| pieces.contains(tree)), "{pieces:?}");
    assert!(pieces.len() < all, "only the trees in the box");
    assert!(app.selection.is_empty(), "{named:?}");
    assert_eq!(app.plants.pieces.len(), pieces.len());
    assert_eq!(
        app.piece_parts().len(),
        pieces.len(),
        "they get their blue boxes"
    );

    // Delete takes only those trees, as one undo step, and the line stays.
    let count = pieces.len();
    // Where they grew.
    let grew: Vec<Vec3> = app
        .piece_parts()
        .into_iter()
        .map(|part| {
            let placed = app.generators.scatter_placed(trees, part).unwrap();
            Vec3::new(placed.grown.x, 0.0, placed.grown.y)
        })
        .collect();
    assert!(app.delete_plants());
    assert_eq!(
        app.history.undo_label(),
        Some(format!("Delete {count} Plants").as_str())
    );
    app.generate_frame();
    for whole in [ground, road, asphalt, line, trees] {
        assert!(app.world.get(whole).is_some_and(|i| i.parent().is_some()));
    }
    assert_eq!(app.world.get(trees).unwrap().children().len(), all - count);
    assert!(trees_between(&app, trees, 12.0, 41.0).is_empty());

    // Made again after it gets longer (17 more at its start, so every
    // tree's number and place shifts), the line leaves those places empty
    // still: no tree stands within half its spacing of where they grew.
    let point = crate::splines::points(&app.world, line)[0];
    let was = position(&app, point);
    app.move_spline_point(point, Vec3::new(was.x, was.y, was.z + 17.0));
    app.history.seal();
    app.generate_frame();
    let standing: Vec<Vector3> = app
        .world
        .get(trees)
        .unwrap()
        .children()
        .iter()
        .map(|&tree| position(&app, tree))
        .collect();
    for place in &grew {
        assert!(
            standing
                .iter()
                .all(|at| Vec3::new(at.x, 0.0, at.z).distance(*place) > 2.0),
            "a tree stands where one was taken away, near {place:?}"
        );
    }
    app.undo();
    app.undo();
    app.generate_frame();
    assert_eq!(app.world.get(trees).unwrap().children().len(), all);

    // The whole ground is taken by a box that holds all of it.
    app.viewport
        .look_at(Vec3::new(0.0, 700.0, -39.0), Vec3::new(0.0, 0.0, -40.0));
    let rect = view();
    let (ids, _) = app
        .viewport
        .box_pick_pieces(&app.world, rect, rect.min, rect.max);
    // The road as a click takes it: its mesh, not its Spline.
    assert!(ids.contains(&ground) && ids.contains(&asphalt), "{ids:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_clicked_tree_of_a_line_moves_and_deletes_alone_and_stays_so_when_the_line_is_made_again() {
    let folder = copy_of_example("roads", "click-tree-line");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let line = find(&app, &["Treeline"]);
    let trees = find(&app, &["Treeline", "Trees"]);
    let tree = trees_between(&app, trees, 12.0, 41.0)[0];
    let was = position(&app, tree);
    let others: Vec<Vector3> = app
        .world
        .get(trees)
        .unwrap()
        .children()
        .iter()
        .filter(|&&other| other != tree)
        .map(|&other| position(&app, other))
        .collect();

    // A click picks the tree, not its line.
    let piece = app.scatter_piece_of(tree).expect("a tree of the line");
    assert_eq!(piece.scatter, trees);
    app.select_piece_clicked(piece, egui::Modifiers::NONE);
    assert!(app.selection.is_empty());
    assert_eq!(app.piece_parts(), vec![tree]);

    // A drag let go where it started (or Escape) changes nothing.
    let from = Vec3::new(was.x, 0.0, was.z);
    let steps = app.history.undo_label().map(str::to_owned);
    app.drag_pieces(PieceDrag {
        from,
        to: from + Vec3::new(1.0, 0.0, 0.0),
        done: false,
    });
    app.drag_pieces(PieceDrag {
        from,
        to: from,
        done: true,
    });
    app.generate_frame();
    app.keep_standing_pieces();
    assert_eq!(app.history.undo_label().map(str::to_owned), steps);
    assert_eq!(app.plants.pieces, vec![piece]);
    assert_eq!(app.piece_parts().len(), 1);

    // Dragged 3 along X and 2 back along Z, over several frames: one step.
    for step in 1..=3 {
        let by = step as f32 / 3.0;
        app.drag_pieces(PieceDrag {
            from,
            to: from + Vec3::new(3.0 * by, 0.0, -2.0 * by),
            done: step == 3,
        });
        app.generate_frame();
    }
    assert_eq!(app.history.undo_label(), Some("Move Plants"));
    // Now a moved tree, named by where it grew.
    let moved_piece = app.plants.pieces[0];
    assert!(matches!(
        moved_piece.spot,
        axcenity_procedural::Spot::Moved(_)
    ));
    let moved = app
        .generators
        .scatter_piece(trees, moved_piece.spot)
        .unwrap();
    let now = position(&app, moved);
    assert!((now.x - was.x - 3.0).abs() < 0.01 && (now.z - was.z + 2.0).abs() < 0.01);
    let rest: Vec<Vector3> = app
        .world
        .get(trees)
        .unwrap()
        .children()
        .iter()
        .filter(|&&other| other != moved)
        .map(|&other| position(&app, other))
        .collect();
    assert_eq!(rest, others, "the rest of the line stays");
    // Still selected, now standing where it was put.
    assert_eq!(app.piece_parts(), vec![moved]);

    // Saved and opened again, it's still moved.
    assert!(app.save());
    let mut again = EditorApp::new(Some(&folder));
    again.generate_frame();
    let again_trees = find(&again, &["Treeline", "Trees"]);
    let still = again
        .generators
        .scatter_piece(again_trees, moved_piece.spot)
        .map(|id| position(&again, id))
        .unwrap();
    assert!((still.x - now.x).abs() < 0.01 && (still.z - now.z).abs() < 0.01);

    // Deleted, it's gone; Put Line Back brings it back where it grew.
    assert!(app.delete_plants());
    assert_eq!(app.history.undo_label(), Some("Delete Plant"));
    app.generate_frame();
    assert!(
        app.generators
            .scatter_piece(trees, moved_piece.spot)
            .is_none()
    );
    assert!(app.generators.scatter_piece(trees, piece.spot).is_none());
    assert_eq!(app.world.get(trees).unwrap().children().len(), others.len());
    app.put_lines_back(&[trees]);
    assert_eq!(app.history.undo_label(), Some("Put Back Plants"));
    app.generate_frame();
    let back = app.generators.scatter_piece(trees, piece.spot).unwrap();
    let back = position(&app, back);
    assert!((back.x - was.x).abs() < 0.01 && (back.z - was.z).abs() < 0.01);
    // The line itself was never baked or changed in class.
    assert_eq!(
        app.world.get(trees).unwrap().class(),
        ClassName::SplineScatter
    );
    assert!(app.world.is_descendant_of(trees, line));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_box_takes_a_big_flat_part_only_when_it_holds_all_of_it() {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    let mut block = |name: &str, position: Vector3, size: Vector3| {
        let part = app.world.create(ClassName::Part).unwrap();
        app.world.set_name(part, name).unwrap();
        app.world.set_parent(part, Some(workspace)).unwrap();
        for (key, value) in [
            ("Position", Value::Vector3(position)),
            ("Size", Value::Vector3(size)),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(part, key, value).unwrap();
        }
        part
    };
    let plate = block(
        "Baseplate",
        Vector3::new(0.0, -0.5, 0.0),
        Vector3::new(40.0, 1.0, 40.0),
    );
    let crate_ = block(
        "Crate",
        Vector3::new(0.0, 2.0, 0.0),
        Vector3::new(4.0, 4.0, 4.0),
    );
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 1.0), Vec3::new(0.0, 0.0, 0.0));
    let (a, b) = (
        on_view(&app, Vec3::new(-3.0, 0.0, -3.0)),
        on_view(&app, Vec3::new(3.0, 0.0, 3.0)),
    );
    let (ids, _) = app.viewport.box_pick_pieces(&app.world, view(), a, b);
    assert_eq!(ids, vec![crate_], "crossing the plate isn't enough");
    let rect = view();
    let (ids, _) = app
        .viewport
        .box_pick_pieces(&app.world, rect, rect.min, rect.max);
    assert!(ids.contains(&plate) && ids.contains(&crate_), "{ids:?}");
}
