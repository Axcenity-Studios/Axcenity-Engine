//! Phase 73 in the editor: Insert > Spline, and each point edit as one
//! undo step.

use axcenity_core::{ClassName, Value, Vector3};
use axcenity_render::glam::Vec3;

use super::tests::{example, inserted};
use super::*;
use crate::viewport::SplineAction;

fn points(app: &EditorApp, spline: InstanceId) -> Vec<Vector3> {
    crate::splines::points(&app.world, spline)
        .into_iter()
        .map(|id| {
            app.world
                .get(id)
                .unwrap()
                .property("Position")
                .and_then(Value::as_vector3)
                .unwrap()
        })
        .collect()
}

#[test]
fn insert_spline_makes_two_points_in_one_step_and_selects_it_for_editing() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let spline = inserted(&mut app, Insertable::Spline, None);
    assert_eq!(app.world.get(spline).unwrap().class(), ClassName::Spline);
    assert_eq!(points(&app, spline).len(), 2);
    assert_eq!(app.spline_editing(), Some(spline));
    app.undo();
    assert!(app.world.get(spline).and_then(|s| s.parent()).is_none());
}

#[test]
fn dragging_a_point_adding_one_and_deleting_one_are_each_one_undo_step() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let spline = inserted(&mut app, Insertable::Spline, None);
    let before = points(&app, spline);
    let ids = crate::splines::points(&app.world, spline);

    // A drag over several frames, then let go: one step.
    app.spline_action(SplineAction::Pick(ids[1]));
    assert_eq!(app.selected, Some(ids[1]));
    assert_eq!(app.spline_editing(), Some(spline));
    for z in 1..=5 {
        app.spline_action(SplineAction::Move {
            point: ids[1],
            to: Vec3::new(before[1].x, before[1].y, before[1].z + z as f32),
        });
    }
    app.history.seal();
    assert_eq!(points(&app, spline)[1].z, before[1].z + 5.0);
    app.undo();
    assert_eq!(points(&app, spline), before);
    app.redo();

    // Alt-drag from the first point adds one between the two.
    let at = Vec3::new(before[0].x, before[0].y, before[0].z - 3.0);
    app.spline_action(SplineAction::Add { after: ids[0], at });
    app.history.seal();
    let now = points(&app, spline);
    assert_eq!(now.len(), 3);
    assert_eq!(now[1], Vector3::new(at.x, at.y, at.z));
    let added = app.selected.unwrap();
    app.undo();
    assert_eq!(points(&app, spline).len(), 2);
    app.redo();

    // Delete removes the selected point, and undo puts it back.
    app.select_from_viewport(Some(added));
    app.delete_selected();
    assert_eq!(points(&app, spline).len(), 2);
    app.undo();
    assert_eq!(points(&app, spline).len(), 3);
}

/// A Street through `points` in a copy of the "touched" example (drawing
/// writes the road's materials into the project), and its Spline.
fn road(test: &str, points: &[Vec3]) -> (EditorApp, InstanceId, InstanceId) {
    let mut app = EditorApp::new(Some(&super::tests::copy_of_example("touched", test)));
    let path = app
        .draw_road(axcenity_procedural::PathPreset::Street, points)
        .expect("a road is drawn");
    let spline = app.world.get(path).unwrap().parent().unwrap();
    (app, path, spline)
}

fn gone(app: &EditorApp, id: InstanceId) -> bool {
    !app.world.is_descendant_of(id, app.world.root())
}

#[test]
fn deleting_a_dragged_road_point_deletes_the_road_with_its_line() {
    let line = [
        Vec3::new(-30.0, 0.5, 0.0),
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::new(30.0, 0.5, 0.0),
    ];
    let (mut app, path, spline) = road("dragged-road-point", &line);
    let ids = crate::splines::points(&app.world, spline);
    // The middle point is dragged aside and let go: the road keeps the
    // selection, so Delete doesn't just take the point away (which put the
    // road back where it was).
    app.spline_action(SplineAction::Pick(ids[1]));
    for z in 1..=4 {
        app.spline_action(SplineAction::Move {
            point: ids[1],
            to: Vec3::new(0.0, 0.5, z as f32 * 2.0),
        });
    }
    app.spline_action(SplineAction::Moved(ids[1]));
    app.history.seal();
    // The road itself, so its kinds stay in Properties (the layout walk,
    // 2026-12-29: it was its Spline, and the kinds went).
    assert_eq!(app.selected, Some(path));
    assert_eq!(app.spline_editing(), Some(spline), "its points still show");
    app.delete_selected();
    assert!(
        gone(&app, spline) && gone(&app, path),
        "road, line and points go"
    );
    app.undo();
    assert!(!gone(&app, path));
    assert_eq!(
        points(&app, spline)[1].z,
        8.0,
        "undo brings back the moved road"
    );

    // A point that's only clicked is what Delete deletes; the road stays.
    app.spline_action(SplineAction::Pick(ids[1]));
    app.history.seal();
    assert_eq!(app.selected, Some(ids[1]));
    app.delete_selected();
    assert_eq!(points(&app, spline).len(), 2);
    assert!(!gone(&app, path));
    // With two left, a point can't be a road by itself: the road goes.
    app.select_from_viewport(Some(ids[0]));
    app.delete_selected();
    assert!(gone(&app, spline) && gone(&app, path));
    app.undo();
    assert_eq!(points(&app, spline).len(), 2);
}

#[test]
fn deleting_a_road_clicked_in_the_scene_view_leaves_no_line_behind() {
    let (mut app, path, spline) = road(
        "deleted-road-line",
        &[Vec3::new(-30.0, 0.5, 0.0), Vec3::new(30.0, 0.5, 0.0)],
    );
    // A click on the road selects its TerrainPath, and shows its points.
    app.select_from_viewport(Some(path));
    assert_eq!(app.spline_editing(), Some(spline));
    app.delete_selected();
    assert!(gone(&app, spline), "the orange line goes with the road");
    app.undo();
    assert!(!gone(&app, path) && !gone(&app, spline));

    // A Spline that holds more than the road keeps the rest.
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_parent(part, Some(spline)).unwrap();
    app.select_from_viewport(Some(path));
    app.delete_selected();
    assert!(gone(&app, path) && !gone(&app, spline));
}

#[test]
fn backspace_deletes_the_selection_like_delete_but_not_while_a_road_is_drawn() {
    use crate::viewport::road::RoadAction;
    let (mut app, path, spline) = road(
        "backspace-road",
        &[Vec3::new(-30.0, 0.5, 0.0), Vec3::new(30.0, 0.5, 0.0)],
    );
    let ctx = crate::theme::test_context();
    let frame = |app: &mut EditorApp, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            events,
            ..Default::default()
        };
        let _ = crate::theme::run(&ctx, input, |ui| app.frame(ui, None));
    };
    let backspace = |pressed| egui::Event::Key {
        key: egui::Key::Backspace,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    for _ in 0..3 {
        frame(&mut app, Vec::new());
    }
    ctx.memory_mut(|memory| memory.stop_text_input());

    // While a road is drawn, Backspace is left for the road tool (which
    // takes its last point back) and the selected road stays.
    app.select_from_viewport(Some(path));
    app.toggle_road_tool(axcenity_procedural::PathPreset::Street);
    app.viewport.road_tool.points = vec![Vec3::new(0.0, 0.5, 40.0), Vec3::new(20.0, 0.5, 40.0)];
    frame(&mut app, vec![backspace(true), backspace(false)]);
    assert!(!gone(&app, path), "drawing keeps Backspace");
    app.road_action(RoadAction::Stop);

    app.select_from_viewport(Some(path));
    frame(&mut app, vec![backspace(true), backspace(false)]);
    frame(&mut app, Vec::new());
    assert!(
        gone(&app, path) && gone(&app, spline),
        "Backspace deletes the road"
    );
}

#[test]
fn a_spline_follower_inserted_into_a_part_follows_the_first_spline() {
    let mut app = EditorApp::new(Some(&example("touched")));
    let spline = inserted(&mut app, Insertable::Spline, None);
    let part = inserted(&mut app, Insertable::Part(PartType::Block), None);
    let follower = inserted(&mut app, Insertable::SplineFollower, Some(part));
    let instance = app.world.get(follower).unwrap();
    assert_eq!(instance.parent(), Some(part));
    assert_eq!(
        instance.property("Spline"),
        Some(&Value::Instance(Some(spline)))
    );
    // With the follower selected, no Spline is being edited.
    assert_eq!(app.spline_editing(), None);
}

#[test]
fn a_click_on_an_older_roads_piece_selects_the_spline_its_drawn_as() {
    // The layout walk, 2026-12-29: the "roads" sample's Spline "Road"
    // with its SplineMesh "Asphalt", made of MeshParts Piece1, Piece2, ...
    let folder = super::tests::copy_of_example("roads", "click-older-road");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let world = &app.world;
    let road = world
        .all_of(ClassName::Spline)
        .into_iter()
        .find(|&s| world.get(s).is_some_and(|s| s.name() == "Road"))
        .expect("the sample's road");
    let asphalt = world
        .get(road)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| {
            world
                .get(c)
                .is_some_and(|c| c.class() == ClassName::SplineMesh)
        });
    let pieces = axcenity_core::spline::made_children(world, asphalt.expect("its SplineMesh"));
    assert!(!pieces.is_empty(), "the asphalt is made");
    for piece in pieces {
        assert_eq!(crate::splines::drawn_of(world, piece), road);
        assert!(crate::splines::made_by_a_line(world, piece));
    }
    // Selected, its points show and can be dragged, and Delete leaves
    // nothing of it behind.
    app.select_from_viewport(Some(road));
    assert_eq!(app.spline_editing(), Some(road));
    app.delete_selected();
    assert!(gone(&app, road));
    let left = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .any(|id| {
            app.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::MeshPart && i.name().starts_with("Piece"))
        });
    assert!(!left, "a piece of the road was left");
}
