//! The Climate from scripts: biomes, temperatures, seasons and forecasts.

use axcenity_core::{ClassName, Value, World};

use super::*;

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

fn world_with_climate() -> World {
    let mut world = World::new();
    let climate = world.create(ClassName::Climate).unwrap();
    world.set_parent(climate, Some(world.lighting())).unwrap();
    world
        .set_property(climate, "Seed", Value::Number(5.0))
        .unwrap();
    world
}

#[test]
fn a_script_picks_a_biome_and_reads_the_climate() {
    let mut world = world_with_climate();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local climate = game.Lighting.Climate
        print(table.concat(climate:GetBiomeNames(), ", "))
        climate:ApplyBiome("Boreal")
        print(climate.Biome.Name)
        local season, progress = climate:GetSeasonAt(0.5)
        print(season.Name, progress < 0.2)
        print(climate:GetSeasonAt(20) == Enum.Season.Winter)
        local warm = climate:GetTemperatureAt(nil, 8.625)
        local cold = climate:GetTemperatureAt(nil, 22.25)
        print(warm > cold)
        local high = climate:GetTemperatureAt(Vector3.new(0, 1000, 0), 8.625)
        print(math.abs((warm - high) - 2) < 1e-6)
        local days = climate:GetForecast(5)
        print(#days, days[1].Low <= days[1].High, typeof(days[1].Precipitation))
        print(pcall(function() climate:ApplyBiome("Tundra") end))
        print(pcall(function() climate.Temperature = 3 end))
        local winter = climate:GetGroundAt(22.25)
        local summer = climate:GetGroundAt(8.625)
        print(winter.SnowDepth >= 0, summer.SnowDepth == 0, winter.Wetness <= 1)
        print(winter.LeafFall > summer.LeafFall, summer.LeafLitter >= 0)
        "#,
    );
    assert_eq!(printed[0], "TemperateForest, Boreal, Alpine, Arid");
    assert_eq!(printed[1], "Boreal");
    assert_eq!(printed[2], "Spring true");
    assert_eq!(printed[3], "true");
    assert_eq!(printed[4], "true");
    assert_eq!(printed[5], "true");
    assert_eq!(printed[6], "5 true EnumItem");
    assert!(
        printed[7].starts_with("false ") && printed[7].contains("Arid"),
        "{}",
        printed[7]
    );
    assert!(
        printed[8].starts_with("false ") && printed[8].contains("read-only"),
        "{}",
        printed[8]
    );
    assert_eq!(printed[9], "true true true");
    assert_eq!(printed[10], "true true");
}
