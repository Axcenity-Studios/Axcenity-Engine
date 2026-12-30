use super::*;
use glam::Vec3;

/// A 129-sample terrain, 1 unit between samples, 100 units of height,
/// sloping up along +X by 1 in 3 from world Y 30 at X = 0.
fn bank() -> (TerrainData, Placement) {
    bank_of(1.0 / 3.0)
}

/// The same, sloping up by `rise` units for every unit across.
fn bank_of(rise: f32) -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(128.0, 100.0, 128.0),
    };
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 - 64.0;
            heights[z * size_x + x] = placement.height_of(30.0 + world_x * rise);
        }
    }
    (data, placement)
}

/// Paints water at world Y 30 on the cells in `xs` by `zs` that are under
/// it, as the Lake brush would, keeping a copy in `recorder` if given.
fn paint(
    data: &mut TerrainData,
    placement: &Placement,
    xs: std::ops::Range<usize>,
    zs: std::ops::Range<usize>,
    recorder: Option<&mut EditRecorder>,
) {
    let rect = SampleRect::new(xs.start, zs.start, xs.end, zs.end);
    if let Some(recorder) = recorder {
        recorder.before_change(data, rect);
    }
    let level = placement.height_of(30.0);
    let size_x = data.size().0;
    let under: Vec<(usize, usize)> = zs
        .clone()
        .flat_map(|z| xs.clone().map(move |x| (x, z)))
        .filter(|&(x, z)| data.height(x as isize, z as isize) < level)
        .collect();
    let water = data.water_mut_in(rect);
    for (x, z) in under {
        water[z * size_x + x] = level;
    }
}

fn moved(before: &TerrainData, after: &TerrainData, x: usize, z: usize) -> f32 {
    after.height(x as isize, z as isize) - before.height(x as isize, z as isize)
}

#[test]
fn a_new_lakes_bank_moves_a_little_by_its_waterline_and_nowhere_else() {
    let (mut data, placement) = bank();
    let mut recorder = EditRecorder::new();
    paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
    let before = data.clone();
    let count = roughen_new_waterline(
        &mut data,
        &placement,
        Waterline::River,
        None,
        &mut recorder,
        |_, _| false,
    );
    assert!(count > 40, "only {count} samples moved");
    let most = RAGGED_HEIGHT / placement.size.y + 1e-6;
    let mut ups = 0;
    let mut downs = 0;
    for z in 0..129 {
        for x in 0..129 {
            let by = moved(&before, &data, x, z);
            assert!(by.abs() <= most, "({x}, {z}) moved {by}");
            if by.abs() < 1e-7 {
                continue;
            }
            // Within the reach of the new water, by its waterline at X 64.
            assert!((28..92).contains(&z), "({x}, {z}) is far from the water");
            let off = (before.height(x as isize, z as isize) - placement.height_of(30.0)).abs();
            assert!(
                off * placement.size.y < RAGGED_BAND,
                "({x}, {z}) is off the bank's face"
            );
            if by > 0.0 {
                ups += 1;
            } else {
                downs += 1;
            }
        }
    }
    assert!(ups > 5 && downs > 5, "{ups} up, {downs} down");
}

#[test]
fn the_roughened_bank_is_undone_with_the_lake() {
    let (mut data, placement) = bank();
    let original = data.clone();
    let mut recorder = EditRecorder::new();
    paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
    roughen_new_waterline(
        &mut data,
        &placement,
        Waterline::River,
        None,
        &mut recorder,
        |_, _| false,
    );
    let edit = recorder.finish(&data).unwrap();
    edit.undo(&mut data);
    assert_eq!(data.heights(), original.heights());
    assert!(data.water_at(50, 50).is_none());
}

#[test]
fn the_shore_of_water_already_there_stays_as_it_was() {
    for kind in [Waterline::River, Waterline::Lake] {
        let (mut data, placement) = bank();
        // A lake painted earlier along z 30..60, then the step adds 60..90.
        paint(&mut data, &placement, 20..80, 30..60, None);
        let mut recorder = EditRecorder::new();
        paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
        let before = data.clone();
        let count =
            roughen_new_waterline(&mut data, &placement, kind, None, &mut recorder, |_, _| {
                false
            });
        assert!(count > 10, "only {count} samples moved");
        for z in 0..60 + RAGGED_KEEP {
            for x in 0..129 {
                assert_eq!(
                    moved(&before, &data, x, z),
                    0.0,
                    "({x}, {z}) by the old water moved"
                );
            }
        }
    }
}

#[test]
fn a_step_that_adds_no_water_leaves_the_ground() {
    let (mut data, placement) = bank();
    paint(&mut data, &placement, 20..80, 30..90, None);
    // Painting the same water again adds nothing.
    let mut recorder = EditRecorder::new();
    paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
    let before = data.clone();
    assert_eq!(
        roughen_new_waterline(
            &mut data,
            &placement,
            Waterline::River,
            None,
            &mut recorder,
            |_, _| false
        ),
        0
    );
    assert_eq!(data.heights(), before.heights());
}

#[test]
fn ground_under_or_beside_a_part_stays_as_it_was() {
    for kind in [Waterline::River, Waterline::Lake] {
        let (mut data, placement) = bank();
        let mut recorder = EditRecorder::new();
        paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
        let before = data.clone();
        // A ferry slip's box over the waterline from Z -10 to 0 (z 54..64).
        let slip = |at: Vec2, _: f32| (-10.0..=0.0).contains(&at.y);
        roughen_new_waterline(&mut data, &placement, kind, None, &mut recorder, slip);
        for z in 54..=64 {
            for x in 0..129 {
                assert_eq!(
                    moved(&before, &data, x, z),
                    0.0,
                    "({x}, {z}) under the slip moved"
                );
            }
        }
        assert!((0..129).any(|z| moved(&before, &data, 64, z) != 0.0));
    }
}

#[test]
fn ground_a_road_laid_stays_as_it_was() {
    for kind in [Waterline::River, Waterline::Lake] {
        let (mut data, placement) = bank();
        // A road laid across the waterline at z 70.
        let size_x = data.size().0;
        for x in 0..129 {
            let index = (70 * size_x + x) as u32;
            let sample = axcenity_core::kept_ground::KeptSample::default();
            data.kept_ground_mut().samples.insert(index, sample);
        }
        let mut recorder = EditRecorder::new();
        paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
        let before = data.clone();
        roughen_new_waterline(&mut data, &placement, kind, None, &mut recorder, |_, _| {
            false
        });
        for z in 70 - RAGGED_KEEP..=70 + RAGGED_KEEP {
            for x in 0..129 {
                assert_eq!(
                    moved(&before, &data, x, z),
                    0.0,
                    "({x}, {z}) by the road moved"
                );
            }
        }
    }
}

#[test]
fn the_same_lake_gets_the_same_bank() {
    let run = || {
        let (mut data, placement) = bank();
        let mut recorder = EditRecorder::new();
        paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
        roughen_new_waterline(
            &mut data,
            &placement,
            Waterline::River,
            None,
            &mut recorder,
            |_, _| false,
        );
        data.heights().to_vec()
    };
    assert_eq!(run(), run());
}

/// Each cell with water that ends over air rather than the ground beside a
/// dry neighbour (the two corners they share under its water), and that
/// neighbour.
fn steps(data: &TerrainData) -> Vec<((usize, usize), (usize, usize))> {
    let (size_x, size_z) = data.size();
    let h = |x: usize, z: usize| data.height(x as isize, z as isize);
    let mut found = Vec::new();
    for z in 0..size_z - 1 {
        for x in 0..size_x - 1 {
            let Some(wet) = data.water_at(x, z) else {
                continue;
            };
            for (nx, nz, a, b) in [
                (x.wrapping_sub(1), z, (x, z), (x, z + 1)),
                (x + 1, z, (x + 1, z), (x + 1, z + 1)),
                (x, z.wrapping_sub(1), (x, z), (x + 1, z)),
                (x, z + 1, (x, z + 1), (x + 1, z + 1)),
            ] {
                if nx < size_x - 1
                    && nz < size_z - 1
                    && data.water_at(nx, nz).is_none()
                    && h(a.0, a.1).min(h(b.0, b.1)) < wet - 1e-6
                {
                    found.push(((x, z), (nx, nz)));
                }
            }
        }
    }
    found
}

#[test]
fn the_water_still_ends_where_it_meets_the_ground() {
    // A gentle bank, so the ground next to the water is close enough over
    // it for the bumps to take it under.
    let (mut data, placement) = bank_of(0.08);
    let mut recorder = EditRecorder::new();
    paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
    // (The test's rectangle of water ends square at its sides: those are
    // the steps there already.)
    let was = steps(&data);
    roughen_new_waterline(
        &mut data,
        &placement,
        Waterline::River,
        None,
        &mut recorder,
        |_, _| false,
    );
    let new: Vec<_> = steps(&data)
        .into_iter()
        .filter(|s| !was.contains(s))
        .collect();
    assert!(new.is_empty(), "new steps at {new:?}");
}

#[test]
fn the_floods_shore_stays_as_it_was() {
    let (mut data, placement) = bank();
    let mut recorder = EditRecorder::new();
    paint(&mut data, &placement, 20..80, 30..90, Some(&mut recorder));
    let before = data.clone();
    // A flood 0.5 units under the lake.
    roughen_new_waterline(
        &mut data,
        &placement,
        Waterline::River,
        Some(29.5),
        &mut recorder,
        |_, _| false,
    );
    let under = placement.height_of(29.5 + RAGGED_BAND);
    for z in 0..129 {
        for x in 0..129 {
            if before.height(x as isize, z as isize) < under {
                assert_eq!(
                    moved(&before, &data, x, z),
                    0.0,
                    "({x}, {z}) by the flood moved"
                );
            }
        }
    }
}

/// Where, along +X, row `z`'s ground rises through world Y 30 (the lake's
/// level), in world units.
fn edge_x(data: &TerrainData, placement: &Placement, z: usize) -> f32 {
    let level = placement.height_of(30.0);
    let h = |x: usize| data.height(x as isize, z as isize);
    let x = (1..129)
        .find(|&x| h(x) >= level && h(x - 1) < level)
        .unwrap();
    let t = (level - h(x - 1)) / (h(x) - h(x - 1));
    x as f32 - 1.0 + t - 64.0
}

/// Paints water at world Y 30 on every cell in `xs` by `zs`, over the
/// ground or under it, as the Lake brush paints its circle.
fn paint_all(
    data: &mut TerrainData,
    placement: &Placement,
    xs: std::ops::Range<usize>,
    zs: std::ops::Range<usize>,
    recorder: &mut EditRecorder,
) {
    let rect = SampleRect::new(xs.start, zs.start, xs.end, zs.end);
    recorder.before_change(data, rect);
    let level = placement.height_of(30.0);
    let size_x = data.size().0;
    let water = data.water_mut_in(rect);
    for z in zs {
        for x in xs.clone() {
            water[z * size_x + x] = level;
        }
    }
}

#[test]
fn a_lakes_edge_moves_across_its_bank_by_the_same_distance_however_steep() {
    for rise in [0.2, 1.0] {
        let (mut data, placement) = bank_of(rise);
        let mut recorder = EditRecorder::new();
        paint_all(&mut data, &placement, 20..80, 10..120, &mut recorder);
        let before = data.clone();
        roughen_new_waterline(
            &mut data,
            &placement,
            Waterline::Lake,
            None,
            &mut recorder,
            |_, _| false,
        );
        let shifts: Vec<f32> = (20..110)
            .map(|z| edge_x(&data, &placement, z) - edge_x(&before, &placement, z))
            .collect();
        let most_in = shifts.iter().copied().fold(0.0, f32::min);
        let most_out = shifts.iter().copied().fold(0.0, f32::max);
        // Out (a bay up the bank) and in (a point), each by about a unit
        // or more, and never past the shift.
        assert!(
            most_out > 0.8 && most_in < -0.8,
            "1 in {}: {most_in} to {most_out}",
            1.0 / rise
        );
        assert!(
            most_out <= LAKE_SHIFT + 0.3 && most_in >= -LAKE_SHIFT - 0.3,
            "1 in {}: {most_in} to {most_out}",
            1.0 / rise
        );
        let new: Vec<_> = steps(&data)
            .into_iter()
            .filter(|s| !steps(&before).contains(s))
            .collect();
        assert!(new.is_empty(), "new steps at {new:?}");
    }
}
