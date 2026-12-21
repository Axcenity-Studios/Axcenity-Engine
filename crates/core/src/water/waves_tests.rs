use super::*;

fn rough() -> WaveLook {
    WaveLook {
        height: 1.5,
        length: 20.0,
        speed: 1.0,
        direction: 0.4,
        variation: 0.6,
        ..WaveLook::default()
    }
}

#[test]
fn still_water_has_no_waves() {
    let look = WaveLook {
        height: 0.0,
        ..rough()
    };
    let at = waves([3.0, 4.0], 10.0, &look, CORNER_WAVES, 0.0);
    assert_eq!(at.offset, [0.0; 3]);
    assert_eq!(look.height_over(3.0, 4.0, 10.0, 0.0, 1.0), 0.0);
    assert_eq!(rough().height_over(3.0, 4.0, 10.0, 0.0, 0.0), 0.0);
}

#[test]
fn the_height_over_a_point_is_the_wave_that_moved_there() {
    let look = rough();
    for i in 0..200 {
        let rest = [i as f32 * 1.37 - 120.0, (i * 7 % 50) as f32 * 2.1 - 40.0];
        let time = i as f32 * 0.37;
        let moved = waves(rest, time, &look, CORNER_WAVES, 0.0).offset;
        let (x, z) = (rest[0] + moved[0], rest[1] + moved[2]);
        let height = look.height_over(x, z, time, 0.0, 1.0);
        assert!(
            (height - moved[1]).abs() < 2e-3,
            "{i}: {height} vs {}",
            moved[1]
        );
    }
}

#[test]
fn waves_stay_within_their_reach_and_roll_on() {
    let look = rough();
    let mut highest = 0.0f32;
    let mut changed = false;
    for i in 0..500 {
        let (x, z) = (i as f32 * 0.9, i as f32 * -0.4);
        let now = look.height_over(x, z, 3.0, 0.0, 1.0);
        let later = look.height_over(x, z, 3.5, 0.0, 1.0);
        highest = highest.max(now.abs());
        changed |= (now - later).abs() > 0.01;
    }
    assert!(highest > 0.3, "the waves are {highest} high at most");
    assert!(highest < look.reach(), "{highest} past {}", look.reach());
    assert!(changed);
}

#[test]
fn waves_shorter_than_the_grid_shows_fade_out() {
    let look = rough();
    // Every wave shorter than two cells is gone.
    let at = waves([5.0, 6.0], 1.0, &look, CORNER_WAVES, look.length);
    assert_eq!(at.offset, [0.0; 3]);
}

#[test]
fn the_shore_calms_waves() {
    let look = rough();
    assert_eq!(look.shore(0.0), 0.0);
    assert_eq!(look.shore(100.0), 1.0);
    assert!(look.shore(2.0) > 0.0 && look.shore(2.0) < 1.0);
}

#[test]
fn a_swell_rolls_long_crests_under_the_waves_and_floats_ride_it() {
    let still = WaveLook {
        height: 0.0,
        ..rough()
    };
    let swell = WaveLook {
        swell_height: 1.2,
        swell_length: 160.0,
        swell_direction: 0.0,
        ..still
    };
    // None without a swell; with one, the water rises and falls over a
    // stretch far longer than the waves', as high as the swell says.
    assert_eq!(still.reach(), 0.0);
    let mut highest = 0.0f32;
    let mut lowest = 0.0f32;
    for i in 0..400 {
        let x = i as f32 * 2.0;
        let h = swell.height_over(x, 30.0, 12.0, 0.0, 1.0);
        highest = highest.max(h);
        lowest = lowest.min(h);
    }
    assert!(highest > 0.8 && lowest < -0.8, "{lowest} to {highest}");
    assert!(highest <= swell.reach(), "{highest} past {}", swell.reach());
    // Neighbouring points a unit apart differ by little: it's a long,
    // gentle swell, not chop.
    let a = swell.height_over(100.0, 30.0, 12.0, 0.0, 1.0);
    let b = swell.height_over(101.0, 30.0, 12.0, 0.0, 1.0);
    assert!((a - b).abs() < 0.1, "{a} then {b}");
    // The float's height is the swell that moved there.
    for i in 0..50 {
        let rest = [i as f32 * 7.3 - 150.0, i as f32 * 3.1];
        let moved = waves(rest, 5.0, &swell, CORNER_WAVES, 0.0).offset;
        let height = swell.height_over(rest[0] + moved[0], rest[1] + moved[2], 5.0, 0.0, 1.0);
        assert!(
            (height - moved[1]).abs() < 2e-3,
            "{i}: {height} vs {}",
            moved[1]
        );
    }
    // It adds to the waves: a sea with both moves more than either.
    let both = WaveLook {
        swell_height: 1.2,
        swell_length: 160.0,
        ..rough()
    };
    assert!(both.reach() > rough().reach() && both.reach() > swell.reach());
    // Shallows calm it over more depth than the waves, and leave the
    // waves' own calm as it was.
    let coast = WaveLook {
        height: 0.3,
        ..both
    };
    let no_swell = WaveLook {
        swell_height: 0.0,
        ..coast
    };
    assert!(coast.swell_shore(2.0) < coast.shore(2.0));
    assert_eq!(coast.shore(2.0), no_swell.shore(2.0));
    assert_eq!(both.height_over_depth(10.0, 3.0, 2.0, 0.0, 0.0), 0.0);
    let deep = both.height_over_depth(10.0, 3.0, 2.0, 0.0, 100.0);
    assert!((deep - both.height_over(10.0, 3.0, 2.0, 0.0, 1.0)).abs() < 1e-6);
}
