//! Sketch tools on a floor plan before Bake: a shape drawn on a wall goes
//! in the wall, Pull pushing it in cuts the wall live, deleting the wall
//! keeps the sketch, and Bake keeps both.

use axcenity_core::{ClassName, InstanceId, Value, Vector2};
use axcenity_mesh_edit::profile::Shape;
use axcenity_render::glam::{DVec2, Vec3};

use super::*;
use crate::viewport::pull::{Target, face_under};
use crate::viewport::sketch::SketchAction;

/// A FloorPlan with one wall along X from 0 to 20 (1 thick, its faces at
/// z ±0.5), made.
fn plan_with_wall(app: &mut EditorApp) -> (InstanceId, InstanceId) {
    let plan = app.world.create(ClassName::FloorPlan).unwrap();
    app.world.set_name(plan, "House").unwrap();
    app.world
        .set_parent(plan, Some(app.world.workspace()))
        .unwrap();
    let wall = app.world.create(ClassName::PlanWall).unwrap();
    app.world.set_name(wall, "Wall").unwrap();
    app.world
        .set_property(wall, "Start", Value::Vector2(Vector2::new(0.0, 0.0)))
        .unwrap();
    app.world
        .set_property(wall, "End", Value::Vector2(Vector2::new(20.0, 0.0)))
        .unwrap();
    app.world.set_parent(wall, Some(plan)).unwrap();
    app.generate_frame();
    app.history.seal();
    (plan, wall)
}

fn cut_pieces(app: &EditorApp, wall: InstanceId) -> usize {
    axcenity_core::spline::made_children(&app.world, wall)
        .into_iter()
        .filter(|&id| {
            matches!(
                app.world.get(id).unwrap().property("MeshId"),
                Some(Value::String(mesh)) if mesh.starts_with(":runtime/plancut")
            )
        })
        .count()
}

/// Looking at the wall's -Z face from in front, at `(x, y)`.
fn ray_at(x: f32, y: f32) -> axcenity_scene::Ray {
    axcenity_scene::Ray {
        origin: Vec3::new(x, y, -20.0),
        direction: Vec3::Z,
    }
}

#[test]
fn a_shape_drawn_on_a_wall_goes_in_it_and_pushed_in_cuts_it_live() {
    let mut app = EditorApp::new(None);
    let (plan, wall) = plan_with_wall(&mut app);
    // The wall is what's under the mouse: the sketch goes in it.
    let surface = crate::viewport::sketch::surface_under(&app.world, ray_at(10.0, 4.0), None, 0.5)
        .expect("the wall's face");
    assert_eq!(surface.host, Some(wall));
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: surface.origin,
        turn: surface.turn,
        shape: Shape::Rectangle {
            center: DVec2::ZERO,
            size: DVec2::new(3.0, 2.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: None,
        host: surface.host,
    });
    let sketch = app
        .world
        .all_of(ClassName::Sketch)
        .next()
        .expect("a sketch");
    assert_eq!(app.world.get(sketch).unwrap().parent(), Some(wall));
    app.generate_frame();
    assert!(
        app.world.get(sketch).is_some(),
        "the wall keeps it when remade"
    );

    // Pushed into the wall with Pull (no project open): a live cut.
    let at = surface.origin;
    let face = face_under(&app.world, ray_at(at.x, at.y), None).expect("the shape");
    assert_eq!(
        face.target,
        Target::Shape {
            sketch,
            host: Some(wall)
        }
    );
    app.toggle_pull_tool();
    app.pull(face, -1.5, false);
    assert_eq!(app.history.undo_label(), Some("Cut Sketch into Wall"));
    let extrude = app
        .world
        .all_of(ClassName::Extrude)
        .next()
        .expect("an Extrude");
    assert!(axcenity_procedural::sketch::is_cut(
        app.world.get(extrude).unwrap()
    ));
    app.generate_frame();
    assert_eq!(cut_pieces(&app, wall), 1, "the wall is cut");

    // The plan moves: the cut goes with it.
    let moved = Value::Vector3(axcenity_core::Vector3::new(5.0, 0.0, 0.0));
    app.world.set_property(plan, "Position", moved).unwrap();
    app.generate_frame();
    let x = app
        .world
        .get(sketch)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
        .x;
    assert!((x - (at.x + 5.0)).abs() < 1e-3, "{x}");
    assert_eq!(cut_pieces(&app, wall), 1);

    // Undone, the wall is whole again.
    app.world
        .set_property(plan, "Position", Value::Vector3(Default::default()))
        .unwrap();
    app.undo();
    app.generate_frame();
    assert_eq!(cut_pieces(&app, wall), 0);
}

#[test]
fn deleting_a_wall_keeps_its_sketches_in_the_plan_and_bake_keeps_them() {
    let mut app = EditorApp::new(None);
    let (plan, wall) = plan_with_wall(&mut app);
    let sketch = app.world.create(ClassName::Sketch).unwrap();
    app.world.set_name(sketch, "Sketch").unwrap();
    app.world.set_parent(sketch, Some(wall)).unwrap();
    app.history.seal();
    app.delete(wall);
    assert!(
        app.world.get(wall).is_none_or(|w| w.parent().is_none()),
        "the wall is gone"
    );
    assert_eq!(app.world.get(sketch).unwrap().parent(), Some(plan));
    // One step: undone, the sketch is back on the wall.
    app.undo();
    assert_eq!(app.world.get(sketch).unwrap().parent(), Some(wall));

    // Bake moves it into the baked Model.
    app.bake_floor_plan(plan);
    assert!(app.world.get(plan).is_none());
    let model = app.world.get(sketch).unwrap().parent().unwrap();
    assert_eq!(app.world.get(model).unwrap().class(), ClassName::Model);
}

#[test]
fn pulling_a_plain_wall_face_moves_the_wall_and_pulling_its_top_makes_it_taller() {
    let mut app = EditorApp::new(None);
    let (_, wall) = plan_with_wall(&mut app);
    app.toggle_pull_tool();
    let side = face_under(&app.world, ray_at(10.0, 4.0), None).expect("the wall's side");
    assert!(
        matches!(side.target, Target::PlanWall { wall: w, .. } if w == wall),
        "{side:?}"
    );
    app.pull(side, 3.0, false);
    let point = |app: &EditorApp, name| app.world.get(wall).unwrap().property(name).cloned();
    assert_eq!(
        point(&app, "Start"),
        Some(Value::Vector2(Vector2::new(0.0, -3.0)))
    );
    assert_eq!(
        point(&app, "End"),
        Some(Value::Vector2(Vector2::new(20.0, -3.0)))
    );
    // Its pieces are made again where it went: the face is 3 further out.
    let moved = face_under(&app.world, ray_at(10.0, 4.0), None).unwrap();
    assert!((moved.anchor.z + 3.5).abs() < 1e-3, "{moved:?}");
    // One undo step puts it back.
    assert!(app.step_world(true));
    assert_eq!(
        point(&app, "Start"),
        Some(Value::Vector2(Vector2::new(0.0, 0.0)))
    );
    // Its top, from above.
    let down = axcenity_scene::Ray {
        origin: Vec3::new(10.0, 30.0, 0.0),
        direction: -Vec3::Y,
    };
    app.generate_frame();
    let top = face_under(&app.world, down, None).expect("the wall's top");
    app.pull(top, 2.0, false);
    assert_eq!(point(&app, "Height"), Some(Value::Number(12.0)));
}

#[test]
fn offset_and_sweep_around_on_a_wall_face_go_in_the_wall_and_follow_it() {
    use crate::viewport::face_tool::FaceAction;
    let mut app = EditorApp::new(None);
    let (_, wall) = plan_with_wall(&mut app);
    // Offset the wall's side in by 1: a panel drawn flat on it, in it.
    app.toggle_offset_tool();
    let surface = crate::viewport::sketch::surface_under(&app.world, ray_at(10.0, 4.0), None, 0.0)
        .expect("the wall's side");
    assert_eq!(surface.host, Some(wall));
    let outer: Vec<DVec2> = surface.loops[0]
        .iter()
        .map(|&p| {
            let local = surface.turn.inverse() * (p - surface.origin);
            DVec2::new(local.x.into(), local.z.into())
        })
        .collect();
    app.face_action(FaceAction::Offset {
        surface,
        outer,
        distance: -1.0,
    });
    let panels = axcenity_procedural::plan_sketches::sketches_on(&app.world, wall);
    assert_eq!(panels.len(), 1, "the offset panel is in the wall");
    // Sweep a small square round the wall's side: it goes in the wall too.
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: Vec3::new(40.0, 0.0, 0.0),
        turn: axcenity_render::glam::Quat::IDENTITY,
        shape: Shape::Rectangle {
            center: DVec2::new(0.25, 0.25),
            size: DVec2::new(0.5, 0.5),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: Some("Trim"),
        host: None,
    });
    let trim = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::Sketch)
        .into_iter()
        .find(|&s| axcenity_procedural::plan_sketches::host_of(&app.world, s).is_none())
        .expect("the trim's sketch, loose");
    app.start_sweep_around(trim);
    let side = face_under(&app.world, ray_at(0.5, 9.5), None).expect("the wall's side");
    assert!(matches!(side.target, Target::PlanWall { .. }), "{side:?}");
    app.face_action(FaceAction::SweepAround { face: side });
    assert_eq!(app.world.get(trim).unwrap().parent(), Some(wall));
    let sweep = app.selected.expect("the Sweep is selected");
    let Some(Value::Instance(Some(spline))) =
        app.world.get(sweep).unwrap().property("Path").cloned()
    else {
        panic!("it follows a Spline");
    };
    assert_eq!(app.world.get(spline).unwrap().parent(), Some(trim));
    let first = |app: &EditorApp| {
        let point = app.world.get(spline).unwrap().children()[0];
        app.world.get(point).unwrap().property("Position").cloned()
    };
    let Some(Value::Vector3(before)) = first(&app) else {
        panic!()
    };
    // Moving the wall 2 out carries the path with it.
    for name in ["Start", "End"] {
        let Some(Value::Vector2(v)) = app.world.get(wall).unwrap().property(name).cloned() else {
            panic!()
        };
        app.world
            .set_property(wall, name, Value::Vector2(Vector2::new(v.x, v.y - 2.0)))
            .unwrap();
    }
    app.generate_frame();
    let Some(Value::Vector3(after)) = first(&app) else {
        panic!()
    };
    assert!(
        (after.z - (before.z - 2.0)).abs() < 1e-3,
        "{before:?} {after:?}"
    );
    assert!((after.x - before.x).abs() < 1e-3 && (after.y - before.y).abs() < 1e-3);
}
