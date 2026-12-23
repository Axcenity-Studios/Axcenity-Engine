//! Mechanisms: doors, drawers and hatches the server opens and closes,
//! their prompts, locks, keys, power and events.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::{GameSystem, OutputKind, ScriptRuntime};

use crate::mechanism::{MechanismSystem, PROMPT_NAME, TOGGLE_REQUEST};
use crate::script_runtime;

const FRAME: f64 = 1.0 / 60.0;

/// Starts `source` as a Script (or a LocalScript) and gives its output.
fn run(
    runtime: &mut ScriptRuntime,
    world: &mut World,
    class: ClassName,
    source: &str,
) -> Vec<String> {
    let script = world.create(class).unwrap();
    let parent = if class == ClassName::Script {
        world.server_script_service()
    } else {
        world.starter_player_scripts()
    };
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/mechanism.lua", source);
    runtime.fire_changes(world);
    output(runtime)
}

fn output(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            _ => format!("error: {}", line.text),
        })
        .collect()
}

fn steps(runtime: &mut ScriptRuntime, world: &mut World, frames: usize) {
    for _ in 0..frames {
        runtime.step(world, FRAME);
    }
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// An anchored part `size` big at `position`, named `name`, in `parent`.
fn part(
    world: &mut World,
    name: &str,
    parent: InstanceId,
    position: Vector3,
    size: Vector3,
) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world.set_name(part, name).unwrap();
    set(world, part, "Position", Value::Vector3(position));
    set(world, part, "Size", Value::Vector3(size));
    set(world, part, "Anchored", Value::Bool(true));
    world.set_parent(part, Some(parent)).unwrap();
    part
}

/// A Mechanism in `parent`.
fn mechanism(world: &mut World, parent: InstanceId) -> InstanceId {
    let m = world.create(ClassName::Mechanism).unwrap();
    world.set_parent(m, Some(parent)).unwrap();
    m
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_number)
        .unwrap()
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

fn near(a: Vector3, b: Vector3) -> bool {
    (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3 && (a.z - b.z).abs() < 1e-3
}

/// A 4 wide, 7 high door with its hinge Attachment on its left edge, X
/// pointing up, and a Mechanism turning it there.
fn door(world: &mut World) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let door = part(
        world,
        "Door",
        workspace,
        Vector3::new(2.0, 3.5, 0.0),
        Vector3::new(4.0, 7.0, 0.2),
    );
    let hinge = world.create(ClassName::Attachment).unwrap();
    world.set_name(hinge, "Hinge").unwrap();
    set(
        world,
        hinge,
        "Position",
        Value::Vector3(Vector3::new(-2.0, 0.0, 0.0)),
    );
    set(
        world,
        hinge,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 0.0, 90.0)),
    );
    world.set_parent(hinge, Some(door)).unwrap();
    let m = mechanism(world, door);
    set(world, m, "Pivot", Value::Instance(Some(hinge)));
    set(world, m, "OpenTime", Value::Number(0.5));
    (door, m)
}

#[test]
fn a_door_swings_open_around_its_hinge_over_open_time_and_back_to_where_it_was_placed() {
    let mut world = World::new();
    let (door, m) = door(&mut world);
    let placed = vector(&world, door, "Position");
    let mut runtime = script_runtime();
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local m = world.Door.Mechanism
m.Opened:Connect(function() print("opened") end)
m.Closed:Connect(function() print("closed") end)
m.StateChanged:Connect(function(state) print("state", state) end)
print(m.Openness, m:Open())
"#,
    );
    // Opened fires as it starts opening.
    assert_eq!(lines, ["0 true", "opened", "state Open"]);
    steps(&mut runtime, &mut world, 15);
    let half = number(&world, m, "Openness");
    assert!(half > 0.3 && half < 0.7, "about half way at 0.25 s: {half}");
    steps(&mut runtime, &mut world, 20);
    assert_eq!(number(&world, m, "Openness"), 1.0);
    // Turned 90° around its left edge (x = 0): its middle swung from
    // (2, 3.5, 0) to the far side of the hinge line.
    let open = vector(&world, door, "Position");
    assert!(near(open, Vector3::new(0.0, 3.5, -2.0)), "{open:?}");
    assert!(output(&mut runtime).is_empty());

    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        "world.Door.Mechanism:Close()",
    );
    assert_eq!(lines, ["closed", "state Closed"]);
    steps(&mut runtime, &mut world, 40);
    assert_eq!(number(&world, m, "Openness"), 0.0);
    assert!(near(vector(&world, door, "Position"), placed));
    assert!(near(
        vector(&world, door, "Orientation"),
        Vector3::new(0.0, 0.0, 0.0)
    ));
}

#[test]
fn a_locked_door_denies_a_player_until_they_hold_its_key_and_its_prompt_says_so() {
    let mut world = World::new();
    let (door, m) = door(&mut world);
    set(&mut world, m, "IsLocked", Value::Bool(true));
    set(
        &mut world,
        m,
        "KeyItem",
        Value::String("Cellar Key".to_owned()),
    );
    let mut runtime = script_runtime();
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
local m = world.Door.Mechanism
m.Denied:Connect(function(player, why) print("denied", player.Name, why) end)
m.StateChanged:Connect(function(state) print("state", state) end)
"#,
    );
    steps(&mut runtime, &mut world, 1);
    // It made its own prompt in the door, which says it's locked.
    let prompt = world
        .find_first_child(door, PROMPT_NAME)
        .expect("its prompt");
    assert_eq!(
        world.get(m).unwrap().property("Prompt"),
        Some(&Value::Instance(Some(prompt)))
    );
    let text = |world: &World| world.get(prompt).unwrap().property("ActionText").cloned();
    assert_eq!(text(&world), Some(Value::String("Unlock".to_owned())));

    let system = runtime.system::<MechanismSystem>().unwrap().clone();
    let trigger = |runtime: &mut ScriptRuntime, world: &mut World| {
        let input = runtime.prompt_input();
        system.prompt_triggered(runtime, world, prompt, &input);
        steps(runtime, world, 40);
    };
    trigger(&mut runtime, &mut world);
    assert!(!flag(&world, m, "IsOpen"));
    let name = world.get(player).unwrap().name().to_owned();
    assert_eq!(output(&mut runtime), [format!("denied {name} Locked")]);

    // With the key (a Tool of that name) it unlocks and opens.
    let key = world.create(ClassName::Tool).unwrap();
    world.set_name(key, "Cellar Key").unwrap();
    world.set_parent(key, Some(player)).unwrap();
    trigger(&mut runtime, &mut world);
    assert!(!flag(&world, m, "IsLocked"));
    assert!(flag(&world, m, "IsOpen"));
    assert_eq!(number(&world, m, "Openness"), 1.0);
    assert_eq!(text(&world), Some(Value::String("Close".to_owned())));
    assert_eq!(output(&mut runtime), ["state Unlocked", "state Open"]);
    trigger(&mut runtime, &mut world);
    assert!(!flag(&world, m, "IsOpen"));
    assert_eq!(text(&world), Some(Value::String("Open".to_owned())));
}

#[test]
fn a_toggle_from_out_of_reach_or_for_a_non_interactive_one_does_nothing() {
    let mut world = World::new();
    let (_, m) = door(&mut world);
    let mut runtime = script_runtime();
    runtime.step(&mut world, 0.0);
    let player = runtime.local_player().unwrap();
    let workspace = world.workspace();
    let body = part(
        &mut world,
        "Body",
        workspace,
        Vector3::new(60.0, 3.0, 0.0),
        Vector3::new(2.0, 2.0, 1.0),
    );
    let character = world.create(ClassName::Model).unwrap();
    world
        .set_parent(character, Some(world.workspace()))
        .unwrap();
    world.set_parent(body, Some(character)).unwrap();
    set(
        &mut world,
        player,
        "Character",
        Value::Instance(Some(character)),
    );
    steps(&mut runtime, &mut world, 1);
    let system = runtime.system::<MechanismSystem>().unwrap().clone();
    system.requested(TOGGLE_REQUEST, m, player, &[]);
    steps(&mut runtime, &mut world, 2);
    assert!(!flag(&world, m, "IsOpen"), "60 units away");

    // Near, it opens; not Interactive, it doesn't.
    world.set_parent(body, None).unwrap();
    let body = part(
        &mut world,
        "Body",
        character,
        Vector3::new(2.0, 3.0, 4.0),
        Vector3::new(2.0, 2.0, 1.0),
    );
    let _ = body;
    system.requested(TOGGLE_REQUEST, m, player, &[]);
    steps(&mut runtime, &mut world, 2);
    assert!(flag(&world, m, "IsOpen"));
    set(&mut world, m, "Interactive", Value::Bool(false));
    system.requested(TOGGLE_REQUEST, m, player, &[]);
    steps(&mut runtime, &mut world, 2);
    assert!(flag(&world, m, "IsOpen"));
    let prompt = world
        .find_first_child(
            world.find_first_child(world.workspace(), "Door").unwrap(),
            PROMPT_NAME,
        )
        .unwrap();
    assert!(!flag(&world, prompt, "Enabled"), "its prompt hides");
}

#[test]
fn a_drawer_in_a_model_slides_to_its_front_needs_power_and_closes_itself() {
    let mut world = World::new();
    let cabinet = world.create(ClassName::Model).unwrap();
    world.set_name(cabinet, "Drawer").unwrap();
    world.set_parent(cabinet, Some(world.workspace())).unwrap();
    let front = part(
        &mut world,
        "Front",
        cabinet,
        Vector3::new(0.0, 1.0, 0.0),
        Vector3::new(2.0, 1.0, 0.2),
    );
    let tray = part(
        &mut world,
        "Tray",
        cabinet,
        Vector3::new(0.0, 0.6, 1.0),
        Vector3::new(2.0, 0.2, 2.0),
    );
    let m = mechanism(&mut world, cabinet);
    set(
        &mut world,
        m,
        "Motion",
        Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "MechanismMotion".to_owned(),
            item: "Slide".to_owned(),
        }),
    );
    set(&mut world, m, "OpenAmount", Value::Number(1.5));
    set(&mut world, m, "OpenTime", Value::Number(1.0));
    set(&mut world, m, "NeedsPower", Value::Bool(true));
    set(&mut world, m, "IsPowered", Value::Bool(true));
    set(&mut world, m, "AutoCloseDelay", Value::Number(1.0));
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 1);
    set(&mut world, m, "IsOpen", Value::Bool(true));
    steps(&mut runtime, &mut world, 30);
    // The power goes off half way: it stops there, and Open says no.
    set(&mut world, m, "IsPowered", Value::Bool(false));
    let stopped = vector(&world, front, "Position");
    steps(&mut runtime, &mut world, 30);
    assert!(near(vector(&world, front, "Position"), stopped));
    assert!(stopped.z < -0.3 && stopped.z > -1.2, "{stopped:?}");
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        "print(world.Drawer.Mechanism:Open())",
    );
    assert_eq!(lines, ["false"]);
    set(&mut world, m, "IsPowered", Value::Bool(true));
    steps(&mut runtime, &mut world, 40);
    // Both parts slid 1.5 toward the front (-Z) together.
    assert!(near(
        vector(&world, front, "Position"),
        Vector3::new(0.0, 1.0, -1.5)
    ));
    assert!(near(
        vector(&world, tray, "Position"),
        Vector3::new(0.0, 0.6, -0.5)
    ));
    // A second after it got all the way open, it closes itself.
    steps(&mut runtime, &mut world, 70);
    assert!(!flag(&world, m, "IsOpen"));
    steps(&mut runtime, &mut world, 70);
    assert!(near(
        vector(&world, tray, "Position"),
        Vector3::new(0.0, 0.6, 1.0)
    ));
}

#[test]
fn one_placed_open_starts_open_and_scripts_cant_write_openness_or_move_it_from_a_client() {
    let mut world = World::new();
    let (door, m) = door(&mut world);
    // Placed as it looks open (the editor writes Openness): closing turns
    // it back 90° around the hinge.
    set(&mut world, m, "IsOpen", Value::Bool(true));
    set(&mut world, m, "Openness", Value::Number(1.0));
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 1);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(2.0, 3.5, 0.0)
    ));
    set(&mut world, m, "IsOpen", Value::Bool(false));
    steps(&mut runtime, &mut world, 40);
    assert_eq!(number(&world, m, "Openness"), 0.0);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(0.0, 3.5, 2.0)
    ));
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        "print(pcall(function() world.Door.Mechanism.Openness = 0 end))",
    );
    assert!(
        lines[0].starts_with("false") && lines[0].contains("read-only"),
        "{lines:?}"
    );
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        "print(pcall(function() world.Door.Mechanism:Close() end))",
    );
    assert!(
        lines[0].contains("only be called from a Script"),
        "{lines:?}"
    );
}

#[test]
fn one_opened_before_the_first_step_swings_open_from_where_it_was_placed() {
    let mut world = World::new();
    let (door, m) = door(&mut world);
    set(&mut world, m, "IsOpen", Value::Bool(true));
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 2);
    let openness = number(&world, m, "Openness");
    assert!(openness > 0.0 && openness < 0.1, "{openness}");
    steps(&mut runtime, &mut world, 40);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(0.0, 3.5, -2.0)
    ));
}

#[test]
fn a_device_following_a_server_leaves_the_parts_to_the_server() {
    let mut world = World::new();
    let (door, m) = door(&mut world);
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 1);
    let player = runtime.local_player().unwrap();
    let replica = world.clone();
    runtime.become_client(&mut world, replica, player);
    set(&mut world, m, "IsOpen", Value::Bool(true));
    steps(&mut runtime, &mut world, 40);
    assert_eq!(number(&world, m, "Openness"), 0.0);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(2.0, 3.5, 0.0)
    ));
}

#[test]
fn the_editor_places_a_door_open_and_it_starts_that_way_in_play() {
    use crate::mechanism::{PivotPlace, place, set_pivot};
    let mut world = World::new();
    let workspace = world.workspace();
    let door = part(
        &mut world,
        "Door",
        workspace,
        Vector3::new(2.0, 3.5, 0.0),
        Vector3::new(4.0, 7.0, 0.2),
    );
    let m = mechanism(&mut world, door);
    // Hinged on its right edge: it swings toward its front as well.
    let pivot = set_pivot(&mut world, m, PivotPlace::RightEdge).unwrap();
    assert_eq!(
        world.get(m).unwrap().property("Pivot"),
        Some(&Value::Instance(Some(pivot)))
    );
    assert_eq!(world.get(pivot).unwrap().parent(), Some(door));
    place(&mut world, m, 1.0).unwrap();
    assert!(flag(&world, m, "IsOpen"));
    assert_eq!(number(&world, m, "Openness"), 1.0);
    // Turned 90° around the right edge (x 4), toward -Z.
    assert!(
        near(
            vector(&world, door, "Position"),
            Vector3::new(4.0, 3.5, -2.0)
        ),
        "{:?}",
        vector(&world, door, "Position")
    );
    // Moving the pivot puts it back closed first.
    set_pivot(&mut world, m, PivotPlace::LeftEdge).unwrap();
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(2.0, 3.5, 0.0)
    ));
    assert!(!flag(&world, m, "IsOpen"));
    // The left edge swings toward -Z too.
    place(&mut world, m, 1.0).unwrap();
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(0.0, 3.5, -2.0)
    ));

    // In Play it stays open, and closes back to where it was placed closed.
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 2);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(0.0, 3.5, -2.0)
    ));
    set(&mut world, m, "IsOpen", Value::Bool(false));
    steps(&mut runtime, &mut world, 60);
    assert!(near(
        vector(&world, door, "Position"),
        Vector3::new(2.0, 3.5, 0.0)
    ));
}

#[test]
fn slide_pivots_point_their_way_and_switch_the_motion() {
    use crate::mechanism::{PivotPlace, place, set_pivot};
    let mut world = World::new();
    let workspace = world.workspace();
    let drawer = part(
        &mut world,
        "Drawer",
        workspace,
        Vector3::new(0.0, 2.0, 0.0),
        Vector3::new(2.0, 1.0, 2.0),
    );
    let m = mechanism(&mut world, drawer);
    set(&mut world, m, "OpenAmount", Value::Number(1.5));
    for (way, to) in [
        (PivotPlace::Front, Vector3::new(0.0, 2.0, -1.5)),
        (PivotPlace::Back, Vector3::new(0.0, 2.0, 1.5)),
        (PivotPlace::Left, Vector3::new(-1.5, 2.0, 0.0)),
        (PivotPlace::Right, Vector3::new(1.5, 2.0, 0.0)),
        (PivotPlace::Up, Vector3::new(0.0, 3.5, 0.0)),
        (PivotPlace::Down, Vector3::new(0.0, 0.5, 0.0)),
    ] {
        set_pivot(&mut world, m, way).unwrap();
        let motion = world.get(m).unwrap().property("Motion").cloned();
        assert!(
            matches!(motion, Some(Value::EnumItem(ref item)) if item.item == "Slide"),
            "{motion:?}"
        );
        place(&mut world, m, 1.0).unwrap();
        let at = vector(&world, drawer, "Position");
        assert!(near(at, to), "{way:?}: {at:?}");
    }
}

#[test]
fn every_hinge_edge_swings_the_part_toward_its_front() {
    use crate::mechanism::{PivotPlace, place, set_pivot};
    let mut world = World::new();
    let workspace = world.workspace();
    let flap = part(
        &mut world,
        "Flap",
        workspace,
        Vector3::new(2.0, 3.5, 0.0),
        Vector3::new(4.0, 7.0, 0.2),
    );
    let m = mechanism(&mut world, flap);
    for (edge, to) in [
        (PivotPlace::LeftEdge, Vector3::new(0.0, 3.5, -2.0)),
        (PivotPlace::RightEdge, Vector3::new(4.0, 3.5, -2.0)),
        (PivotPlace::TopEdge, Vector3::new(2.0, 7.0, -3.5)),
        (PivotPlace::BottomEdge, Vector3::new(2.0, 0.0, -3.5)),
    ] {
        set_pivot(&mut world, m, edge).unwrap();
        place(&mut world, m, 1.0).unwrap();
        let at = vector(&world, flap, "Position");
        assert!(near(at, to), "{edge:?}: {at:?}");
    }
}

#[test]
fn a_floor_plan_door_shares_a_mechanisms_methods_and_events() {
    let mut world = World::new();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(plan, "House").unwrap();
    world.set_parent(plan, Some(world.workspace())).unwrap();
    let door = world.create(ClassName::PlanOpening).unwrap();
    world.set_name(door, "FrontDoor").unwrap();
    world.set_parent(door, Some(plan)).unwrap();
    let mut runtime = script_runtime();
    steps(&mut runtime, &mut world, 1);
    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        "local door = world.House.FrontDoor
        door.Opened:Connect(function() print('opened') end)
        door.StateChanged:Connect(function(state) print('state', state) end)
        door:Lock()
        print('locked toggle', door:Toggle(), door.IsOpen)
        door:Unlock()
        print('toggle', door:Toggle(), door.IsOpen)",
    );
    // The events come as the system sees the changes: locking and
    // unlocking again within one script run is no change.
    assert_eq!(
        lines,
        [
            "locked toggle false false",
            "toggle true true",
            "opened",
            "state Open"
        ]
    );
    set(&mut world, door, "IsLocked", Value::Bool(true));
    steps(&mut runtime, &mut world, 1);
    assert_eq!(output(&mut runtime), ["state Locked"]);

    let lines = run(
        &mut runtime,
        &mut world,
        ClassName::LocalScript,
        "print(pcall(function() world.House.FrontDoor:Close() end))",
    );
    assert!(
        lines[0].contains("PlanOpening:Close can only be called from a Script"),
        "{lines:?}"
    );
}
