//! `workspace.CurrentCamera` (unified Phase 31): camera types, the field
//! of view, following a subject, shakes, screen points, and tweening it.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::cframe::to_vec3;
use glam::Vec3;

const FRAME: f64 = 1.0 / 60.0;

fn start(runtime: &mut ScriptRuntime, world: &mut World, source: &str) {
    let script = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(script, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(world, script, "scripts/camera.client.lua", source);
}

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Error => format!("error: {}", line.text),
            _ => line.text,
        })
        .collect()
}

fn add(world: &mut World, class: ClassName, name: &str, position: Vector3) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(position))
        .unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    id
}

fn near(a: Vector3, b: Vector3) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.z - b.z).abs() < 1e-3
}

const HOST: CameraState = CameraState {
    position: Vector3::new(1.0, 2.0, 3.0),
    orientation: Vector3::new(0.0, 90.0, 0.0),
};

#[test]
fn a_scriptable_camera_ignores_the_host_until_it_is_custom_again() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        print(camera.CameraType, camera.FieldOfView)
        camera.CameraType = Enum.CameraType.Scriptable
        camera.CFrame = CFrame.new(0, 10, 0)
        "#,
    );
    assert_eq!(lines(&mut runtime), ["Enum.CameraType.Custom\t50"]);
    // The host's camera moves on, and the script's stays.
    runtime.set_camera(CameraState::default());
    assert_eq!(
        runtime.take_camera_move(),
        None,
        "only a Custom camera's moves are taken"
    );
    let game = runtime.step_camera(&world, FRAME);
    let scripted = game.scripted.expect("Scriptable holds the view");
    assert_eq!(scripted.position, Vector3::new(0.0, 10.0, 0.0));
    assert_eq!(game.view(HOST).position, Vector3::new(0.0, 10.0, 0.0));
    assert!(runtime.camera_scripted());

    // Back to Custom: scripts see the host's camera at once.
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Custom
        print(camera.Position)
        "#,
    );
    assert_eq!(lines(&mut runtime), ["1, 2, 3"]);
    assert_eq!(runtime.step_camera(&world, FRAME).scripted, None);
    assert!(!runtime.camera_scripted());
}

#[test]
fn a_fixed_camera_stays_and_cutting_to_a_viewpoint_copies_its_cframe() {
    let mut world = World::new();
    let overlook = add(
        &mut world,
        ClassName::Camera,
        "Overlook",
        Vector3::new(0.0, 30.0, 10.0),
    );
    world
        .set_property(
            overlook,
            "Orientation",
            Value::Vector3(Vector3::new(-50.0, 0.0, 0.0)),
        )
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Fixed
        camera.CFrame = world.Overlook.CFrame
        print(camera.Orientation, world.Overlook.FieldOfView)
        "#,
    );
    assert_eq!(lines(&mut runtime), ["-50, 0, 0\t50"]);
    for _ in 0..3 {
        runtime.set_camera(HOST);
        let game = runtime.step_camera(&world, FRAME);
        assert_eq!(
            game.scripted,
            Some(CameraState {
                position: Vector3::new(0.0, 30.0, 10.0),
                orientation: Vector3::new(-50.0, 0.0, 0.0),
            })
        );
    }
}

#[test]
fn track_follows_a_subject_without_turning_and_follow_turns_with_it() {
    let mut world = World::new();
    let target = add(
        &mut world,
        ClassName::Part,
        "Target",
        Vector3::new(0.0, 0.0, 0.0),
    );
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraSubject = world.Target
        camera.CameraType = Enum.CameraType.Track
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 10), Vector3.new(0, 0, 0))
        "#,
    );
    let start_view = runtime.step_camera(&world, FRAME).scripted.unwrap();
    world
        .set_property(
            target,
            "Position",
            Value::Vector3(Vector3::new(4.0, 0.0, -2.0)),
        )
        .unwrap();
    let tracked = runtime.step_camera(&world, FRAME).scripted.unwrap();
    assert!(
        near(tracked.position, Vector3::new(4.0, 5.0, 8.0)),
        "{tracked:?}"
    );
    assert!(near(tracked.orientation, start_view.orientation));

    // Follow: a quarter turn of the subject swings the camera round it.
    world
        .set_property(
            target,
            "Position",
            Value::Vector3(Vector3::new(0.0, 0.0, 0.0)),
        )
        .unwrap();
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Follow
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 5, 10), Vector3.new(0, 0, 0))
        print(camera.Focus.Position)
        "#,
    );
    assert_eq!(lines(&mut runtime), ["0, 0, 0"]);
    runtime.step_camera(&world, FRAME);
    world
        .set_property(
            target,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    let followed = runtime.step_camera(&world, FRAME).scripted.unwrap();
    // Behind it (+Z) turns to its new behind (+X).
    assert!(
        near(followed.position, Vector3::new(10.0, 5.0, 0.0)),
        "{followed:?}"
    );
    assert!((followed.orientation.y - (start_view.orientation.y + 90.0)).abs() < 1e-2);
}

#[test]
fn field_of_view_and_cframe_tween_and_the_field_of_view_is_drawn() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(CameraState::default());
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.CFrame = CFrame.new(0, 0, 0)
        local tween = game:GetService("TweenService"):Create(camera, TweenInfo.new(1, Enum.EasingStyle.Linear), {
            FieldOfView = 70,
            CFrame = CFrame.new(10, 0, 0),
        })
        print(tween.Instance == nil, typeof(tween.Instance))
        tween:Play()
        camera.FieldOfView = 500
        print(camera.FieldOfView)
        camera.FieldOfView = 50
        print(pcall(function()
            game:GetService("TweenService"):Create(camera, TweenInfo.new(), {LookVector = Vector3.new()})
        end))
        "#,
    );
    let output = lines(&mut runtime);
    assert_eq!(output[..2], ["false\tCamera", "120"]);
    assert!(
        output[2].contains("LookVector can't be tweened on the Camera"),
        "{}",
        output[2]
    );
    for _ in 0..30 {
        runtime.step(&mut world, FRAME);
    }
    let game = runtime.step_camera(&world, FRAME);
    assert!((game.field_of_view - 60.0).abs() < 1e-3, "{game:?}");
    assert!(near(
        game.scripted.unwrap().position,
        Vector3::new(5.0, 0.0, 0.0)
    ));
    assert!((game.view(HOST).render_camera().fov_y_degrees - 60.0).abs() < 1e-3);
}

#[test]
fn a_shake_moves_any_camera_type_and_fades_out_by_its_end() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        "world.CurrentCamera:Shake(2, 0.5)",
    );
    let first = runtime.step_camera(&world, FRAME);
    assert_eq!(first.scripted, None, "a Custom camera stays the host's");
    let shaken = first.view(HOST);
    assert_ne!(shaken.position, HOST.position);
    assert!((shaken.position.x - HOST.position.x).abs() < 0.5 * 2.0);
    let mut last = first;
    for _ in 0..30 {
        last = runtime.step_camera(&world, FRAME);
    }
    assert_eq!(last.view(HOST).position, HOST.position);
    assert_eq!(last.view(HOST).orientation, HOST.orientation);
}

#[test]
fn screen_points_and_rays_meet_in_the_middle_and_points_behind_are_off_screen() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_viewport_size(800.0, 600.0);
    runtime.set_camera(CameraState {
        position: Vector3::new(0.0, 5.0, 10.0),
        orientation: Vector3::default(),
    });
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        print(camera.ViewportSize)
        local ray = camera:ScreenPointToRay(400, 300)
        print(typeof(ray), ray.Origin, ray.Direction)
        local at, visible = camera:WorldToScreenPoint(Vector3.new(0, 5, 0))
        print(at, visible)
        local _, behind = camera:WorldToScreenPoint(Vector3.new(0, 5, 20))
        local _, aside = camera:WorldToViewportPoint(Vector3.new(100, 5, 0))
        print(behind, aside)
        print(camera:ScreenPointToRay(400, 300, 2).Origin)
        "#,
    );
    assert_eq!(
        lines(&mut runtime),
        [
            "800, 600",
            "Ray\t0, 5, 10\t0, 0, -1",
            "400, 300, 10\ttrue",
            "false\tfalse",
            "0, 5, 8",
        ]
    );
}

#[test]
fn a_rolled_camera_tilts_the_picture_and_its_screen_points_and_rays_with_it() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    runtime.set_viewport_size(800.0, 600.0);
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Scriptable
        camera.Position = Vector3.new(0, 5, 10)
        camera.Orientation = Vector3.new(0, 0, 90)
        -- A quarter turn round the line of sight: what's above the middle
        -- of the view in the world shows to its right.
        local at = camera:WorldToScreenPoint(Vector3.new(0, 6, 0))
        print(math.round(at.X * 10) / 10, at.Y, at.Z)
        local ray = camera:ScreenPointToRay(at.X, at.Y)
        local there = ray.Origin + ray.Direction * (10 / -ray.Direction.Z)
        print(math.round(there.X * 1000) / 1000, math.round(there.Y * 1000) / 1000)
        -- Without a roll, it shows above the middle as before.
        camera.Orientation = Vector3.new(0, 0, 0)
        local level = camera:WorldToScreenPoint(Vector3.new(0, 6, 0))
        print(level.X, math.round(level.Y * 10) / 10)
        camera.Orientation = Vector3.new(0, 0, 90)
        "#,
    );
    // One unit at ten away is 300 / (10 tan 25°) = 64.3 pixels.
    assert_eq!(lines(&mut runtime), ["464.3	300	10", "0	6", "400	235.7"]);

    let game = runtime.step_camera(&world, FRAME);
    let view = game.view(HOST);
    let up = view.up().expect("a rolled camera has its own up");
    assert!(
        (up - glam::Vec3::NEG_X).length() < 1e-4,
        "rolled a quarter turn, up is -X: {up}"
    );
    assert_eq!(view.render_view().up, Some(up));
    // Where it looks is unchanged: the roll is only round that line.
    let camera = view.render_camera();
    assert!((camera.look_at - camera.position - glam::Vec3::NEG_Z).length() < 1e-4);

    // A camera that isn't rolled draws exactly as it always did.
    let level = CameraView {
        orientation: Vector3::new(-20.0, 35.0, 0.0),
        ..view
    };
    assert_eq!(level.up(), None);
    assert_eq!(level.render_view(), axcenity_render_types::View::default());
}

#[test]
fn the_mouse_is_only_on_the_players_side() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    // A LocalScript starting makes the player join.
    start(
        &mut runtime,
        &mut world,
        "print(typeof(game.Players.LocalPlayer:GetMouse()))",
    );
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/mouse.server.lua",
        "local player = game.Players:GetChildren()[1]\nprint(pcall(function() return player:GetMouse() end))",
    );
    let output = lines(&mut runtime);
    assert_eq!(output[0], "Mouse");
    assert!(
        output[1].starts_with("false")
            && output[1].contains("GetMouse only works in a ClientScript"),
        "{output:?}"
    );
}

#[test]
fn current_camera_looks_through_a_placed_camera_as_it_tweens_until_set_back_to_nil() {
    let mut world = World::new();
    let shot = add(
        &mut world,
        ClassName::Camera,
        "Shot",
        Vector3::new(0.0, 10.0, 0.0),
    );
    world
        .set_property(shot, "FieldOfView", Value::Number(30.0))
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    runtime.set_camera(HOST);
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        world.CurrentCamera = world.Shot
        print(camera.Viewpoint, camera.CameraType, camera.Position, camera.FieldOfView)
        game:GetService("TweenService"):Create(world.Shot, TweenInfo.new(1, Enum.EasingStyle.Linear), {
            Position = Vector3.new(10, 10, 0),
            FieldOfView = 70,
        }):Play()
        print(pcall(function() world.CurrentCamera = world end))
        "#,
    );
    let output = lines(&mut runtime);
    assert_eq!(output[0], "Shot\tEnum.CameraType.Scriptable\t0, 10, 0\t30");
    assert!(
        output[1].starts_with("false") && output[1].contains("look through a Camera"),
        "{output:?}"
    );
    // Half way through the tween, the view is half way along with the Camera.
    for _ in 0..30 {
        runtime.step(&mut world, FRAME);
    }
    let game = runtime.step_camera(&world, FRAME);
    let view = game.view(HOST);
    assert!(
        near(view.position, Vector3::new(5.0, 10.0, 0.0)),
        "{view:?}"
    );
    assert!((view.field_of_view - 50.0).abs() < 0.5, "{view:?}");

    // Nil gives the camera back to the host.
    start(
        &mut runtime,
        &mut world,
        r#"
        world.CurrentCamera = nil
        print(world.CurrentCamera.Viewpoint, world.CurrentCamera.CameraType)
        "#,
    );
    assert_eq!(lines(&mut runtime), ["nil\tEnum.CameraType.Custom"]);
    assert_eq!(runtime.step_camera(&world, FRAME).scripted, None);

    // Setting CameraType lets go of the viewpoint too, and a destroyed
    // viewpoint is let go of where it last was.
    start(
        &mut runtime,
        &mut world,
        r#"
        world.CurrentCamera.Viewpoint = world.Shot
        world.CurrentCamera.CameraType = Enum.CameraType.Fixed
        print(world.CurrentCamera.Viewpoint)
        world.CurrentCamera = world.Shot
        world.Shot:Destroy()
        "#,
    );
    assert_eq!(lines(&mut runtime), ["nil"]);
    let game = runtime.step_camera(&world, FRAME);
    assert!(game.scripted.is_some(), "it stays where the Camera was");
    start(
        &mut runtime,
        &mut world,
        "print(world.CurrentCamera.Viewpoint, world.CurrentCamera.CameraType)",
    );
    assert_eq!(lines(&mut runtime), ["nil\tEnum.CameraType.Scriptable"]);
}

#[test]
fn following_a_car_from_its_driver_seat_chases_it_from_behind() {
    // Seen on the showcase's round 5 shoot: Follow on a truck's chassis,
    // switched to from the seated driver's view, watched from inside the
    // truck.
    let mut world = World::new();
    let truck = world.create(ClassName::Model).unwrap();
    world.set_name(truck, "Truck").unwrap();
    world.set_parent(truck, Some(world.workspace())).unwrap();
    let chassis = add(
        &mut world,
        ClassName::Part,
        "Chassis",
        Vector3::new(0.0, 3.0, 0.0),
    );
    world
        .set_property(
            chassis,
            "Size",
            Value::Vector3(Vector3::new(10.0, 2.0, 20.0)),
        )
        .unwrap();
    world.set_parent(chassis, Some(truck)).unwrap();
    // The seat faces -X: the truck drives that way, whatever the chassis.
    let seat = add(
        &mut world,
        ClassName::VehicleSeat,
        "Seat",
        Vector3::new(-2.0, 4.5, 0.0),
    );
    world
        .set_property(
            seat,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    world.set_parent(seat, Some(truck)).unwrap();
    let mut runtime = ScriptRuntime::new();
    // The driver's eyes, in the cab.
    runtime.set_camera(CameraState {
        position: Vector3::new(-2.0, 6.0, 0.0),
        orientation: Vector3::new(0.0, 90.0, 0.0),
    });
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraSubject = world.Truck.Chassis
        camera.CameraType = Enum.CameraType.Follow
        "#,
    );
    let chased = runtime.step_camera(&world, FRAME).scripted.unwrap();
    let at = chased.position;
    let middle = Vec3::new(0.0, 3.0, 0.0);
    let from = to_vec3(at) - middle;
    assert!(from.length() > 15.0, "outside the truck: {at:?}");
    assert!(from.x > 10.0, "behind it (it drives toward -X): {at:?}");
    assert!(from.y > 2.0, "above it: {at:?}");
    let looking = to_vec3(camera::look_vector(chased.orientation));
    assert!(looking.dot(-from.normalize()) > 0.95, "at it: {looking:?}");

    // Then it follows as Follow does: the truck turns, the camera with it.
    world
        .set_property(
            chassis,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    let turned = runtime.step_camera(&world, FRAME).scripted.unwrap();
    assert!(
        to_vec3(turned.position).distance(middle) > 15.0,
        "{turned:?}"
    );

    // A camera already outside its subject keeps its place.
    start(
        &mut runtime,
        &mut world,
        r#"
        local camera = world.CurrentCamera
        camera.CameraType = Enum.CameraType.Track
        camera.CFrame = CFrame.lookAt(Vector3.new(0, 40, 40), Vector3.new(0, 3, 0))
        "#,
    );
    let kept = runtime.step_camera(&world, FRAME).scripted.unwrap();
    assert!(
        near(kept.position, Vector3::new(0.0, 40.0, 40.0)),
        "{kept:?}"
    );
}

#[test]
fn a_rigged_camera_follows_and_looks_at_its_targets_and_scripts_see_it() {
    let mut world = World::new();
    let mut runtime = ScriptRuntime::new();
    let car = add(
        &mut world,
        ClassName::Part,
        "Car",
        Vector3::new(0.0, 1.0, 0.0),
    );
    let camera = add(
        &mut world,
        ClassName::Camera,
        "Chase",
        Vector3::new(0.0, 0.0, 0.0),
    );
    for (name, value) in [
        ("FollowTarget", Value::Instance(Some(car))),
        ("FollowOffset", Value::Vector3(Vector3::new(0.0, 5.0, 20.0))),
        ("FollowDamping", Value::Number(0.0)),
        ("LookAtTarget", Value::Instance(Some(car))),
    ] {
        world.set_property(camera, name, value).unwrap();
    }
    start(
        &mut runtime,
        &mut world,
        "workspace.CurrentCamera = workspace.Chase",
    );
    runtime.step(&mut world, FRAME);
    world
        .set_property(
            car,
            "Position",
            Value::Vector3(Vector3::new(40.0, 1.0, 0.0)),
        )
        .unwrap();
    runtime.step(&mut world, FRAME);
    let vector = |name| {
        world
            .get(camera)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap()
    };
    assert_eq!(vector("Position"), Vector3::new(40.0, 6.0, 20.0));
    // Looking down at the car, along -Z.
    let turned = vector("Orientation");
    assert!(turned.x < 0.0 && turned.y.abs() < 1e-3, "{turned:?}");
    let view = runtime.step_camera(&world, FRAME);
    assert_eq!(view.through, Some(camera));
    assert_eq!(
        view.view(CameraState::default()).position,
        Vector3::new(40.0, 6.0, 20.0)
    );
}
