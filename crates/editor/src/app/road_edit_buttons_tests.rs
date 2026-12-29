//! Editing a road in the Scene View, driven as a person would (Paul,
//! 2026-12-29: the road's curve and the line tool lay on top of each
//! other; "simply clickable buttons along the roadway", and the move tools
//! "still functioning and easy to use"). Each stretch has a button beside
//! it, the points win the clicks near them, and Move, Resize and Turn work
//! on a point, on several and on the whole road, with the road or its
//! Spline selected, each one undo step. Needs a GPU (lavapipe will do) for
//! the Scene View to draw.

use std::cell::RefCell;

use axcenity_core::{ClassName, Value};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::ground_at;
use super::*;
use crate::gizmo::{Axis, Handle, Side};
use crate::snapshot::Recorder;

const SIZE: egui::Vec2 = egui::vec2(1440.0, 900.0);

/// The editor drawn frame by frame with a GPU, a project open.
pub(super) struct Drive {
    pub(super) recorder: Recorder,
    pub(super) app: RefCell<EditorApp>,
}

impl Drive {
    /// A copy of the "touched" example open, or `None` without a GPU.
    pub(super) fn open(test: &str) -> Option<Self> {
        let recorder = Recorder::new(SIZE)?;
        let mut drive = Self {
            recorder,
            app: RefCell::new(EditorApp::new(None)),
        };
        let ctx = drive.recorder.ctx().clone();
        drive
            .app
            .borrow_mut()
            .begin_open(&ctx, &super::tests::copy_of_example("touched", test));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(900);
        loop {
            let setting_up = drive
                .recorder
                .texts()
                .iter()
                .any(|drawn| drawn.text.starts_with("Setting up the Scene View"));
            let waiting = setting_up || {
                let app = drive.app.borrow();
                app.loading.is_some() || app.cover_until.is_some()
            };
            if !waiting {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "never opened");
            drive.frame(Vec::new());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        Some(drive)
    }

    fn frame(&mut self, events: Vec<egui::Event>) {
        let app = &self.app;
        self.recorder.frame(events, &mut |ui, render_state| {
            app.borrow_mut().frame(ui, Some(render_state));
        });
    }

    pub(super) fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(Vec::new());
        }
    }

    /// Where `at` is drawn in the Scene View.
    fn on_screen(&self, at: Vec3) -> egui::Pos2 {
        let app = self.app.borrow();
        app.viewport
            .editing_screen(app.viewport.last_rect())
            .point(at)
            .expect("in front of the camera")
    }

    pub(super) fn key(&mut self, key: egui::Key) {
        // So a text box doesn't take the key.
        self.recorder
            .ctx()
            .memory_mut(|memory| memory.stop_text_input());
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
        self.idle(2);
    }

    /// A left press at `from`, the mouse moved to `to` in a few steps, and
    /// let go there.
    pub(super) fn drag(&mut self, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(from)]);
        self.frame(vec![button(from, true)]);
        for step in 1..=6 {
            let at = from + (to - from) * (step as f32 / 6.0);
            self.frame(vec![egui::Event::PointerMoved(at)]);
        }
        self.frame(vec![button(to, false)]);
        self.idle(3);
    }

    pub(super) fn click(&mut self, at: egui::Pos2) {
        self.drag(at, at);
    }
}

/// A Street through `plan` (X, Z) on the ground, seen from above, its
/// TerrainPath, Spline and points.
fn street(drive: &mut Drive, plan: &[(f32, f32)]) -> (InstanceId, InstanceId, Vec<InstanceId>) {
    let mut app = drive.app.borrow_mut();
    let terrain = app
        .world
        .descendants(app.world.workspace())
        .into_iter()
        .find(|&id| app.world.get(id).map(|i| i.class()) == Some(ClassName::Terrain))
        .expect("the example has ground");
    let line: Vec<Vec3> = plan
        .iter()
        .map(|&(x, z)| Vec3::new(x, ground_at(&app, terrain, x, z), z))
        .collect();
    let path = app.draw_road(PathPreset::Street, &line).expect("a road");
    app.history.seal();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let middle = line.iter().copied().sum::<Vec3>() / line.len() as f32;
    app.viewport
        .look_at(middle + Vec3::new(0.0, 70.0, 45.0), middle);
    let points = crate::splines::points(&app.world, spline);
    drop(app);
    drive.idle(4);
    (path, spline, points)
}

fn at(drive: &Drive, point: InstanceId) -> Vec3 {
    let app = drive.app.borrow();
    let v = app
        .world
        .get(point)
        .and_then(|p| p.property("Position"))
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

fn places(drive: &Drive, points: &[InstanceId]) -> Vec<Vec3> {
    points.iter().map(|&p| at(drive, p)).collect()
}

#[test]
fn each_stretch_has_a_button_beside_it_whose_menu_adds_a_point_and_the_points_win_their_clicks() {
    let Some(mut drive) = Drive::open("road_buttons") else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (path, spline, points) = street(&mut drive, &[(-40.0, 0.0), (0.0, 0.0), (40.0, 0.0)]);
    drive.app.borrow_mut().select_from_viewport(Some(path));
    drive.idle(3);
    let buttons = drive.app.borrow().viewport.stretch_buttons.clone();
    assert_eq!(
        buttons.iter().map(|(start, _)| *start).collect::<Vec<_>>(),
        points[..2].to_vec(),
        "one button for each stretch"
    );
    // Beside the curve, clear of every point.
    for &(_, button) in &buttons {
        for &point in &points {
            let away = button.distance(drive.on_screen(at(&drive, point)));
            assert!(away > crate::splines::GRAB_POINTS + 11.0, "{away}");
        }
    }

    // A press on a point drags the point, never a button.
    let before = places(&drive, &points);
    let from = drive.on_screen(before[1]);
    drive.drag(from, from + egui::vec2(0.0, 40.0));
    let after = places(&drive, &points);
    assert!(after[1].distance(before[1]) > 2.0, "the point moved");
    assert_eq!(after[0], before[0]);
    assert_eq!(drive.app.borrow().selected, Some(path), "the road stays selected");
    drive.app.borrow_mut().undo();
    drive.idle(3);
    assert_eq!(places(&drive, &points), before);

    // A click on the curve itself picks nothing now.
    let on_curve = drive.on_screen((before[0] + before[1]) / 2.0);
    drive.click(on_curve);
    assert!(drive.app.borrow().spline_segments.is_empty());

    // The first stretch's button: it picks the stretch and opens its menu.
    let buttons = drive.app.borrow().viewport.stretch_buttons.clone();
    drive.click(buttons[0].1);
    assert_eq!(drive.app.borrow().spline_segments, vec![points[0]]);
    let add = drive
        .recorder
        .find_in("Add a point here", None)
        .expect("the stretch's menu is open")
        .center();
    drive.click(add);
    let now = crate::splines::points(&drive.app.borrow().world, spline);
    assert_eq!(now.len(), 4, "a point was added in the middle");
    let added = at(&drive, now[1]);
    assert!((added.x - (before[0].x + before[1].x) / 2.0).abs() < 1.0);
    drive.app.borrow_mut().undo();
    assert_eq!(
        crate::splines::points(&drive.app.borrow().world, spline).len(),
        3
    );
}

/// The handle `handle` of those shown, and where a press takes it, clear
/// of every stretch's button.
fn grab(drive: &Drive, handle: Handle) -> egui::Pos2 {
    let app = drive.app.borrow();
    let shape = app
        .viewport
        .handle_shapes
        .iter()
        .find(|shape| shape.handle == handle)
        .unwrap_or_else(|| panic!("{handle:?} isn't shown"));
    let at = shape.grab_point().expect("a handle to grab");
    for &(_, button) in &app.viewport.stretch_buttons {
        assert!(
            button.distance(at) > 8.0 + 11.0,
            "a button sits on {handle:?}"
        );
    }
    at
}

/// Selects `ids` (the last the one shown), picks the tool by its key and
/// lets the Scene View show its handles.
fn with_tool(drive: &mut Drive, ids: &[InstanceId], key: egui::Key) {
    drive.app.borrow_mut().select_many(ids.to_vec());
    drive.idle(2);
    drive.key(key);
    drive.idle(2);
}

fn undo_puts_back(drive: &mut Drive, points: &[InstanceId], before: &[Vec3]) {
    drive.app.borrow_mut().undo();
    drive.idle(2);
    let back = places(drive, points);
    for (a, b) in back.iter().zip(before) {
        assert!(a.distance(*b) < 1e-3, "one undo puts it back: {a} {b}");
    }
}

#[test]
fn move_resize_and_turn_work_on_a_point_on_several_and_on_the_whole_road() {
    let Some(mut drive) = Drive::open("road_handles") else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (path, spline, points) = street(&mut drive, &[(-40.0, 0.0), (0.0, 0.0), (40.0, 0.0)]);
    let shove = |drive: &Drive, from: egui::Pos2, world_by: Vec3| {
        let a = drive.on_screen(Vec3::ZERO);
        let b = drive.on_screen(world_by);
        from + (b - a)
    };

    // Move: one point, two points, the road by its TerrainPath and by its
    // Spline. Each moves along X by the red arrow, and is one undo step.
    for (what, ids, moved) in [
        ("one point", vec![points[1]], vec![1]),
        ("two points", vec![points[0], points[1]], vec![0, 1]),
        ("the road", vec![path], vec![0, 1, 2]),
        ("its Spline", vec![spline], vec![0, 1, 2]),
    ] {
        let before = places(&drive, &points);
        with_tool(&mut drive, &ids, egui::Key::Num2);
        let from = grab(&drive, Handle::Move(Axis::X));
        let to = shove(&drive, from, Vec3::new(12.0, 0.0, 0.0));
        drive.drag(from, to);
        let after = places(&drive, &points);
        for (i, (a, b)) in after.iter().zip(&before).enumerate() {
            if moved.contains(&i) {
                assert!(a.x - b.x > 4.0, "{what}: point {i} moved along X ({b} -> {a})");
                assert!((a.z - b.z).abs() < 0.5, "{what}: only along X");
            } else {
                assert!(a.distance(*b) < 1e-3, "{what}: point {i} stayed");
            }
        }
        undo_puts_back(&mut drive, &points, &before);
    }

    // Resize spreads several points from their middle; one point has no
    // size, so it stays.
    for (what, ids, spreads) in [
        ("one point", vec![points[1]], false),
        ("the road", vec![path], true),
        ("its Spline", vec![spline], true),
    ] {
        let before = places(&drive, &points);
        with_tool(&mut drive, &ids, egui::Key::Num3);
        let shown = drive
            .app
            .borrow()
            .viewport
            .handle_shapes
            .iter()
            .any(|shape| shape.handle == Handle::Scale(Axis::X, Side::Plus));
        if !spreads && !shown {
            continue;
        }
        let from = grab(&drive, Handle::Scale(Axis::X, Side::Plus));
        let to = shove(&drive, from, Vec3::new(20.0, 0.0, 0.0));
        drive.drag(from, to);
        let after = places(&drive, &points);
        let span = |p: &[Vec3]| p[2].x - p[0].x;
        if spreads {
            assert!(span(&after) > span(&before) + 4.0, "{what}: spread");
            undo_puts_back(&mut drive, &points, &before);
        } else {
            assert_eq!(after, before, "{what}: a point has no size");
        }
    }

    // Turn: the road round its middle, by the green ring. The points keep
    // their distances apart.
    for (what, ids) in [("the road", vec![path]), ("its Spline", vec![spline])] {
        let before = places(&drive, &points);
        with_tool(&mut drive, &ids, egui::Key::Num4);
        let from = grab(&drive, Handle::Rotate(Axis::Y));
        let middle = drive.on_screen(before[1]);
        let out = (from - middle).normalized();
        let to = from + egui::vec2(-out.y, out.x) * 60.0;
        drive.drag(from, to);
        let after = places(&drive, &points);
        assert!(
            (after[0].z - before[0].z).abs() > 2.0,
            "{what}: turned ({:?} -> {:?})",
            before[0],
            after[0]
        );
        let length = |p: &[Vec3]| p[0].distance(p[2]);
        assert!((length(&after) - length(&before)).abs() < 0.5, "{what}: same length");
        undo_puts_back(&mut drive, &points, &before);
    }
}
