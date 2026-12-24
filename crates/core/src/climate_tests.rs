use super::*;

fn world_with_climate() -> (World, InstanceId) {
    let mut world = World::new();
    let climate = world.create(ClassName::Climate).unwrap();
    world.set_parent(climate, Some(world.lighting())).unwrap();
    world
        .set_property(climate, "Seed", Value::Number(42.0))
        .unwrap();
    (world, climate)
}

fn config() -> ClimateConfig {
    ClimateConfig {
        seed: 7,
        ..ClimateConfig::default()
    }
}

fn property(world: &World, id: InstanceId, name: &str) -> Value {
    world.get(id).unwrap().property(name).unwrap().clone()
}

#[test]
fn the_year_runs_through_its_four_seasons_and_wraps() {
    let config = config();
    assert_eq!(config.year_length(), 28.0);
    assert_eq!(config.place(0.0).season, 0);
    assert_eq!(config.place(7.5).season, 1);
    assert_eq!(config.place(15.0).season, 2);
    let winter = config.place(24.5);
    assert_eq!(winter.season, 3);
    assert!((winter.progress - 0.5).abs() < 1e-9);
    // The year wraps, and a day before the first is last winter's.
    assert_eq!(config.place(28.0 + 1.0).season, 0);
    assert_eq!(config.place(-1.0).season, 3);
}

#[test]
fn days_are_warmest_in_the_afternoon_and_coldest_at_dawn() {
    assert_eq!(diurnal(6.0), 0.0);
    assert!((diurnal(15.0) - 1.0).abs() < 1e-9);
    assert!(diurnal(12.0) > diurnal(9.0) && diurnal(21.0) < diurnal(15.0));
    // Continuous across midnight.
    assert!((diurnal(23.999) - diurnal(0.0)).abs() < 1e-3);
    let config = ClimateConfig {
        front_strength: 0.0,
        ..config()
    };
    // Mid-summer with no fronts and no storm: low at 06:00, high at 15:00.
    let day = 10.0;
    if config.storm_at(day + 0.25).is_none() && config.storm_at(day + 0.625).is_none() {
        assert!((config.temperature(day + 0.25) - 14.0).abs() < 1e-6);
        assert!((config.temperature(day + 0.625) - 26.0).abs() < 1e-6);
    }
}

#[test]
fn seasons_ease_into_each_other_without_a_jump() {
    let config = ClimateConfig {
        front_strength: 0.0,
        ..config()
    };
    // Across every boundary and every hour, the day's low never jumps
    // more than a few tenths of a degree in an hour.
    let mut last = config.lows_and_highs(0.0).0;
    let mut hour = 1.0;
    while hour < 28.0 * 24.0 * 2.0 {
        let low = config.lows_and_highs(hour / 24.0).0;
        assert!(
            (low - last).abs() < 0.5,
            "jump at hour {hour}: {last} to {low}"
        );
        last = low;
        hour += 1.0;
    }
    // Deep in winter it's winter's own.
    let winter = config.profile_at(24.5);
    assert_eq!(winter.min_temperature, -6.0);
}

#[test]
fn fronts_move_the_temperature_within_their_strength_and_follow_the_seed() {
    let config = config();
    let mut biggest: f64 = 0.0;
    for step in 0..2000 {
        let front = config.front(step as f64 * 0.05);
        assert!(front.abs() <= config.front_strength + 1e-9);
        biggest = biggest.max(front.abs());
    }
    assert!(biggest > 1.0, "fronts should move it: {biggest}");
    let other = ClimateConfig {
        seed: 8,
        ..config.clone()
    };
    assert_ne!(config.front(3.3), other.front(3.3));
    assert_eq!(config.front(3.3), config.clone().front(3.3));
}

#[test]
fn rain_sleet_and_snow_follow_the_temperature() {
    let config = config();
    assert_eq!(config.phase(5.0), Phase::Rain);
    assert_eq!(config.phase(0.5), Phase::Sleet);
    assert_eq!(config.phase(-0.5), Phase::Sleet);
    assert_eq!(config.phase(-3.0), Phase::Snow);
    let no_band = ClimateConfig {
        sleet_band: 0.0,
        ..config
    };
    assert_eq!(no_band.phase(0.0), Phase::Snow);
    assert_eq!(no_band.phase(0.1), Phase::Rain);
}

#[test]
fn storms_keep_their_dry_spells_and_lengths() {
    let config = config();
    let storms = config.storms(0, 280);
    assert!(storms.len() > 40, "{} storms", storms.len());
    for pair in storms.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let gap_hours = (b.start - a.end) * HOURS;
        assert!(
            gap_hours >= a.dry_after.0 - 1e-6,
            "{a:?} then {b:?}: {gap_hours} hours dry"
        );
    }
    for storm in &storms {
        assert!(
            storm.hours() >= 0.25 && storm.hours() <= 16.0 + 1e-6,
            "{storm:?}"
        );
        assert!((0.0..=1.0).contains(&storm.peak));
    }
    // The same day's storm whatever range it's asked in.
    let alone = config.storms(150, 150);
    let in_range: Vec<_> = storms
        .iter()
        .filter(|storm| storm.start.floor() as i64 == 150 || alone.contains(storm))
        .copied()
        .collect();
    assert_eq!(alone, in_range);
}

#[test]
fn the_daily_chance_sets_how_often_it_storms() {
    let mut dry = config();
    for season in &mut dry.seasons {
        season.precipitation_chance = 0.0;
        season.dry_spell_hours.1 = 0.0;
    }
    assert!(dry.storms(0, 200).is_empty());
    let mut wet = config();
    for season in &mut wet.seasons {
        season.precipitation_chance = 1.0;
        season.dry_spell_hours = (0.0, 0.0);
    }
    // A storm a day (some pushed into the next by the one before).
    assert!(wet.storms(0, 99).len() >= 90);
}

#[test]
fn a_drought_breaks_by_the_longest_dry_spell() {
    let mut config = config();
    for season in &mut config.seasons {
        season.precipitation_chance = 0.0;
        season.dry_spell_hours = (6.0, 48.0);
    }
    // Nothing rolls, so nothing starts the chain: the schedule stays dry.
    assert!(config.storms(0, 60).is_empty());
    // One storm that rolled starts it; then a storm comes at least every
    // two days and a bit.
    config.seasons[0].precipitation_chance = 1.0;
    let storms = config.storms(10, 60);
    for pair in storms.windows(2) {
        assert!((pair[1].start - pair[0].end) * HOURS <= 48.0 + 1e-6);
    }
    assert!(storms.len() > 15);
}

#[test]
fn a_storm_builds_and_eases_off() {
    let storm = Storm {
        start: 1.0,
        end: 2.0,
        peak: 0.8,
        dry_after: (0.0, 0.0),
    };
    assert_eq!(storm.envelope(0.99), 0.0);
    assert_eq!(storm.envelope(1.5), 1.0);
    assert!(storm.envelope(1.05) > 0.0 && storm.envelope(1.05) < 1.0);
    assert!(storm.envelope(1.9) < 1.0);
    assert_eq!(storm.envelope(2.0), 0.0);
}

#[test]
fn the_same_seed_gives_the_same_year() {
    let a = config();
    let b = config();
    for step in 0..500 {
        let day = step as f64 * 0.113;
        assert_eq!(a.state(day), b.state(day));
    }
    let other = ClimateConfig {
        seed: 99,
        ..config()
    };
    assert_ne!(a.storms(0, 60), other.storms(0, 60));
}

#[test]
fn a_forecast_lists_each_days_low_high_and_storms() {
    let config = config();
    let days = config.forecast(3.4, 10);
    assert_eq!(days.len(), 10);
    assert_eq!(days[0].day, 3.0);
    for day in &days {
        assert!(day.low <= day.high);
        assert_eq!(day.phase.is_some(), day.storm_hours > 0.0, "{day:?}");
    }
    assert!(days.iter().any(|day| day.phase.is_some()));
}

#[test]
fn the_world_reads_a_climate_with_its_season_overrides() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(
            climate,
            "Biome",
            Value::EnumItem(EnumItem {
                enum_name: "ClimateBiome".to_owned(),
                item: "Arid".to_owned(),
            }),
        )
        .unwrap();
    let config = ClimateConfig::read(&world, climate);
    assert_eq!(config.seed, 42);
    assert_eq!(config.seasons, biome("Arid").unwrap().seasons);
    add_season_overrides(&mut world, climate).unwrap();
    let winter = world
        .get(climate)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().name() == "Winter")
        .unwrap();
    world
        .set_property(winter, "MinTemperature", Value::Number(-30.0))
        .unwrap();
    world
        .set_property(winter, "Length", Value::Number(20.0))
        .unwrap();
    let config = ClimateConfig::read(&world, climate);
    assert_eq!(config.seasons[3].min_temperature, -30.0);
    assert_eq!(config.seasons[3].length, 20.0);
    assert_eq!(config.seasons[0], biome("Arid").unwrap().seasons[0]);
    // In real minutes: 20 minutes of 20-minute days is a day.
    world
        .set_property(
            climate,
            "LengthUnit",
            Value::EnumItem(EnumItem {
                enum_name: "ClimateLengthUnit".to_owned(),
                item: "RealMinutes".to_owned(),
            }),
        )
        .unwrap();
    assert!((ClimateConfig::read(&world, climate).seasons[3].length - 1.0).abs() < 1e-9);
    // A biome rewrites the overrides with its own values.
    apply_biome(&mut world, climate, "boreal").unwrap();
    let config = ClimateConfig::read(&world, climate);
    assert_eq!(config.seasons[3].min_temperature, -24.0);
    assert!((config.seasons[3].length - 12.0).abs() < 1e-9);
    assert!(apply_biome(&mut world, climate, "Tundra").is_err());
}

#[test]
fn stepping_drives_the_weather_season_and_clock() {
    let (mut world, climate) = world_with_climate();
    let clouds = world.create(ClassName::Clouds).unwrap();
    world.set_parent(clouds, Some(world.lighting())).unwrap();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 0.0);
    // It made the Weather and Season it drives.
    let weather = crate::weather::find_weather(&world).expect("a Weather");
    let season = first_in_lighting(&world, ClassName::Season).expect("a Season");
    assert_eq!(
        property(&world, season, "Season"),
        enum_value("Season", "Spring")
    );
    // Lighting's clock follows the time of day: Day 0.25 is 06:00.
    assert_eq!(
        property(&world, world.lighting(), "ClockTime"),
        Value::Number(6.0)
    );
    // A game day takes DayLength seconds; run ten days an hour at a time.
    let mut stormed = false;
    for _ in 0..240 {
        sim.step(&mut world, 1200.0 / 24.0);
        let config = ClimateConfig::read(&world, climate);
        let day = property(&world, climate, "Day").as_number().unwrap();
        let state = config.state(day);
        let falling = property(&world, weather, "Precipitation");
        let expected = state.phase.map_or("None", Phase::name);
        assert_eq!(falling, enum_value("Precipitation", expected));
        stormed |= state.intensity > 0.0;
        let temperature = property(&world, climate, "Temperature")
            .as_number()
            .unwrap();
        assert!((temperature - state.temperature).abs() <= 0.06);
    }
    assert!(stormed);
    let day = property(&world, climate, "Day").as_number().unwrap();
    assert!((day - 10.25).abs() < 0.01, "{day}");
    assert_eq!(
        property(&world, season, "Season"),
        enum_value("Season", "Summer")
    );
}

#[test]
fn a_script_moving_the_day_jumps_the_climate_there() {
    let (mut world, climate) = world_with_climate();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 60.0);
    world
        .set_property(climate, "Day", Value::Number(24.5))
        .unwrap();
    sim.step(&mut world, 0.0);
    assert_eq!(
        property(&world, climate, "CurrentSeason"),
        enum_value("Season", "Winter")
    );
    assert_eq!(
        property(&world, world.lighting(), "ClockTime"),
        Value::Number(12.0)
    );
}

#[test]
fn seed_zero_picks_a_seed_and_keeps_it() {
    let mut world = World::new();
    let climate = world.create(ClassName::Climate).unwrap();
    world.set_parent(climate, Some(world.lighting())).unwrap();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 1.0);
    let seed = property(&world, climate, "Seed").as_number().unwrap();
    assert!(seed >= 1.0);
    sim.step(&mut world, 1.0);
    assert_eq!(property(&world, climate, "Seed").as_number().unwrap(), seed);
}

#[test]
fn a_disabled_or_missing_climate_changes_nothing() {
    let mut world = World::new();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 1.0);
    assert!(crate::weather::find_weather(&world).is_none());
    let climate = world.create(ClassName::Climate).unwrap();
    world.set_parent(climate, Some(world.lighting())).unwrap();
    world
        .set_property(climate, "Enabled", Value::Bool(false))
        .unwrap();
    sim.step(&mut world, 1.0);
    assert!(crate::weather::find_weather(&world).is_none());
}

#[test]
fn preview_writes_the_day_at_once() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "Day", Value::Number(16.6))
        .unwrap();
    preview(&mut world);
    let weather = crate::weather::find_weather(&world).unwrap();
    assert_eq!(
        property(&world, weather, "TransitionTime"),
        Value::Number(0.0)
    );
    assert_eq!(
        property(&world, climate, "CurrentSeason"),
        enum_value("Season", "Autumn")
    );
}

#[test]
fn sleet_falls_as_rain_and_wet_flakes() {
    let mut world = World::new();
    let weather = world.create(ClassName::Weather).unwrap();
    world.set_parent(weather, Some(world.lighting())).unwrap();
    world
        .set_property(
            weather,
            "Precipitation",
            enum_value("Precipitation", "Sleet"),
        )
        .unwrap();
    world
        .set_property(weather, "Intensity", Value::Number(1.0))
        .unwrap();
    let target = crate::weather::WeatherTarget::of(&world);
    assert!(target.rain > 0.5 && target.snowfall > 0.2);
    assert_eq!(target.cover, 0.0);
    assert!(target.wetness >= target.rain);
}

#[test]
fn lying_snow_and_wetness_reach_the_weather() {
    let (mut world, climate) = world_with_climate();
    apply_biome(&mut world, climate, "Boreal").unwrap();
    world
        .set_property(climate, "Day", Value::Number(27.5))
        .unwrap();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 0.0);
    let config = ClimateConfig::read(&world, climate);
    let ground = ground_at(&config, 27.5);
    assert!(ground.open > 0.2, "{ground:?}");
    let number = |world: &World, id, name| property(world, id, name).as_number().unwrap();
    assert!((number(&world, climate, "SnowDepth") - ground.open).abs() < 0.01);
    assert!((number(&world, climate, "CanopySnowDepth") - ground.canopy).abs() < 0.01);
    let weather = crate::weather::find_weather(&world).unwrap();
    assert!((number(&world, weather, "SnowThickness") - ground.deepest()).abs() < 0.01);
    assert_eq!(
        number(&world, weather, "SnowCover"),
        1.0,
        "deep snow covers"
    );
    let open = number(&world, weather, "OpenSnowShare");
    let canopy = number(&world, weather, "CanopySnowShare");
    assert!((open * ground.deepest() - ground.open).abs() < 0.02);
    assert!((canopy * ground.deepest() - ground.canopy).abs() < 0.02);
    // What a script or footstep reads under the crowns is the canopy's.
    let target = crate::weather::WeatherTarget::of(&world);
    let point = Vector3::new(0.0, 0.0, 0.0);
    let under = crate::weather::weather_under(&world, &target, point, 1.0);
    assert!((under.snow_thickness as f64 - ground.canopy).abs() < 0.02);
    let out = crate::weather::weather_at(&world, &target, point);
    assert!((out.snow_thickness as f64 - ground.open).abs() < 0.02);

    // Summer: bare.
    world
        .set_property(climate, "Day", Value::Number(8.5))
        .unwrap();
    sim.step(&mut world, 0.0);
    assert_eq!(number(&world, climate, "SnowDepth"), 0.0);
    assert_eq!(number(&world, weather, "SnowCover"), 0.0);
}

#[test]
fn the_leaf_year_drives_the_season() {
    let (mut world, climate) = world_with_climate();
    // Late autumn in the temperate forest.
    world
        .set_property(climate, "Day", Value::Number(20.5))
        .unwrap();
    let mut sim = ClimateSim::default();
    sim.step(&mut world, 0.0);
    let season = first_in_lighting(&world, ClassName::Season).unwrap();
    assert_eq!(
        property(&world, season, "FollowsCalendar"),
        Value::Bool(false)
    );
    let config = ClimateConfig::read(&world, climate);
    let leaves = ground_at(&config, 20.5).leaves;
    let number = |name| property(&world, season, name).as_number().unwrap();
    assert!((number("LeafColor") - leaves.turned).abs() < 0.01);
    assert!((number("LeafFall") - leaves.fallen).abs() < 0.01);
    assert!((number("LeafLitter") - leaves.litter).abs() < 0.01);
    assert!(leaves.turned > 0.5, "{leaves:?}");
    let output = property(&world, climate, "LeafColor").as_number().unwrap();
    assert!((output - leaves.turned).abs() < 0.01);

    // Switched off, the Season is left to the calendar.
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "DrivesLeaves", Value::Bool(false))
        .unwrap();
    ClimateSim::default().step(&mut world, 0.0);
    let season = first_in_lighting(&world, ClassName::Season).unwrap();
    assert_eq!(
        property(&world, season, "FollowsCalendar"),
        Value::Bool(true)
    );
}

fn number_of(world: &World, id: InstanceId, name: &str) -> f64 {
    property(world, id, name).as_number().unwrap()
}

#[test]
fn days_per_year_stretches_the_biomes_seasons() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "DaysPerYear", Value::Number(56.0))
        .unwrap();
    let config = ClimateConfig::read(&world, climate);
    assert_eq!(config.year_length(), 56.0);
    assert!(config.seasons.iter().all(|season| season.length == 14.0));
    // The calendar counts in it: day 60 is the 5th of year 2, in spring.
    let date = config.calendar(60.5);
    assert_eq!(
        date,
        CalendarDay {
            year: 2,
            day_of_year: 5,
            day_of_season: 5,
            season: 0,
        }
    );
    // Customize Seasons fills them in at that length.
    add_season_overrides(&mut world, climate).unwrap();
    assert_eq!(ClimateConfig::read(&world, climate).year_length(), 56.0);
}

#[test]
fn summer_days_are_long_and_winter_days_short_by_the_latitude() {
    let (mut world, climate) = world_with_climate();
    let lighting = world.lighting();
    world
        .set_property(lighting, "GeographicLatitude", Value::Number(45.0))
        .unwrap();
    let mut sim = ClimateSim::default();
    let daylight_on = |world: &mut World, sim: &mut ClimateSim, day: f64| {
        world
            .set_property(climate, "Day", Value::Number(day))
            .unwrap();
        sim.step(world, 0.0);
        (
            number_of(world, climate, "DaylightHours"),
            number_of(world, world.lighting(), "SunDeclination"),
        )
    };
    // Midsummer (day 10.5 of 28): about 15½ hours, the sun 23.4° north.
    let (summer, north) = daylight_on(&mut world, &mut sim, 10.5);
    assert!((summer - 15.4).abs() < 0.1, "{summer}");
    assert!((north - clock::AXIAL_TILT).abs() < 0.02, "{north}");
    // Midwinter: under 9 hours.
    let (winter, _) = daylight_on(&mut world, &mut sim, 24.5);
    assert!((winter - 8.6).abs() < 0.1, "{winter}");
    // Mid-spring is an equinox day, as Lighting has always been.
    let (spring, _) = daylight_on(&mut world, &mut sim, 3.5);
    assert!((spring - 12.0).abs() < 0.01, "{spring}");
    assert!((number_of(&world, climate, "SunriseTime") - 6.0).abs() < 0.01);
    assert!((number_of(&world, climate, "SunsetTime") - 18.0).abs() < 0.01);

    // Off, the sun keeps Lighting's own declination.
    world
        .set_property(climate, "SeasonalDaylight", Value::Bool(false))
        .unwrap();
    world
        .set_property(lighting, "SunDeclination", Value::Number(0.0))
        .unwrap();
    let (fixed, declination) = daylight_on(&mut world, &mut sim, 10.5);
    assert_eq!(declination, 0.0);
    assert!((fixed - 12.0).abs() < 1e-9);
}

#[test]
fn the_geographic_sun_takes_the_seasons_date() {
    let (mut world, climate) = world_with_climate();
    let lighting = world.lighting();
    world
        .set_property(lighting, "SunMode", enum_value("SunMode", "Geographic"))
        .unwrap();
    world
        .set_property(lighting, "GeographicLatitude", Value::Number(51.5))
        .unwrap();
    world
        .set_property(climate, "Day", Value::Number(10.5))
        .unwrap();
    ClimateSim::default().step(&mut world, 0.0);
    assert_eq!(
        property(&world, lighting, "Date"),
        Value::String("2026-06-21".to_owned())
    );
    let daylight = number_of(&world, climate, "DaylightHours");
    assert!(
        (daylight - 16.4).abs() < 0.2,
        "London's longest day: {daylight}"
    );
}

#[test]
fn the_calendar_and_the_suns_day_reach_the_outputs() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "Day", Value::Number(28.0 + 7.0 + 2.5))
        .unwrap();
    ClimateSim::default().step(&mut world, 0.0);
    assert_eq!(number_of(&world, climate, "Year"), 2.0);
    assert_eq!(number_of(&world, climate, "DayOfYear"), 10.0);
    assert_eq!(number_of(&world, climate, "DayOfSeason"), 3.0);
    assert_eq!(property(&world, climate, "IsDaytime"), Value::Bool(true));
    world
        .set_property(climate, "Day", Value::Number(37.95))
        .unwrap();
    ClimateSim::default().step(&mut world, 0.0);
    assert_eq!(property(&world, climate, "IsDaytime"), Value::Bool(false));
}

#[test]
fn longer_nights_and_an_endless_day_change_how_the_clock_runs() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "SeasonalDaylight", Value::Bool(false))
        .unwrap();
    world
        .set_property(climate, "NightScale", Value::Number(3.0))
        .unwrap();
    world
        .set_property(climate, "Day", Value::Number(0.75))
        .unwrap();
    // Night's 12 hours take three times their 10 minutes.
    let mut sim = ClimateSim::default();
    let mut seconds: f64 = 0.0;
    sim.step(&mut world, 0.0);
    while number_of(&world, climate, "Day") < 1.25 - 1e-3 {
        sim.step(&mut world, 10.0);
        seconds += 10.0;
        assert!(seconds < 5000.0);
    }
    assert!((seconds - 1800.0).abs() <= 20.0, "{seconds}");

    world
        .set_property(climate, "EndlessDay", Value::Bool(true))
        .unwrap();
    for _ in 0..100 {
        sim.step(&mut world, 60.0);
    }
    assert!((number_of(&world, world.lighting(), "ClockTime") - 12.0).abs() < 0.01);
    let held = number_of(&world, climate, "Day");
    sim.step(&mut world, 600.0);
    assert_eq!(number_of(&world, climate, "Day"), held);
}

#[test]
fn without_weather_the_climate_runs_the_year_and_leaves_the_weather_alone() {
    let (mut world, climate) = world_with_climate();
    world
        .set_property(climate, "DrivesWeather", Value::Bool(false))
        .unwrap();
    let config = ClimateConfig::read(&world, climate);
    assert!((0..60).all(|day| config.storm_of_day(day).is_none()));
    let mut sim = ClimateSim::default();
    for _ in 0..48 {
        sim.step(&mut world, 1200.0);
    }
    assert!(crate::weather::find_weather(&world).is_none());
    assert_eq!(property(&world, climate, "Storming"), Value::Bool(false));
    // The year still turns.
    assert_eq!(
        property(&world, climate, "CurrentSeason"),
        enum_value("Season", "Autumn")
    );
}
