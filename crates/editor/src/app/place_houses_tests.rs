//! Quick Building's houses placed with a ghost (`place_houses.rs`).

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_render::glam::{DVec3, Vec3};

use super::super::EditorApp;
use super::super::place_browser::TURN_STEP;
use super::super::quick_houses::HOUSES;
use super::house_of;

/// An editor with a wide floor at y = 0 and a block named "Shed" 12 by 8
/// at the origin, the mouse over `at`.
fn app_over(at: Vec3) -> EditorApp {
    let mut app = EditorApp::new(None);
    let workspace = app.world.workspace();
    for (name, size, position) in [
        (
            "Floor",
            Vector3::new(2000.0, 1.0, 2000.0),
            Vector3::new(0.0, -0.5, 0.0),
        ),
        (
            "Shed",
            Vector3::new(12.0, 6.0, 8.0),
            Vector3::new(0.0, 3.0, 0.0),
        ),
    ] {
        let id = app.world.create(ClassName::Part).unwrap();
        for (property, value) in [
            ("Size", Value::Vector3(size)),
            ("Position", Value::Vector3(position)),
            ("Anchored", Value::Bool(true)),
        ] {
            app.world.set_property(id, property, value).unwrap();
        }
        app.world.set_name(id, name).unwrap();
        app.world.set_parent(id, Some(workspace)).unwrap();
    }
    point_at(&mut app, at);
    app
}

/// The mouse over `at`, seen from high up to the south.
fn point_at(app: &mut EditorApp, at: Vec3) {
    let eye = Vec3::new(0.0, 300.0, 400.0);
    app.viewport.pointer_ray = Some(axcenity_scene::Ray {
        origin: eye,
        direction: (at - eye).normalize(),
    });
}

fn plans(app: &EditorApp) -> Vec<InstanceId> {
    let workspace = app.world.workspace();
    app.world
        .get(workspace)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| app.world.get(id).unwrap().class() == ClassName::FloorPlan)
        .collect()
}

fn cottage() -> usize {
    HOUSES
        .iter()
        .position(|h| h.name == "Brick Cottage")
        .unwrap()
}

#[test]
fn a_picked_house_has_a_ghost_under_the_mouse_and_a_click_puts_it_there() {
    let ctx = eframe::egui::Context::default();
    let mut app = app_over(Vec3::new(100.0, 0.0, 60.0));
    app.arm_house(cottage());
    assert_eq!(
        house_of(app.placing.as_ref().unwrap().piece),
        Some(cottage())
    );
    // The mouse moves over the Scene view: the ghost follows it.
    app.update_place_ghost();
    point_at(&mut app, Vec3::new(120.0, 0.0, 40.0));
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().expect("a ghost under the mouse");
    assert!(ghost.verdict.fits(), "{:?}", ghost.verdict);
    assert!(!ghost.pieces.is_empty(), "drawn as it will look");
    assert_eq!(ghost.label.as_ref().unwrap().1, "Brick Cottage");
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(
        pose.foot.abs_diff_eq(DVec3::new(120.0, 0.0, 40.0), 1.0),
        "{pose:?}"
    );

    // `.` turns it.
    app.placing.as_mut().unwrap().turn += TURN_STEP;
    app.update_place_ghost();
    let turned = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert_eq!((turned.yaw - pose.yaw).rem_euclid(360.0), TURN_STEP);

    app.place_armed_piece(&ctx);
    let placed = plans(&app);
    assert_eq!(placed.len(), 1);
    assert_eq!(
        app.selected,
        Some(placed[0]),
        "selected for the Floor Plan tools"
    );
    assert_eq!(app.history.undo_label(), Some("Insert Brick Cottage"));
    assert!(app.placing.is_none(), "one house a pick");
    let plan = axcenity_procedural::floor_plan::Plan::of(&app.world, placed[0]).unwrap();
    let (width, depth) = HOUSES[cottage()].size();
    let middle = plan.to_world(
        axcenity_render::glam::Vec2::new(width / 2.0, depth / 2.0),
        0.0,
    );
    assert!(
        (middle.x - 120.0).abs() < 1.5 && (middle.z - 40.0).abs() < 1.5,
        "its middle where the mouse was: {middle}"
    );
    app.undo();
    assert!(plans(&app).is_empty(), "one undo step");
}

#[test]
fn over_something_the_ghost_is_orange_names_it_and_a_click_puts_nothing() {
    let ctx = eframe::egui::Context::default();
    let mut app = app_over(Vec3::new(40.0, 0.0, 40.0));
    app.arm_house(cottage());
    app.update_place_ghost();
    point_at(&mut app, Vec3::new(5.0, 0.0, 5.0));
    app.update_place_ghost();
    let ghost = app.viewport.ghost.ghost().unwrap();
    assert_eq!(ghost.verdict.reason(), Some("Overlaps Shed"));
    app.place_armed_piece(&ctx);
    assert!(plans(&app).is_empty());
    assert!(app.placing.is_some(), "still armed to try elsewhere");
}

#[test]
fn picked_without_the_mouse_moving_it_waits_on_open_ground_in_view() {
    let ctx = eframe::egui::Context::default();
    // The view looks at the shed; the mouse is still, over it.
    let mut app = app_over(Vec3::new(0.0, 0.0, 0.0));
    app.viewport
        .look_at(Vec3::new(0.0, 80.0, 120.0), Vec3::new(0.0, 0.0, 0.0));
    app.arm_house(cottage());
    app.update_place_ghost();
    app.update_place_ghost();
    let pose = app.placing.as_ref().unwrap().at.clone().unwrap();
    assert!(pose.verdict.fits(), "{:?}", pose.verdict);
    assert!(
        pose.foot.with_y(0.0).length() > 10.0,
        "beside the shed, not on it: {pose:?}"
    );
    // Enter (or a click with the mouse still) puts it there.
    app.place_armed_piece(&ctx);
    assert_eq!(plans(&app).len(), 1);
}

/// A house's paths and steps take a roadside material: written into the
/// project without saying "a material for roads" (coordinator
/// 2026-12-30).
#[test]
fn a_house_brings_its_materials_without_a_line_about_roads() {
    let folder = super::super::tests::copy_of_example("part", "house-materials");
    let mut app = EditorApp::new(Some(&folder));
    app.generate_frame();
    let before = app.output.lines().len();
    app.insert_quick_house(cottage());
    app.generate_frame();
    let said: Vec<String> = app.output.lines()[before..]
        .iter()
        .map(|line| line.text.clone())
        .collect();
    assert!(
        !said.iter().any(|line| line.contains("for roads")),
        "{said:?}"
    );
    assert_eq!(plans(&app).len(), 1);
}
