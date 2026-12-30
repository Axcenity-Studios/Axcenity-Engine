//! End drops the selection onto the surface below: each lands on the first
//! thing under it, a stack lands on itself, one undo step.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};

use axcenity_render::glam::Vec3;
use eframe::egui;

use super::*;

/// A 2-unit cube with its middle at `at`.
fn block(app: &mut EditorApp, name: &str, at: (f32, f32, f32)) -> InstanceId {
    let workspace = app.world.workspace();
    let part = app.world.create(ClassName::Part).unwrap();
    app.world.set_name(part, name).unwrap();
    let vector = |(x, y, z)| Value::Vector3(Vector3::new(x, y, z));
    app.world
        .set_property(part, "Position", vector(at))
        .unwrap();
    app.world
        .set_property(part, "Size", vector((2.0, 2.0, 2.0)))
        .unwrap();
    app.world.set_parent(part, Some(workspace)).unwrap();
    part
}

fn y_of(app: &EditorApp, id: InstanceId) -> f32 {
    match app.world.get(id).unwrap().property("Position") {
        Some(Value::Vector3(at)) => at.y,
        other => panic!("{other:?}"),
    }
}

#[test]
fn end_drops_each_selected_thing_onto_what_is_under_it_in_one_undo_step() {
    let mut app = EditorApp::new(None);
    // A floor whose top is at 0, a crate floating over it, and a box
    // stacked high over the crate.
    let floor = block(&mut app, "Floor", (0.0, -1.0, 0.0));
    app.world
        .set_property(floor, "Size", Value::Vector3(Vector3::new(40.0, 2.0, 40.0)))
        .unwrap();
    let low = block(&mut app, "Crate", (0.0, 5.0, 0.0));
    let high = block(&mut app, "Box", (0.0, 20.0, 0.0));
    app.history.seal();
    let steps = app.history.step_numbers().0.len();
    app.select_many(vec![high, low]);
    app.drop_selection_to_surface();
    assert!((y_of(&app, low) - 1.0).abs() < 1e-3, "{}", y_of(&app, low));
    assert!(
        (y_of(&app, high) - 3.0).abs() < 1e-3,
        "the box lands on the crate where it ended up: {}",
        y_of(&app, high)
    );
    assert_eq!(app.history.step_numbers().0.len(), steps + 1);
    assert_eq!(
        app.history.undo_label(),
        Some("Drop 2 items to the surface")
    );
    app.undo();
    assert_eq!(y_of(&app, low), 5.0);
    assert_eq!(y_of(&app, high), 20.0);
}

#[test]
fn something_with_nothing_under_it_stays_put() {
    let mut app = EditorApp::new(None);
    let lone = block(&mut app, "Lone", (500.0, 10.0, 500.0));
    app.history.seal();
    app.select_many(vec![lone]);
    app.drop_selection_to_surface();
    assert_eq!(y_of(&app, lone), 10.0);
}

#[test]
fn the_end_key_drops_the_selection() {
    let mut app = EditorApp::new(Some(&super::tests::example("touched")));
    let part = block(&mut app, "Falling Crate", (0.0, 60.0, 0.0));
    app.select_many(vec![part]);
    super::tests::press(&mut app, egui::Modifiers::NONE, egui::Key::End);
    assert!(y_of(&app, part) < 59.0, "{}", y_of(&app, part));
    assert_eq!(
        app.history.undo_label(),
        Some("Drop Falling Crate to the surface")
    );
}

/// A 20 × 20 room of walls with a baseboard round it, made: the baseboard
/// is one moulding swept round the room, a MeshPart whose box covers the
/// whole floor up to the moulding's top. Returns the room and its baseboard.
pub(super) fn room_with_a_baseboard(app: &mut EditorApp) -> (InstanceId, InstanceId) {
    let plan = super::tests::inserted(app, crate::tree::Insertable::FloorPlan, None);
    app.plan_action(crate::viewport::floor_plan::PlanAction::AddWalls {
        plan,
        corners: vec![
            axcenity_render::glam::Vec2::new(0.0, 0.0),
            axcenity_render::glam::Vec2::new(20.0, 0.0),
            axcenity_render::glam::Vec2::new(20.0, 20.0),
            axcenity_render::glam::Vec2::new(0.0, 20.0),
        ],
        closed: true,
    });
    app.history.seal();
    let rooms = axcenity_procedural::floor_plan::Plan::of(&app.world, plan)
        .unwrap()
        .rooms;
    app.switch_rooms(&rooms, "Baseboard", true);
    app.history.seal();
    app.generate_frame();
    let room = app
        .world
        .descendants(plan)
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().class() == ClassName::PlanRoom)
        .unwrap();
    let baseboard = app
        .world
        .descendants(room)
        .into_iter()
        .find(|&id| app.world.get(id).unwrap().name() == "Baseboard")
        .expect("a baseboard round the room");
    (room, baseboard)
}

/// The middle of `id`'s world box.
pub(super) fn middle(app: &EditorApp, id: InstanceId) -> Vec3 {
    let (min, max) = super::assets::bounds(&app.world, &[id]).unwrap();
    (min + max) / 2.0
}

/// The world box of `id`: its bottom and top.
pub(super) fn heights(app: &EditorApp, id: InstanceId) -> (f32, f32) {
    let (min, max) = super::assets::bounds(&app.world, &[id]).unwrap();
    (min.y, max.y)
}

#[test]
fn end_lands_on_a_rooms_floor_not_on_its_baseboards_box() {
    let mut app = EditorApp::new(None);
    let (room, baseboard) = room_with_a_baseboard(&mut app);
    let (floor, board_top) = heights(&app, baseboard);
    assert!(
        board_top - floor > 0.3,
        "a baseboard stands up off the floor"
    );
    // In the middle of the room, far from any wall, but over the box.
    let mid = middle(&app, baseboard);
    let crate_ = block(&mut app, "Crate", (mid.x, 6.0, mid.z));
    let _ = room;
    app.select_many(vec![crate_]);
    app.drop_selection_to_surface();
    let (bottom, _) = heights(&app, crate_);
    assert!(
        (bottom - floor).abs() < 0.02,
        "on the floor at {floor}, not the baseboard's box at {board_top}: {bottom}"
    );
}

#[test]
fn a_part_dragged_over_a_rooms_floor_rests_on_it_not_on_its_baseboards_box() {
    let mut app = EditorApp::new(None);
    let (_, baseboard) = room_with_a_baseboard(&mut app);
    let (floor, _) = heights(&app, baseboard);
    let mid = middle(&app, baseboard);
    let crate_ = block(&mut app, "Crate", (mid.x, 6.0, mid.z));
    let mut place =
        crate::placing::PlaceDrag::start(&app.world, crate_, Vec3::new(mid.x, 7.0, mid.z)).unwrap();
    let down = axcenity_scene::Ray {
        origin: Vec3::new(mid.x + 2.0, 40.0, mid.z - 4.0),
        direction: Vec3::NEG_Y,
    };
    let Some(Value::Vector3(at)) = place.update(&app.world, &app.assets, down, &app.snap) else {
        panic!("the floor is under the pointer");
    };
    assert!(
        (at.y - 1.0 - floor).abs() < 0.02,
        "its 2-unit box on the floor at {floor}: middle at {}",
        at.y
    );
}
