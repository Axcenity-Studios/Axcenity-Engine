//! Weather presets and the weather at a point from scripts (scripting
//! coverage SC4).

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

fn world_with_weather() -> World {
    let mut world = World::new();
    let weather = world.create(ClassName::Weather).unwrap();
    world.set_parent(weather, Some(world.lighting())).unwrap();
    world
}

#[test]
fn a_script_applies_the_inspectors_presets() {
    let mut world = world_with_weather();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local weather = game.Lighting.Weather
        print(table.concat(weather:GetPresetNames(), ", "))
        weather:ApplyPreset("Heavy Snow", 3)
        print(weather.Enabled, weather.Precipitation.Name, weather.Intensity, weather.SnowCover, weather.TransitionTime)
        print(workspace.GlobalWind)
        weather:ApplyPreset("clear")
        print(weather.Enabled, weather.TransitionTime)
        print(pcall(function() weather:ApplyPreset("Hail") end))
        print(pcall(function() weather:ApplyPreset("Rain", -1) end))
        "#,
    );
    assert_eq!(
        printed[0],
        "Clear, Drizzle, Rain, Storm, Light Snow, Heavy Snow, Blizzard, Wet After Rain"
    );
    assert_eq!(printed[1], "true Snow 0.8 0.9 3");
    assert_eq!(printed[2], "10, 0, 4");
    assert_eq!(printed[3], "false 6");
    assert!(
        printed[4].starts_with("false ") && printed[4].contains("\"Wet After Rain\""),
        "{printed:?}"
    );
    assert!(printed[5].contains("0 or more"), "{printed:?}");
}

#[test]
fn a_script_asks_how_wet_and_snowy_it_is_at_a_point() {
    let mut world = world_with_weather();
    let mut runtime = ScriptRuntime::new();
    // A snow shed: no snow falls in it, but half the world's snow lies.
    let shed = world.create(ClassName::WeatherVolume).unwrap();
    world.set_name(shed, "Shed").unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(Vector3::new(20.0, 0.0, 0.0))),
        ("Size", Value::Vector3(Vector3::new(10.0, 10.0, 10.0))),
        ("Snow", Value::Number(0.5)),
        ("Wetness", Value::Number(0.0)),
        ("Precipitation", Value::Bool(false)),
    ] {
        world.set_property(shed, name, value).unwrap();
    }
    world.set_parent(shed, Some(world.workspace())).unwrap();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local weather = game.Lighting.Weather
        weather:ApplyPreset("Blizzard")
        local function show(at)
            local w = weather:GetWeatherAt(at)
            print(string.format("%.2f %.2f %.2f", w.Snow, w.SnowThickness, w.Snowfall), w.Sheltered)
        end
        show(Vector3.new(0, 0, 0))
        show(Vector3.new(20, 0, 0))
        weather.Enabled = false
        show(Vector3.new(0, 0, 0))
        print(pcall(function() weather:GetWeatherAt("here") end))
        "#,
    );
    assert_eq!(printed[0], "1.00 1.20 1.00 false");
    assert_eq!(printed[1], "0.50 0.60 0.00 true");
    assert_eq!(printed[2], "0.00 0.00 0.00 false");
    assert!(
        printed[3].contains("GetWeatherAt needs a Vector3"),
        "{printed:?}"
    );
}
