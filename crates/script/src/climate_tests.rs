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

/// Runs the climate and the scripts' heartbeat for `frames` frames of
/// `seconds`, as a host's frame does, and what they printed.
fn run_clock(
    runtime: &mut ScriptRuntime,
    world: &mut World,
    frames: usize,
    seconds: f64,
) -> Vec<String> {
    let mut sim = axcenity_core::climate::ClimateSim::default();
    for _ in 0..frames {
        sim.step(world, seconds);
        runtime.heartbeat(world, seconds);
    }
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
fn the_clock_fires_its_days_sunrises_sunsets_seasons_years_and_times() {
    let mut world = world_with_climate();
    let climate = axcenity_core::climate::find_climate(&world).unwrap();
    world
        .set_property(climate, "SeasonalDaylight", Value::Bool(false))
        .unwrap();
    // The last evening of the year.
    world
        .set_property(climate, "Day", Value::Number(27.5))
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local climate = game.Lighting.Climate
        climate.DayStarted:Connect(function(year, day) print("day", year, day) end)
        climate.Sunrise:Connect(function() print("sunrise", climate.IsDaytime) end)
        climate.Sunset:Connect(function() print("sunset", climate.IsDaytime) end)
        climate.SeasonChanged:Connect(function(season) print("season", season.Name) end)
        climate.YearStarted:Connect(function(year) print("year", year) end)
        climate:AtTime(9.5, function(hour) print("half past nine", hour) end)
        local tea = climate:GetTimeSignal(16):Connect(function() print("tea") end)
        tea:Disconnect()
        local rise, set, hours = climate:GetSunTimes()
        print(rise, set, hours)
        print(climate:GetDate().Text)
        "#,
    );
    assert_eq!(printed, ["6 18 12", "Winter 7, Year 1, 12:00"]);
    // A game hour a minute for a day: 12:00 to 12:00 the next day.
    let printed = run_clock(&mut runtime, &mut world, 24, 50.0);
    assert_eq!(
        printed,
        [
            "sunset false",
            "day 2 1",
            "season Spring",
            "year 2",
            "sunrise true",
            "half past nine 9.5",
        ]
    );
}

#[test]
fn a_script_reads_the_date_and_sets_the_time() {
    let mut world = world_with_climate();
    let mut runtime = ScriptRuntime::new();
    let printed = run(
        &mut runtime,
        &mut world,
        r#"
        local climate = game.Lighting.Climate
        climate.Day = 7 + 2 + 0.75
        local date = climate:GetDate()
        print(date.Year, date.Season.Name, date.DayOfSeason, date.DayOfYear, date.Hour, date.Minute)
        print(climate:GetDate(28 + 0.5).Text)
        climate:SetTime(6.5)
        print(climate.Day, climate:GetDate().Text)
        climate:SetTime(25)
        print(climate:GetDate().Hour)
        print(pcall(function() climate:SetTime("noon") end))
        print(pcall(function() climate:AtTime(12) end))
        "#,
    );
    assert_eq!(printed[0], "1 Summer 3 10 18 0");
    assert_eq!(printed[1], "Spring 1, Year 2, 12:00");
    assert_eq!(printed[2], "9.270833333333334 Summer 3, Year 1, 06:30");
    assert_eq!(printed[3], "1");
    assert!(printed[4].starts_with("false ") && printed[4].contains("hour must be a number"));
    assert!(printed[5].starts_with("false ") && printed[5].contains("function"));
}
