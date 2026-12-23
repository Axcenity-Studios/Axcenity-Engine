//! `workspace.CurrentCamera` in the editor's Play (unified Phase 31), with
//! the `camera` example. The player runs it in
//! `player/src/camera_tests.rs` and checks the same numbers, so the
//! flyover plays the same in both.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, PartType, UserInputType, Value, Vector3};
use axcenity_render::glam::Vec3;
use axcenity_scene::CameraView as ScreenView;
use axcenity_script::{CameraState, CameraView};

use super::EditorApp;
use super::tests::{copy_of_example, inserted, printed, property};
use crate::tree::Insertable;

const FRAME: f64 = 1.0 / 60.0;
const SIZE: (u32, u32) = (960, 540);

/// The flyover's points, as `camera.client.lua` makes them.
const CORNER: Vector3 = Vector3::new(30.0, 20.0, 30.0);
const OVERLOOK: Vector3 = Vector3::new(0.0, 30.0, 10.0);
const FAR_SIDE: Vector3 = Vector3::new(-30.0, 12.0, 10.0);

fn lerp(a: Vector3, b: Vector3, t: f32) -> Vector3 {
    Vector3::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
    )
}

fn near(a: Vector3, b: Vector3, within: f32) -> bool {
    (a.x - b.x).abs() < within && (a.y - b.y).abs() < within && (a.z - b.z).abs() < within
}

/// The camera the viewport draws during Play, as `chrome/panes.rs` asks.
fn shown(app: &EditorApp) -> CameraView {
    let (position, orientation) = app.viewport.camera_view();
    app.play.as_ref().unwrap().shown_camera(CameraState {
        position,
        orientation,
    })
}

fn frame(app: &mut EditorApp, input: &[InputEvent]) {
    app.play_frame(FRAME, input, None, None);
}

fn playing(test: &str) -> EditorApp {
    let folder = copy_of_example("camera", test);
    let mut app = EditorApp::new(Some(&folder));
    app.viewport.set_pixel_size(SIZE);
    app.play();
    app
}

fn done(app: &EditorApp) -> bool {
    printed(app)
        .iter()
        .any(|line| line.starts_with("Flyover done"))
}

/// Where `point` is drawn by the scene's own projection (the renderer's),
/// in pixels from the viewport's top left.
fn drawn_at(app: &EditorApp, point: Vector3) -> [f32; 2] {
    let shown = shown(app);
    let view = ScreenView::with_up(
        shown.render_camera(),
        SIZE.0 as f32 / SIZE.1 as f32,
        shown.up(),
    );
    let screen = view
        .project_point(Vec3::new(point.x, point.y, point.z))
        .expect("in front of the camera");
    [
        (screen.x + 1.0) / 2.0 * SIZE.0 as f32,
        (1.0 - screen.y) / 2.0 * SIZE.1 as f32,
    ]
}

fn position_of(app: &EditorApp, name: &str) -> Vector3 {
    let world = app.play.as_ref().unwrap().world();
    let id = world.find_first_child(world.workspace(), name).unwrap();
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

#[test]
fn a_scriptable_flyover_plays_as_in_the_player_and_stop_brings_the_editor_camera_back() {
    let mut app = playing("camera-flyover");
    let fly = app.viewport.camera_view();
    for step in 1..=60 {
        frame(&mut app, &[]);
        let view = shown(&app);
        let want = lerp(CORNER, OVERLOOK, step as f32 / 60.0);
        assert!(
            near(view.position, want, 1e-3),
            "frame {step}: {view:?}, want {want:?}"
        );
        assert!(app.play.as_ref().unwrap().holds_camera());
    }
    assert!(near(
        shown(&app).orientation,
        Vector3::new(-50.0, 0.0, 0.0),
        1e-2
    ));
    let mut views = Vec::new();
    while !done(&app) {
        assert!(views.len() < 300, "the flyover never ended");
        frame(&mut app, &[]);
        views.push(shown(&app));
    }
    for (step, view) in views[..views.len() - 1].iter().enumerate() {
        let want = lerp(OVERLOOK, FAR_SIDE, (step + 1) as f32 / 60.0);
        assert!(
            near(view.position, want, 1e-3),
            "frame {step}: {view:?}, want {want:?}"
        );
    }
    assert_eq!(views.len(), 60);

    // Custom again: the character's controller has the camera.
    let character = app.play.as_ref().unwrap().character_camera().unwrap();
    assert!(near(shown(&app).position, character.position, 1e-4));
    // The fly camera never moved, and comes back on Stop.
    assert_eq!(app.viewport.camera_view(), fly);
    app.stop();
    assert_eq!(app.viewport.camera_view(), fly);
}

#[test]
fn part_under_the_mouse_and_the_beacon_tag_line_up_with_what_the_viewport_draws() {
    let mut app = playing("camera-mouse");
    let mut moved = 0;
    let mut last = None;
    while !done(&app) {
        frame(&mut app, &[]);
        let camera = shown(&app);
        // The tag is centred over the beacon's top, as drawn.
        let session = app.play.as_ref().unwrap();
        let world = session.world();
        let tag = world
            .find_first_child(world.workspace(), "Hud")
            .and_then(|hud| world.find_first_child(hud, "Tag"))
            .unwrap();
        let layout = axcenity_ui::layout_ui(world, SIZE.0, SIZE.1, &[]);
        if let Some(element) = layout.elements.iter().find(|element| element.id == tag) {
            let beacon = position_of(&app, "Beacon");
            let want = drawn_at(&app, Vector3::new(beacon.x, beacon.y + 5.0, beacon.z));
            let middle = [
                element.rect.x + element.rect.width / 2.0,
                element.rect.y + element.rect.height / 2.0,
            ];
            assert!(
                (middle[0] - want[0]).abs() < 0.5 && (middle[1] - want[1]).abs() < 0.5,
                "the tag's middle is {middle:?}, the beacon's top is drawn at {want:?}"
            );
        }
        if last.is_some_and(|last: CameraView| last.position != camera.position) {
            moved += 1;
        }
        last = Some(camera);
    }
    assert!(moved > 100, "{moved}");

    // A click names the part drawn under it.
    for name in ["Beacon", "Crate"] {
        let [x, y] = drawn_at(&app, position_of(&app, name));
        let click = |pressed| {
            InputEvent::new(InputKind::MouseButton {
                button: UserInputType::MouseButton1,
                pressed,
                position: [x, y],
            })
        };
        frame(&mut app, &[click(true), click(false)]);
        let said = format!("Under the mouse: {name}");
        assert!(
            printed(&app).contains(&said.as_str()),
            "{:?}",
            printed(&app)
        );
    }
}

#[test]
fn an_inserted_camera_is_a_viewpoint_where_the_editor_looks_from_and_saves_as_a_camera() {
    let folder = copy_of_example("camera", "camera-insert");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(5.0, 9.0, 12.0), Vec3::new(5.0, 0.0, 0.0));
    let (position, orientation) = app.viewport.camera_view();
    let camera = inserted(&mut app, Insertable::Camera, None);
    let instance = app.world.get(camera).unwrap();
    assert_eq!(instance.class(), ClassName::Camera);
    assert_eq!(instance.parent(), Some(app.world.workspace()));
    assert_eq!(
        instance.property("Position"),
        Some(&Value::Vector3(position))
    );
    assert_eq!(
        instance.property("Orientation"),
        Some(&Value::Vector3(orientation))
    );

    assert!(app.save());
    let reopened = EditorApp::new(Some(&folder));
    let world = &reopened.world;
    let cameras: Vec<_> = world
        .get(world.workspace())
        .unwrap()
        .children()
        .iter()
        .filter(|&&id| world.get(id).unwrap().class() == ClassName::Camera)
        .collect();
    assert_eq!(cameras.len(), 2, "the example's Overlook and the new one");
    let _ = std::fs::remove_dir_all(&folder);
}

fn vector(app: &EditorApp, id: axcenity_core::InstanceId, name: &str) -> Vector3 {
    match property(app, id, name) {
        Value::Vector3(v) => v,
        other => panic!("{name} is {other:?}"),
    }
}

#[test]
fn a_camera_shows_as_an_icon_with_its_view_and_moves_like_a_free_light() {
    let folder = copy_of_example("camera", "camera-icon");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(0.0, 5.0, 20.0), Vec3::new(0.0, 5.0, 0.0));
    let camera = inserted(&mut app, Insertable::Camera, None);
    let marker = axcenity_scene::light_markers(&app.world)
        .into_iter()
        .find(|marker| marker.id == camera)
        .expect("a Camera has an icon");
    assert_eq!(marker.kind, axcenity_scene::MarkerKind::Camera);
    assert_eq!(marker.part, None);
    assert!(marker.position.abs_diff_eq(Vec3::new(0.0, 5.0, 20.0), 1e-3));
    let (rotation, field_of_view) = marker.view.unwrap();
    assert!((rotation * Vec3::NEG_Z).abs_diff_eq(Vec3::NEG_Z, 1e-3));
    assert_eq!(field_of_view, 50.0);
    // The Move and Rotate handles take it, as a free-standing light.
    let movable = crate::viewport::movable_parts(&app.world, &[camera], Some(camera));
    assert_eq!(movable.len(), 1);
    assert!(movable[0].1.position.abs_diff_eq(marker.position, 1e-3));
    assert!(app.world.get(camera).unwrap().class().can_lock());

    // Inside a part, it's still where its Position says: that's where
    // camera cuts and scripts look from.
    app.selection.clear();
    app.selected = None;
    let part = inserted(&mut app, Insertable::Part(PartType::Block), None);
    assert!(app.move_into(camera, part));
    assert_eq!(app.world.get(camera).unwrap().parent(), Some(part));
    let inside = axcenity_scene::light_markers(&app.world)
        .into_iter()
        .find(|marker| marker.id == camera)
        .unwrap();
    assert_eq!(inside.part, None);
    assert!(inside.position.abs_diff_eq(marker.position, 1e-3));
    assert_eq!(
        crate::viewport::movable_parts(&app.world, &[camera], Some(camera)).len(),
        1
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn looking_through_a_camera_takes_its_lens_and_flying_moves_it_as_one_undo_step() {
    let folder = copy_of_example("camera", "camera-look-through");
    let mut app = EditorApp::new(Some(&folder));
    app.viewport
        .look_at(Vec3::new(4.0, 6.0, 8.0), Vec3::new(4.0, 6.0, 0.0));
    let camera = inserted(&mut app, Insertable::Camera, None);
    app.history.seal();
    app.world
        .set_property(camera, "FieldOfView", Value::Number(30.0))
        .unwrap();
    app.viewport
        .look_at(Vec3::new(50.0, 50.0, 50.0), Vec3::ZERO);

    // Double-clicking it in the Explorer looks through it.
    assert_eq!(
        crate::explorer::opens_with(&app.world, camera),
        crate::explorer::Opens::Camera
    );
    app.open_instance(&eframe::egui::Context::default(), camera);
    assert_eq!(app.looking_through(), Some(camera));
    assert_eq!(app.selected, Some(camera));
    let (position, _) = app.viewport.camera_view();
    assert_eq!(position, Vector3::new(4.0, 6.0, 8.0));
    app.look_through_before_drawing();
    assert_eq!(app.viewport.render_camera().fov_y_degrees, 30.0);
    assert_eq!(app.viewport.looking_through(), Some(camera));

    // Flying the view (two frames of it) moves the Camera with it.
    let undo_steps = app.history.undo_labels().len();
    for x in [5.0, 6.0] {
        app.look_through_before_drawing();
        app.viewport
            .set_camera_view(Vector3::new(x, 6.0, 8.0), Vector3::new(-10.0, 20.0, 0.0));
        app.look_through_after_drawing();
    }
    // A frame the view stays still ends the step.
    app.look_through_before_drawing();
    app.look_through_after_drawing();
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(6.0, 6.0, 8.0)
    );
    assert_eq!(
        vector(&app, camera, "Orientation"),
        Vector3::new(-10.0, 20.0, 0.0)
    );
    assert_eq!(app.history.undo_labels().len(), undo_steps + 1);
    assert_eq!(app.history.undo_label(), Some("Move Camera"));

    // Undo moves the Camera back, and the view follows it.
    app.undo();
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(4.0, 6.0, 8.0)
    );
    app.look_through_before_drawing();
    app.look_through_after_drawing();
    assert_eq!(app.viewport.camera_view().0, Vector3::new(4.0, 6.0, 8.0));
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(4.0, 6.0, 8.0)
    );

    // Stopping leaves the view there with its own lens.
    app.stop_looking_through();
    assert_eq!(app.viewport.looking_through(), None);
    assert_eq!(app.viewport.render_camera().fov_y_degrees, 50.0);
    assert_eq!(app.viewport.camera_view().0, Vector3::new(4.0, 6.0, 8.0));

    // Deleting the Camera stops looking through it.
    app.look_through(camera);
    app.world.destroy(camera).unwrap();
    app.look_through_before_drawing();
    assert_eq!(app.looking_through(), None);
    assert_eq!(app.viewport.looking_through(), None);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn move_to_view_puts_a_camera_where_the_scene_view_is_in_one_undo_step() {
    let folder = copy_of_example("camera", "camera-move-to-view");
    let mut app = EditorApp::new(Some(&folder));
    let camera = inserted(&mut app, Insertable::Camera, None);
    app.world
        .set_property(
            camera,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 0.0, 15.0)),
        )
        .unwrap();
    app.viewport
        .look_at(Vec3::new(10.0, 3.0, 0.0), Vec3::new(0.0, 3.0, 0.0));
    let before = vector(&app, camera, "Position");
    app.move_camera_to_view(camera);
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(10.0, 3.0, 0.0)
    );
    let turned = vector(&app, camera, "Orientation");
    assert_eq!((turned.x, turned.y), (0.0, 90.0));
    assert_eq!(
        turned.z, 15.0,
        "the Scene view doesn't roll, so the roll stays"
    );
    assert_eq!(app.history.undo_label(), Some("Move Camera to view"));
    app.undo();
    assert_eq!(vector(&app, camera, "Position"), before);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Flies the Scene view, looking through a Camera, to `position` for one
/// frame, as `chrome/panes.rs` runs it.
fn fly(app: &mut EditorApp, position: Vector3, orientation: Vector3) {
    app.look_through_before_drawing();
    app.viewport.set_camera_view(position, orientation);
    app.look_through_after_drawing();
    app.look_through_before_drawing();
    app.look_through_after_drawing();
}

#[test]
fn looking_through_a_camera_can_be_confirmed_or_cancelled_with_enter_and_escape() {
    use super::tests::press;
    use eframe::egui::{Key, Modifiers};

    let folder = copy_of_example("camera", "camera-confirm-cancel");
    let mut app = EditorApp::new(Some(&folder));
    let start = Vector3::new(4.0, 6.0, 8.0);
    app.viewport
        .look_at(Vec3::new(4.0, 6.0, 8.0), Vec3::new(4.0, 6.0, 0.0));
    let camera = inserted(&mut app, Insertable::Camera, None);
    app.history.seal();
    let turned = vector(&app, camera, "Orientation");
    let editing_from = Vector3::new(40.0, 40.0, 40.0);
    app.viewport
        .set_camera_view(editing_from, Vector3::new(-30.0, 45.0, 0.0));

    // Cancel (Escape) puts the Camera back, lens too, as one undo step,
    // and the view back where it was before looking through.
    app.look_through(camera);
    fly(
        &mut app,
        Vector3::new(9.0, 6.0, 8.0),
        Vector3::new(-5.0, 10.0, 0.0),
    );
    app.set_looked_through_field_of_view(camera, 35.0);
    app.history.seal();
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(9.0, 6.0, 8.0)
    );
    let steps = app.history.undo_labels().len();
    press(&mut app, Modifiers::NONE, Key::Escape);
    assert_eq!(app.looking_through(), None);
    assert_eq!(vector(&app, camera, "Position"), start);
    assert_eq!(vector(&app, camera, "Orientation"), turned);
    assert_eq!(
        property(&app, camera, "FieldOfView"),
        Value::Number(f64::from(axcenity_script::DEFAULT_FIELD_OF_VIEW))
    );
    assert_eq!(app.history.undo_labels().len(), steps + 1);
    assert_eq!(app.history.undo_label(), Some("Put Camera back"));
    assert_eq!(app.viewport.camera_view().0, editing_from);
    // The Escape didn't also go on to other uses.
    assert_eq!(app.tool, crate::gizmo::Tool::Select);

    // Confirm (Enter) keeps the new placement; the view stays there.
    app.look_through(camera);
    fly(
        &mut app,
        Vector3::new(2.0, 6.0, 8.0),
        Vector3::new(0.0, 30.0, 0.0),
    );
    press(&mut app, Modifiers::NONE, Key::Enter);
    assert_eq!(app.looking_through(), None);
    assert_eq!(
        vector(&app, camera, "Position"),
        Vector3::new(2.0, 6.0, 8.0)
    );
    assert_eq!(app.viewport.camera_view().0, Vector3::new(2.0, 6.0, 8.0));
    assert_eq!(app.history.undo_label(), Some("Move Camera"));

    // Cancelling with nothing moved adds no undo step.
    let steps = app.history.undo_labels().len();
    app.look_through(camera);
    app.cancel_look_through();
    assert_eq!(app.history.undo_labels().len(), steps);
    assert_eq!(app.viewport.camera_view().0, Vector3::new(2.0, 6.0, 8.0));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_physical_cameras_look_through_bar_sets_its_focal_length_and_cancel_puts_it_back() {
    use super::tests::press;
    use eframe::egui::{Key, Modifiers};

    let folder = copy_of_example("camera", "camera-physical-lens");
    let mut app = EditorApp::new(Some(&folder));
    let camera = inserted(&mut app, Insertable::Camera, None);
    app.world
        .set_property(
            camera,
            "LensMode",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "CameraLensMode".to_owned(),
                item: "Physical".to_owned(),
            }),
        )
        .unwrap();
    app.history.seal();
    let lens = |app: &EditorApp| {
        axcenity_core::optics::CameraLens::of(app.world.get(camera).unwrap()).vertical_fov()
    };
    // 35 mm on full frame's 24 mm height.
    assert!((lens(&app) - 37.85).abs() < 0.01, "{}", lens(&app));

    app.look_through(camera);
    app.set_looked_through_field_of_view(camera, 20.0);
    app.history.seal();
    assert!((lens(&app) - 20.0).abs() < 0.01, "{}", lens(&app));
    assert_eq!(
        property(&app, camera, "FieldOfView"),
        Value::Number(50.0),
        "a Physical lens's FieldOfView isn't what changes"
    );
    press(&mut app, Modifiers::NONE, Key::Escape);
    assert_eq!(property(&app, camera, "FocalLength"), Value::Number(35.0));
}
