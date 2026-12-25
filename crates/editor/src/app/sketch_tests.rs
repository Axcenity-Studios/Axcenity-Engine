//! Sketch modeling in the editor: New Sketch waits for a click, a placed
//! sketch is edited, a drawn shape stays flat (only Make adds a solid,
//! kept as one step), a drag moves it, and Bake saves the solid.

use axcenity_core::{ClassName, InstanceId, Value, Vector2};
use axcenity_mesh_edit::profile::{PathPoint, Shape};
use axcenity_render::glam::{DVec2, Quat, Vec3};

use super::tests::copy_of_example;
use super::*;
use crate::properties::Edit;
use crate::viewport::sketch::{SketchAction, SketchTool};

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

fn placed(app: &mut EditorApp) -> InstanceId {
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(4.0, 0.0, 2.0),
        turn: Quat::IDENTITY,
        reach: 8.0,
        host: None,
    });
    app.history.seal();
    app.selected.expect("placing selects the sketch")
}

/// An Extrude made from `sketch` with the Sketch panel's Extrude and
/// kept at once (Enter), as one step.
pub(super) fn extruded(app: &mut EditorApp, sketch: InstanceId) -> InstanceId {
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    let extrude = app.selected.expect("a new Extrude is selected");
    assert!(app.confirm_shaping());
    app.history.seal();
    extrude
}

fn plate() -> Shape {
    Shape::Rectangle {
        center: DVec2::ZERO,
        size: DVec2::new(8.0, 6.0),
        corner_radius: 0.0,
        rotation: 0.0,
    }
}

#[test]
fn new_sketch_waits_for_a_click_and_placing_one_edits_it_with_the_rectangle_tool() {
    let mut app = EditorApp::new(None);
    let before = app
        .world
        .get(app.world.workspace())
        .unwrap()
        .children()
        .len();
    app.act(Action::Insert {
        what: Insertable::Sketch,
        near: None,
    });
    assert!(app.viewport.sketch.placing);
    assert_eq!(
        app.world
            .get(app.world.workspace())
            .unwrap()
            .children()
            .len(),
        before,
        "nothing is made before the click"
    );
    let sketch = placed(&mut app);
    let instance = app.world.get(sketch).unwrap();
    assert_eq!(instance.class(), ClassName::Sketch);
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    assert_eq!(app.sketch_editing(), Some(sketch));
    assert!(!app.viewport.sketch.placing);
    assert_eq!(app.viewport.sketch.tool, SketchTool::Rectangle);
}

#[test]
fn placing_a_sketch_turns_the_camera_to_face_it_and_finish_turns_it_back() {
    let mut app = EditorApp::new(None);
    app.viewport
        .look_at(Vec3::new(20.0, 10.0, 30.0), Vec3::new(0.0, 0.0, 0.0));
    let before = app.viewport.fly_camera();
    // A sketch on a wall facing +Z, 10 across.
    let wall = Quat::from_rotation_arc(Vec3::Y, Vec3::Z);
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(0.0, 5.0, 1.0),
        turn: wall,
        reach: 5.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    let facing = app.viewport.swinging_to().expect("the camera swings round");
    assert!(
        facing.forward().dot(-Vec3::Z) > 0.99,
        "{:?}",
        facing.forward()
    );
    let middle =
        facing.position + facing.forward() * facing.position.distance(Vec3::new(0.0, 5.0, 1.0));
    assert!(middle.distance(Vec3::new(0.0, 5.0, 1.0)) < 0.01, "{middle}");
    // Finish swings back to where the camera was.
    app.finish_sketch(sketch);
    let back = app.viewport.swinging_to().expect("the camera swings back");
    assert!(back.position.distance(before.position) < 1e-4);
    assert!(back.forward().dot(before.forward()) > 0.9999);
    // Finishing again leaves the camera alone.
    app.viewport.look_at(Vec3::new(1.0, 2.0, 3.0), Vec3::ZERO);
    app.finish_sketch(sketch);
    assert!(app.viewport.swinging_to().is_none());
}

#[test]
fn a_drawn_shape_stays_flat_and_extrude_makes_its_solid_in_one_step() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    // Drawing makes only the shape: no Extrude, no solid.
    let profiles = children_of(&app, sketch, ClassName::SketchProfile);
    assert_eq!(profiles.len(), 1);
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    assert_eq!(app.selected, Some(profiles[0]));
    assert_eq!(app.sketch_editing(), Some(sketch));
    assert_eq!(app.history.undo_label(), Some("Draw Rectangle"));
    app.history.seal();
    // A second shape inside is a hole, and still nothing is made.
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Circle {
            center: DVec2::ZERO,
            radius: 1.0,
        },
    });
    app.history.seal();
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    // Finish leaves a flat sketch to come back to.
    app.finish_sketch(sketch);
    assert_eq!(app.sketch_editing(), None);
    assert!(app.world.get(sketch).is_some());
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());

    // Extrude from the Sketch panel: the solid shows at once, 8 × 4 × 6 by
    // default, and stays open to adjust until kept.
    app.edit_sketch(sketch);
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    let extrude = children_of(&app, sketch, ClassName::Extrude)[0];
    assert_eq!(app.selected, Some(extrude));
    assert!(app.shaping(sketch));
    app.generate_frame();
    let body = app.world.get(extrude).unwrap().children()[0];
    let size = app.world.get(body).unwrap().property("Size").cloned();
    assert_eq!(size, Some(Value::Vector3(Vector3::new(8.0, 4.0, 6.0))));
    app.set_sketch_property(extrude, "Distance", Value::Number(2.0));
    app.history.seal();
    app.set_sketch_property(extrude, "Distance", Value::Number(3.0));
    app.history.seal();
    // Kept: one step for adding it and every change since.
    assert!(app.confirm_shaping());
    assert!(!app.shaping(sketch));
    assert_eq!(app.history.undo_label(), Some("Extrude Sketch"));
    app.undo();
    app.generate_frame();
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    assert_eq!(children_of(&app, sketch, ClassName::SketchProfile).len(), 2);
    app.redo();
    let extrude = children_of(&app, sketch, ClassName::Extrude)[0];
    let distance = app
        .world
        .get(extrude)
        .unwrap()
        .property("Distance")
        .cloned();
    assert_eq!(distance, Some(Value::Number(3.0)));
}

#[test]
fn escape_takes_back_an_extrude_being_made_and_a_cut_keeps_its_arrow() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    app.history.seal();
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    app.set_sketch_property(app.selected.unwrap(), "Distance", Value::Number(7.0));
    app.history.seal();
    // Escape: as if it had never been started, back in the sketch.
    app.cancel_shaping();
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    assert_eq!(app.selected, Some(sketch));
    assert_eq!(app.history.undo_label(), Some("Draw Rectangle"));
    assert_eq!(app.history.redo_label(), None);
    // A Cut starts shallow, pointing into what it's on, and its arrow
    // stays on it while it's adjusted.
    app.make_from_sketch(sketch, ClassName::Extrude, true);
    let cut = children_of(&app, sketch, ClassName::Extrude)[0];
    assert_eq!(app.world.get(cut).unwrap().name(), "Cut");
    assert!(axcenity_procedural::sketch::is_cut(
        app.world.get(cut).unwrap()
    ));
    let distance = app.world.get(cut).unwrap().property("Distance").cloned();
    assert_eq!(distance, Some(Value::Number(-1.0)));
    app.generate_frame();
    assert!(crate::viewport::pull::far_cap(&app.world, cut).is_some());
    // The panel names it a Cut and offers Through all.
    let texts = panel_texts(&mut app);
    assert!(
        shows(&texts, "Through all") && shows(&texts, "Cancel"),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t.ends_with("Cut")), "{texts:?}");
    assert!(app.confirm_shaping());
    assert_eq!(app.history.undo_label(), Some("Cut Sketch"));
}

#[test]
fn a_path_keeps_its_points_and_dragging_them_is_one_step_each() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    let corner = |x, y| PathPoint::corner(DVec2::new(x, y));
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Path(vec![
            corner(0.0, 0.0),
            corner(6.0, 0.0),
            corner(6.0, 4.0),
            corner(0.0, 4.0),
        ]),
    });
    app.history.seal();
    let profile = children_of(&app, sketch, ClassName::SketchProfile)[0];
    let points = children_of(&app, profile, ClassName::SketchPoint);
    assert_eq!(points.len(), 4);
    app.sketch_action(SketchAction::MovePoint {
        point: points[2],
        position: DVec2::new(8.0, 4.0),
    });
    app.sketch_action(SketchAction::MovePoint {
        point: points[2],
        position: DVec2::new(9.0, 5.0),
    });
    app.history.seal();
    assert_eq!(
        app.world
            .get(points[2])
            .unwrap()
            .property("Position")
            .cloned(),
        Some(Value::Vector2(Vector2::new(9.0, 5.0)))
    );
    app.undo();
    assert_eq!(
        app.world
            .get(points[2])
            .unwrap()
            .property("Position")
            .cloned(),
        Some(Value::Vector2(Vector2::new(6.0, 4.0))),
        "one drag is one step"
    );
}

#[test]
fn baking_saves_the_solid_and_keeps_it_as_a_mesh_part_in_a_model() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-sketch-bake-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Sketch Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    app.history.seal();
    extruded(&mut app, sketch);
    app.generate_frame();
    let profile = children_of(&app, sketch, ClassName::SketchProfile)[0];
    app.apply(profile, Edit::BakeSpline);
    assert!(app.world.get(sketch).is_none());
    let model = app.selected.unwrap();
    let baked = app.world.get(model).unwrap();
    assert_eq!(baked.class(), ClassName::Model);
    assert_eq!(baked.name(), "Sketch");
    let body = baked.children()[0];
    let mesh = app.world.get(body).unwrap();
    assert_eq!(mesh.class(), ClassName::MeshPart);
    let Some(Value::String(file)) = mesh.property("MeshId").cloned() else {
        panic!("the baked solid has a model file");
    };
    assert!(file.ends_with(".sketch.glb"), "{file}");
    assert!(folder.join(&file).is_file(), "{file} is saved");
    assert_eq!(app.history.undo_label(), Some("Bake Sketch"));
    app.undo();
    assert!(app.world.get(sketch).is_some());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn the_hole_tool_drills_into_the_solid_in_one_step_and_moves_with_a_drag() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    // A plate below the sketch, for the hole to drill down into.
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    app.history.seal();
    let extrude = extruded(&mut app, sketch);
    app.world
        .set_property(extrude, "Distance", Value::Number(-1.0))
        .unwrap();
    app.generate_frame();
    app.history.seal();
    let triangles = |app: &EditorApp| {
        let body = app.world.get(extrude).unwrap().children()[0];
        let Some(Value::String(model)) = app.world.get(body).unwrap().property("MeshId") else {
            panic!("the solid has a model");
        };
        app.assets
            .model_blocking(model)
            .map(|m| m.primitives.iter().map(|p| p.indices.len()).sum::<usize>())
            .unwrap_or(0)
    };
    let plain = triangles(&app);
    app.viewport.sketch.tool = SketchTool::Hole;
    app.viewport.sketch.hole_diameter = 1.0;
    app.viewport.sketch.hole_depth = 2.0;
    app.viewport.sketch.hole_type = 1;
    app.sketch_action(SketchAction::AddHole {
        sketch,
        at: DVec2::new(1.0, 1.0),
    });
    let holes = children_of(&app, sketch, ClassName::SketchHole);
    assert_eq!(holes.len(), 1);
    assert_eq!(app.selected, Some(holes[0]));
    assert_eq!(
        app.sketch_editing(),
        Some(sketch),
        "a hole keeps the sketch open"
    );
    let hole = app.world.get(holes[0]).unwrap();
    assert_eq!(
        hole.property("Position"),
        Some(&Value::Vector2(Vector2::new(1.0, 1.0)))
    );
    assert_eq!(hole.property("Diameter"), Some(&Value::Number(1.0)));
    assert!(matches!(
        hole.property("HoleType"),
        Some(Value::EnumItem(e)) if e.item == "Counterbore"
    ));
    assert_eq!(app.history.undo_label(), Some("Drill Hole"));
    app.generate_frame();
    assert!(triangles(&app) > plain, "the plate has a hole in it");
    app.history.seal();
    app.sketch_action(SketchAction::MoveHole {
        hole: holes[0],
        position: DVec2::new(-2.0, 0.5),
    });
    assert_eq!(
        app.world.get(holes[0]).unwrap().property("Position"),
        Some(&Value::Vector2(Vector2::new(-2.0, 0.5)))
    );
    app.history.seal();
    app.undo();
    app.undo();
    app.generate_frame();
    assert!(children_of(&app, sketch, ClassName::SketchHole).is_empty());
    assert_eq!(triangles(&app), plain, "undone, the plate is whole again");
}

#[test]
fn cut_parts_cuts_a_sketchs_holes_out_of_parts_it_reaches_as_one_step() {
    let parent =
        std::env::temp_dir().join(format!("axcenity-editor-sketch-cut-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Cut Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let block = |app: &mut EditorApp, x: f32| {
        let part = app.world.create(ClassName::Part).unwrap();
        app.world.set_name(part, "Block").unwrap();
        app.world
            .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.5, 2.0)))
            .unwrap();
        app.world
            .set_property(part, "Size", Value::Vector3(Vector3::new(4.0, 1.0, 4.0)))
            .unwrap();
        app.world.set_parent(part, Some(workspace)).unwrap();
        part
    };
    let under = block(&mut app, 4.0);
    let far = block(&mut app, 40.0);
    // On the block's top, drilled not quite through it, so the project's
    // Ground under it isn't cut too.
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(4.0, 1.0, 2.0),
        turn: Quat::IDENTITY,
        reach: 8.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    app.viewport.sketch.hole_depth = 0.9;
    app.sketch_action(SketchAction::AddHole {
        sketch,
        at: DVec2::ZERO,
    });
    app.history.seal();
    app.cut_parts(sketch);
    let union = app.world.get(under).unwrap().parent().unwrap();
    let cut = app.world.get(union).unwrap();
    assert_eq!(cut.class(), ClassName::UnionOperation);
    assert_eq!(cut.parent(), Some(workspace));
    let Some(Value::String(file)) = cut.property("MeshId").cloned() else {
        panic!("the cut part has a model file");
    };
    assert!(folder.join(&file).is_file(), "{file} is saved");
    assert_eq!(
        app.world.get(far).unwrap().parent(),
        Some(workspace),
        "a part the hole doesn't reach stays as it was"
    );
    assert_eq!(app.history.undo_label(), Some("Cut 1 part"));
    app.undo();
    assert_eq!(app.world.get(under).unwrap().parent(), Some(workspace));
    assert!(app.world.get(union).is_none());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_moulding_comes_with_a_sweep_that_follows_the_spline_picked_and_bakes() {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-sketch-sweep-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, "Sweep Test").unwrap();
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let spline = app.world.create(ClassName::Spline).unwrap();
    app.world.set_parent(spline, Some(workspace)).unwrap();
    for at in [Vector3::new(0.0, 3.0, 0.0), Vector3::new(10.0, 3.0, 0.0)] {
        let point = app.world.create(ClassName::SplinePoint).unwrap();
        app.world
            .set_property(point, "Position", Value::Vector3(at))
            .unwrap();
        app.world.set_parent(point, Some(spline)).unwrap();
    }
    let sketch = placed(&mut app);
    app.add_sketch_moulding(sketch, axcenity_mesh_edit::profile::Moulding::HandrailRound);
    let profiles = children_of(&app, sketch, ClassName::SketchProfile);
    let sweeps = children_of(&app, sketch, ClassName::Sweep);
    assert_eq!((profiles.len(), sweeps.len()), (1, 1));
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    assert_eq!(app.selected, Some(profiles[0]));
    assert_eq!(app.world.get(profiles[0]).unwrap().name(), "HandrailRound");
    assert_eq!(app.history.undo_label(), Some("Draw Round handrail"));
    app.generate_frame();
    assert!(
        app.world.get(sweeps[0]).unwrap().children().is_empty(),
        "no solid before a Spline is picked"
    );
    app.history.seal();
    app.set_sketch_property(sweeps[0], "Path", Value::Instance(Some(spline)));
    app.generate_frame();
    let body = app.world.get(sweeps[0]).unwrap().children()[0];
    let Some(Value::Vector3(size)) = app.world.get(body).unwrap().property("Size").cloned() else {
        panic!("the Body has a size");
    };
    assert!(
        (size.x - 10.0).abs() < 1e-3 && (size.y - 0.3).abs() < 1e-3,
        "{size:?}"
    );
    app.history.seal();
    app.bake_sketch(sketch);
    assert!(app.world.get(sketch).is_none());
    let model = app.selected.unwrap();
    let baked = app.world.get(model).unwrap().children()[0];
    let Some(Value::String(file)) = app.world.get(baked).unwrap().property("MeshId").cloned()
    else {
        panic!("the baked rail has a model file");
    };
    assert!(folder.join(&file).is_file(), "{file} is saved");
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn add_revolve_and_add_loft_make_solids_in_one_step_each() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Rectangle {
            center: DVec2::new(1.0, 0.0),
            size: DVec2::new(1.0, 2.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
    });
    app.history.seal();
    app.make_from_sketch(sketch, ClassName::Revolve, false);
    let revolve = children_of(&app, sketch, ClassName::Revolve)[0];
    assert_eq!(app.selected, Some(revolve));
    assert_eq!(app.sketch_editing(), Some(sketch));
    assert_eq!(app.history.undo_label(), Some("Add Revolve"));
    app.generate_frame();
    assert_eq!(
        app.world.get(revolve).unwrap().children().len(),
        1,
        "a Body"
    );
    app.history.seal();
    // A second sketch above, and a Loft up to it.
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(4.0, 5.0, 2.0),
        turn: Quat::IDENTITY,
        reach: 8.0,
        host: None,
    });
    let top = app.selected.unwrap();
    app.sketch_action(SketchAction::AddProfile {
        sketch: top,
        shape: Shape::Circle {
            center: DVec2::ZERO,
            radius: 1.0,
        },
    });
    app.history.seal();
    app.make_from_sketch(sketch, ClassName::Loft, false);
    let loft = children_of(&app, sketch, ClassName::Loft)[0];
    app.set_sketch_property(loft, "To", Value::Instance(Some(top)));
    app.generate_frame();
    assert_eq!(app.world.get(loft).unwrap().children().len(), 1, "a Body");
    app.history.seal();
    app.undo();
    app.undo();
    app.generate_frame();
    assert!(children_of(&app, sketch, ClassName::Loft).is_empty());
}

#[test]
fn rounding_a_paths_corners_is_one_step_and_a_pattern_widens_the_solid() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    let corner = |x, y| PathPoint::corner(DVec2::new(x, y));
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Path(vec![
            corner(0.0, 0.0),
            corner(6.0, 0.0),
            corner(6.0, 4.0),
            corner(0.0, 4.0),
        ]),
    });
    app.history.seal();
    let profile = children_of(&app, sketch, ClassName::SketchProfile)[0];
    app.round_path_corners(profile, 1.0);
    app.round_path_corners(profile, 1.5);
    app.history.seal();
    let radii = |app: &EditorApp| -> Vec<f64> {
        children_of(app, profile, ClassName::SketchPoint)
            .into_iter()
            .map(|p| {
                app.world
                    .get(p)
                    .unwrap()
                    .property("CornerRadius")
                    .and_then(Value::as_number)
                    .unwrap()
            })
            .collect()
    };
    assert_eq!(radii(&app), vec![1.5; 4]);
    assert_eq!(app.history.undo_label(), Some("Round the corners of Path"));
    app.undo();
    assert_eq!(radii(&app), vec![0.0; 4], "one drag is one step");

    // Three in a row, 10 apart, and a bevel round the top.
    let extrude = extruded(&mut app, sketch);
    app.generate_frame();
    let size_of = |app: &EditorApp| {
        let body = app.world.get(extrude).unwrap().children()[0];
        app.world
            .get(body)
            .unwrap()
            .property("Size")
            .and_then(Value::as_vector3)
            .unwrap()
    };
    let one = size_of(&app);
    let pattern = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "SketchPattern".to_owned(),
        item: "Row".to_owned(),
    });
    app.set_sketch_property(extrude, "Pattern", pattern);
    app.set_sketch_property(
        extrude,
        "PatternSpacing",
        Value::Vector2(Vector2::new(10.0, 0.0)),
    );
    let chamfer = Value::EnumItem(axcenity_core::EnumItem {
        enum_name: "ExtrudeEdges".to_owned(),
        item: "Chamfer".to_owned(),
    });
    app.set_sketch_property(extrude, "Edges", chamfer);
    app.generate_frame();
    let three = size_of(&app);
    assert!((three.x - (one.x + 20.0)).abs() < 1e-3, "{one:?} {three:?}");
    assert!((three.y - one.y).abs() < 1e-3);
}

#[test]
fn a_parameter_drives_a_formula_and_setting_the_value_by_hand_drops_it() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    app.history.seal();
    let extrude = extruded(&mut app, sketch);
    app.apply(
        sketch,
        Edit::Attribute("Height".into(), Some(Value::Number(3.0))),
    );
    app.history.seal();
    app.set_sketch_property(
        extrude,
        "Formulas",
        Value::String("Distance = Height * 2".into()),
    );
    app.history.seal();
    app.generate_frame();
    let distance = |app: &EditorApp| {
        app.world
            .get(extrude)
            .unwrap()
            .property("Distance")
            .and_then(Value::as_number)
            .unwrap()
    };
    assert_eq!(distance(&app), 6.0);
    app.apply(
        sketch,
        Edit::Attribute("Height".into(), Some(Value::Number(5.0))),
    );
    app.history.seal();
    app.generate_frame();
    assert_eq!(distance(&app), 10.0);
    // Undoing the parameter puts the distance back with it.
    app.undo();
    app.generate_frame();
    assert_eq!(distance(&app), 6.0);

    // Set by hand, the distance stays and its formula goes, in one step.
    app.set_sketch_property(extrude, "Distance", Value::Number(1.5));
    app.history.seal();
    app.generate_frame();
    assert_eq!(distance(&app), 1.5);
    let formulas = |app: &EditorApp| {
        app.world
            .get(extrude)
            .unwrap()
            .property("Formulas")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned()
    };
    assert_eq!(formulas(&app), "");
    app.undo();
    app.generate_frame();
    assert_eq!(formulas(&app), "Distance = Height * 2");
    assert_eq!(distance(&app), 6.0);
}

#[test]
fn the_sketches_sample_opens_with_every_solid_made_and_its_bench_held_square() {
    let folder = copy_of_example("sketches", "sketch sample");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    for id in app.world.all_of(ClassName::Extrude).collect::<Vec<_>>() {
        let name = app.world.get(id).unwrap().name().to_owned();
        assert_eq!(
            app.world.get(id).unwrap().children().len(),
            1,
            "{name} makes its solid"
        );
    }
    // The planter is as wide as its Width parameter.
    let planter = app
        .world
        .find_first_child(app.world.workspace(), "Planter")
        .unwrap();
    let extrude = app
        .world
        .all_of(ClassName::Extrude)
        .find(|&id| app.world.get(id).unwrap().name() == "Planter")
        .unwrap();
    let body = app.world.get(extrude).unwrap().children()[0];
    let size = |app: &EditorApp| {
        app.world
            .get(body)
            .unwrap()
            .property("Size")
            .and_then(Value::as_vector3)
            .unwrap()
    };
    assert!((size(&app).x - 6.0).abs() < 1e-3, "{:?}", size(&app));
    app.apply(
        planter,
        Edit::Attribute("Width".into(), Some(Value::Number(9.0))),
    );
    app.generate_frame();
    let body = app.world.get(extrude).unwrap().children()[0];
    let wide = app
        .world
        .get(body)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    assert!((wide.x - 9.0).abs() < 1e-3, "{wide:?}");
    // The bench's L keeps its arm 1 across.
    let seat = app
        .world
        .all_of(ClassName::SketchProfile)
        .find(|&id| app.world.get(id).unwrap().name() == "L Seat")
        .unwrap();
    let points = children_of(&app, seat, ClassName::SketchPoint);
    let at = |k: usize| match app.world.get(points[k]).unwrap().property("Position") {
        Some(Value::Vector2(v)) => *v,
        _ => panic!(),
    };
    assert!(((at(5).x - at(4).x).abs() - 1.0).abs() < 1e-4);
    let problems: Vec<String> = app
        .output
        .lines()
        .iter()
        .filter(|line| {
            matches!(
                line.kind,
                crate::output::OutputKind::Warning | crate::output::OutputKind::Error
            )
        })
        .map(|line| line.text.clone())
        .collect();
    assert!(problems.is_empty(), "{problems:?}");
}

/// What the Sketch panel says, drawn twice so its layout settles.
fn panel_texts(app: &mut EditorApp) -> Vec<String> {
    let ctx = crate::theme::test_context();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    let mut texts = Vec::new();
    for _ in 0..2 {
        let output = crate::theme::run(&ctx, Default::default(), |ui| {
            app.sketch_panel(ui.ctx(), rect);
        });
        texts = super::tests::drawn_texts(&output)
            .into_iter()
            .map(|(text, _)| text)
            .collect();
    }
    texts
}

fn shows(texts: &[String], words: &str) -> bool {
    texts.iter().any(|text| text.contains(words))
}

#[test]
fn the_sketch_panel_shows_one_step_at_a_time_and_more_options_on_request() {
    let mut app = EditorApp::new(None);
    // Face: only where to click, and Cancel.
    app.start_sketch();
    let texts = panel_texts(&mut app);
    assert!(
        shows(&texts, "Click a face or the ground to draw on it."),
        "{texts:?}"
    );
    assert!(shows(&texts, "Cancel"));
    assert!(!shows(&texts, "Rectangle") && !shows(&texts, "Distance"));
    // Draw: the tools and Finish, nothing about the solid.
    let sketch = placed(&mut app);
    let texts = panel_texts(&mut app);
    assert!(
        shows(&texts, "Pick a tool and draw a shape on the grid."),
        "{texts:?}"
    );
    assert!(shows(&texts, "Rectangle") && shows(&texts, "Finish"));
    assert!(
        !shows(&texts, "Distance") && !shows(&texts, "Taper"),
        "{texts:?}"
    );
    assert!(shows(&texts, "More options"));
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    let texts = panel_texts(&mut app);
    assert!(
        shows(
            &texts,
            "Draw more, or pick what to make from it under Make."
        ),
        "{texts:?}"
    );
    assert!(shows(&texts, "Drawing in Sketch"), "{texts:?}");
    for words in ["Extrude", "Cut", "Sweep", "Revolve", "Loft", "New Sketch"] {
        assert!(shows(&texts, words), "{words} in {texts:?}");
    }
    // Extrude: its own settings in plain words, Edit Sketch, Done and
    // Cancel, and no drawing tools.
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    let texts = panel_texts(&mut app);
    assert!(
        shows(&texts, "Drag the arrow or type a distance. Enter keeps it."),
        "{texts:?}"
    );
    for words in [
        "Distance",
        "Makes",
        "New solid",
        "Grows",
        "Both ways",
        "Taper",
    ] {
        assert!(shows(&texts, words), "{words} in {texts:?}");
    }
    assert!(shows(&texts, "Edit Sketch") && shows(&texts, "Done") && shows(&texts, "Cancel"));
    assert!(
        !shows(&texts, "Rectangle") && !shows(&texts, "Add Revolve"),
        "{texts:?}"
    );
    // More options: everything else, and it stays open.
    app.viewport.sketch.more = true;
    let texts = panel_texts(&mut app);
    for words in [
        "Parameters",
        "Formulas",
        "Pattern",
        "Add Sweep",
        "Add Revolve",
        "Add Loft",
    ] {
        assert!(shows(&texts, words), "{words} in {texts:?}");
    }
    // Edit Sketch goes back to drawing.
    app.edit_sketch(sketch);
    assert_eq!(app.selected, Some(sketch));
    let texts = panel_texts(&mut app);
    assert!(shows(&texts, "Rectangle"), "{texts:?}");
}

/// With `AXCENITY_SNAPSHOTS` set: the Sketch panel while drawing (its
/// tools and Make row) and while shaping an Extrude, at twice its size, to
/// see its pictures.
#[test]
fn the_sketch_panel_shows_its_pictures() {
    let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) else {
        return;
    };
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: plate(),
    });
    let appearance = crate::theme::Appearance {
        ui_scale: 2.0,
        ..Default::default()
    };
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 420.0));
    crate::snapshot::snapshot(
        &folder.join("sketch-panel-draw.png"),
        rect.size(),
        vec![Vec::new(); 3],
        |ui| {
            crate::theme::apply(ui.ctx(), &appearance);
            app.sketch_panel(ui.ctx(), rect);
        },
    );
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    app.viewport.sketch.more = true;
    crate::snapshot::snapshot(
        &folder.join("sketch-panel-extrude.png"),
        egui::vec2(700.0, 700.0),
        vec![Vec::new(); 3],
        |ui| {
            crate::theme::apply(ui.ctx(), &appearance);
            app.sketch_panel(
                ui.ctx(),
                egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 700.0)),
            );
        },
    );
}

#[test]
fn turning_features_off_from_the_explorer_is_one_step_and_takes_their_solids_away() {
    let mut app = EditorApp::new(None);
    let sketch = placed(&mut app);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: Shape::Rectangle {
            center: DVec2::new(1.0, 0.0),
            size: DVec2::new(1.0, 2.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
    });
    app.history.seal();
    let extrude = extruded(&mut app, sketch);
    app.make_from_sketch(sketch, ClassName::Revolve, false);
    app.confirm_shaping();
    app.history.seal();
    let revolve = children_of(&app, sketch, ClassName::Revolve)[0];
    app.generate_frame();
    let made = |app: &EditorApp, id| app.world.get(id).unwrap().children().len();
    assert_eq!((made(&app, extrude), made(&app, revolve)), (1, 1));

    // Both picked, Turn Off on one of them turns both off.
    app.selection = vec![extrude, revolve];
    app.act(Action::SetFeatureOn(revolve, false));
    assert_eq!(app.history.undo_label(), Some("Turn off 2 features"));
    app.generate_frame();
    assert_eq!((made(&app, extrude), made(&app, revolve)), (0, 0));
    // A sketch isn't a feature: nothing to turn off.
    app.selection = vec![sketch];
    app.act(Action::SetFeatureOn(sketch, false));
    assert_eq!(app.history.undo_label(), Some("Turn off 2 features"));

    app.undo();
    app.generate_frame();
    assert_eq!((made(&app, extrude), made(&app, revolve)), (1, 1));
    let on = |app: &EditorApp, id| app.world.get(id).unwrap().property("Enabled").cloned();
    assert_eq!(on(&app, extrude), Some(Value::Bool(true)));
}
