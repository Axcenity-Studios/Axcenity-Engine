use super::*;

fn rough() -> WaveLook {
    WaveLook {
        height: 1.5,
        length: 20.0,
        speed: 1.0,
        direction: 0.4,
        variation: 0.6,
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
