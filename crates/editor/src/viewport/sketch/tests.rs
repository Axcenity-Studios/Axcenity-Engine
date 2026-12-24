//! Drawing in the Scene view with real mouse and key events: drawing
//! anywhere puts a shape on the face under the mouse, a click and another
//! click draws as a drag does, a size typed and entered makes it exact,
//! and an Arc takes its ends then its bulge.

use axcenity_core::{ClassName, Value, Vector3, World};
use axcenity_mesh_edit::profile::Shape;
use axcenity_render::Camera;
use axcenity_render::glam::{DVec2, Quat, Vec3};
use eframe::egui;

use super::{SketchAction, SketchInput, SketchTool};
use crate::screen::Screen;

const SIZE: egui::Vec2 = egui::vec2(800.0, 600.0);

/// A world with an 8 × 1 × 8 block whose top is at Y = 1, a camera
/// looking straight down at it, and the Sketch tools drawing anywhere
/// with `tool`.
struct Scene {
    world: World,
    screen: Screen,
    input: SketchInput,
    ctx: egui::Context,
    time: f64,
    /// The sketch being edited, if one is.
    editing: Option<axcenity_core::InstanceId>,
}

impl Scene {
    fn new(tool: SketchTool) -> Self {
        let mut world = World::new();
        let workspace = world.workspace();
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(Vector3::new(0.0, 0.5, 0.0)),
            )
            .unwrap();
        world
            .set_property(part, "Size", Value::Vector3(Vector3::new(8.0, 1.0, 8.0)))
            .unwrap();
        world.set_parent(part, Some(workspace)).unwrap();
        let camera = Camera {
            position: Vec3::new(0.0, 20.0, 0.001),
            look_at: Vec3::ZERO,
            fov_y_degrees: 50.0,
        };
        let screen = Screen::new(camera, egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE));
        let input = SketchInput {
            anywhere: true,
            tool,
            ..SketchInput::default()
        };
        Self {
            world,
            screen,
            input,
            ctx: crate::theme::test_context(),
            time: 0.0,
            editing: None,
        }
    }

    /// Where the block's top at (x, z) is on the screen.
    fn at(&self, x: f32, z: f32) -> egui::Pos2 {
        self.screen.point(Vec3::new(x, 1.0, z)).unwrap()
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Option<SketchAction> {
        self.time += 0.05;
        let raw = egui::RawInput {
            events,
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)),
            time: Some(self.time),
            ..Default::default()
        };
        let mut action = None;
        let (input, screen, world, editing) =
            (&mut self.input, &self.screen, &self.world, self.editing);
        crate::theme::run(&self.ctx, raw, |ui| {
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE);
            let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
            action = input.input(ui, &response, screen, world, editing, None).0;
        });
        action
    }

    fn moved(&mut self, x: f32, z: f32) -> Option<SketchAction> {
        let at = self.at(x, z);
        self.frame(vec![egui::Event::PointerMoved(at)])
    }

    fn button(&mut self, x: f32, z: f32, pressed: bool) -> Option<SketchAction> {
        let at = self.at(x, z);
        self.frame(vec![
            egui::Event::PointerMoved(at),
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ])
    }

    fn typed(&mut self, text: &str) -> Option<SketchAction> {
        self.frame(vec![egui::Event::Text(text.to_owned())]);
        self.frame(vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }])
    }
}

/// The shape a DrawOn made, checking it went on the block's top: a new
/// sketch at the top's middle, facing up.
fn drawn_on_top(action: Option<SketchAction>) -> Shape {
    match action {
        Some(SketchAction::DrawOn {
            into: None,
            origin,
            turn,
            shape,
            ..
        }) => {
            assert!(
                (origin - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-4,
                "{origin}"
            );
            assert!((turn * Vec3::Y - Vec3::Y).length() < 1e-4);
            assert!(turn.angle_between(Quat::IDENTITY) < 1e-3);
            shape
        }
        other => panic!("drew {other:?}"),
    }
}

fn near(a: DVec2, b: DVec2) -> bool {
    (a - b).length() < 1e-3
}

#[test]
fn a_rectangle_dragged_anywhere_lies_on_the_face_under_the_mouse() {
    let mut scene = Scene::new(SketchTool::Rectangle);
    scene.moved(-2.0, -2.0);
    assert_eq!(scene.button(-2.0, -2.0, true), None);
    scene.moved(0.0, 0.0);
    scene.moved(2.0, 1.0);
    let Shape::Rectangle { center, size, .. } = drawn_on_top(scene.button(2.0, 1.0, false)) else {
        panic!("a rectangle");
    };
    assert!(near(center, DVec2::new(0.0, -0.5)), "{center}");
    assert!(near(size, DVec2::new(4.0, 3.0)), "{size}");
    assert!(!scene.input.drawing());
}

#[test]
fn a_corner_of_the_face_snaps_the_point_and_says_so() {
    let mut scene = Scene::new(SketchTool::Rectangle);
    // The first frame only lays the view out.
    scene.moved(0.0, 0.0);
    scene.moved(3.93, 3.94);
    let snapped = scene.input.snapped.expect("snapped");
    assert_eq!(snapped.hint, super::Hint::Endpoint);
    assert!(
        near(snapped.at.abs(), DVec2::new(4.0, 4.0)),
        "{:?}",
        snapped.at
    );
}

#[test]
fn a_click_starts_a_circle_and_a_typed_radius_ends_it() {
    let mut scene = Scene::new(SketchTool::Circle);
    scene.moved(1.0, 1.0);
    scene.button(1.0, 1.0, true);
    scene.button(1.0, 1.0, false);
    assert!(scene.input.drawing(), "a click keeps drawing");
    scene.moved(2.0, 1.0);
    let Shape::Circle { center, radius } = drawn_on_top(scene.typed("1.5")) else {
        panic!("a circle");
    };
    assert!(near(center, DVec2::new(1.0, 1.0)), "{center}");
    assert!((radius - 1.5).abs() < 1e-6, "{radius}");
}

#[test]
fn a_typed_rectangle_size_goes_the_way_the_mouse_points() {
    let mut scene = Scene::new(SketchTool::Rectangle);
    scene.moved(1.0, 1.0);
    scene.button(1.0, 1.0, true);
    scene.button(1.0, 1.0, false);
    scene.moved(0.0, 2.0);
    let Shape::Rectangle { center, size, .. } = drawn_on_top(scene.typed("3,2")) else {
        panic!("a rectangle");
    };
    assert!(near(size, DVec2::new(3.0, 2.0)), "{size}");
    // Toward -X and +Z from where it started.
    assert!(near(center, DVec2::new(-0.5, 2.0)), "{center}");
}

#[test]
fn an_arc_takes_its_two_ends_then_its_bulge() {
    let mut scene = Scene::new(SketchTool::Arc);
    scene.moved(-2.0, 0.0);
    scene.button(-2.0, 0.0, true);
    scene.moved(0.0, 0.0);
    scene.moved(2.0, 0.0);
    assert_eq!(scene.button(2.0, 0.0, false), None);
    scene.moved(0.0, -1.5);
    let action = scene.button(0.0, -1.5, true);
    let name = match &action {
        Some(SketchAction::DrawOn { name, .. }) => *name,
        _ => None,
    };
    assert_eq!(name, Some("Arc"));
    let Shape::Path(points) = drawn_on_top(action) else {
        panic!("an arc is a path");
    };
    assert!(near(points[0].position, DVec2::new(-2.0, 0.0)));
    assert!(near(points.last().unwrap().position, DVec2::new(2.0, 0.0)));
    let outline = axcenity_mesh_edit::profile::outline(&Shape::Path(points));
    let lowest = outline.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
    assert!(
        (lowest + 1.5).abs() < 0.02,
        "it bulges to the mouse: {lowest}"
    );
}

#[test]
fn escape_drops_a_shape_then_puts_drawing_anywhere_away() {
    let mut scene = Scene::new(SketchTool::Rectangle);
    scene.moved(1.0, 1.0);
    scene.button(1.0, 1.0, true);
    scene.button(1.0, 1.0, false);
    let escape = || egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    scene.frame(vec![escape()]);
    assert!(!scene.input.drawing());
    assert!(scene.input.anywhere);
    scene.frame(vec![escape()]);
    assert!(!scene.input.anywhere);
}

/// A sketch on the block's top holding an 8 × 6 rectangle, edited with
/// the Rectangle tool and the rectangle picked.
fn rectangle_picked() -> (Scene, axcenity_core::InstanceId) {
    let mut scene = Scene::new(SketchTool::Rectangle);
    scene.input.anywhere = false;
    let world = &mut scene.world;
    let sketch = world.create(ClassName::Sketch).unwrap();
    world
        .set_property(
            sketch,
            "Position",
            Value::Vector3(Vector3::new(0.0, 1.0, 0.0)),
        )
        .unwrap();
    world.set_parent(sketch, Some(world.workspace())).unwrap();
    let profile = world.create(ClassName::SketchProfile).unwrap();
    world.set_parent(profile, Some(sketch)).unwrap();
    world
        .set_property(
            profile,
            "Size",
            Value::Vector2(axcenity_core::Vector2::new(8.0, 6.0)),
        )
        .unwrap();
    scene.editing = Some(sketch);
    scene.input.sized = Some(profile);
    (scene, profile)
}

/// Where the rectangle's width label is on the screen.
fn width_label(scene: &Scene, sketch: axcenity_core::InstanceId) -> egui::Pos2 {
    let profile = scene.input.sized.unwrap();
    let width = super::sizes::dimensions(&scene.world, profile).remove(0);
    super::sizes::label_center(
        &scene.screen,
        super::Plane::of(&scene.world, sketch),
        &width,
    )
    .unwrap()
}

fn press_at(scene: &mut Scene, at: egui::Pos2, pressed: bool) -> Option<SketchAction> {
    scene.frame(vec![
        egui::Event::PointerMoved(at),
        egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        },
    ])
}

#[test]
fn clicking_a_size_on_the_sketch_and_typing_sets_it_without_drawing() {
    let (mut scene, profile) = rectangle_picked();
    let sketch = scene.editing.unwrap();
    let label = width_label(&scene, sketch);
    scene.frame(vec![egui::Event::PointerMoved(label)]);
    scene.frame(vec![egui::Event::PointerMoved(label)]);
    assert_eq!(press_at(&mut scene, label, true), None);
    assert_eq!(press_at(&mut scene, label, false), None);
    // The press went to the size, not to the Rectangle tool.
    assert!(!scene.input.drawing());
    assert!(scene.input.typing(), "typing into the width");
    let action = scene.typed("10");
    assert_eq!(
        action,
        Some(SketchAction::SetSize {
            target: profile,
            property: "Size",
            value: Value::Vector2(axcenity_core::Vector2::new(10.0, 6.0)),
        })
    );
    assert!(!scene.input.typing());
}

#[test]
fn escape_or_a_press_elsewhere_leaves_a_size_unchanged() {
    let (mut scene, _) = rectangle_picked();
    let sketch = scene.editing.unwrap();
    let label = width_label(&scene, sketch);
    scene.frame(vec![egui::Event::PointerMoved(label)]);
    scene.frame(vec![egui::Event::PointerMoved(label)]);
    press_at(&mut scene, label, true);
    press_at(&mut scene, label, false);
    scene.frame(vec![egui::Event::Text("3".into())]);
    let escape = scene.frame(vec![egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }]);
    assert_eq!(escape, None);
    assert!(!scene.input.typing());
    // Again, then a press away from it: that press draws as usual.
    press_at(&mut scene, label, true);
    press_at(&mut scene, label, false);
    assert!(scene.input.typing());
    let away = scene.at(-3.5, -3.5);
    press_at(&mut scene, away, true);
    assert!(!scene.input.typing());
}
