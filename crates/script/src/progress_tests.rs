use axcenity_core::{ClassName, InstanceId, Value, World};

use crate::{OutputKind, ScriptRuntime};

/// A ScreenGui `Hud` in the Workspace holding a ProgressBar `Bar` and a
/// TextLabel `Status`, and an IntValue `Coins` in the Workspace.
fn hud() -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let workspace = world.workspace();
    let hud = world.create(ClassName::ScreenGui).unwrap();
    world.set_name(hud, "Hud").unwrap();
    world.set_parent(hud, Some(workspace)).unwrap();
    let bar = world.create(ClassName::ProgressBar).unwrap();
    world.set_name(bar, "Bar").unwrap();
    world.set_parent(bar, Some(hud)).unwrap();
    let label = world.create(ClassName::TextLabel).unwrap();
    world.set_name(label, "Status").unwrap();
    world.set_parent(label, Some(hud)).unwrap();
    let coins = world.create(ClassName::IntValue).unwrap();
    world.set_name(coins, "Coins").unwrap();
    world.set_parent(coins, Some(workspace)).unwrap();
    (world, bar, label)
}

fn start(runtime: &mut ScriptRuntime, world: &mut World, source: &str) {
    let script = world.create(ClassName::Script).unwrap();
    world.set_name(script, "Loading").unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, "scripts/Loading.server.lua", source);
}

fn output(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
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
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_bool)
        .unwrap()
}

fn text(world: &World, id: InstanceId) -> String {
    world
        .get(id)
        .unwrap()
        .property("Text")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned()
}

#[test]
fn a_tracked_bar_follows_named_steps_and_its_label_says_where_it_is() {
    let (mut world, bar, label) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        local hud = workspace.Hud
        tracker = hud.Bar:Track({"Terrain", "Sounds", "Players"}, hud.Status)
        tracker.Changed:Connect(function(fraction, step)
            print("changed", fraction, step)
        end)
        tracker.Completed:Connect(function()
            print("completed", tracker.Finished)
        end)
        task.wait(1)
        tracker:Begin("Sounds")
        task.wait(1)
        tracker:Advance(2)
        "#,
    );
    runtime.step(&mut world, 0.016);
    assert!(output(&mut runtime).is_empty());
    assert!(!flag(&world, bar, "Indeterminate"));
    assert_eq!(number(&world, bar, "Value"), 0.0);
    assert_eq!(text(&world, label), "Terrain… 0%");

    runtime.step(&mut world, 1.0);
    // A third of the way, between MinValue 0 and MaxValue 100.
    assert!((number(&world, bar, "Value") - 100.0 / 3.0).abs() < 1e-6);
    assert_eq!(text(&world, label), "Sounds… 33%");

    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 100.0);
    assert_eq!(text(&world, label), "Done");
    let printed = output(&mut runtime);
    assert!(
        printed.contains(&"completed\ttrue".to_owned()),
        "{printed:?}"
    );
    assert!(
        printed
            .iter()
            .any(|line| line.starts_with("changed\t0.333")),
        "{printed:?}"
    );
}

#[test]
fn run_goes_through_each_step_and_a_failing_step_fails_the_tracker() {
    let (mut world, bar, label) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        local hud = workspace.Hud
        local seen = {}
        local tracker = hud.Bar:Track(nil, hud.Status)
        print("indeterminate", hud.Bar.Indeterminate)
        local ok = tracker:Run({
            {"Map", function(t) table.insert(seen, math.floor(hud.Bar.Value)) end},
            {"Music", function(t) table.insert(seen, math.floor(hud.Bar.Value)) end},
        })
        print("ran", ok, table.concat(seen, ","), hud.Bar.Value, hud.Status.Text)

        local failing = hud.Bar:Track(3, hud.Status)
        failing.Failed:Connect(function(message) print("failed", message) end)
        local ok2, message = failing:Run(function(t)
            t:Advance(1)
            error("no connection", 0)
        end)
        print("ran again", ok2, message, failing.Error)
        "#,
    );
    runtime.step(&mut world, 0.016);
    let printed = output(&mut runtime);
    assert_eq!(printed[0], "indeterminate\ttrue");
    assert_eq!(printed[1], "ran\ttrue\t0,50\t100\tDone");
    assert!(
        printed.contains(&"failed\tno connection".to_owned()),
        "{printed:?}"
    );
    assert!(
        printed.contains(&"ran again\tfalse\tno connection\tno connection".to_owned()),
        "{printed:?}"
    );
    // The failed tracker stays where it got to and says why.
    assert!((number(&world, bar, "Value") - 100.0 / 3.0).abs() < 1e-6);
    assert_eq!(text(&world, label), "no connection");
}

#[test]
fn a_bound_bar_follows_a_number_property_and_unbind_stops_it() {
    let (mut world, bar, _) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        workspace.Coins.Value = 20
        workspace.Hud.Bar:Bind(workspace.Coins, "Value")
        "#,
    );
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 20.0);
    start(&mut runtime, &mut world, "workspace.Coins.Value = 75");
    runtime.step(&mut world, 0.016);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 75.0);
    start(
        &mut runtime,
        &mut world,
        "workspace.Hud.Bar:Unbind() workspace.Coins.Value = 5",
    );
    runtime.step(&mut world, 0.016);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 75.0);
    assert!(output(&mut runtime).is_empty());
}

#[test]
fn a_watching_bar_counts_an_events_fires_and_completes() {
    let (mut world, bar, _) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        local loaded = Instance.new("BindableEvent")
        local tracker = workspace.Hud.Bar:Watch(loaded.Event, 4)
        tracker.Completed:Connect(function() print("all loaded") end)
        task.wait(1)
        loaded:Fire()
        loaded:Fire()
        task.wait(1)
        for i = 1, 3 do loaded:Fire() end
        "#,
    );
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 0.0);
    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 50.0);
    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 100.0);
    assert_eq!(output(&mut runtime), ["all loaded"]);
}

#[test]
fn mistakes_say_what_to_do() {
    let (mut world, _, _) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        print(pcall(function() workspace.Hud.Bar.Track() end))
        print(pcall(function() workspace.Hud.Bar:Track("soon") end))
        print(pcall(function() workspace.Hud.Bar:Track(2, workspace.Coins) end))
        print(pcall(function() workspace.Hud.Bar:Watch(workspace.Hud.Bar.Changed, 0) end))
        "#,
    );
    runtime.step(&mut world, 0.016);
    let printed = output(&mut runtime);
    assert_eq!(printed.len(), 4, "{printed:?}");
    assert!(
        printed[0].contains("call it with a colon: bar:Track(...)"),
        "{}",
        printed[0]
    );
    assert!(printed[1].contains("not a string"), "{}", printed[1]);
    assert!(
        printed[2].contains("must be a TextLabel or TextButton"),
        "{}",
        printed[2]
    );
    assert!(
        printed[3].contains("how many times it fires"),
        "{}",
        printed[3]
    );
}

#[test]
fn run_steps_can_wait_and_the_bar_moves_between_them() {
    let (mut world, bar, label) = hud();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        r#"
        local loading = workspace.Hud.Bar:Track({"Map", "Sounds"}, workspace.Hud.Status)
        print("ran", loading:Run({
            {"Map", function() task.wait(1) end},
            {"Sounds", function() task.wait(1) end},
        }))
        "#,
    );
    runtime.step(&mut world, 0.016);
    assert_eq!(text(&world, label), "Map… 0%");
    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 50.0);
    assert_eq!(text(&world, label), "Sounds… 50%");
    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.016);
    assert_eq!(number(&world, bar, "Value"), 100.0);
    assert_eq!(text(&world, label), "Done");
    assert_eq!(output(&mut runtime), ["ran\ttrue"]);
}
