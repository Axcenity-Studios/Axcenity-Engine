//! Making solids from a sketch, as the user picks them: shapes drawn with
//! the ribbon's draw tools go in one sketch (the one being drawn in), an
//! empty sketch isn't kept, and a Cut starts at a sensible depth, goes
//! Through all on a thin baseplate, a thick block and a floor plan wall,
//! and is kept as one undo step.

use axcenity_core::{ClassName, InstanceId, Value, Vector2, Vector3};
use axcenity_mesh_edit::profile::Shape;
use axcenity_render::glam::{DVec2, Quat, Vec3};

use super::*;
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

fn distance(app: &EditorApp, id: InstanceId) -> f64 {
    app.world
        .get(id)
        .unwrap()
        .property("Distance")
        .and_then(Value::as_number)
        .unwrap()
}

fn sketches(app: &EditorApp) -> usize {
    app.world.all_of(ClassName::Sketch).count()
}

fn circle(x: f64) -> Shape {
    Shape::Circle {
        center: DVec2::new(x, 0.0),
        radius: 0.5,
    }
}

/// A Part `size` big standing on the ground at `(x, z)`.
fn block(app: &mut EditorApp, (x, z): (f32, f32), size: Vec3) -> InstanceId {
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, "Block").unwrap();
    let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
    let at = Vec3::new(x, size.y / 2.0, z);
    app.world
        .set_property(part, "Position", vector(at))
        .unwrap();
    app.world.set_property(part, "Size", vector(size)).unwrap();
    app.world
        .set_parent(part, Some(app.world.workspace()))
        .unwrap();
    part
}

/// A sketch on the top of `part` (`height` tall at `(x, z)`), with a circle
/// drawn on it.
fn circle_on_top(app: &mut EditorApp, (x, z): (f32, f32), height: f32) -> InstanceId {
    app.sketch_action(SketchAction::Place {
        origin: Vec3::new(x, height, z),
        turn: Quat::IDENTITY,
        reach: 4.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: circle(0.0),
    });
    app.history.seal();
    app.generate_frame();
    sketch
}

fn project(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-sketch-make-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    let folder = axcenity_project::create_project(&parent, name).unwrap();
    (parent, folder)
}

#[test]
fn shapes_drawn_with_the_ribbon_tools_go_in_the_sketch_being_drawn_in() {
    let mut app = EditorApp::new(None);
    // The first shape drawn anywhere makes a sketch.
    app.toggle_draw_tool(SketchTool::Rectangle);
    assert!(app.viewport.sketch.anywhere);
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: Vec3::new(2.0, 0.0, 2.0),
        turn: Quat::IDENTITY,
        shape: circle(0.0),
        name: None,
        host: None,
    });
    assert_eq!(sketches(&app), 1);
    let sketch = app.world.all_of(ClassName::Sketch).next().unwrap();
    // The next shapes go in it, not each into a sketch of its own, also
    // after switching tools and clicking away.
    assert!(!app.viewport.sketch.anywhere);
    assert_eq!(app.sketch_editing(), Some(sketch));
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: circle(2.0),
    });
    app.history.seal();
    app.select_from_viewport(None);
    app.toggle_draw_tool(SketchTool::Circle);
    assert_eq!(app.sketch_editing(), Some(sketch));
    assert_eq!(app.viewport.sketch.tool, SketchTool::Circle);
    assert!(!app.viewport.sketch.anywhere);
    app.sketch_action(SketchAction::AddProfile {
        sketch,
        shape: circle(4.0),
    });
    assert_eq!(sketches(&app), 1);
    assert_eq!(children_of(&app, sketch, ClassName::SketchProfile).len(), 3);
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    // Finish ends it: the next shape drawn anywhere starts a new sketch.
    app.finish_sketch(sketch);
    app.toggle_draw_tool(SketchTool::Rectangle);
    assert!(app.viewport.sketch.anywhere);
}

#[test]
fn a_sketch_left_with_nothing_drawn_in_it_is_not_kept() {
    let mut app = EditorApp::new(None);
    let steps = app.history.step_numbers().0.len();
    app.start_sketch();
    app.sketch_action(SketchAction::Place {
        origin: Vec3::ZERO,
        turn: Quat::IDENTITY,
        reach: 4.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    app.history.seal();
    app.finish_sketch(sketch);
    assert!(app.world.get(sketch).is_none());
    assert_eq!(sketches(&app), 0);
    assert_eq!(app.history.step_numbers().0.len(), steps, "no step left");
}

#[test]
fn several_shapes_make_a_solid_from_the_picked_one_only() {
    let mut app = EditorApp::new(None);
    app.sketch_action(SketchAction::Place {
        origin: Vec3::ZERO,
        turn: Quat::IDENTITY,
        reach: 8.0,
        host: None,
    });
    let sketch = app.selected.unwrap();
    for x in [0.0, 3.0] {
        app.sketch_action(SketchAction::AddProfile {
            sketch,
            shape: circle(x),
        });
        app.history.seal();
    }
    // The second circle is picked: the Extrude uses only it.
    let second = children_of(&app, sketch, ClassName::SketchProfile)[1];
    let name = app.world.get(second).unwrap().name().to_owned();
    app.make_from_sketch(sketch, ClassName::Extrude, false);
    let extrude = app.selected.unwrap();
    assert_eq!(
        app.world.get(extrude).unwrap().property("Shapes").cloned(),
        Some(Value::String(name.clone()))
    );
    let used = axcenity_procedural::sketch::feature_outlines(&app.world, sketch, extrude);
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].0, second);
    app.confirm_shaping();
}

#[test]
fn a_cut_on_a_thin_baseplate_starts_halfway_and_goes_through_all_when_kept() {
    let (parent, folder) = project("Thin");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let plate = block(&mut app, (0.0, 0.0), Vec3::new(8.0, 0.4, 8.0));
    app.history.seal();
    let sketch = circle_on_top(&mut app, (0.0, 0.0), 0.4);
    app.make_from_sketch(sketch, ClassName::Extrude, true);
    let cut = app.selected.unwrap();
    // Half the plate's thickness, not through it by accident.
    assert!(
        (distance(&app, cut) + 0.2).abs() < 1e-3,
        "{}",
        distance(&app, cut)
    );
    app.cut_through_all(cut);
    assert!(
        (distance(&app, cut) + 0.41).abs() < 1e-3,
        "{}",
        distance(&app, cut)
    );
    app.generate_frame();
    assert!(crate::viewport::pull::far_cap(&app.world, cut).is_some());
    // The plate is cut when it's kept, as one step.
    assert_eq!(app.world.get(plate).unwrap().parent(), Some(workspace));
    assert!(app.confirm_shaping());
    let union = app.world.get(plate).unwrap().parent().unwrap();
    assert_eq!(
        app.world.get(union).unwrap().class(),
        ClassName::UnionOperation
    );
    assert_eq!(app.history.undo_label(), Some("Cut Sketch"));
    app.undo();
    assert_eq!(app.world.get(plate).unwrap().parent(), Some(workspace));
    assert!(children_of(&app, sketch, ClassName::Extrude).is_empty());
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_cut_on_a_thick_block_starts_shallow_and_escape_leaves_it_whole() {
    let (parent, folder) = project("Thick");
    let mut app = EditorApp::new(Some(&folder));
    let workspace = app.world.workspace();
    let thick = block(&mut app, (0.0, 0.0), Vec3::new(6.0, 6.0, 6.0));
    app.history.seal();
    let sketch = circle_on_top(&mut app, (0.0, 0.0), 6.0);
    app.make_from_sketch(sketch, ClassName::Extrude, true);
    let cut = app.selected.unwrap();
    assert!((distance(&app, cut) + 1.0).abs() < 1e-3);
    app.cut_through_all(cut);
    assert!(
        (distance(&app, cut) + 6.01).abs() < 1e-3,
        "{}",
        distance(&app, cut)
    );
    app.cancel_shaping();
    assert!(app.world.get(cut).is_none());
    assert_eq!(app.world.get(thick).unwrap().parent(), Some(workspace));
    assert_eq!(app.selected, Some(sketch));
    let _ = std::fs::remove_dir_all(&parent);
}

#[test]
fn a_cut_on_a_floor_plan_wall_cuts_it_live_and_through_all_goes_through_it() {
    let mut app = EditorApp::new(None);
    let plan = app.world.create(ClassName::FloorPlan).unwrap();
    app.world
        .set_parent(plan, Some(app.world.workspace()))
        .unwrap();
    let wall = app.world.create(ClassName::PlanWall).unwrap();
    app.world.set_name(wall, "Wall").unwrap();
    for (name, at) in [("Start", (0.0, 0.0)), ("End", (20.0, 0.0))] {
        app.world
            .set_property(wall, name, Value::Vector2(Vector2::new(at.0, at.1)))
            .unwrap();
    }
    app.world.set_parent(wall, Some(plan)).unwrap();
    app.generate_frame();
    app.history.seal();
    let ray = axcenity_scene::Ray {
        origin: Vec3::new(10.0, 4.0, -20.0),
        direction: Vec3::Z,
    };
    let surface = crate::viewport::sketch::surface_under(&app.world, ray, None, 0.5)
        .expect("the wall's face");
    app.sketch_action(SketchAction::DrawOn {
        into: None,
        origin: surface.origin,
        turn: surface.turn,
        shape: Shape::Rectangle {
            center: DVec2::ZERO,
            size: DVec2::new(2.0, 3.0),
            corner_radius: 0.0,
            rotation: 0.0,
        },
        name: None,
        host: surface.host,
    });
    let sketch = app.world.all_of(ClassName::Sketch).next().unwrap();
    assert_eq!(app.world.get(sketch).unwrap().parent(), Some(wall));
    app.generate_frame();
    app.make_from_sketch(sketch, ClassName::Extrude, true);
    let cut = app.selected.unwrap();
    // The wall is 1 thick: the cut starts halfway in, then goes through.
    assert!(
        (distance(&app, cut) + 0.5).abs() < 1e-3,
        "{}",
        distance(&app, cut)
    );
    app.cut_through_all(cut);
    assert!(
        (distance(&app, cut) + 1.01).abs() < 1e-3,
        "{}",
        distance(&app, cut)
    );
    app.generate_frame();
    let cut_pieces = |app: &EditorApp| {
        axcenity_core::spline::made_children(&app.world, wall)
            .into_iter()
            .filter(|&id| {
                matches!(
                    app.world.get(id).unwrap().property("MeshId"),
                    Some(Value::String(mesh)) if mesh.starts_with(":runtime/plancut")
                )
            })
            .count()
    };
    assert_eq!(cut_pieces(&app), 1, "the wall is cut while it's adjusted");
    assert!(app.confirm_shaping());
    assert_eq!(app.history.undo_label(), Some("Cut Sketch"));
    app.undo();
    app.generate_frame();
    assert_eq!(cut_pieces(&app), 0);
}
