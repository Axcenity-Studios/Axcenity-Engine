//! PathService (engineering audit EA05-09): scripts' paths on the game's
//! navigation mesh, on both sides, and `Blocked` after a rebuild.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_nav::{NavMesh, NavSettings};
use axcenity_script::{OutputKind, ScriptRuntime};

use crate::script_runtime;

const FRAME: f64 = 1.0 / 60.0;

fn part(world: &mut World, position: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(position))
        .unwrap();
    world
        .set_property(id, "Size", Value::Vector3(size))
        .unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    id
}

fn at(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

/// A 60×60 floor with its top at Y = 0, a wall 2 thick and 8 tall across
/// X = 0 from Z = -30 to Z = 10 (so going from -X to +X means going round
/// its end at +Z), and a platform 20 up that no route reaches.
fn floor_wall_and_ledge() -> World {
    let mut world = World::new();
    part(&mut world, at(0.0, -0.5, 0.0), at(60.0, 1.0, 60.0));
    part(&mut world, at(0.0, 4.0, -10.0), at(2.0, 8.0, 40.0));
    part(&mut world, at(100.0, 19.5, 0.0), at(10.0, 1.0, 10.0));
    world
}

/// The output's prints, and errors marked `error: `.
fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("error: {}", line.text),
        })
        .collect()
}

/// Starts `source` as a Script and as a LocalScript.
fn start_both(runtime: &mut ScriptRuntime, world: &mut World, source: &str) {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, "scripts/path.server.lua", source);
    let local = world.create(ClassName::LocalScript).unwrap();
    world
        .set_parent(local, Some(world.starter_player_scripts()))
        .unwrap();
    runtime.start_script(world, local, "scripts/path.client.lua", source);
}

fn close(a: Vector3, b: Vector3) -> bool {
    (a.x - b.x).abs() < 0.01 && (a.y - b.y).abs() < 0.01 && (a.z - b.z).abs() < 0.01
}

fn parse(line: &str) -> Vec<Vector3> {
    line.split(';')
        .filter(|point| !point.is_empty())
        .map(|point| {
            let n: Vec<f32> = point.split(' ').map(|n| n.parse().unwrap()).collect();
            at(n[0], n[1], n[2])
        })
        .collect()
}

const ROUND_THE_WALL: &str = r#"
local PathService = game:GetService("PathService")
local path = PathService:CreatePath()
print(path.Status, typeof(path), typeof(PathService))
print(path:Compute(Vector3.new(-10, 0, -20), Vector3.new(10, 0, -20)), path.Reason)
local out = {}
for _, point in path:GetWaypoints() do
    table.insert(out, string.format("%.3f %.3f %.3f", point.X, point.Y, point.Z))
end
print(table.concat(out, ";"))
"#;

#[test]
fn a_path_round_a_wall_starts_and_ends_at_the_points_and_each_stretch_is_walkable() {
    let mut world = floor_wall_and_ledge();
    let mut runtime = script_runtime();
    start_both(&mut runtime, &mut world, ROUND_THE_WALL);
    let printed = lines(&mut runtime);
    assert_eq!(printed.len(), 6, "{printed:?}");
    let mesh = NavMesh::build(&world, &Assets::default(), NavSettings::default());
    // The server's lines, then the client's: the same on both sides.
    for side in [&printed[..3], &printed[3..]] {
        assert_eq!(side[0], "NotComputed Path PathService");
        assert_eq!(side[1], "Success nil");
        let waypoints = parse(&side[2]);
        assert!(waypoints.len() >= 3, "goes round the wall: {waypoints:?}");
        let first = waypoints[0];
        let last = *waypoints.last().unwrap();
        assert!(close(first, at(-10.0, 0.0, -20.0)), "{first:?}");
        assert!(close(last, at(10.0, 0.0, -20.0)), "{last:?}");
        for pair in waypoints.windows(2) {
            assert!(
                mesh.walkable_line(pair[0], pair[1]),
                "{:?} to {:?}",
                pair[0],
                pair[1]
            );
        }
    }
    assert_eq!(printed[2], printed[5]);
}

#[test]
fn an_unreachable_target_is_no_path_and_says_why() {
    let mut world = floor_wall_and_ledge();
    let mut runtime = script_runtime();
    start_both(
        &mut runtime,
        &mut world,
        r#"
local PathService = game:GetService("PathService")
local path = PathService:CreatePath()
print(path:Compute(Vector3.new(-10, 0, 0), Vector3.new(100, 20, 0)), path.Reason, #path:GetWaypoints())
print(path:Compute(Vector3.new(-10, 0, 0), Vector3.new(500, 0, 0)), path.Reason)
print(path:Compute(Vector3.new(500, 0, 0), Vector3.new(-10, 0, 0)), path.Reason)
print(PathService:IsReachable(Vector3.new(-10, 0, 0), Vector3.new(100, 20, 0)),
    PathService:IsReachable(Vector3.new(-10, 0, 0), Vector3.new(10, 0, -20)))
print(pcall(function() path:Compute(5, Vector3.new()) end))
"#,
    );
    let printed = lines(&mut runtime);
    assert_eq!(printed.len(), 10, "{printed:?}");
    for side in [&printed[..5], &printed[5..]] {
        assert_eq!(side[0], "NoPath NotConnected 0");
        assert_eq!(side[1], "NoPath DestinationOffMesh");
        assert_eq!(side[2], "NoPath StartOffMesh");
        assert_eq!(side[3], "false true");
        assert!(
            side[4].ends_with("path:Compute needs a Vector3, not a number"),
            "{side:?}"
        );
    }
}

#[test]
fn a_door_slid_across_a_kept_path_fires_blocked_within_0_6_seconds_and_unblocked_after() {
    let mut world = World::new();
    part(&mut world, at(0.0, -0.5, 0.0), at(60.0, 1.0, 60.0));
    // Out of the way to start with.
    let door = part(&mut world, at(0.0, 4.0, 25.0), at(2.0, 8.0, 8.0));
    let mut runtime = script_runtime();
    start_both(
        &mut runtime,
        &mut world,
        r#"
local path = game:GetService("PathService"):CreatePath()
print(path:Compute(Vector3.new(-20, 0, 0), Vector3.new(20, 0, 0)), #path:GetWaypoints())
path.Blocked:Connect(function(index) print("blocked", index) end)
path.Unblocked:Connect(function() print("unblocked") end)
-- A path nothing keeps isn't checked, and its handlers go with it.
game:GetService("PathService"):CreatePath():Compute(Vector3.new(-20, 0, 0), Vector3.new(20, 0, 0))
_G_path = path
"#,
    );
    assert_eq!(lines(&mut runtime), ["Success 2", "Success 2"]);
    // Long enough that the mesh is looked at every frame.
    for _ in 0..60 {
        runtime.step(&mut world, FRAME);
    }
    assert!(lines(&mut runtime).is_empty());

    world
        .set_property(door, "Position", Value::Vector3(at(0.0, 4.0, 0.0)))
        .unwrap();
    let mut frames = 0;
    let mut printed = Vec::new();
    while printed.is_empty() && frames < 120 {
        runtime.step(&mut world, FRAME);
        frames += 1;
        printed = lines(&mut runtime);
    }
    assert_eq!(printed, ["blocked 2", "blocked 2"]);
    assert!(frames <= 36, "blocked after {frames} frames");

    // Still blocked: no second Blocked for the same cut.
    for _ in 0..60 {
        runtime.step(&mut world, FRAME);
    }
    world
        .set_property(door, "Position", Value::Vector3(at(0.0, 4.0, 25.0)))
        .unwrap();
    for _ in 0..60 {
        runtime.step(&mut world, FRAME);
    }
    assert_eq!(lines(&mut runtime), ["unblocked", "unblocked"]);
}

#[test]
fn a_destroyed_path_is_not_checked_and_forgets_its_handlers() {
    let mut world = World::new();
    part(&mut world, at(0.0, -0.5, 0.0), at(60.0, 1.0, 60.0));
    let door = part(&mut world, at(0.0, 4.0, 25.0), at(2.0, 8.0, 8.0));
    let mut runtime = script_runtime();
    start_both(
        &mut runtime,
        &mut world,
        r#"
local path = game:GetService("PathService"):CreatePath()
path:Compute(Vector3.new(-20, 0, 0), Vector3.new(20, 0, 0))
path.Blocked:Connect(function() print("blocked") end)
path:Destroy()
print(path.Status, #path:GetWaypoints())
_G_path = path
"#,
    );
    assert_eq!(lines(&mut runtime), ["NotComputed 0", "NotComputed 0"]);
    world
        .set_property(door, "Position", Value::Vector3(at(0.0, 4.0, 0.0)))
        .unwrap();
    for _ in 0..90 {
        runtime.step(&mut world, FRAME);
    }
    assert!(lines(&mut runtime).is_empty());
}
