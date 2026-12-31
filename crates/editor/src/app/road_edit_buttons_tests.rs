//! Editing a road in the Scene View, driven as a person would (Paul,
//! 2026-12-29: the road's curve and the line tool lay on top of each
//! other; "simply clickable buttons along the roadway", and the move tools
//! "still functioning and easy to use"). Each stretch has a button beside
//! it, the points win the clicks near them, and Move, Resize and Turn work
//! on a point, on several and on the whole road, with the road or its
//! Spline selected, each one undo step. Needs a GPU (lavapipe will do) for
//! the Scene View to draw.

use std::cell::RefCell;

use axcenity_core::{ClassName, TerrainData, Value, Vector3};
use axcenity_procedural::PathPreset;
use axcenity_render::glam::Vec3;

use super::roads_tests::ground_at;
use super::*;
use crate::gizmo::{Axis, Handle, Side, Tool};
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
    pub(super) fn on_screen(&self, at: Vec3) -> egui::Pos2 {
        let app = self.app.borrow();
        app.viewport
            .editing_screen(app.viewport.last_rect())
            .point(at)
            .expect("in front of the camera")
    }

    pub(super) fn key(&mut self, key: egui::Key) {
        self.key_with(key, egui::Modifiers::NONE);
    }

    /// `key` pressed with `modifiers` held.
    pub(super) fn key_with(&mut self, key: egui::Key, modifiers: egui::Modifiers) {
        // So a text box doesn't take the key.
        self.recorder
            .ctx()
            .memory_mut(|memory| memory.stop_text_input());
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let held = modifiers != egui::Modifiers::NONE;
        if held {
            self.frame(vec![egui::Event::ModifiersChanged(modifiers)]);
        }
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
        if held {
            self.frame(vec![egui::Event::ModifiersChanged(egui::Modifiers::NONE)]);
        }
        self.idle(2);
    }

    /// The mouse moved to `at`.
    pub(super) fn hover(&mut self, at: egui::Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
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

    /// A press and let go at `at` on the next frame (each frame is half
    /// a second on, and a press held longer isn't a click).
    pub(super) fn click(&mut self, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.idle(3);
    }
}

/// Flat ground 400 across round the origin (2 units a sample), its
/// terrain: room for a 100 m street beside the T.
pub(super) fn ground(app: &mut EditorApp) -> InstanceId {
    let workspace = app.world.workspace();
    let terrain = app.world.create(ClassName::Terrain).unwrap();
    app.world.set_parent(terrain, Some(workspace)).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::default())),
        ("Size", Value::Vector3(Vector3::new(400.0, 100.0, 400.0))),
    ] {
        app.world.set_property(terrain, name, value).unwrap();
    }
    let data = TerrainData::flat(201, 201, 0.05).unwrap();
    app.world.set_terrain(terrain, std::sync::Arc::new(data));
    let layer = app.world.create(ClassName::TerrainLayer).unwrap();
    app.world.set_name(layer, "Grass".to_owned()).unwrap();
    app.world.set_parent(layer, Some(terrain)).unwrap();
    terrain
}

/// A T as in Paul's picture: a Street along X and a side Street coming
/// into it from +Z, ending on it. The side street's TerrainPath, Spline
/// and points, seen from above and to the side.
fn tee(drive: &mut Drive) -> (InstanceId, InstanceId, Vec<InstanceId>) {
    let mut app = drive.app.borrow_mut();
    let terrain = ground(&mut app);
    let on = |app: &EditorApp, &(x, z): &(f32, f32)| Vec3::new(x, ground_at(app, terrain, x, z), z);
    let main: Vec<Vec3> = [(-60.0, 0.0), (0.0, 2.0), (60.0, 0.0)]
        .iter()
        .map(|p| on(&app, p))
        .collect();
    app.draw_road(PathPreset::Street, &main).expect("a road");
    app.history.seal();
    let side: Vec<Vec3> = [(4.0, 66.0), (8.0, 34.0), (0.0, 2.0)]
        .iter()
        .map(|p| on(&app, p))
        .collect();
    let path = app.draw_road(PathPreset::Street, &side).expect("a road");
    app.history.seal();
    let spline = app.world.get(path).unwrap().parent().unwrap();
    let target = Vec3::new(2.0, main[1].y, 30.0);
    app.viewport
        .look_at(target + Vec3::new(32.0, 56.0, 66.0), target);
    app.select_from_viewport(Some(path));
    let points = crate::splines::points(&app.world, spline);
    drop(app);
    drive.idle(4);
    (path, spline, points)
}

/// Saves the Scene View as `name` in the folder `ROAD_BUTTON_PICTURES`
/// names, when it's set: the pictures for a review.
fn picture(drive: &Drive, name: &str) {
    if let Some(folder) = std::env::var_os("ROAD_BUTTON_PICTURES") {
        drive
            .recorder
            .save(&std::path::Path::new(&folder).join(name), &[]);
    }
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

/// The buttons along the side street of a T: one beside each stretch,
/// clear of the points; a press on a point drags the point; a click on
/// the curve picks nothing; a button picks its stretch and its menu adds a
/// point.
fn buttons_along_the_road(drive: &mut Drive, path: InstanceId, spline: InstanceId) {
    let points = crate::splines::points(&drive.app.borrow().world, spline);
    let buttons = drive.app.borrow().viewport.stretch_buttons.clone();
    assert_eq!(
        buttons.iter().map(|(start, _)| *start).collect::<Vec<_>>(),
        points[..2].to_vec(),
        "one button for each stretch"
    );
    for &(_, button) in &buttons {
        for &point in &points {
            let away = button.distance(drive.on_screen(at(drive, point)));
            assert!(away > crate::splines::GRAB_POINTS + 11.0, "{away}");
        }
    }

    // A press on a point drags the point, never a button, and the road
    // stays selected.
    let before = places(drive, &points);
    let from = drive.on_screen(before[1]);
    drive.drag(from, from + egui::vec2(-30.0, -10.0));
    let after = places(drive, &points);
    assert!(after[1].distance(before[1]) > 2.0, "the point moved");
    assert_eq!(after[0], before[0]);
    assert_eq!(
        drive.app.borrow().selected,
        Some(path),
        "the road stays selected"
    );
    drive.app.borrow_mut().undo();
    drive.idle(3);
    assert_eq!(places(drive, &points), before);

    // A click on the curve itself picks nothing now.
    let on_curve = drive.on_screen((before[0] + before[1]) / 2.0);
    drive.click(on_curve);
    assert!(drive.app.borrow().spline_segments.is_empty());
    drive.app.borrow_mut().select_from_viewport(Some(path));
    drive.idle(3);

    // The first stretch's bar: each button works in one click. Its plus
    // adds a point in the middle of the stretch.
    let plus = bar_button(drive, 0, crate::theme::icons::PLUS_CIRCLE);
    drive.click(plus);
    let now = crate::splines::points(&drive.app.borrow().world, spline);
    assert_eq!(now.len(), 4, "a point was added in the middle");
    let added = at(drive, now[1]);
    assert!(
        (added.z - (before[0].z + before[1].z) / 2.0).abs() < 4.0,
        "{added}"
    );
    // It's selected with its arrows on it, and dragged straight away by
    // its dot it moves (the arrows don't take the press from it). Dragged
    // past where the road can bend (its neighbours are close), it stops
    // at the farthest place that fits, and says so.
    assert_eq!(drive.app.borrow().selection, vec![now[1]]);
    let dot = drive.on_screen(added);
    drive.drag(dot, dot + egui::vec2(0.0, -40.0));
    let dragged = at(drive, now[1]);
    assert!(
        dragged.distance(added) > 1.0,
        "the added point moved by its dot ({added} -> {dragged}); said: {:?}",
        drive.app.borrow().toasts.texts()
    );
    drive.app.borrow_mut().undo();
    drive.idle(2);
    drive.app.borrow_mut().undo();
    drive.idle(2);
    assert_eq!(
        crate::splines::points(&drive.app.borrow().world, spline).len(),
        3
    );
    // The point added was selected; it's gone with the undo.
    drive.app.borrow_mut().select_from_viewport(Some(path));
    drive.idle(3);

    // Its curve toggle shows the stretch is curved; a click makes it
    // straight, and the toggle then shows that; another click curves it.
    let straight = |drive: &Drive| {
        drive
            .app
            .borrow()
            .world
            .get(points[1])
            .unwrap()
            .property("Straight")
            == Some(&Value::Bool(true))
    };
    assert!(!straight(drive));
    let curve = bar_button(drive, 1, crate::theme::icons::BEZIER_CURVE);
    drive.click(curve);
    assert!(
        straight(drive),
        "one click made it straight: {:?} {:?}",
        drive.app.borrow().spline_segments,
        drive.app.borrow().toasts.texts()
    );
    picture(drive, "4-a-stretch-made-straight.png");
    let line = bar_button(drive, 1, crate::theme::icons::LINE_SEGMENT);
    drive.click(line);
    assert!(
        !straight(drive),
        "one click curved it again: {:?}",
        drive.app.borrow().toasts.texts()
    );
    picture(drive, "5-a-curve-made-by-the-button.png");
    drive.app.borrow_mut().undo();
    drive.app.borrow_mut().undo();
    drive.app.borrow_mut().select_from_viewport(Some(path));
    drive.idle(2);
}

/// Where the `glyph` button of the bar along stretch `index` is drawn.
fn bar_button(drive: &Drive, index: usize, glyph: &str) -> egui::Pos2 {
    let app = drive.app.borrow();
    let (start, _) = app.viewport.stretch_buttons[index];
    app.viewport
        .stretch_button_rects
        .iter()
        .find(|(of, icon, _)| *of == start && *icon == glyph)
        .unwrap_or_else(|| panic!("no {glyph:?} on stretch {index}'s bar"))
        .2
        .center()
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

/// Selects `ids` (the last the one shown), picks `tool` by its key (a
/// tool's key again would put it down) and lets the Scene View show its
/// handles.
fn with_tool(drive: &mut Drive, ids: &[InstanceId], tool: Tool, key: egui::Key) {
    drive.app.borrow_mut().select_many(ids.to_vec());
    drive.idle(2);
    if drive.app.borrow().tool != tool {
        drive.key(key);
    }
    assert_eq!(drive.app.borrow().tool, tool);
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

/// Move, Resize and Turn on a point, on several and on the whole road.
fn handles_on_the_road(
    drive: &mut Drive,
    path: InstanceId,
    spline: InstanceId,
    points: &[InstanceId],
) {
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
        let before = places(drive, points);
        with_tool(drive, &ids, Tool::Move, egui::Key::Num2);
        let from = grab(drive, Handle::Move(Axis::X));
        let to = shove(drive, from, Vec3::new(12.0, 0.0, 0.0));
        drive.drag(from, to);
        let after = places(drive, points);
        for (i, (a, b)) in after.iter().zip(&before).enumerate() {
            if moved.contains(&i) {
                assert!(
                    a.x - b.x > 4.0,
                    "{what}: point {i} moved along X ({b} -> {a})"
                );
                assert!((a.z - b.z).abs() < 0.5, "{what}: only along X");
            } else {
                assert!(a.distance(*b) < 1e-3, "{what}: point {i} stayed");
            }
        }
        undo_puts_back(drive, points, &before);
    }

    // Resize spreads several points from their middle; one point has no
    // size, so it stays.
    for (what, ids, spreads) in [
        ("one point", vec![points[1]], false),
        ("the road", vec![path], true),
        ("its Spline", vec![spline], true),
    ] {
        let before = places(drive, points);
        with_tool(drive, &ids, Tool::Scale, egui::Key::Num3);
        let shown = drive
            .app
            .borrow()
            .viewport
            .handle_shapes
            .iter()
            .any(|shape| shape.handle == Handle::Scale(Axis::Z, Side::Plus));
        if !spreads && !shown {
            continue;
        }
        let from = grab(drive, Handle::Scale(Axis::Z, Side::Plus));
        let to = shove(drive, from, Vec3::new(0.0, 0.0, 20.0));
        drive.drag(from, to);
        let after = places(drive, points);
        let span = |p: &[Vec3]| (p[0].z - p[2].z).abs();
        if spreads {
            assert!(span(&after) > span(&before) + 4.0, "{what}: spread");
            undo_puts_back(drive, points, &before);
        } else {
            assert_eq!(after, before, "{what}: a point has no size");
        }
    }

    // Turn: the road round its middle, by the green ring. The points keep
    // their distances apart.
    for (what, ids) in [("the road", vec![path]), ("its Spline", vec![spline])] {
        let before = places(drive, points);
        with_tool(drive, &ids, Tool::Rotate, egui::Key::Num4);
        let from = grab(drive, Handle::Rotate(Axis::Y));
        let middle = drive.on_screen(before[1]);
        let out = (from - middle).normalized();
        let to = from + egui::vec2(-out.y, out.x) * 60.0;
        drive.drag(from, to);
        let after = places(drive, points);
        assert!(
            (after[0].x - before[0].x).abs() > 2.0,
            "{what}: turned ({:?} -> {:?})",
            before[0],
            after[0]
        );
        let length = |p: &[Vec3]| p[0].distance(p[2]);
        assert!(
            (length(&after) - length(&before)).abs() < 0.5,
            "{what}: same length"
        );
        undo_puts_back(drive, points, &before);
    }
}

#[test]
fn a_road_is_edited_by_its_points_the_buttons_along_it_and_move_resize_and_turn() {
    let Some(mut drive) = Drive::open("road_edit_buttons") else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (path, spline, points) = tee(&mut drive);
    // Let the two roads be made.
    for _ in 0..20 {
        drive.idle(1);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    picture(&drive, "1-the-street-selected.png");
    // One click on a point: its flat Move arrows show at once.
    let middle = drive.on_screen(at(&drive, points[1]));
    drive.click(middle);
    assert_eq!(drive.app.borrow().selected, Some(points[1]));
    let arrows: Vec<Handle> = drive
        .app
        .borrow()
        .viewport
        .handle_shapes
        .iter()
        .map(|shape| shape.handle)
        .collect();
    assert!(arrows.contains(&Handle::Move(Axis::X)) && arrows.contains(&Handle::Move(Axis::Z)));
    assert!(
        !arrows.contains(&Handle::Move(Axis::Y)),
        "the knob lifts it"
    );
    picture(&drive, "2-a-point-picked-with-its-arrows.png");
    let from = grab(&drive, Handle::Move(Axis::X));
    let was = at(&drive, points[1]);
    let to = from + (drive.on_screen(Vec3::new(8.0, 0.0, 0.0)) - drive.on_screen(Vec3::ZERO));
    drive.drag(from, to);
    assert!(
        at(&drive, points[1]).x - was.x > 3.0,
        "the arrow moved the point"
    );
    drive.app.borrow_mut().undo();
    drive.app.borrow_mut().select_from_viewport(Some(path));
    drive.idle(3);
    buttons_along_the_road(&mut drive, path, spline);
    with_tool(&mut drive, &[path], Tool::Move, egui::Key::Num2);
    picture(&drive, "3-move-tool-on-the-street.png");
    handles_on_the_road(&mut drive, path, spline, &points);
    with_tool(&mut drive, &[path], Tool::Select, egui::Key::Num1);
    a_fresh_point_goes_where_it_is_pulled(&mut drive);
    the_buttons_say_what_they_do_and_stay_big_from_afar(&mut drive);
}

/// The coordinator (2026-12-29): each button names what it does under the
/// mouse, and stays big enough to hit with the camera far away.
fn the_buttons_say_what_they_do_and_stay_big_from_afar(drive: &mut Drive) {
    drive.idle(3);
    let plus = bar_button(drive, 0, crate::theme::icons::PLUS_CIRCLE);
    drive.frame(vec![egui::Event::PointerMoved(plus)]);
    drive.idle(3);
    assert!(
        drive
            .recorder
            .texts()
            .iter()
            .any(|drawn| drawn.text.contains("Add a point here")),
        "the plus names itself under the mouse: {:?}",
        drive
            .recorder
            .texts()
            .iter()
            .map(|drawn| drawn.text.as_str())
            .collect::<Vec<_>>()
    );
    drive.frame(vec![egui::Event::PointerMoved(egui::pos2(5.0, 5.0))]);
    let sizes = |drive: &Drive| -> Vec<egui::Vec2> {
        drive
            .app
            .borrow()
            .viewport
            .stretch_button_rects
            .iter()
            .map(|(_, _, rect)| rect.size())
            .collect()
    };
    let near = sizes(drive);
    {
        let mut app = drive.app.borrow_mut();
        let target = Vec3::new(0.0, 0.0, -70.0);
        app.viewport
            .look_at(target + Vec3::new(0.0, 420.0, 260.0), target);
    }
    drive.idle(3);
    let far = sizes(drive);
    assert!(!far.is_empty(), "the buttons still show from afar");
    for size in near.iter().chain(&far) {
        assert!(size.x >= 24.0 && size.y >= 24.0, "{size:?}");
    }
}

/// The coordinator's check (2026-12-29): on an ordinary 100 m street, a
/// point just added by its plus and dragged 10 m sideways at once ends
/// within half a metre of the mouse, the road bending smoothly to it.
fn a_fresh_point_goes_where_it_is_pulled(drive: &mut Drive) {
    use axcenity_core::units::UNITS_PER_METRE;
    let metre = UNITS_PER_METRE as f32;
    let (path, spline) = {
        let mut app = drive.app.borrow_mut();
        let terrain = app
            .world
            .all_below(app.world.workspace(), |class| class == ClassName::Terrain)[0];
        let half = 50.0 * metre;
        let line: Vec<Vec3> = [-half, half]
            .iter()
            .map(|&x| Vec3::new(x, ground_at(&app, terrain, x, -70.0), -70.0))
            .collect();
        let path = app.draw_road(PathPreset::Street, &line).expect("a road");
        app.history.seal();
        let spline = app.world.get(path).unwrap().parent().unwrap();
        let target = Vec3::new(0.0, line[0].y, -80.0);
        app.viewport
            .look_at(target + Vec3::new(0.0, 230.0, 120.0), target);
        app.select_from_viewport(Some(path));
        (path, spline)
    };
    for _ in 0..20 {
        drive.idle(1);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let plus = bar_button(drive, 0, crate::theme::icons::PLUS_CIRCLE);
    drive.click(plus);
    let points = crate::splines::points(&drive.app.borrow().world, spline);
    assert_eq!(points.len(), 3, "a point was added in the middle");
    let added = at(drive, points[1]);
    assert!(added.x.abs() < 2.0, "{added}");
    let mouse = added + Vec3::new(0.0, 0.0, -10.0 * metre);
    let (from, to) = (drive.on_screen(added), drive.on_screen(mouse));
    // Only what this drag says.
    drive.app.borrow_mut().toasts = crate::toast::Toasts::default();
    drive.drag(from, to);
    picture(drive, "6-a-fresh-point-pulled-10-m.png");
    let now = at(drive, points[1]);
    let off = Vec3::new(now.x - mouse.x, 0.0, now.z - mouse.z).length() / metre;
    assert!(
        off < 0.5,
        "{off} m from the mouse ({added} -> {now}); said: {:?}",
        drive.app.borrow().toasts.texts()
    );
    assert!(
        !drive
            .app
            .borrow()
            .toasts
            .texts()
            .iter()
            .any(|t| t.starts_with("The point stopped")),
        "it didn't stop"
    );
    let app = &mut drive.app.borrow_mut();
    app.undo();
    app.undo();
    assert_eq!(crate::splines::points(&app.world, spline).len(), 2);
    app.select_from_viewport(Some(path));
}

/// The walk on main (2026-12-30): from far off, two clicks along a road
/// landed nearer each other than half a Street is wide, so the second
/// was dropped without a word, and Enter on the one point made nothing
/// and said nothing. Now each says why, and the point waits for the next.
#[test]
fn a_click_too_near_the_last_point_and_enter_on_one_point_say_why() {
    let Some(mut drive) = Drive::open("road_short_leg") else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let on = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        let y = ground_at(&app, terrain, 0.0, 0.0);
        app.viewport
            .look_at(Vec3::new(20.0, y + 50.0, 60.0), Vec3::new(15.0, y, 0.0));
        app.toggle_road_tool(PathPreset::Street);
        move |x: f32| Vec3::new(x, y, 0.0)
    };
    drive.idle(3);
    let roads = |drive: &Drive| {
        let app = drive.app.borrow();
        app.world
            .descendants(app.world.workspace())
            .into_iter()
            .filter(|&id| app.world.get(id).unwrap().class() == ClassName::TerrainPath)
            .count()
    };
    let said = |drive: &Drive, words: &str| {
        drive
            .app
            .borrow()
            .toasts
            .texts()
            .iter()
            .any(|text| text.contains(words))
    };
    let click = |drive: &mut Drive, x: f32| {
        let at = drive.on_screen(on(x));
        drive.frame(vec![egui::Event::PointerMoved(at)]);
        drive.idle(2);
        drive.click(at);
    };
    click(&mut drive, 0.0);
    // 2 units on: a Street is far wider than twice that.
    click(&mut drive, 2.0);
    assert_eq!(drive.app.borrow().viewport.road_tool.points.len(), 1);
    assert!(said(&drive, "It's too close to the last point"));
    drive.key(egui::Key::Enter);
    assert!(said(&drive, "A road needs at least two points"));
    // The lone point is let go (the town block walk, 2026-12-30: kept, it
    // started the next road far off).
    assert!(drive.app.borrow().viewport.road_tool.points.is_empty());
    assert_eq!(roads(&drive), 0);
    // A leg long enough is laid as it's clicked.
    click(&mut drive, 0.0);
    click(&mut drive, 30.0);
    assert_eq!(roads(&drive), 1);
    // A lone point left when another tool takes over goes too.
    drive.key(egui::Key::Enter);
    click(&mut drive, 60.0);
    assert_eq!(drive.app.borrow().viewport.road_tool.points.len(), 1);
    drive.app.borrow_mut().toggle_measure_tool();
    drive.idle(2);
    assert!(drive.app.borrow().viewport.road_tool.points.is_empty());
}

#[test]
fn a_road_end_dragged_near_another_roads_end_snaps_onto_it_and_joins_it() {
    // Paul 2026-12-30: one road's end dragged next to another's, and
    // "nothing to catch it".
    let Some(mut drive) = Drive::open("road_end_joins") else {
        eprintln!("skipped: no graphics adapter");
        return;
    };
    let (spline, other) = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        let y = ground_at(&app, terrain, 0.0, 0.0);
        let mut street = |from: f32, to: f32| {
            let line = [Vec3::new(from, y, 0.0), Vec3::new(to, y, 0.0)];
            let path = app.draw_road(PathPreset::Street, &line).expect("a street");
            app.world.get(path).unwrap().parent().unwrap()
        };
        let spline = street(-70.0, -15.0);
        let other = street(15.0, 70.0);
        app.finish_roads();
        app.viewport
            .look_at(Vec3::new(0.0, 90.0, 60.0), Vec3::new(0.0, y, 0.0));
        app.select_from_viewport(Some(spline));
        (spline, other)
    };
    drive.idle(3);
    let end = *crate::splines::points(&drive.app.borrow().world, spline)
        .last()
        .unwrap();
    let theirs = crate::splines::points(&drive.app.borrow().world, other)[0];
    let from = drive.on_screen(at(&drive, end));
    // Let go a little off their end: it snaps onto it.
    let to = drive.on_screen(at(&drive, theirs)) + egui::vec2(9.0, 7.0);
    drive.drag(from, to);
    drive.app.borrow_mut().finish_roads();
    drive.idle(2);
    let app = drive.app.borrow();
    assert!(
        app.world.get(other).is_none(),
        "the other street is part of it"
    );
    assert_eq!(crate::splines::points(&app.world, spline).len(), 3);
    assert_eq!(app.history.undo_label(), Some("Join roads"));
}

/// The town block walk (2026-12-30): a street drawn across two others
/// was left as stubs, because a click on a street ended the drawing
/// there and the next click began a new road. Now it carries on through,
/// a crossing at each street, and Enter ends it.
#[test]
fn a_street_clicked_across_two_others_carries_on_through_both_as_one_road() {
    let Some(mut drive) = Drive::open("a_street_clicked_across_two_others") else {
        return;
    };
    let terrain = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        for z in [0.0, 80.0] {
            let line = [
                Vec3::new(-100.0, ground_at(&app, terrain, -100.0, z), z),
                Vec3::new(100.0, ground_at(&app, terrain, 100.0, z), z),
            ];
            app.draw_road(PathPreset::Street, &line).expect("a street");
            app.history.seal();
        }
        app.finish_roads();
        app.select_from_viewport(None);
        app.toggle_road_tool(PathPreset::Street);
        app.viewport
            .look_at(Vec3::new(0.0, 260.0, 150.0), Vec3::new(0.0, 0.0, 40.0));
        terrain
    };
    drive.idle(3);
    let roads_before = drive
        .app
        .borrow()
        .world
        .all_of(ClassName::TerrainPath)
        .count();
    for z in [-40.0, 0.0, 80.0, 120.0] {
        let at = Vec3::new(0.0, ground_at(&drive.app.borrow(), terrain, 0.0, z), z);
        let on_screen = drive.on_screen(at);
        drive.click(on_screen);
    }
    drive.key(egui::Key::Enter);
    let mut app = drive.app.borrow_mut();
    app.finish_roads();
    let paths: Vec<InstanceId> = app.world.all_of(ClassName::TerrainPath).collect();
    assert_eq!(paths.len(), roads_before + 1, "one new road, not stubs");
    let new = *paths.last().unwrap();
    let spline = app.world.get(new).unwrap().parent().unwrap();
    let points = crate::splines::points(&app.world, spline);
    assert_eq!(points.len(), 4, "through both streets to the last click");
    // A crossing at each street: stop lines both sides of each.
    let stops: usize = paths
        .iter()
        .map(|&path| axcenity_procedural::junctions::stop_lines(&app.world, path).len())
        .sum();
    assert!(stops >= 4, "{stops} stop lines");
}

/// The town block walk (2026-12-30): a Road raised over a street still
/// snapped to it, so its click made a crossing, and nothing said which a
/// click would make. Now the card says "A crossing on the level" and
/// Ctrl+Page Up raises the next point to bridge over; raised, the street
/// lets go and the card says "A bridge over the road".
#[test]
fn ctrl_page_up_over_a_street_lets_go_of_it_and_the_road_bridges_over() {
    use crate::viewport::road::MeetLevel;
    let Some(mut drive) = Drive::open("ctrl_page_up_over_a_street") else {
        return;
    };
    let (terrain, street) = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        let line = [
            Vec3::new(-190.0, ground_at(&app, terrain, -190.0, 0.0), 0.0),
            Vec3::new(190.0, ground_at(&app, terrain, 190.0, 0.0), 0.0),
        ];
        let street = app.draw_road(PathPreset::Street, &line).expect("a street");
        app.history.seal();
        app.finish_roads();
        app.select_from_viewport(None);
        app.toggle_road_tool(PathPreset::Road);
        app.viewport
            .look_at(Vec3::new(0.0, 420.0, 160.0), Vec3::new(0.0, 0.0, 0.0));
        (terrain, street)
    };
    drive.idle(3);
    let spot = |drive: &Drive, x: f32, z: f32| {
        drive.on_screen(Vec3::new(
            x,
            ground_at(&drive.app.borrow(), terrain, x, z),
            z,
        ))
    };
    // Corner to corner: room for a Road to climb 6.4 m and down again.
    let start = spot(&drive, -185.0, -185.0);
    drive.click(start);
    let over = spot(&drive, 0.0, 0.0);
    drive.hover(over);
    drive.idle(2);
    {
        let app = drive.app.borrow();
        let input = &app.viewport.road_tool;
        assert!(input.snapped.is_some(), "on the street first");
        let meeting = input.meeting.expect("the card says what the click makes");
        assert_eq!(meeting.level, MeetLevel::Crossing);
    }
    drive.key_with(
        egui::Key::PageUp,
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
    );
    drive.hover(over);
    drive.idle(2);
    {
        let app = drive.app.borrow();
        let input = &app.viewport.road_tool;
        assert_eq!(input.snapped, None, "raised, the street lets go");
        let meeting = input.meeting.expect("still over the street");
        assert!(
            matches!(meeting.level, MeetLevel::Over { .. }),
            "{meeting:?}"
        );
        assert_eq!(input.blocked, None, "{:?}", input.blocked);
    }
    drive.click(over);
    drive.key_with(
        egui::Key::PageDown,
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND,
    );
    let end = spot(&drive, 185.0, 185.0);
    drive.click(end);
    drive.key(egui::Key::Enter);
    let mut app = drive.app.borrow_mut();
    app.finish_roads();
    let paths: Vec<InstanceId> = app.world.all_of(ClassName::TerrainPath).collect();
    assert_eq!(paths.len(), 2);
    let bridge = *paths.iter().find(|&&path| path != street).unwrap();
    let spline = app.world.get(bridge).unwrap().parent().unwrap();
    let points: Vec<Vec3> = crate::splines::points(&app.world, spline)
        .into_iter()
        .map(|point| {
            let v = app.world.get(point).unwrap().property("Position").unwrap();
            let v = v.as_vector3().unwrap();
            Vec3::new(v.x, v.y, v.z)
        })
        .collect();
    assert_eq!(points.len(), 3, "{points:?}");
    let ground_mid = ground_at(&app, terrain, 0.0, 0.0);
    assert!(
        points[1].y - ground_mid >= axcenity_procedural::road_shape::PASS_OVER,
        "{points:?}"
    );
    // A bridge, not a crossing: no stop lines on either.
    for path in [street, bridge] {
        assert!(axcenity_procedural::junctions::stop_lines(&app.world, path).is_empty());
    }
}

/// The town block walk (2026-12-30): "Finish the route to …" came up
/// where the next click went, and took it. It waits until the pointer is
/// away from where it stands, then stays to be pressed.
#[test]
fn the_finish_the_route_offer_never_comes_up_under_the_pointer() {
    let Some(mut drive) = Drive::open("finish_the_route_offer_under_pointer") else {
        return;
    };
    let (spline, gap) = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        let on = |app: &EditorApp, x: f32, z: f32| Vec3::new(x, ground_at(app, terrain, x, z), z);
        let mine = [on(&app, 0.0, -150.0), on(&app, 0.0, -20.0)];
        let path = app.draw_road(PathPreset::Street, &mine).expect("a street");
        let theirs = [on(&app, 80.0, 150.0), on(&app, 80.0, 60.0)];
        app.draw_road(PathPreset::Street, &theirs).expect("another");
        app.history.seal();
        app.finish_roads();
        app.select_from_viewport(None);
        app.viewport
            .look_at(Vec3::new(0.0, 260.0, 160.0), Vec3::new(0.0, 0.0, 20.0));
        (path, (mine[1] + theirs[1]) * 0.5)
    };
    drive.idle(3);
    let stands = drive.on_screen(gap) - egui::vec2(0.0, 34.0);
    let offered = |drive: &Drive| {
        drive
            .recorder
            .texts()
            .iter()
            .any(|drawn| drawn.text.starts_with("Finish the route"))
    };
    // Selected with the pointer where the offer would stand: not yet.
    drive.hover(stands);
    drive.app.borrow_mut().select_from_viewport(Some(spline));
    drive.idle(3);
    assert!(drive.app.borrow().route_offer().is_some());
    assert!(!offered(&drive), "not under the pointer");
    // The pointer away: it comes up, and stays with the pointer on it.
    drive.hover(stands + egui::vec2(0.0, 200.0));
    drive.idle(2);
    assert!(offered(&drive));
    drive.hover(stands);
    drive.idle(2);
    assert!(offered(&drive), "it stays to be pressed");
}

/// Paul 2026-12-30: drawing roads and tracks "should allow for adjusting
/// the terrain in the process". A Street drawn up a ridge's 50% side: the
/// card says the ground can be shaped and how deep, the click takes it,
/// and the road lies in the cut, one undo step.
#[test]
fn a_street_drawn_up_too_steep_a_side_is_laid_in_ground_shaped_to_fit_by_a_click() {
    let Some(mut drive) = Drive::open("a_street_drawn_up_too_steep_a_side") else {
        return;
    };
    let terrain = {
        let mut app = drive.app.borrow_mut();
        let terrain = ground(&mut app);
        super::road_route_tests::raise_ridge(&mut app, terrain);
        app.toggle_road_tool(PathPreset::Street);
        app.viewport
            .look_at(Vec3::new(-40.0, 120.0, -90.0), Vec3::new(-40.0, 5.0, 0.0));
        terrain
    };
    drive.idle(2);
    let before = drive
        .app
        .borrow()
        .world
        .terrain(terrain)
        .unwrap()
        .heights()
        .to_vec();
    let a = Vec3::new(
        -80.0,
        ground_at(&drive.app.borrow(), terrain, -80.0, 0.0),
        0.0,
    );
    let top = Vec3::new(0.0, ground_at(&drive.app.borrow(), terrain, 0.0, 0.0), 0.0);
    let at = drive.on_screen(a);
    drive.click(at);
    let to = drive.on_screen(top);
    drive.frame(vec![egui::Event::PointerMoved(to)]);
    drive.idle(3);
    {
        let app = drive.app.borrow();
        let tool = &app.viewport.road_tool;
        assert!(
            matches!(
                tool.blocked,
                Some(crate::viewport::road::Blocked::Steep { .. })
            ),
            "{:?}",
            tool.blocked
        );
        let shape = tool.shapes.as_ref().expect("the ground offered");
        assert!(!tool.refuses());
        assert!(shape.end_y < top.y - 1.0, "{} vs {}", shape.end_y, top.y);
    }
    drive.click(to);
    let mut app = drive.app.borrow_mut();
    app.finish_roads();
    let path = app.laying_road.expect("the leg is laid");
    assert_ne!(app.world.terrain(terrain).unwrap().heights(), &before[..]);
    let line = axcenity_procedural::paths::road_line(&app.world, path, 2.0).unwrap();
    let steepest = line
        .windows(9)
        .map(|w| {
            let run = axcenity_render::glam::Vec2::new(w[8].x - w[0].x, w[8].z - w[0].z).length();
            ((w[8].y - w[0].y) / run).abs()
        })
        .fold(0.0, f32::max);
    assert!(steepest <= 0.12 + 0.01, "climbs {steepest}");
    app.undo();
    assert_eq!(app.world.terrain(terrain).unwrap().heights(), &before[..]);
}
