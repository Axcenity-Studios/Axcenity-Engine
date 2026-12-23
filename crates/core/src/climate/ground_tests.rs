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
    // A jump works it out from two years before: after a summer the snow
    // and wetness are the same however it started, and the leaves near
    // enough (a cold year's litter may not all have rotted).
    let jumped = ground_at(&config, 40.0);
    let agree = |a: &Ground, b: &Ground| {
        assert_eq!((a.open, a.canopy, a.wetness), (b.open, b.canopy, b.wetness));
        let (x, y) = (&a.leaves, &b.leaves);
        for (p, q) in [
            (x.turned, y.turned),
            (x.fallen, y.fallen),
            (x.fresh, y.fresh),
            (x.dry, y.dry),
            (x.litter, y.litter),
        ] {
            assert!((p - q).abs() < 0.05, "{a:?} {b:?}");
        }
    };
    agree(&steady, &jumped);
    // And from a run that started somewhere else.
    let mut late = GroundRun::default();
    late.at(&config, 12.3);
    agree(&late.at(&config, 40.0), &jumped);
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

#[test]
fn leaves_turn_and_fall_in_autumn_and_come_back_in_spring() {
    for seed in [3, 4, 5] {
        let config = ClimateConfig {
            seed,
            ..ClimateConfig::default()
        };
        // Temperate: 7-day seasons.
        let summer = ground_at(&config, 10.5).leaves;
        assert!(
            summer.fallen < 0.05 && summer.turned < 0.1,
            "seed {seed}: {summer:?}"
        );
        let autumn = ground_at(&config, 19.0).leaves;
        assert!(autumn.turned > 0.5, "seed {seed}: {autumn:?}");
        let winter = ground_at(&config, 25.0).leaves;
        assert!(winter.fallen > 0.8, "seed {seed}: {winter:?}");
        assert!(winter.litter > 0.3, "seed {seed}: {winter:?}");
        // By spring's end, new leaves are out.
        let spring = ground_at(&config, 28.0 + 6.9).leaves;
        assert!(spring.fallen < 0.5, "seed {seed}: {spring:?}");
        assert!(spring.fresh > 0.3, "seed {seed}: {spring:?}");
        // Leaves fell sometime in autumn.
        let mut run = GroundRun::default();
        let dropped = (0..(7 * 24))
            .map(|hour| run.at(&config, 14.0 + hour as f64 / 24.0).leaves.dropping)
            .fold(0.0, f64::max);
        assert!(dropped > 0.3, "seed {seed}: {dropped}");
    }
}

#[test]
fn a_warmer_turn_temperature_turns_leaves_sooner() {
    let config = ClimateConfig {
        seed: 6,
        ..ClimateConfig::default()
    };
    let mut early = config.clone();
    early.leaves.turn_temperature = 16.0;
    let day = 16.5;
    assert!(ground_at(&early, day).leaves.turned > ground_at(&config, day).leaves.turned);
}

#[test]
#[ignore]
fn print_a_leaf_year() {
    let config = ClimateConfig {
        seed: 3,
        ..ClimateConfig::default()
    };
    let mut run = GroundRun::default();
    for half in 0..64 {
        let day = 28.0 + half as f64 * 0.5;
        let l = run.at(&config, day).leaves;
        println!(
            "{day:5.1} T{:5.1} turned {:.2} fallen {:.2} fresh {:.2} dry {:.2} litter {:.2} bright {:.2} drop {:.2} warm {:.1}",
            config.temperature(day),
            l.turned,
            l.fallen,
            l.fresh,
            l.dry,
            l.litter,
            l.litter_bright,
            l.dropping,
            l.warmth
        );
    }
}

#[test]
fn icicles_grow_in_sunny_frost_and_melt_in_a_thaw() {
    let day = |mut icicles: f64, temperature: f64, sun: f64, snow: f64| {
        for _ in 0..96 {
            icicles = icicles_after(icicles, snow, temperature, sun);
        }
        icicles
    };
    // A sunny day just below freezing with snow on the roofs grows them.
    let grown = day(0.0, -2.0, 0.8, 0.5);
    assert!(grown > 0.15 && grown < 0.6, "{grown}");
    // Out of the sun the house's warmth grows them more slowly.
    let grey = day(0.0, -2.0, 0.0, 0.5);
    assert!(grey > 0.0 && grey < grown * 0.5, "{grey} against {grown}");
    // Bitter cold melts nothing to freeze, and without snow none grow.
    assert_eq!(day(0.0, -20.0, 1.0, 0.5), 0.0);
    assert_eq!(day(0.0, -2.0, 1.0, 0.0), 0.0);
    // A thaw melts them, and they never pass their longest.
    assert!(day(0.6, 6.0, 0.5, 0.5) < 0.05);
    let mut icicles = 0.0;
    for _ in 0..20 {
        icicles = day(icicles, -2.0, 1.0, 0.5);
    }
    assert!(icicles > 0.9 && icicles <= 1.0, "{icicles}");
}

#[test]
fn a_boreal_winter_has_icicles_and_summer_none() {
    let config = boreal(4);
    let longest = (0..12 * 24)
        .map(|hour| ground_at(&config, 16.0 + hour as f64 / 24.0).icicles)
        .fold(0.0, f64::max);
    assert!(longest > 0.1, "{longest}");
    assert_eq!(ground_at(&config, 8.5).icicles, 0.0);
}
