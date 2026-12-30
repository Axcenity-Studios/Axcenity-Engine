use super::*;

#[test]
fn wasd_e_and_q_fly_the_camera_and_other_keys_do_nothing() {
    let mut keys = MoveKeys::default();
    set_move_key(&mut keys, egui::Key::W, true);
    set_move_key(&mut keys, egui::Key::E, true);
    set_move_key(&mut keys, egui::Key::Z, true);
    assert!(keys.forward && keys.up);
    assert!(!(keys.back || keys.left || keys.right || keys.down));
    set_move_key(&mut keys, egui::Key::W, false);
    assert!(!keys.forward);
}

#[test]
fn speed_popup_stays_for_a_second_then_fades_out() {
    assert_eq!(popup_opacity(0.0), 1.0);
    assert_eq!(popup_opacity(POPUP_SECONDS), 1.0);
    let halfway = popup_opacity(POPUP_SECONDS + POPUP_FADE_SECONDS / 2.0);
    assert!((halfway - 0.5).abs() < 1e-6);
    // (Not exactly 0 at the end: 1.4 - 1.0 isn't exactly 0.4 in floating point.)
    assert!(popup_opacity(POPUP_SECONDS + POPUP_FADE_SECONDS) < 1e-6);
    assert_eq!(popup_opacity(100.0), 0.0);
}

#[test]
fn speed_label_shows_a_decimal_only_when_slow() {
    assert_eq!(speed_label(20.0), "Fly speed: 20 units/s");
    assert_eq!(speed_label(57.6), "Fly speed: 58 units/s");
    assert_eq!(speed_label(2.4), "Fly speed: 2.4 units/s");
}

/// A part at the origin in the Workspace, and one above it.
fn two_stacked_parts(world: &mut World) -> (InstanceId, InstanceId) {
    let make = |world: &mut World, y: f32| {
        let part = world.create(axcenity_core::ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        let at = axcenity_core::Vector3::new(0.0, y, 0.0);
        world
            .set_property(part, "Position", axcenity_core::Value::Vector3(at))
            .unwrap();
        part
    };
    (make(world, 0.0), make(world, 5.0))
}

#[test]
fn a_click_goes_through_a_locked_part_to_what_is_behind_it() {
    let mut world = World::new();
    let (below, above) = two_stacked_parts(&mut world);
    let down = axcenity_scene::Ray {
        origin: Vec3::new(0.0, 20.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    let viewport = Viewport::new();
    assert_eq!(viewport.pick_unlocked(&world, down).unwrap().part, above);
    world
        .set_property(above, "Locked", axcenity_core::Value::Bool(true))
        .unwrap();
    assert_eq!(viewport.pick_unlocked(&world, down).unwrap().part, below);
    world
        .set_property(below, "Locked", axcenity_core::Value::Bool(true))
        .unwrap();
    assert!(viewport.pick_unlocked(&world, down).is_none());
}

/// R16.2: a hidden data layer isn't drawn and a click goes through it, as
/// through a locked one.
#[test]
fn a_click_goes_through_hidden_and_locked_layers() {
    let mut world = World::new();
    let (below, above) = two_stacked_parts(&mut world);
    let down = axcenity_scene::Ray {
        origin: Vec3::new(0.0, 20.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    let mut viewport = Viewport::new();
    viewport.set_layer_sets([above].into(), [above].into());
    assert!(viewport.terrain.streaming.is_hidden(above));
    assert!(!viewport.terrain.streaming.is_hidden(below));
    assert_eq!(viewport.pick_unlocked(&world, down).unwrap().part, below);
    viewport.set_layer_sets(Default::default(), [above, below].into());
    assert!(!viewport.terrain.streaming.is_hidden(above));
    assert!(viewport.pick_unlocked(&world, down).is_none());
}

#[test]
fn the_tools_leave_locked_parts_and_what_is_in_a_locked_model_alone() {
    let mut world = World::new();
    let (free, locked) = two_stacked_parts(&mut world);
    world
        .set_property(locked, "Locked", axcenity_core::Value::Bool(true))
        .unwrap();
    let ids = |world: &World, selection: &[InstanceId]| -> Vec<InstanceId> {
        selected_parts(world, selection, None)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    };
    assert_eq!(ids(&world, &[free, locked]), [free]);

    let model = world.create(axcenity_core::ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    world.set_parent(free, Some(model)).unwrap();
    assert_eq!(ids(&world, &[model]), [free]);
    world
        .set_property(model, "Locked", axcenity_core::Value::Bool(true))
        .unwrap();
    assert!(ids(&world, &[model]).is_empty(), "inside a locked Model");
    assert!(world.is_locked(free));
}

#[test]
fn clicking_the_middle_of_the_view_picks_the_part_the_camera_faces() {
    let mut world = World::new();
    let part = world.create(axcenity_core::ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    // The start camera looks at the origin, where a new part sits.
    let viewport = Viewport::new();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let screen = viewport.editing_screen(rect);
    assert_eq!(
        axcenity_scene::pick(&world, screen.ray(rect.center())),
        Some(part)
    );
    let corner = screen.ray(rect.left_top());
    assert_eq!(axcenity_scene::pick(&world, corner), None);
}

#[test]
fn opening_another_project_keeps_the_flying_speed() {
    let mut viewport = Viewport::new();
    viewport.camera.change_speed(3.0);
    let speed = viewport.camera.speed();
    viewport.camera.position = Vec3::splat(100.0);
    viewport.reset_camera();
    assert_eq!(viewport.camera.position, START_CAMERA_POSITION);
    assert_eq!(viewport.camera.speed(), speed);
}

#[test]
fn a_light_dragged_by_its_icon_follows_the_mouse_in_the_plane_it_started_in() {
    let mut world = World::new();
    let id = world.create(ClassName::PointLight).unwrap();
    let drag = IconDrag {
        id,
        start: Vec3::new(0.0, 2.0, -10.0),
        grab_offset: Vec3::ZERO,
        normal: Vec3::NEG_Z,
        report: None,
    };
    let ray = |toward: Vec3| axcenity_scene::Ray {
        origin: Vec3::ZERO,
        direction: toward.normalize(),
    };
    let snap = Snap {
        move_on: false,
        ..Snap::default()
    };
    let at = drag.update(ray(Vec3::new(3.0, 1.0, -10.0)), &snap).unwrap();
    assert!(at.abs_diff_eq(Vec3::new(3.0, 1.0, -10.0), 1e-4), "{at}");
    // On the move grid, each axis moves in whole steps.
    let snap = Snap {
        move_on: true,
        move_step: 1.0,
        ..Snap::default()
    };
    let at = drag.update(ray(Vec3::new(3.4, 1.0, -10.0)), &snap).unwrap();
    assert!(at.abs_diff_eq(Vec3::new(3.0, 1.0, -10.0), 1e-4), "{at}");
    // Looking away from the plane, it stays where it is.
    assert!(drag.update(ray(Vec3::Z), &snap).is_none());
}

/// A wide floor with its top at y = 0, and a Spline on it from (-6, 0, 0)
/// to (6, 0, 0). Returns the world, the Spline and its points.
fn spline_on_a_floor() -> (World, InstanceId, Vec<InstanceId>) {
    let mut world = World::new();
    let floor = world.create(ClassName::Part).unwrap();
    world.set_parent(floor, Some(world.workspace())).unwrap();
    for (name, value) in [
        (
            "Size",
            Value::Vector3(axcenity_core::Vector3::new(200.0, 1.0, 200.0)),
        ),
        (
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(0.0, -0.5, 0.0)),
        ),
    ] {
        world.set_property(floor, name, value).unwrap();
    }
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    let points = [-6.0, 6.0]
        .map(|x| {
            let point = world.create(ClassName::SplinePoint).unwrap();
            world.set_parent(point, Some(spline)).unwrap();
            world
                .set_property(
                    point,
                    "Position",
                    Value::Vector3(axcenity_core::Vector3::new(x, 0.0, 0.0)),
                )
                .unwrap();
            point
        })
        .to_vec();
    (world, spline, points)
}

/// One frame of the viewport's spline input over a 1280×720 view, with
/// `events` and `modifiers`.
fn spline_frame(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    editing: Option<InstanceId>,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) -> (Option<SplineAction>, bool, bool) {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let input = egui::RawInput {
        screen_rect: Some(rect),
        events: std::iter::once(egui::Event::ModifiersChanged(modifiers))
            .chain(events)
            .collect(),
        ..Default::default()
    };
    let mut result = (None, false, false);
    let _ = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let screen = viewport.editing_screen(rect);
                result = viewport.spline_input(ui, &response, &screen, world, editing);
            });
    });
    result
}

#[test]
fn a_spline_point_drags_onto_the_surface_under_the_mouse_and_alt_drag_adds_one() {
    let (world, spline, points) = spline_on_a_floor();
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let screen = viewport.editing_screen(rect);
    let on_screen = |x: f32, z: f32| screen.point(Vec3::new(x, 0.0, z)).unwrap();
    let none = egui::Modifiers::NONE;
    let press = |pos, pressed, modifiers| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };

    // A click on the curve between the points edits the Spline.
    let middle = on_screen(0.0, 0.0);
    spline_frame(
        &ctx,
        &mut viewport,
        &world,
        None,
        vec![egui::Event::PointerMoved(middle)],
        none,
    );
    let (action, taken, _) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        None,
        vec![press(middle, true, none)],
        none,
    );
    assert_eq!(action, Some(SplineAction::Edit(spline)));
    assert!(taken);
    spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![press(middle, false, none)],
        none,
    );

    // Dragging the second point moves it onto the floor under the mouse.
    let grab = on_screen(6.0, 0.0);
    spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![egui::Event::PointerMoved(grab)],
        none,
    );
    let (action, _, _) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![press(grab, true, none)],
        none,
    );
    assert_eq!(action, Some(SplineAction::Pick(points[1])));
    let to = on_screen(6.0, 5.0);
    let (action, taken, _) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![egui::Event::PointerMoved(to)],
        none,
    );
    match action {
        Some(SplineAction::Move { point, to }) => {
            assert_eq!(point, points[1]);
            assert!(to.abs_diff_eq(Vec3::new(6.0, 0.0, 5.0), 0.05), "{to}");
        }
        other => panic!("not moved: {other:?}"),
    }
    assert!(taken);
    let (action, _, released) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![press(to, false, none)],
        none,
    );
    assert!(released, "letting go ends the drag's undo step");
    assert_eq!(
        action,
        Some(SplineAction::Moved(points[1])),
        "and says it moved"
    );

    // Alt-dragging the first point adds one after it where it's let go.
    let alt = egui::Modifiers::ALT;
    let first = on_screen(-6.0, 0.0);
    spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![egui::Event::PointerMoved(first)],
        alt,
    );
    spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![press(first, true, alt)],
        alt,
    );
    let to = on_screen(-3.0, -4.0);
    let (action, _, _) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![egui::Event::PointerMoved(to)],
        alt,
    );
    assert_eq!(action, None, "nothing moves until it's let go");
    let (action, _, released) = spline_frame(
        &ctx,
        &mut viewport,
        &world,
        Some(spline),
        vec![press(to, false, alt)],
        alt,
    );
    match action {
        Some(SplineAction::Add { after, at }) => {
            assert_eq!(after, points[0]);
            assert!(at.abs_diff_eq(Vec3::new(-3.0, 0.0, -4.0), 0.05), "{at}");
        }
        other => panic!("nothing added: {other:?}"),
    }
    assert!(released);
}

#[test]
fn streaming_while_editing_hides_what_is_far_but_never_the_selection() {
    let mut world = World::new();
    let workspace = world.workspace();
    world
        .set_property(workspace, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    world
        .set_property(workspace, "StreamingTargetRadius", Value::Number(200.0))
        .unwrap();
    let mut part_at = |x: f32| {
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(x, 0.0, 0.0)),
            )
            .unwrap();
        world.set_parent(part, Some(workspace)).unwrap();
        part
    };
    let near = part_at(0.0);
    let far = part_at(900.0);
    let selected = part_at(1500.0);
    let mut streaming = axcenity_scene::Streaming::default();

    stream_editing(&mut streaming, &world, true, Vec3::ZERO, 1.0, &[selected]);
    assert!(!streaming.is_hidden(near));
    assert!(streaming.is_hidden(far), "out of range isn't drawn");
    assert!(!streaming.is_hidden(selected), "the selection always shows");

    // A click goes through what isn't drawn (R16.3b).
    let mut viewport = Viewport::new();
    stream_editing(
        &mut viewport.terrain.streaming,
        &world,
        true,
        Vec3::ZERO,
        1.0,
        &[],
    );
    let toward = |x: f32| axcenity_scene::Ray {
        origin: Vec3::new(x, 50.0, 0.0),
        direction: Vec3::NEG_Y,
    };
    assert_eq!(
        viewport.pick_unlocked(&world, toward(0.0)).unwrap().part,
        near
    );
    assert!(viewport.pick_unlocked(&world, toward(900.0)).is_none());

    // Off, editing shows everything again.
    stream_editing(&mut streaming, &world, false, Vec3::ZERO, 1.0, &[]);
    assert!(!streaming.is_hidden(far));
    assert!(streaming.settings().is_none());
}

#[test]
fn a_cameras_frustum_is_its_view_shaped_like_the_game_and_never_rolled() {
    // Straight ahead (-Z), 90° tall and twice as wide: one unit out, the
    // view is two units tall and four wide.
    let corners = camera_corners(Vec3::ZERO, Quat::IDENTITY, 90.0, 2.0, 1.0);
    let expected = [
        Vec3::new(-2.0, 1.0, -1.0),
        Vec3::new(2.0, 1.0, -1.0),
        Vec3::new(2.0, -1.0, -1.0),
        Vec3::new(-2.0, -1.0, -1.0),
    ];
    for (corner, expected) in corners.iter().zip(expected) {
        assert!(corner.abs_diff_eq(expected, 1e-4), "{corner} vs {expected}");
    }
    // A roll doesn't turn the frustum: the game's view has no roll.
    let rolled =
        axcenity_scene::rotation_from_orientation(axcenity_core::Vector3::new(0.0, 0.0, 40.0));
    let rolled = camera_corners(Vec3::ZERO, rolled, 90.0, 2.0, 1.0);
    assert!(rolled[0].abs_diff_eq(expected[0], 1e-4));
    // Turned a quarter left (Y = 90), it looks along -X, up still +Y.
    let left =
        axcenity_scene::rotation_from_orientation(axcenity_core::Vector3::new(0.0, 90.0, 0.0));
    let (forward, _, up) = camera_axes(left);
    assert!(forward.abs_diff_eq(Vec3::NEG_X, 1e-4), "{forward}");
    assert!(up.abs_diff_eq(Vec3::Y, 1e-4), "{up}");
    // Looking straight down still has a frustum, turned the way it faces.
    let down =
        axcenity_scene::rotation_from_orientation(axcenity_core::Vector3::new(-90.0, 0.0, 0.0));
    let (forward, right, up) = camera_axes(down);
    assert!(forward.y < -0.99 && right.is_finite() && up.is_finite());
    assert!(up.z < -0.01, "the top of the view is ahead of it: {up}");
}

/// One frame of the viewport's dragging over a 1280×720 view with the
/// Select tool and nothing selected, given `events` and whether the
/// window has the focus. Returns what the drag did, and whether egui
/// thinks the left button is down after it.
fn drag_frame(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    events: Vec<egui::Event>,
    focused: bool,
) -> (DragInput, bool) {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let input = egui::RawInput {
        screen_rect: Some(rect),
        events,
        focused,
        ..Default::default()
    };
    let layout = UiLayout::default();
    let mut result = None;
    let _ = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let screen = viewport.editing_screen(rect);
                let ui_scene = UiScene {
                    layout: &layout,
                    handles: None,
                    origin: rect.min,
                    pixels_per_point: 1.0,
                    viewport: UiRect {
                        x: 0.0,
                        y: 0.0,
                        width: rect.width(),
                        height: rect.height(),
                    },
                };
                let chosen = DragSelection {
                    selected: None,
                    selection: &[],
                    modes: Modes::default(),
                    edit_pivot: false,
                };
                let assets = Assets::new(env!("CARGO_MANIFEST_DIR"));
                let drag = viewport.drag_input(
                    ui,
                    &response,
                    &screen,
                    world,
                    &assets,
                    chosen,
                    Some(Tool::Select),
                    Snap::default(),
                    &ui_scene,
                    &[],
                    &[],
                );
                result = Some(drag);
            });
    });
    let left_down = ctx.input(|input| input.pointer.primary_down());
    (result.expect("drawn"), left_down)
}

fn button(button: egui::PointerButton, pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }
}

/// A part at the origin, which the start camera looks at, and the middle
/// of the 1280×720 view where it's drawn.
fn part_in_the_middle() -> (World, InstanceId, egui::Pos2) {
    let mut world = World::new();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
    (world, part, egui::pos2(640.0, 360.0))
}

/// Paul's bug: now and then a right-drag to look around grabbed the part
/// under the mouse and carried it until the next click. egui had missed the
/// left button's let-go (here: the window lost the focus while it was
/// held), so `drag_started_by(Primary)` was true for the right-drag too.
#[test]
fn a_right_drag_never_grabs_a_part_even_when_the_left_button_seems_stuck_down() {
    use egui::PointerButton::{Primary, Secondary};
    let (world, _, middle) = part_in_the_middle();
    let moved = |dx: f32| egui::Event::PointerMoved(middle + egui::vec2(dx, 0.0));

    // The left button's let-go lost while another window had the focus.
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let frames = [
        (vec![egui::Event::PointerMoved(middle)], true),
        (vec![button(Primary, middle, true)], true),
        (vec![egui::Event::WindowFocused(false)], false),
        (vec![egui::Event::WindowFocused(true)], true),
        (vec![button(Secondary, middle, true)], true),
        (vec![moved(20.0)], true),
        (vec![moved(60.0)], true),
        (vec![moved(120.0)], true),
    ];
    let mut stuck = false;
    for (events, focused) in frames {
        let (drag, left_down) = drag_frame(&ctx, &mut viewport, &world, events, focused);
        assert!(drag.grabbed.is_none() && drag.edit.is_none());
        assert!(viewport.drag.is_none(), "a right-drag grabbed a part");
        stuck = left_down;
    }
    assert!(stuck, "egui still thinks the left button is down");

    // The left button held (or thought held) when the right one goes down.
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let frames = [
        vec![egui::Event::PointerMoved(middle)],
        vec![button(Primary, middle, true)],
        vec![button(Secondary, middle, true)],
        vec![moved(20.0)],
        vec![moved(60.0)],
    ];
    for events in frames {
        let (drag, _) = drag_frame(&ctx, &mut viewport, &world, events, true);
        assert!(drag.grabbed.is_none() && drag.edit.is_none());
        assert!(
            viewport.drag.is_none(),
            "grabbed with the right button down"
        );
    }
}

/// The layout walk, 2026-12-29: in the "roads" sample a click on the road
/// selected one of its pieces (the press grabbed it to carry it off), so
/// Properties showed a MeshPart and the road's points couldn't be dragged.
#[test]
fn a_press_on_a_roads_piece_doesnt_grab_the_piece() {
    use egui::PointerButton::Primary;
    let (mut world, part, middle) = part_in_the_middle();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(world.workspace())).unwrap();
    let mesh = world.create(ClassName::SplineMesh).unwrap();
    world.set_parent(mesh, Some(spline)).unwrap();
    world.set_parent(part, Some(mesh)).unwrap();
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let moved = |dx: f32| egui::Event::PointerMoved(middle + egui::vec2(dx, 0.0));
    drag_frame(&ctx, &mut viewport, &world, vec![moved(0.0)], true);
    drag_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![button(Primary, middle, true)],
        true,
    );
    for dx in [20.0, 60.0] {
        let (drag, _) = drag_frame(&ctx, &mut viewport, &world, vec![moved(dx)], true);
        assert_eq!(drag.grabbed, None, "the piece was grabbed");
    }
    assert!(viewport.drag.is_none());
    assert_eq!(crate::splines::drawn_of(&world, part), spline);
}

/// A plain left-drag still grabs the part under the mouse, and Escape
/// stops it so the app can put the part back.
#[test]
fn a_left_drag_grabs_a_part_and_escape_cancels_it() {
    use egui::PointerButton::Primary;
    let (world, part, middle) = part_in_the_middle();
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let moved = |dx: f32| egui::Event::PointerMoved(middle + egui::vec2(dx, 0.0));
    drag_frame(&ctx, &mut viewport, &world, vec![moved(0.0)], true);
    drag_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![button(Primary, middle, true)],
        true,
    );
    let mut grabbed = None;
    for dx in [20.0, 60.0] {
        let (drag, _) = drag_frame(&ctx, &mut viewport, &world, vec![moved(dx)], true);
        grabbed = grabbed.or(drag.grabbed);
    }
    assert_eq!(grabbed, Some(part));
    assert!(viewport.drag.is_some(), "the part follows the mouse");

    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    let (drag, _) = drag_frame(&ctx, &mut viewport, &world, vec![escape], true);
    assert!(drag.cancelled && !drag.released && drag.edit.is_none());
    assert!(viewport.drag.is_none());
    // Moving on with the button still held doesn't grab it again.
    let (drag, _) = drag_frame(&ctx, &mut viewport, &world, vec![moved(90.0)], true);
    assert!(drag.grabbed.is_none() && viewport.drag.is_none());
}

/// Losing the focus mid-drag lets the part go where it is, so it can't
/// follow the mouse back in when the button's let-go was lost.
#[test]
fn losing_the_focus_lets_a_dragged_part_go() {
    use egui::PointerButton::Primary;
    let (world, _, middle) = part_in_the_middle();
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let moved = |dx: f32| egui::Event::PointerMoved(middle + egui::vec2(dx, 0.0));
    drag_frame(&ctx, &mut viewport, &world, vec![moved(0.0)], true);
    drag_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![button(Primary, middle, true)],
        true,
    );
    drag_frame(&ctx, &mut viewport, &world, vec![moved(20.0)], true);
    drag_frame(&ctx, &mut viewport, &world, vec![moved(60.0)], true);
    assert!(viewport.drag.is_some());
    let (drag, left_down) = drag_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![egui::Event::WindowFocused(false)],
        false,
    );
    assert!(left_down, "egui never heard the let-go");
    assert!(drag.released && !drag.cancelled);
    assert!(viewport.drag.is_none());
    let (drag, _) = drag_frame(&ctx, &mut viewport, &world, vec![moved(120.0)], true);
    assert!(drag.grabbed.is_none() && viewport.drag.is_none());
}

#[test]
fn a_renderer_still_being_made_is_looked_for_but_never_waited_on() {
    let mut viewport = Viewport::new();
    assert!(!viewport.renderer_on_its_way(), "none was asked for");
    let thread = viewport.pretend_renderer_on_its_way();
    // Each look returns at once while the thread is still at work.
    let looked = Instant::now();
    assert!(viewport.renderer_on_its_way());
    assert!(viewport.renderer_on_its_way());
    assert!(looked.elapsed() < std::time::Duration::from_secs(1));
    // A thread that failed leaves the first frame to make one itself.
    drop(thread);
    assert!(!viewport.renderer_on_its_way());
    assert!(viewport.making.is_none());
}

/// Found in the showcase's session D shoot: previewing a sequence through
/// a shot camera still drew the editor's light and camera icons over the
/// film.
#[test]
fn editor_icons_show_while_editing_but_not_through_a_shot_or_the_game_camera() {
    assert!(shows_editor_icons(true, false));
    assert!(!shows_editor_icons(true, true), "a Sequencer shot");
    assert!(!shows_editor_icons(false, true), "Play");
    assert!(!shows_editor_icons(false, false), "no tool");
}

/// The 2026-12-29 train walk: a line's trains' lamp icons covered the
/// train and its stop numbers. They show only once that train (or a part
/// of it) is selected, not the line, which is selected the whole time it's
/// made; a light standing on its own always shows.
#[test]
fn a_train_lines_own_lamps_show_their_icons_only_when_the_line_is_selected() {
    let mut world = World::new();
    let workspace = world.workspace();
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    let train = world.create(ClassName::Model).unwrap();
    world.set_parent(train, Some(line)).unwrap();
    let lamp = world.create(ClassName::PointLight).unwrap();
    world.set_parent(lamp, Some(train)).unwrap();
    let own = world.create(ClassName::PointLight).unwrap();
    world.set_parent(own, Some(workspace)).unwrap();
    let car = world.create(ClassName::Part).unwrap();
    world.set_parent(car, Some(train)).unwrap();
    assert!(!light_icon_shown(&world, &[], lamp));
    assert!(
        !light_icon_shown(&world, &[line], lamp),
        "the line being made"
    );
    assert!(light_icon_shown(&world, &[train], lamp));
    assert!(
        light_icon_shown(&world, &[car], lamp),
        "a part of the train"
    );
    assert!(light_icon_shown(&world, &[], own));
}

/// A selected train seen from afar: its lamps' icons crowd into a row
/// that hides it, so one stands for them all, until the camera comes
/// close enough for them to stand apart, or one of them is picked.
#[test]
fn a_far_trains_lamps_show_one_icon_until_they_stand_apart() {
    let mut world = World::new();
    let workspace = world.workspace();
    let line = world.create(ClassName::TransitLine).unwrap();
    world.set_parent(line, Some(workspace)).unwrap();
    let train = world.create(ClassName::Model).unwrap();
    world.set_parent(train, Some(line)).unwrap();
    let lamps: Vec<InstanceId> = (0..5)
        .map(|_| {
            let lamp = world.create(ClassName::PointLight).unwrap();
            world.set_parent(lamp, Some(train)).unwrap();
            lamp
        })
        .collect();
    let own = world.create(ClassName::PointLight).unwrap();
    world.set_parent(own, Some(workspace)).unwrap();
    let row = |spacing: f32| -> Vec<(InstanceId, InstanceId, egui::Pos2)> {
        lamps
            .iter()
            .enumerate()
            .map(|(k, &lamp)| (lamp, lamp, egui::pos2(100.0 + k as f32 * spacing, 50.0)))
            .chain([(own, own, egui::pos2(110.0, 50.0))])
            .collect()
    };
    let far = one_icon_per_far_train(&world, &[train], row(8.0));
    assert_eq!(
        far,
        vec![lamps[2], own],
        "the middle lamp, and a light of its own"
    );
    let near = one_icon_per_far_train(&world, &[train], row(60.0));
    assert_eq!(near.len(), 6, "close up, each lamp");
    let picked = one_icon_per_far_train(&world, &[lamps[0]], row(8.0));
    assert_eq!(picked.len(), 6, "a lamp picked shows them all");
}

/// One frame of the viewport's camera and box selection over a 1280×720
/// view, given `events`: what a box let go this frame picked, if anything.
fn box_frame(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
) -> (bool, Option<BoxSelected>) {
    box_frame_with(ctx, viewport, world, events, modifiers, None)
}

/// [`box_frame`] with the Select tool's plain drag allowed: `empty` says
/// whether a drag starting this frame began on empty space.
fn box_frame_with(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    plain: Option<bool>,
) -> (bool, Option<BoxSelected>) {
    box_frame_focused(ctx, viewport, world, events, modifiers, plain, true)
}

/// [`box_frame_with`], with the editor's window focused or not.
fn box_frame_focused(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    events: Vec<egui::Event>,
    modifiers: egui::Modifiers,
    plain: Option<bool>,
    focused: bool,
) -> (bool, Option<BoxSelected>) {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let mut events = events;
    events.insert(0, egui::Event::ModifiersChanged(modifiers));
    let input = egui::RawInput {
        screen_rect: Some(rect),
        events,
        focused,
        ..Default::default()
    };
    let mut result = None;
    let _ = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                viewport.handle_input(ui, &response, rect.height(), false, false);
                let screen = viewport.editing_screen(rect);
                result = Some(viewport.box_select_input(
                    ui,
                    &response,
                    &screen,
                    world,
                    &axcenity_assets::Assets::default(),
                    OverlayToggles::default(),
                    plain.is_some(),
                    plain == Some(true) && response.drag_started(),
                ));
            });
    });
    result.expect("drawn")
}

fn with(
    button: egui::PointerButton,
    pos: egui::Pos2,
    pressed: bool,
    modifiers: egui::Modifiers,
) -> egui::Event {
    egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    }
}

/// Paul's ask (2026-12-22): Ctrl+Alt+left-drag draws a box, as Unreal's
/// marquee, and selects what it reaches instead of orbiting the camera.
/// Shift adds to the selection; a click without a drag and Escape select
/// nothing; locked parts are left out, as a click goes through them.
#[test]
fn a_ctrl_alt_drag_box_selects_the_parts_it_reaches_instead_of_orbiting() {
    use egui::PointerButton::Primary;
    let (mut world, part, middle) = part_in_the_middle();
    let far = world.create(ClassName::Part).unwrap();
    world.set_parent(far, Some(world.workspace())).unwrap();
    world
        .set_property(
            far,
            "Position",
            Value::Vector3(axcenity_core::Vector3::new(400.0, 0.0, 0.0)),
        )
        .unwrap();
    let ctrl_alt = egui::Modifiers::COMMAND | egui::Modifiers::ALT;
    let ctrl_alt_shift = ctrl_alt | egui::Modifiers::SHIFT;
    let start = middle - egui::vec2(60.0, 60.0);
    let end = middle + egui::vec2(60.0, 60.0);
    let drag = |ctx: &egui::Context, viewport: &mut Viewport, world: &World, mods, to| {
        box_frame(
            ctx,
            viewport,
            world,
            vec![egui::Event::PointerMoved(start)],
            mods,
        );
        let (taken, none) = box_frame(
            ctx,
            viewport,
            world,
            vec![with(Primary, start, true, mods)],
            mods,
        );
        assert!(taken && none.is_none(), "the box takes the press");
        let mut last = (false, None);
        for step in [0.3, 0.7, 1.0] {
            let at = start + (to - start) * step;
            last = box_frame(
                ctx,
                viewport,
                world,
                vec![egui::Event::PointerMoved(at)],
                mods,
            );
        }
        assert!(
            last.0 && last.1.is_none(),
            "nothing's picked until it's let go"
        );
        box_frame(
            ctx,
            viewport,
            world,
            vec![with(Primary, to, false, mods)],
            mods,
        )
    };

    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let camera = viewport.camera.to_render_camera();
    let (_, boxed) = drag(&ctx, &mut viewport, &world, ctrl_alt, end);
    assert_eq!(
        boxed,
        Some(BoxSelected {
            ids: vec![part],
            plants: Vec::new(),
            grass: Vec::new(),
            pieces: Vec::new(),
            mode: BoxMode::Replace,
        })
    );
    assert!(viewport.box_drag.is_none());
    let after = viewport.camera.to_render_camera();
    assert_eq!(
        (after.position, after.look_at),
        (camera.position, camera.look_at),
        "Ctrl+Alt doesn't orbit"
    );

    // With Shift too, it adds.
    let (_, boxed) = drag(&ctx, &mut viewport, &world, ctrl_alt_shift, end);
    assert!(boxed.is_some_and(|boxed| boxed.mode == BoxMode::Add && boxed.ids == vec![part]));

    // A click without a drag selects nothing.
    let (_, boxed) = drag(
        &ctx,
        &mut viewport,
        &world,
        ctrl_alt,
        start + egui::vec2(1.0, 1.0),
    );
    assert_eq!(boxed, None);

    // A locked part is left out.
    world
        .set_property(part, "Locked", Value::Bool(true))
        .unwrap();
    let (_, boxed) = drag(&ctx, &mut viewport, &world, ctrl_alt, end);
    assert_eq!(boxed.map(|boxed| boxed.ids), Some(vec![]));
    world
        .set_property(part, "Locked", Value::Bool(false))
        .unwrap();

    // Escape lets the box go without selecting anything.
    box_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![with(Primary, start, true, ctrl_alt)],
        ctrl_alt,
    );
    box_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![egui::Event::PointerMoved(end)],
        ctrl_alt,
    );
    let escape = egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: ctrl_alt,
    };
    box_frame(&ctx, &mut viewport, &world, vec![escape], ctrl_alt);
    assert!(viewport.box_drag.is_none());
    let (taken, boxed) = box_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![with(Primary, end, false, ctrl_alt)],
        ctrl_alt,
    );
    assert!(!taken && boxed.is_none());

    // Without Ctrl it's Alt's orbit, not a box.
    let (taken, _) = box_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![with(Primary, start, true, egui::Modifiers::ALT)],
        egui::Modifiers::ALT,
    );
    assert!(!taken && viewport.box_drag.is_none());
}

/// Paul (2026-12-25): a box should be easy to find. With the Select tool a
/// plain drag that starts on empty space draws one, Shift adds and Ctrl
/// takes away (as Shift and Ctrl clicks do); one that starts on something
/// is left to drag it, unless Box Select is on. What it would pick lights
/// up while it's dragged.
#[test]
fn a_plain_drag_from_empty_space_with_the_select_tool_draws_a_box() {
    use egui::PointerButton::Primary;
    let (world, part, middle) = part_in_the_middle();
    let start = middle - egui::vec2(60.0, 60.0);
    let end = middle + egui::vec2(60.0, 60.0);
    // `on_empty`: the drag starts on empty space.
    let drag = |ctx: &egui::Context, viewport: &mut Viewport, mods, on_empty: bool| {
        let frame = |viewport: &mut Viewport, events| {
            box_frame_with(ctx, viewport, &world, events, mods, Some(on_empty))
        };
        frame(viewport, vec![egui::Event::PointerMoved(start)]);
        frame(viewport, vec![with(Primary, start, true, mods)]);
        let mut lit = Vec::new();
        for step in [0.3, 0.7, 1.0] {
            let at = start + (end - start) * step;
            frame(viewport, vec![egui::Event::PointerMoved(at)]);
            if let Some(preview) = &viewport.box_preview {
                lit = preview.picked.iter().map(|(id, _)| *id).collect();
            }
        }
        let (_, boxed) = frame(viewport, vec![with(Primary, end, false, mods)]);
        (boxed, lit)
    };
    let ctx = egui::Context::default();
    let mut viewport = Viewport::new();
    let none = egui::Modifiers::NONE;

    let (boxed, lit) = drag(&ctx, &mut viewport, none, true);
    assert_eq!(lit, vec![part], "lit up before it's let go");
    assert_eq!(
        boxed,
        Some(BoxSelected {
            ids: vec![part],
            plants: Vec::new(),
            grass: Vec::new(),
            pieces: Vec::new(),
            mode: BoxMode::Replace,
        })
    );
    let (boxed, _) = drag(&ctx, &mut viewport, egui::Modifiers::SHIFT, true);
    assert_eq!(boxed.map(|boxed| boxed.mode), Some(BoxMode::Add));
    let (boxed, _) = drag(&ctx, &mut viewport, egui::Modifiers::COMMAND, true);
    assert_eq!(boxed.map(|boxed| boxed.mode), Some(BoxMode::Remove));

    // Starting on something drags it instead...
    let (boxed, _) = drag(&ctx, &mut viewport, none, false);
    assert_eq!(boxed, None);
    // ...unless Box Select is on.
    viewport.box_mode = true;
    let (boxed, _) = drag(&ctx, &mut viewport, none, false);
    assert!(boxed.is_some_and(|boxed| boxed.ids == vec![part]));
    assert!(viewport.box_preview.is_none(), "nothing lit once let go");
}

/// Paul (2026-12-29): the first right-click after a project loaded started
/// a box, which stayed until a left click. egui still thought the left
/// button was down: its let-go was lost while another window (the folder
/// picker, or the loading) had the focus, and a right-drag that starts
/// while the left button "is down" is a drag by the left button to egui.
/// Only a left press the view saw starts a box, a right or middle press
/// ends one, and so do losing the focus and Escape.
#[test]
fn a_right_drag_never_draws_a_box_even_when_the_left_button_seems_stuck_down() {
    use egui::PointerButton::{Primary, Secondary};
    let (world, _, middle) = part_in_the_middle();
    let start = middle - egui::vec2(200.0, 200.0);
    let moved = |dx: f32| egui::Event::PointerMoved(start + egui::vec2(dx, dx));
    let none = egui::Modifiers::NONE;
    for box_mode in [false, true] {
        let ctx = egui::Context::default();
        let mut viewport = Viewport::new();
        viewport.box_mode = box_mode;
        let frames = [
            (vec![moved(0.0)], true),
            // The left press that opened the project; its let-go is lost.
            (vec![button(Primary, start, true)], true),
            (vec![egui::Event::WindowFocused(false)], false),
            (vec![egui::Event::WindowFocused(true)], true),
            // The first right-drag after it.
            (vec![button(Secondary, start, true)], true),
            (vec![moved(20.0)], true),
            (vec![moved(60.0)], true),
            (vec![moved(120.0)], true),
            (
                vec![button(Secondary, start + egui::vec2(120.0, 120.0), false)],
                true,
            ),
            (vec![moved(140.0)], true),
        ];
        for (events, focused) in frames {
            let (taken, boxed) = box_frame_focused(
                &ctx,
                &mut viewport,
                &world,
                events,
                none,
                Some(true),
                focused,
            );
            assert!(!taken && boxed.is_none(), "a right-drag drew a box");
            assert!(viewport.box_drag.is_none() && viewport.box_preview.is_none());
        }
        assert!(
            ctx.input(|input| input.pointer.primary_down()),
            "egui still thinks the left button is down"
        );
    }
}

/// A box under way ends, selecting nothing, when the right or middle
/// button goes down, the window loses the focus, or Escape is pressed.
#[test]
fn a_box_ends_on_escape_another_button_or_losing_the_focus() {
    use egui::PointerButton::{Middle, Primary, Secondary};
    let (world, _, middle) = part_in_the_middle();
    let start = middle - egui::vec2(60.0, 60.0);
    let none = egui::Modifiers::NONE;
    let ends: [(Vec<egui::Event>, bool); 4] = [
        (vec![key(egui::Key::Escape)], true),
        (vec![button(Secondary, middle, true)], true),
        (vec![button(Middle, middle, true)], true),
        (vec![egui::Event::WindowFocused(false)], false),
    ];
    for (end, focused) in ends {
        let ctx = egui::Context::default();
        let mut viewport = Viewport::new();
        let frame = |viewport: &mut Viewport, events, focused| {
            box_frame_focused(&ctx, viewport, &world, events, none, Some(true), focused)
        };
        frame(&mut viewport, vec![egui::Event::PointerMoved(start)], true);
        frame(&mut viewport, vec![button(Primary, start, true)], true);
        for step in [20.0, 60.0, 120.0] {
            let at = start + egui::vec2(step, step);
            frame(&mut viewport, vec![egui::Event::PointerMoved(at)], true);
        }
        assert!(
            viewport.box_drag.is_some(),
            "a plain drag from empty space boxes"
        );
        let (_, boxed) = frame(&mut viewport, end.clone(), focused);
        assert!(boxed.is_none(), "{end:?} selected something");
        assert!(viewport.box_drag.is_none(), "{end:?} left the box");
        assert!(viewport.box_preview.is_none());
        // Letting go afterwards selects nothing either.
        let let_go = start + egui::vec2(120.0, 120.0);
        let (_, boxed) = frame(&mut viewport, vec![button(Primary, let_go, false)], true);
        assert!(boxed.is_none());
    }
}

fn key(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[test]
fn a_character_put_out_of_sight_brings_the_camera_round_without_turning_it() {
    let mut viewport = Viewport::new();
    viewport.look_at(Vec3::new(0.0, 12.0, 24.0), Vec3::ZERO);
    let forward = viewport.fly_camera().forward();
    // Beside the focus: it shows, and the camera stays put.
    let before = viewport.fly_camera().position;
    viewport.keep_in_view(Vec3::new(1.0, 0.0, 0.0), 5.2);
    assert_eq!(viewport.fly_camera().position, before);
    // Far off to the side: the camera slides so it's in the middle.
    let away = Vec3::new(40.0, 0.0, 0.0);
    assert!(!viewport.shows(away, 5.2));
    viewport.keep_in_view(away, 5.2);
    assert!(viewport.shows(away, 5.2));
    assert!((viewport.fly_camera().forward() - forward).length() < 1e-5);
    assert!(
        (viewport.focus().x - 40.0).abs() < 1e-3,
        "{}",
        viewport.focus()
    );
}

/// One frame of the grass menu with `clicked` as the frame's click, and the
/// texts drawn with where.
fn grass_menu_frame(
    ctx: &egui::Context,
    viewport: &mut Viewport,
    world: &World,
    events: Vec<egui::Event>,
    clicked: Option<&Clicked>,
) -> (Option<GrassPick>, bool, Vec<(String, egui::Rect)>) {
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let input = egui::RawInput {
        screen_rect: Some(rect),
        events,
        focused: true,
        ..Default::default()
    };
    let mut picked = (None, false);
    let output = crate::theme::run(ctx, input, |ui| {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let response = ui.allocate_rect(rect, egui::Sense::click_and_drag());
                let screen = viewport.editing_screen(rect);
                picked = viewport.grass_menu(
                    &response,
                    &screen,
                    world,
                    &axcenity_assets::Assets::default(),
                    clicked,
                );
            });
    });
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some((
                text.galley.text().to_owned(),
                text.galley.rect.translate(text.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    (picked.0, picked.1, texts)
}

/// The plant walk (2026-12-29): a forest's grass is a grass layer, which
/// can't be picked blade by blade. A plain click on it says so in the
/// bottom bar and opens nothing, so the next click lands where it's aimed;
/// a right click opens Thin grass here and Remove grass here, which a
/// drag or the camera moving closes. A Shift click, or a terrain without
/// grass, says nothing.
#[test]
fn a_click_on_a_grass_layer_says_how_to_thin_it_and_a_right_click_offers_it() {
    use egui::PointerButton::{Primary, Secondary};
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    world
        .set_property(
            terrain,
            "Size",
            axcenity_core::Value::Vector3(axcenity_core::Vector3::new(256.0, 20.0, 256.0)),
        )
        .unwrap();
    world.set_terrain(
        terrain,
        std::sync::Arc::new(axcenity_core::TerrainData::flat(33, 33, 0.5).unwrap()),
    );
    let bare = world.create(ClassName::Terrain).unwrap();
    world.set_parent(bare, Some(world.workspace())).unwrap();
    // Out of the camera's way.
    world
        .set_property(
            bare,
            "Position",
            axcenity_core::Value::Vector3(axcenity_core::Vector3::new(5000.0, 0.0, 0.0)),
        )
        .unwrap();
    let grass = world.create(ClassName::GrassLayer).unwrap();
    world.set_parent(grass, Some(terrain)).unwrap();
    let at = egui::pos2(640.0, 360.0);
    let point = Vec3::new(3.0, 0.0, 4.0);
    let click = |part, modifiers| Clicked {
        part: Some(part),
        plant: None,
        scattered: None,
        modifiers,
        keep_group: false,
        at: Some(point),
    };
    let press = |which, pos| {
        vec![
            egui::Event::PointerMoved(pos),
            button(which, pos, true),
            button(which, pos, false),
        ]
    };
    let says = |texts: &[(String, egui::Rect)], text: &str| {
        texts.iter().find(|(t, _)| t == text).map(|(_, rect)| *rect)
    };
    let shift = egui::Modifiers::SHIFT;
    for (part, modifiers, hint) in [
        (bare, egui::Modifiers::NONE, false),
        (terrain, shift, false),
        (terrain, egui::Modifiers::NONE, true),
    ] {
        let ctx = crate::theme::test_context();
        let mut viewport = Viewport::new();
        let clicked = click(part, modifiers);
        let (picked, on_grass, _) = grass_menu_frame(
            &ctx,
            &mut viewport,
            &world,
            press(Primary, at),
            Some(&clicked),
        );
        assert_eq!((picked, on_grass), (None, hint));
        for _ in 0..2 {
            let (_, _, texts) = grass_menu_frame(&ctx, &mut viewport, &world, Vec::new(), None);
            assert!(
                says(&texts, "Thin grass here").is_none(),
                "a left click opens no menu"
            );
        }
    }
    // A right click opens it; its first frame only measures it.
    let open = |ctx: &egui::Context, viewport: &mut Viewport| {
        // The view is only under the pointer from its second frame.
        grass_menu_frame(
            ctx,
            viewport,
            &world,
            vec![egui::Event::PointerMoved(at)],
            None,
        );
        grass_menu_frame(
            ctx,
            viewport,
            &world,
            vec![button(Secondary, at, true)],
            None,
        );
        grass_menu_frame(
            ctx,
            viewport,
            &world,
            vec![button(Secondary, at, false)],
            None,
        );
        let mut texts = Vec::new();
        for _ in 0..2 {
            texts = grass_menu_frame(ctx, viewport, &world, Vec::new(), None).2;
        }
        texts
    };
    let ctx = crate::theme::test_context();
    let mut viewport = Viewport::new();
    let texts = open(&ctx, &mut viewport);
    let thin = says(&texts, "Thin grass here").expect("the menu is open");
    assert!(says(&texts, "Remove grass here").is_some());
    let (picked, _, _) = grass_menu_frame(
        &ctx,
        &mut viewport,
        &world,
        press(Primary, thin.center()),
        None,
    );
    let picked = picked.expect("Thin grass here picked");
    assert_eq!((picked.terrain, picked.remove), (terrain, false));
    // The camera moving closes it.
    let ctx = crate::theme::test_context();
    let mut viewport = Viewport::new();
    assert!(says(&open(&ctx, &mut viewport), "Thin grass here").is_some());
    // It stays open while nothing happens.
    for _ in 0..3 {
        let (_, _, texts) = grass_menu_frame(&ctx, &mut viewport, &world, Vec::new(), None);
        assert!(
            says(&texts, "Thin grass here").is_some(),
            "closed by itself"
        );
    }
    viewport.look_at(Vec3::new(40.0, 30.0, 40.0), Vec3::ZERO);
    for _ in 0..2 {
        let (_, _, texts) = grass_menu_frame(&ctx, &mut viewport, &world, Vec::new(), None);
        assert!(
            says(&texts, "Thin grass here").is_none(),
            "closed by the camera"
        );
    }
    // So does a drag in the view.
    let ctx = crate::theme::test_context();
    let mut viewport = Viewport::new();
    assert!(says(&open(&ctx, &mut viewport), "Thin grass here").is_some());
    let from = egui::pos2(200.0, 600.0);
    grass_menu_frame(
        &ctx,
        &mut viewport,
        &world,
        vec![egui::Event::PointerMoved(from), button(Primary, from, true)],
        None,
    );
    for k in 1..4 {
        let to = from + egui::vec2(30.0 * k as f32, 0.0);
        grass_menu_frame(
            &ctx,
            &mut viewport,
            &world,
            vec![egui::Event::PointerMoved(to)],
            None,
        );
    }
    let (_, _, texts) = grass_menu_frame(&ctx, &mut viewport, &world, Vec::new(), None);
    assert!(
        says(&texts, "Thin grass here").is_none(),
        "closed by a drag"
    );
}

/// The forest walk (2026-12-29): a box round four trees in a Deciduous
/// Forest took 68 plants, the moss, ferns and leaf litter under them
/// too, and a SpawnPoint sunk in the ground. A box takes the tallest kind
/// of plant it reaches, and leaves what's buried in the ground.
#[test]
fn a_box_round_trees_takes_the_trees_not_the_floor_or_what_is_buried() {
    use axcenity_core::{FoliageInstance, FoliagePlant, FoliageSource, TerrainData};
    let mut world = World::new();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    world
        .set_property(
            terrain,
            "Size",
            axcenity_core::Value::Vector3(axcenity_core::Vector3::new(64.0, 20.0, 64.0)),
        )
        .unwrap();
    world.set_terrain(
        terrain,
        std::sync::Arc::new(TerrainData::flat(33, 33, 0.5).unwrap()),
    );
    let plant = |plant, x, scale| FoliageInstance {
        source: FoliageSource::Plant(plant),
        x,
        z: 16.0,
        yaw: 0.0,
        scale,
        collide: true,
        shadow: true,
        lean: 0.0,
        sink: 0.0,
    };
    let planted = [
        plant(FoliagePlant::Tree, 10.0, 1.0),
        plant(FoliagePlant::Bush, 12.0, 1.0),
        plant(FoliagePlant::Grass, 14.0, 1.0),
        // A young tree, a third the size of the first: still a tree.
        plant(FoliagePlant::Tree, 8.0, 0.35),
    ];
    world
        .terrain_mut(terrain)
        .unwrap()
        .foliage_mut()
        .extend(planted.iter().cloned());
    let refs: Vec<axcenity_scene::PlantRef> = planted
        .into_iter()
        .map(|instance| axcenity_scene::PlantRef {
            terrain,
            painted: true,
            instance,
        })
        .collect();
    let assets = axcenity_assets::Assets::default();
    let names = |kept: Vec<axcenity_scene::PlantRef>| -> Vec<FoliageSource> {
        kept.into_iter().map(|p| p.instance.source).collect()
    };
    let source = |plant| FoliageSource::Plant(plant);
    assert_eq!(
        names(box_select::tallest_kind(&world, &assets, refs.clone())),
        vec![source(FoliagePlant::Tree), source(FoliagePlant::Tree)]
    );
    // A bush and a grass clump are near enough in height to go together.
    assert!(
        names(box_select::tallest_kind(
            &world,
            &assets,
            refs[1..3].to_vec()
        ))
        .contains(&source(FoliagePlant::Bush))
    );
    assert_eq!(
        names(box_select::tallest_kind(
            &world,
            &assets,
            refs[2..3].to_vec()
        )),
        vec![source(FoliagePlant::Grass)]
    );
    // A part sunk wholly under the ground isn't boxed; one standing on
    // it is.
    let ground = axcenity_scene::terrain_hit(&world, Vec3::new(0.0, 100.0, 0.0), Vec3::NEG_Y, &[])
        .map(|(_, d, _)| 100.0 - d)
        .unwrap();
    let part_at = |world: &mut World, y: f32| {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
        world
            .set_property(
                part,
                "Position",
                axcenity_core::Value::Vector3(axcenity_core::Vector3::new(0.0, y, 0.0)),
            )
            .unwrap();
        part
    };
    let sunk = part_at(&mut world, ground - 2.0);
    let standing = part_at(&mut world, ground + 1.0);
    let mut viewport = Viewport::new();
    viewport.look_at(Vec3::new(0.0, 30.0, 20.0), Vec3::new(0.0, ground, 0.0));
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));
    let screen = viewport.editing_screen(rect);
    let (picked, _) = viewport.boxed_all(
        &world,
        &screen,
        rect.shrink(100.0),
        OverlayToggles::default(),
    );
    let ids: Vec<InstanceId> = picked.into_iter().map(|(id, _)| id).collect();
    assert!(ids.contains(&standing) && !ids.contains(&sunk), "{ids:?}");
}
