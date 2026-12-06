use super::*;
use crate::climate::{ClimateConfig, biome, ground_at};

fn boreal(seed: u64) -> ClimateConfig {
    ClimateConfig {
        seed,
        seasons: biome("Boreal").unwrap().seasons,
        ..ClimateConfig::default()
    }
}

/// A config where it never rains or snows (no storms, no droughts broken).
fn dry(mut config: ClimateConfig) -> ClimateConfig {
    for season in &mut config.seasons {
        season.precipitation_chance = 0.0;
        season.dry_spell_hours = (0.0, 0.0);
    }
    config
}

#[test]
fn snow_builds_through_winter_and_is_gone_by_summer() {
    for seed in [3, 4, 5] {
        let config = boreal(seed);
        // Boreal: spring 5 days, summer 6, autumn 5, winter 12.
        let winter = ground_at(&config, 27.5);
        assert!(winter.open > 0.3, "seed {seed}: {winter:?}");
        // The crowns keep most of it off the ground under them.
        assert!(winter.canopy < winter.open * 0.6, "seed {seed}: {winter:?}");
        let summer = ground_at(&config, 8.5);
        assert_eq!((summer.open, summer.canopy), (0.0, 0.0), "seed {seed}");
        // Day 0 is spring after last winter: it isn't bare from nothing.
        let first_winter = ground_at(&config, -0.5);
        assert!(first_winter.open > 0.3, "seed {seed}: {first_winter:?}");
    }
}

#[test]
fn spring_sun_melts_the_open_before_the_shade() {
    for seed in [3, 4, 5] {
        let config = boreal(seed);
        let mut run = GroundRun::default();
        // Spring after the first winter: days 28 to 33.
        let shade_outlasts = (0..=120).any(|hour| {
            let ground = run.at(&config, 28.0 + hour as f64 / 24.0);
            ground.canopy > ground.open + 0.05
        });
        assert!(shade_outlasts, "seed {seed}");
        // Meltwater wets the ground while it melts.
        let melting = (0..=120)
            .map(|hour| run.at(&config, 28.0 + hour as f64 / 24.0).wetness)
            .fold(0.0, f64::max);
        assert!(melting > 0.9, "seed {seed}: {melting}");
    }
}

#[test]
fn snow_never_lies_deeper_than_its_most() {
    let mut config = boreal(4);
    config.ground.max_snow_depth = 0.3;
    let mut run = GroundRun::default();
    for hour in 0..(28 * 24) {
        let ground = run.at(&config, hour as f64 / 24.0);
        assert!(ground.deepest() <= 0.3 + 1e-9, "{ground:?}");
    }
    config.ground.snowfall_rate = 0.0;
    assert_eq!(
        ground_at(&config, 27.5).deepest(),
        0.0,
        "no snowfall, no snow"
    );
}

#[test]
fn a_steady_run_and_a_jump_agree() {
    let config = boreal(5);
    let mut run = GroundRun::default();
    let mut day = 0.0;
    while day < 40.0 {
        run.at(&config, day);
        // Frames that don't line up with the steps.
        day += 0.0137;
    }
    let steady = run.at(&config, 40.0);
    // A jump works it out from two years before: after a summer the
    // memory is the same however it started.
    let jumped = ground_at(&config, 40.0);
    assert_eq!(steady, jumped);
    // And from a run that started somewhere else.
    let mut late = GroundRun::default();
    late.at(&config, 12.3);
    assert_eq!(late.at(&config, 40.0), jumped);
}

#[test]
fn wet_ground_dries_faster_warm_and_slowly_frozen() {
    let summer = dry(ClimateConfig {
        seed: 9,
        ..ClimateConfig::default()
    });
    let soaked = Ground {
        wetness: 1.0,
        ..Ground::default()
    };
    let mut storms = StormCache::default();
    let dry_from = |config: &ClimateConfig, start: f64, storms: &mut StormCache| {
        let mut ground = soaked;
        let mut step = 0;
        while ground.wetness > 0.2 && step < 96 * 20 {
            ground = ground.stepped(config, start + step as f64 * STEP_DAYS, storms);
            step += 1;
        }
        step as f64 * STEP_DAYS
    };
    // Temperate summer, from 08:00.
    let warm = dry_from(&summer, 10.0 + 8.0 / 24.0, &mut storms);
    assert!(warm < 1.0, "a summer day dries it: {warm} days");
    let winter = dry(boreal(9));
    storms.clear();
    let cold = dry_from(&winter, 22.0 + 8.0 / 24.0, &mut storms);
    assert!(
        cold > warm * 4.0,
        "frozen ground keeps wet: {cold} vs {warm}"
    );
}

#[test]
fn rain_wets_the_ground() {
    let config = ClimateConfig {
        seed: 11,
        ..ClimateConfig::default()
    };
    // The first rain of summer that lasts a few hours and falls hard.
    let storm = config
        .storms(7, 13)
        .into_iter()
        .find(|storm| storm.hours() > 3.0 && storm.peak > 0.4)
        .expect("a summer storm");
    let before = ground_at(&config, storm.start);
    let after = ground_at(&config, storm.start + storm.hours() * 0.6 / HOURS);
    assert!(after.wetness > before.wetness + 0.3, "{before:?} {after:?}");
    assert_eq!(after.open, 0.0, "summer rain lays no snow");
}

#[test]
fn the_sun_is_up_by_day_and_dimmed_by_cloud() {
    assert_eq!(sunshine(0.0, 0.0), 0.0);
    assert!((sunshine(0.5, 0.0) - 1.0).abs() < 1e-9);
    assert!((sunshine(0.5, 1.0) - 0.2).abs() < 1e-9);
    assert_eq!(sunshine(0.8, 0.0), 0.0, "19:12 is after sunset");
}
