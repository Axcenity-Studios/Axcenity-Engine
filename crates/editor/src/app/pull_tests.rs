//! The Pull tool: a face found under the mouse, pulled, changes what it
//! belongs to in one undo step; a typed distance changes the last pull;
//! Ctrl makes a new solid; a shape pushed into its part cuts it.

use axcenity_core::{ClassName, InstanceId, Value, Vector2, Vector3};
use axcenity_mesh_edit::profile::Shape;
use axcenity_render::glam::{DVec2, Quat, Vec3};

use super::*;
use crate::viewport::pull::{Face, PullAction, Target, face_under};
use crate::viewport::sketch::{SketchAction, SketchTool};

fn block(app: &mut EditorApp, at: Vec3, size: Vec3) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Block").unwrap();
    let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    app.world
        .set_property(part, "Position", vector(at))
        .unwrap();
    app.world.set_property(part, "Size", vector(size)).unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn face(app: &EditorApp, from: Vec3, toward: Vec3) -> Face {
    let ray = axcenity_scene::Ray {
        origin: from,
        direction: toward.normalize(),
    };
    face_under(&app.world, ray, None).expect("a face to pull")
}

fn vector3(app: &EditorApp, id: InstanceId, name: &str) -> Vector3 {
    app.world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

fn number(app: &EditorApp, id: InstanceId, name: &str) -> f64 {
    app.world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_number)
        .unwrap()
}

fn children_of(app: &EditorApp, of: InstanceId, class: ClassName) -> Vec<InstanceId> {
    app.world
        .get(of)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == class)
        .collect()
}

fn pulling(app: &mut EditorApp) {
    app.toggle_pull_tool();
    assert!(app.pull_tool.is_some());
}

#[test]
fn pulling_a_parts_top_makes_it_taller_and_a_typed_distance_changes_that_pull() {
    let mut app = EditorApp::new(None);
    let part = block(&mut app, Vec3::new(0.0, 0.5, 0.0), Vec3::new(4.0, 1.0, 4.0));
    app.history.seal();
    // Two steps before the pull, so the pull isn't the only one.
    for x in [20.0, 30.0] {
        let before = app.world.clone();
        block(&mut app, Vec3::new(x, 0.5, 0.0), Vec3::ONE);
        app.history
            .record_world(&mut app.world, "Insert Block".to_owned(), before);
        app.history.seal();
    }
    pulling(&mut app);
    let top = face(&app, Vec3::new(0.5, 10.0, 0.5), -Vec3::Y);
    assert_eq!(
        top.target,
        Target::Part {
            part,
            axis: 1,
            side: 1.0
        }
    );
    let steps = app.history.step_numbers().0.len();
    app.pull_action(PullAction::Pull {
        face: top.clone(),
        distance: 2.0,
        copy: false,
    });
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(4.0, 3.0, 4.0));
    // The bottom stays where it was.
    assert_eq!(vector3(&app, part, "Position"), Vector3::new(0.0, 1.5, 0.0));
    assert_eq!(app.history.undo_label(), Some("Pull Block"));
    // Typed straight after: that pull goes 1 instead, still one step.
    app.pull_action(PullAction::Retype(1.0));
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(4.0, 2.0, 4.0));
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    // A double click on the side pulls it as far as the last pull.
    let side = face(&app, Vec3::new(10.0, 0.5, 0.0), -Vec3::X);
    app.pull_action(PullAction::Repeat {
        face: side,
        copy: false,
    });
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(5.0, 2.0, 4.0));
    assert_eq!(vector3(&app, part, "Position"), Vector3::new(0.5, 1.0, 0.0));
    app.undo();
    app.undo();
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(4.0, 1.0, 4.0));
    // Pushed in further than it is thick, it's refused.
    app.pull_action(PullAction::Pull {
        face: top,
        distance: -1.0,
        copy: false,
    });
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(4.0, 1.0, 4.0));
}

#[test]
fn ctrl_leaves_the_face_and_makes_a_new_part_from_it() {
    let mut app = EditorApp::new(None);
    let part = block(&mut app, Vec3::new(0.0, 0.5, 0.0), Vec3::new(4.0, 1.0, 4.0));
    let script = app.world.create(ClassName::Script).unwrap();
    app.world.set_parent(script, Some(part)).unwrap();
    pulling(&mut app);
    let top = face(&app, Vec3::new(0.5, 10.0, 0.5), -Vec3::Y);
    app.pull_action(PullAction::Pull {
        face: top,
        distance: 0.5,
        copy: true,
    });
    assert_eq!(vector3(&app, part, "Size"), Vector3::new(4.0, 1.0, 4.0));
    let made = app.selected.expect("the new part is selected");
    assert_ne!(made, part);
    assert_eq!(vector3(&app, made, "Size"), Vector3::new(4.0, 0.5, 4.0));
    assert_eq!(
        vector3(&app, made, "Position"),
        Vector3::new(0.0, 1.25, 0.0)
    );
    assert!(
        app.world.get(made).unwrap().children().is_empty(),
        "the script stays with the original"
    );
    app.undo();
    assert!(app.world.get(made).is_none());
}

fn sketch_with_plate(app: &mut EditorApp) -> (InstanceId, InstanceId, InstanceId) {
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(4.0, 0.0, 2.0),
        turn: Quat::IDENTITY,
        reach: 8.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Rectangle {
            center: DVec2::ZERO,
            size: DVec2::new(8.0, 6.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
    });
    app.history.seal();
    let profile = children_of(app, sketch, ClassName::SketchProfile)[0];
    let extrude = super::sketch_tests::extruded(app, sketch);
    (sketch, profile, extrude)
}

#[test]
fn a_sketch_solids_top_changes_its_distance_and_a_side_moves_its_shapes_edge() {
    let mut app = EditorApp::new(None);
    let (_, profile, extrude) = sketch_with_plate(&mut app);
    app.world
        .set_property(
            extrude,
            "Formulas",
            Value::String("Distance = 2 * 2".to_owned()),
        )
        .unwrap();
    pulling(&mut app);
    let top = face(&app, Vec3::new(5.0, 20.0, 3.0), -Vec3::Y);
    assert_eq!(top.target, Target::Cap { extrude, end: true });
    app.pull_action(PullAction::Pull {
        face: top,
        distance: 2.0,
        copy: false,
    });
    assert_eq!(number(&app, extrude, "Distance"), 6.0);
    assert_eq!(
        app.world.get(extrude).unwrap().property("Formulas"),
        Some(&Value::String(String::new())),
        "set by pulling, it's no longer worked out by its formula"
    );
    // The bottom, pulled down, starts lower and goes as far up.
    let bottom = face(&app, Vec3::new(5.0, -20.0, 3.0), Vec3::Y);
    app.pull_action(PullAction::Pull {
        face: bottom,
        distance: 1.0,
        copy: false,
    });
    assert_eq!(number(&app, extrude, "StartOffset"), -1.0);
    assert_eq!(number(&app, extrude, "Distance"), 7.0);
    // The +X side (8 wide about x 4, so at x 8) moves out 1.
    let side = face(&app, Vec3::new(30.0, 2.0, 2.5), -Vec3::X);
    assert!(matches!(side.target, Target::Side { .. }), "{side:?}");
    app.pull_action(PullAction::Pull {
        face: side,
        distance: 1.0,
        copy: false,
    });
    let get = |name| app.world.get(profile).unwrap().property(name).cloned();
    assert_eq!(get("Size"), Some(Value::Vector2(Vector2::new(9.0, 6.0))));
    assert_eq!(get("Center"), Some(Value::Vector2(Vector2::new(0.5, 0.0))));
}

#[test]
fn ctrl_on_a_sketch_solids_top_makes_a_new_sketch_solid_on_it() {
    let mut app = EditorApp::new(None);
    let (sketch, _, extrude) = sketch_with_plate(&mut app);
    pulling(&mut app);
    let top = face(&app, Vec3::new(5.0, 20.0, 3.0), -Vec3::Y);
    app.pull_action(PullAction::Pull {
        face: top,
        distance: 1.5,
        copy: true,
    });
    assert_eq!(number(&app, extrude, "Distance"), 4.0, "the first stays");
    let made = app.selected.expect("the new Extrude is selected");
    let copy = app.world.get(made).unwrap().parent().unwrap();
    assert_ne!(copy, sketch);
    assert_eq!(app.world.get(copy).unwrap().class(), ClassName::Sketch);
    assert_eq!(number(&app, made, "StartOffset"), 4.0);
    assert_eq!(number(&app, made, "Distance"), 1.5);
    assert_eq!(children_of(&app, copy, ClassName::Extrude), vec![made]);
}

#[test]
fn a_flat_shape_pulls_into_a_solid_and_pushed_into_its_part_cuts_a_hole() {
    let parent =
        std::env::temp_dir().join(format!("axcenity-editor-pull-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Pull Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let wall = block(&mut app, Vec3::new(4.0, 0.5, 2.0), Vec3::new(6.0, 1.0, 6.0));
    let sketch = {
        app.sketch_action(SketchAction::Place {
            origin: Vec3::new(4.0, 1.0, 2.0),
            turn: Quat::IDENTITY,
            reach: 8.0,
            host: None,
        });
        let sketch = app.selected.unwrap();
        app.sketch_action(SketchAction::AddProfile {
            sketch,
            shape: Shape::Circle {
                center: DVec2::ZERO,
                radius: 1.0,
            },
        });
        sketch
    };
    // Only its shape: no solid yet.
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    app.generate_frame();
    app.history.seal();
    pulling(&mut app);
    let shape = face(&app, Vec3::new(4.2, 10.0, 2.1), -Vec3::Y);
    assert_eq!(
        shape.target,
        Target::Shape {
            sketch,
            host: Some(wall)
        }
    );
    // Pulled out, it's a solid standing on the part.
    app.pull_action(PullAction::Pull {
        face: shape.clone(),
        distance: 2.0,
        copy: false,
    });
    let made = children_of(&app, sketch, ClassName::Extrude);
    assert_eq!(made.len(), 1);
    assert_eq!(number(&app, made[0], "Distance"), 2.0);
    assert_eq!(app.world.get(wall).unwrap().parent(), Some(workspace));
    app.undo();
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    // Pushed in, it cuts into the part, in one step.
    app.pull_action(PullAction::Pull {
        face: shape,
        distance: -0.5,
        copy: false,
    });
    let made = children_of(&app, sketch, ClassName::Extrude);
    assert_eq!(number(&app, made[0], "Distance"), -0.5);
    assert!(axcenity_procedural::sketch::is_cut(
        app.world.get(made[0]).unwrap()
    ));
    let union = app.world.get(wall).unwrap().parent().unwrap();
    assert_eq!(
        app.world.get(union).unwrap().class(),
        ClassName::UnionOperation
    );
    assert_eq!(app.history.undo_label(), Some("Cut Sketch into Block"));
    app.undo();
    assert_eq!(app.world.get(wall).unwrap().parent(), Some(workspace));
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_shape_drawn_anywhere_is_a_flat_sketch_on_that_face_in_one_step_ready_to_pull() {
    let mut app = EditorApp::new(None);
    let part = block(&mut app, Vec3::new(0.0, 0.5, 0.0), Vec3::new(8.0, 1.0, 8.0));
    app.history.seal();
    app.toggle_draw_tool(SketchTool::Rectangle);
    assert!(app.viewport.sketch.anywhere);
    // The surface under a ray looking down at the block's top.
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(1.0, 10.0, 1.0),
        direction: -Vec3::Y,
    };
    let surface = crate::viewport::sketch::surface_under(&app.world, ray, None, 0.5).unwrap();
    assert_eq!(surface.sketch, None);
    assert!((surface.origin - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-5);
    let steps = app.history.step_numbers().0.len();
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: surface.origin,
        turn: surface.turn,
        shape: Shape::Rectangle {
            center: DVec2::new(1.0, 1.0),
            size: DVec2::new(2.0, 2.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: None,
        host: None,
    });
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    let sketch = app
        .world
        .all_below(app.world.workspace(), |c| c == ClassName::Sketch)[0];
    assert_eq!(children_of(&app, sketch, ClassName::SketchProfile).len(), 1);
    assert!(
        children_of(&app, sketch, ClassName::Extrude).is_empty(),
        "drawn anywhere, a shape stays flat"
    );
    assert_eq!(app.history.undo_label(), Some("Draw Rectangle"));
    // Drawn again inside it, the circle goes into the same flat sketch.
    let inside = crate::viewport::sketch::surface_under(&app.world, ray, None, 0.5).unwrap();
    assert_eq!(inside.sketch, Some(sketch));
    app.sketch_action(SketchAction::DrawOn {
        into: inside.sketch,
        origin: inside.origin,
        turn: inside.turn,
        shape: Shape::Circle {
            center: DVec2::new(1.0, 1.0),
            radius: 0.5,
        },
        name: None,
        host: None,
    });
    assert_eq!(children_of(&app, sketch, ClassName::SketchProfile).len(), 2);
    // Picking Pull puts drawing anywhere away; the flat face pulls up.
    pulling(&mut app);
    assert!(!app.viewport.sketch.anywhere);
    let shape = face(&app, Vec3::new(0.3, 10.0, 0.3), -Vec3::Y);
    assert_eq!(
        shape.target,
        Target::Shape {
            sketch,
            host: Some(part)
        }
    );
    app.undo();
    app.undo();
    assert!(
        app.world
            .all_below(app.world.workspace(), |c| c == ClassName::Sketch)
            .is_empty()
    );
}

#[test]
fn the_extrude_arrow_pulls_its_solids_top_in_one_undo_step_without_the_pull_tool() {
    let mut app = EditorApp::new(None);
    let (_, _, extrude) = sketch_with_plate(&mut app);
    assert!(app.pull_tool.is_none());
    let steps = app.history.step_numbers().0.len();
    let face = crate::viewport::pull::far_cap(&app.world, extrude).unwrap();
    app.sketch_action(SketchAction::PullCap {
        face,
        distance: 1.5,
    });
    assert_eq!(number(&app, extrude, "Distance"), 5.5);
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    app.undo();
    assert_eq!(number(&app, extrude, "Distance"), 4.0);
}

#[test]
fn dragging_the_arrow_down_through_its_sketch_into_a_part_makes_it_a_cut() {
    let parent =
        std::env::temp_dir().join(format!("axcenity-editor-arrow-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Arrow Cut").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let wall = block(&mut app, Vec3::new(4.0, 0.5, 2.0), Vec3::new(6.0, 1.0, 6.0));
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(4.0, 1.0, 2.0),
        turn: Quat::IDENTITY,
        reach: 3.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Circle {
            center: DVec2::ZERO,
            radius: 1.0,
        },
    });
    app.history.seal();
    let extrude = super::sketch_tests::extruded(&mut app, sketch);
    app.generate_frame();
    app.history.seal();
    // Up (4 tall) and a little more stays a solid.
    let face = crate::viewport::pull::far_cap(&app.world, extrude).unwrap();
    assert!(!crate::viewport::pull::turns_into_cut(
        &app.world, extrude, 5.0
    ));
    // Pushed 4.5 down, the top ends half a unit into the block: a Cut.
    assert!(crate::viewport::pull::turns_into_cut(
        &app.world, extrude, -0.5
    ));
    app.sketch_action(SketchAction::PullCap {
        face,
        distance: -4.5,
    });
    assert_eq!(number(&app, extrude, "Distance"), -0.5);
    assert!(axcenity_procedural::sketch::is_cut(
        app.world.get(extrude).unwrap()
    ));
    // The block is cut when it's kept (Enter), not while it's adjusted.
    assert_eq!(app.world.get(wall).unwrap().parent(), Some(workspace));
    assert!(crate::viewport::pull::far_cap(&app.world, extrude).is_some());
    assert!(app.confirm_shaping());
    let union = app.world.get(wall).unwrap().parent().unwrap();
    assert_eq!(
        app.world.get(union).unwrap().class(),
        ClassName::UnionOperation
    );
    assert_eq!(app.history.undo_label(), Some("Cut Sketch"));
    // One step back: a solid again, and the block whole.
    app.undo();
    assert_eq!(number(&app, extrude, "Distance"), 4.0);
    assert!(!axcenity_procedural::sketch::is_cut(
        app.world.get(extrude).unwrap()
    ));
    assert_eq!(app.world.get(wall).unwrap().parent(), Some(workspace));
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn an_extrude_pushed_down_over_empty_ground_stays_a_solid() {
    let mut app = EditorApp::new(None);
    let (_, _, extrude) = sketch_with_plate(&mut app);
    // The plate's sketch is on the ground with nothing under it.
    assert!(!crate::viewport::pull::turns_into_cut(
        &app.world, extrude, -2.0
    ));
}

#[test]
fn the_taper_ring_and_rounding_arrow_each_change_the_extrude_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    let (_, _, extrude) = sketch_with_plate(&mut app);
    let steps = app.history.step_numbers().0.len();
    let cap = crate::viewport::pull::far_cap(&app.world, extrude).unwrap();
    let handles = crate::viewport::sketch::edge_handles_of(&app.world, extrude, &cap);
    assert_eq!(handles, 2);
    app.sketch_action(SketchAction::SetExtrude {
        extrude,
        edits: vec![
            (
                "Edges",
                Value::EnumItem(axcenity_core::EnumItem {
                    enum_name: "ExtrudeEdges".into(),
                    item: "Fillet".into(),
                }),
            ),
            ("EdgeSize", Value::Number(0.5)),
        ],
    });
    assert_eq!(number(&app, extrude, "EdgeSize"), 0.5);
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    app.undo();
    assert!(matches!(
        app.world.get(extrude).unwrap().property("Edges"),
        Some(Value::EnumItem(e)) if e.item == "Sharp"
    ));
}
