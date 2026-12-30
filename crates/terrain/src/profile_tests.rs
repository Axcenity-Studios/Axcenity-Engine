use super::*;
use crate::grade::{SIDE_SLOPE, write};
use axcenity_core::SampleRect;

/// A 257-sample terrain, 2 units between samples, 100 units of height,
/// its ground (world Y) at world (x, z) given by `shape`.
fn terrain(shape: impl Fn(f32, f32) -> f32) -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(512.0, 100.0, 512.0),
    };
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let (wx, wz) = (x as f32 * 2.0 - 256.0, z as f32 * 2.0 - 256.0);
            heights[z * size_x + x] = placement.height_of(shape(wx, wz));
        }
    }
    (data, placement)
}

fn straight(from: f32, to: f32) -> Vec<Vec2> {
    vec![Vec2::new(from, 0.0), Vec2::new(to, 0.0)]
}

fn ask(line: Vec<Vec2>, steepest: f32) -> ProfileAsk {
    ProfileAsk {
        line,
        steepest,
        ..Default::default()
    }
}

#[test]
fn on_flat_ground_the_line_lies_on_the_ground_with_no_dip() {
    let (data, placement) = terrain(|_, _| 40.0);
    // A curve, as a railway's is drawn.
    let line: Vec<Vec2> = (0..=40)
        .map(|i| {
            let a = i as f32 / 40.0 * std::f32::consts::FRAC_PI_2;
            Vec2::new(80.0 * a.cos(), 80.0 * a.sin())
        })
        .collect();
    let made = profile(&data, &placement, &ask(line, 0.02));
    assert!(!made.heights.is_empty());
    for &y in &made.heights {
        assert!((y - 40.0).abs() < 0.01, "{y}");
    }
    assert!(made.steepest < 1e-3);
    let plan = earthwork(&data, &placement, &made, 8.0, Sides::default());
    assert!(!plan.any(), "flat ground isn't touched: {plan:?}");
}

#[test]
fn ground_gentle_enough_is_followed_and_only_rounded() {
    // A 4% slope, allowed 10%.
    let (data, placement) = terrain(|x, _| 40.0 + 0.04 * x);
    let made = profile(&data, &placement, &ask(straight(-60.0, 60.0), 0.1));
    for (h, g) in made.heights.iter().zip(&made.ground) {
        assert!((h - g).abs() < 0.05, "{h} over {g}");
    }
    assert!(made.within(0.1));
}

#[test]
fn a_hill_too_steep_is_cut_through_and_its_foot_filled_no_steeper_than_allowed() {
    // A ridge rising 1 in 4 to 10 high across the line, a track allowed 2%.
    let (data, placement) = terrain(|x, _| 30.0 + (10.0 - x.abs() * 0.25).max(0.0));
    let made = profile(&data, &placement, &ask(straight(-100.0, 100.0), 0.02));
    assert!(made.within(0.02), "{}", made.steepest);
    // It cuts the crest and fills either side of it, about as much.
    let top = made.height_at(100.0);
    assert!(top < 40.0 - 3.0, "crest cut: {top}");
    assert!(
        made.deepest_cut > 3.0 && made.highest_fill > 0.5,
        "{made:?}"
    );
    // Rounded: no kink where the grade changes (the change in slope
    // between neighbouring stations stays small).
    let slopes: Vec<f32> = made
        .along
        .windows(2)
        .zip(made.heights.windows(2))
        .map(|(s, h)| (h[1] - h[0]) / (s[1] - s[0]))
        .collect();
    let sharpest = slopes
        .windows(2)
        .map(|p| (p[1] - p[0]).abs())
        .fold(0.0, f32::max);
    assert!(sharpest < 0.01, "{sharpest}");
    // Laid, the ground along it is at its heights, with 1 in 2 sides.
    let mut shaped = data.clone();
    let plan = earthwork(&data, &placement, &made, 6.0, Sides::default());
    assert!(plan.cut > 0.0 && plan.fill > 0.0);
    write(&mut shaped, &plan);
    for x in [-60.0f32, -20.0, 0.0, 30.0, 70.0] {
        let y = placement.ground_y(&shaped, x, 0.0).unwrap();
        let want = made.height_at(x + 100.0);
        assert!((y - want).abs() < 0.1, "at {x}: {y}, wants {want}");
    }
    // The cut's side at the crest rises 1 in 2 from the strip's edge.
    let side = placement.ground_y(&shaped, 0.0, 3.0 + 4.0).unwrap();
    assert!(side <= top + 4.0 / SIDE_SLOPE + 0.7, "{side}");
}

#[test]
fn fixed_heights_are_kept_exactly() {
    let (data, placement) = terrain(|x, _| 30.0 + (10.0 - x.abs() * 0.25).max(0.0));
    let mut asked = ask(straight(-100.0, 100.0), 0.03);
    // The ends where they were clicked, on the ground, and a join in the
    // middle a little over the cut.
    asked.fixed = vec![(0.0, 30.0), (200.0, 30.0), (120.0, 32.0)];
    let made = profile(&data, &placement, &asked);
    assert!((made.height_at(0.0) - 30.0).abs() < 1e-4);
    assert!((made.height_at(200.0) - 30.0).abs() < 1e-4);
    assert!((made.height_at(120.0) - 32.0).abs() < 1e-4);
    assert!(made.within(0.03), "{}", made.steepest);
    // The line's own points get its heights.
    let points = made.points();
    assert_eq!(points.len(), 2);
    assert!((points[0].y - 30.0).abs() < 1e-4 && (points[1].y - 30.0).abs() < 1e-4);
}

#[test]
fn fixed_heights_too_steep_between_them_say_so() {
    let (data, placement) = terrain(|_, _| 30.0);
    let mut asked = ask(straight(-20.0, 20.0), 0.02);
    asked.fixed = vec![(0.0, 30.0), (40.0, 34.0)];
    let made = profile(&data, &placement, &asked);
    assert!(!made.within(0.02));
    assert!((made.height_at(0.0) - 30.0).abs() < 1e-4);
    assert!((made.height_at(40.0) - 34.0).abs() < 1e-4);
}

#[test]
fn the_earthwork_stays_within_the_strip_and_its_sides() {
    let (data, placement) = terrain(|x, _| 30.0 + (10.0 - x.abs() * 0.25).max(0.0));
    let made = profile(&data, &placement, &ask(straight(-100.0, 100.0), 0.02));
    let sides = Sides::default();
    let width = 8.0;
    let plan = earthwork(&data, &placement, &made, width, sides);
    let (size_x, _) = data.size();
    let reach = width / 2.0 + sides.reach(&placement);
    for &(index, _) in &plan.changes {
        let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
        let at = placement.to_world_xz(&data, grid);
        assert!(at.y.abs() <= reach + 2.0, "{at}");
    }
    // And the same ask gives the same plan.
    assert_eq!(plan, earthwork(&data, &placement, &made, width, sides));
    assert_eq!(
        made,
        profile(&data, &placement, &ask(straight(-100.0, 100.0), 0.02))
    );
}

#[test]
fn a_line_too_short_or_off_the_terrain_gives_nothing() {
    let (data, placement) = terrain(|_, _| 30.0);
    assert!(
        profile(&data, &placement, &ask(vec![Vec2::ZERO], 0.1))
            .heights
            .is_empty()
    );
    let off = straight(1000.0, 1100.0);
    assert!(
        profile(&data, &placement, &ask(off, 0.1))
            .heights
            .is_empty()
    );
}
