//! `workspace:GetWaterAt` (advanced physics AP1a).

use axcenity_core::{ClassName, Value, Vector3, World};

use super::*;

/// Runs `source` as a new server script and returns what it printed, with
/// errors marked.
fn run(runtime: &mut ScriptRuntime, world: &mut World, source: &str) -> Vec<String> {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, "scripts/test.server.lua", source);
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Error => format!("error: {}", line.text),
            _ => line.text.replace('\t', " "),
        })
        .collect()
}

#[test]
fn a_script_finds_the_water_a_point_is_under() {
    let mut world = World::new();
    let pool = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(pool, Some(world.workspace())).unwrap();
    world.set_name(pool, "Pool").unwrap();
    let set = |world: &mut World, name: &str, value: Value| {
        world.set_property(pool, name, value).unwrap();
    };
    set(
        &mut world,
        "Position",
        Value::Vector3(Vector3::new(0.0, 2.0, 0.0)),
    );
    set(
        &mut world,
        "Size",
        Value::Vector3(Vector3::new(10.0, 4.0, 10.0)),
    );
    set(&mut world, "FluidDensity", Value::Number(1.5));
    set(
        &mut world,
        "WaterCurrent",
        Value::Vector3(Vector3::new(2.0, 0.0, 0.0)),
    );
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local water = workspace:GetWaterAt(Vector3.new(1, 1, 1))
        print(water.Instance.Name, water.Surface, water.Depth, water.Density, water.Current.X, water.Buoyancy, water.Swimmable)
        print(workspace:GetWaterAt(Vector3.new(0, 10, 0)))
        print(pcall(function() return workspace:GetWaterAt(5) end))
        "#,
    );
    assert_eq!(printed.len(), 3, "{printed:?}");
    assert_eq!(printed[0], "Pool 4 3 1.5 2 true true", "{printed:?}");
    assert_eq!(printed[1], "nil");
    assert!(
        printed[2].contains("GetWaterAt needs a Vector3, not a number"),
        "{printed:?}"
    );
}

#[test]
fn a_script_gives_water_a_preset_by_name() {
    let mut world = World::new();
    let river = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(river, Some(world.workspace())).unwrap();
    world.set_name(river, "River").unwrap();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    world.set_name(terrain, "Ground").unwrap();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local river = workspace.River
        river:ApplyWaterPreset("river")
        print(river.WaveHeight, river.WaterCurrent.X)
        print(#river:GetWaterPresetNames(), river:GetWaterPresetNames()[6])
        workspace.Ground:ApplyWaterPreset("Open Ocean")
        print(workspace.Ground.WaveLength, workspace.Ground.SwellHeight)
        print(pcall(function() river:ApplyWaterPreset("Puddle") end))
        "#,
    );
    assert_eq!(printed[0], "0.06 3", "{printed:?}");
    assert_eq!(printed[1], "6 Stormy Ocean");
    assert_eq!(printed[2], "22 1.4");
    assert!(
        printed[3].starts_with("false") && printed[3].contains("\"Calm Lake\""),
        "{printed:?}"
    );
}
