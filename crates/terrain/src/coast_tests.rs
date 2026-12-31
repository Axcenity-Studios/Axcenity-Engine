use super::*;
use axcenity_core::TerrainData;
use glam::Vec3;

/// A 257 × 257 terrain a unit between samples, 64 tall from Y -20: sea
/// floor at 2 for x < -20, rising 0.25 a unit to land at 12 by x = 20,
/// level beyond. Its water would be at 6, the waterline at x = -4.
fn shore_ground() -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -20.0, 0.0),
        size: Vec3::new(256.0, 64.0, 256.0),
    };
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..257 {
        for x in 0..257 {
            let world_x = x as f32 - 128.0;
            let y = 2.0 + ((world_x + 20.0) * 0.25).clamp(0.0, 10.0);
            heights[z * 257 + x] = (y + 20.0) / 64.0;
        }
    }
    (data, placement)
}

const WATER: f32 = 6.0;

/// A line along the waterline from z = -60 to 60: walking along +Z the
/// water (-X) is on its left.
fn line() -> Vec<Vec2> {
    vec![
        Vec2::new(-4.0, -60.0),
        Vec2::new(-4.0, 0.0),
        Vec2::new(-4.0, 60.0),
    ]
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

#[test]
fn a_beach_slopes_evenly_up_from_under_the_water_to_a_low_dune_at_its_width() {
    let (mut data, placement) = shore_ground();
    let coast = Coast::new(line(), Shore::Beach, WATER);
    let planned = apply(&mut data, &placement, &coast);
    assert!(planned.any());
    assert_eq!(planned.backwards, 0);
    assert!((planned.length - 120.0).abs() < 1.0, "{}", planned.length);
    let y = |x: f32| ground(&data, &placement, x, 0.0);
    // At the line (x = -4) the water's level; up 2.5 over the first 70%
    // of its 30 units inland; down 2 over 24 out.
    assert!((y(-4.0) - WATER).abs() < 0.05, "{}", y(-4.0));
    assert!((y(6.5) - (WATER + 1.25)).abs() < 0.05, "{}", y(6.5));
    assert!((y(17.0) - (WATER + 2.5)).abs() < 0.1, "{}", y(17.0));
    assert!((y(-16.0) - (WATER - 1.0)).abs() < 0.05, "{}", y(-16.0));
    // Then a low dune along its top, higher in some places than others.
    let crests: Vec<f32> = (-30..=30)
        .step_by(5)
        .map(|z| ground(&data, &placement, 26.0, z as f32))
        .collect();
    for &crest in &crests {
        assert!(crest > WATER + 3.2 && crest < WATER + 4.5, "{crests:?}");
    }
    let spread = crests.iter().fold(f32::MIN, |a, &b| a.max(b))
        - crests.iter().fold(f32::MAX, |a, &b| a.min(b));
    assert!(spread > 0.3, "{crests:?}");
    // Beyond its ends, the old ground again.
    let before = shore_ground().0;
    assert_eq!(
        ground(&data, &placement, 26.0, 110.0),
        ground(&before, &placement, 26.0, 110.0)
    );
    // Even: no step steeper than a dune's front between neighbours.
    for x in -30..40 {
        let rise = y(x as f32 + 1.0) - y(x as f32);
        assert!(rise.abs() < 0.6, "x {x}: {rise}");
    }
}

/// A beach tapers into the shore beside it toward its line's ends rather
/// than stopping square across its full width (2026-12-30 review).
#[test]
fn a_beach_narrows_toward_its_ends() {
    let (mut data, placement) = shore_ground();
    let coast = Coast::new(line(), Shore::Beach, WATER);
    apply(&mut data, &placement, &coast);
    let y = |x: f32, z: f32| ground(&data, &placement, x, z);
    // In the middle the beach is cut down to its top 17 units inland and
    // its dune at 26; near the ends the land as it was (12) comes nearer.
    for z in [-58.0, 58.0] {
        assert!(y(17.0, z) > y(17.0, 0.0) + 1.0, "{} at {z}", y(17.0, z));
        assert!(y(26.0, z) > y(26.0, 0.0) + 1.0, "{} at {z}", y(26.0, z));
    }
    // Half way to an end it's still its full width.
    assert!((y(17.0, 30.0) - y(17.0, 0.0)).abs() < 0.2);
    // Its line still meets the water at the water's level all along.
    assert!((y(-4.0, 55.0) - WATER).abs() < 0.3, "{}", y(-4.0, 55.0));
}

#[test]
fn the_water_side_is_found_from_the_ground_whichever_way_the_line_runs() {
    let (data, placement) = shore_ground();
    let forward = plan(&data, &placement, &Coast::new(line(), Shore::Beach, WATER));
    let mut back = line();
    back.reverse();
    let backward = plan(&data, &placement, &Coast::new(back, Shore::Beach, WATER));
    assert_ne!(forward.water_left, backward.water_left);
    let mut a = forward.ground.changes.clone();
    let mut b = backward.ground.changes.clone();
    a.sort_by_key(|c| c.0);
    b.sort_by_key(|c| c.0);
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(&b) {
        assert_eq!(a.0, b.0);
        assert!((a.1 - b.1).abs() < 1e-4);
    }
}

#[test]
fn a_cliff_stands_steeply_over_its_scree_from_its_foot_in_the_water_to_about_its_height() {
    let (mut data, placement) = shore_ground();
    let before = data.clone();
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 12.0;
    apply(&mut data, &placement, &coast);
    let (mut tops, mut edges) = (Vec::new(), Vec::new());
    for z in (-50..=50).step_by(5) {
        let y = |x: f32| ground(&data, &placement, x, z as f32);
        let top = (-16..=4).map(|x| y(x as f32)).fold(f32::MIN, f32::max);
        // About its height over the water: higher or lower along it.
        let (low, high) = (1.0 - CLIFF_TOP_VARIES, 1.0 + CLIFF_TOP_VARIES);
        assert!(
            top > WATER + 12.0 * low - 0.2 && top < WATER + 12.0 * high + 0.2,
            "z {z}: top {top}"
        );
        // A face steeper than 1.8 up for each across somewhere (its beds'
        // ledges and the blend over 3 by 3 samples take some off).
        let steepest = (-24..4)
            .map(|x| y(x as f32 + 1.0) - y(x as f32))
            .fold(f32::MIN, f32::max);
        assert!(steepest > 1.8, "z {z}: steepest {steepest}");
        // Its scree spreads out under the face, gentler than the face
        // somewhere up out of the water (fallen blocks lie out past it).
        let gentlest = (-24..4)
            .map(|x| (y(x as f32), y(x as f32 + 1.0) - y(x as f32)))
            .filter(|&(at, step)| at > WATER - 1.0 && step > 0.0)
            .map(|(_, step)| step)
            .fold(f32::MAX, f32::min);
        assert!(
            gentlest < steepest / 2.0,
            "z {z}: scree {gentlest}, face {steepest}"
        );
        // Its foot is under the water and the sea in front is dug to it.
        assert!(y(-30.0) <= WATER - CLIFF_FOOT + 0.05, "z {z}: {}", y(-30.0));
        tops.push(top);
        edges.push(
            (-30..10)
                .map(|x| x as f32)
                .find(|&x| y(x) > top - 1.0)
                .unwrap(),
        );
        // Inland it slopes gently back down to the old ground.
        let behind = y(30.0);
        assert!(behind >= ground(&before, &placement, 30.0, z as f32) - 1e-3);
        assert!(behind < top, "z {z}: {behind}");
    }
    let spread = |v: &[f32]| {
        v.iter().fold(f32::MIN, |a, &b| a.max(b)) - v.iter().fold(f32::MAX, |a, &b| a.min(b))
    };
    assert!(spread(&tops) > 1.5, "its top rises and falls: {tops:?}");
    assert!(spread(&edges) > 1.5, "its edge wanders: {edges:?}");
}

#[test]
fn blocks_fallen_from_a_cliff_lie_off_its_foot_some_out_of_the_water() {
    let (mut data, placement) = shore_ground();
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 12.0;
    apply(&mut data, &placement, &coast);
    let (mut out, mut under, mut all) = (0, 0, 0);
    for z in -50..=50 {
        for x in -24..=-12 {
            let y = ground(&data, &placement, x as f32, z as f32);
            all += 1;
            if y > WATER + 0.2 {
                out += 1;
            } else if y < WATER - CLIFF_FOOT + 0.3 {
                under += 1;
            }
        }
    }
    assert!(out > 10, "some stand out of the water: {out} of {all}");
    assert!(
        under > all / 2,
        "most of the sea in front is clear: {under} of {all}"
    );
}

#[test]
fn a_cliff_leaves_land_already_higher_than_its_top() {
    let (mut data, placement) = shore_ground();
    let original = data.clone();
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 4.0;
    apply(&mut data, &placement, &coast);
    for z in [-40.0, 0.0, 40.0] {
        for x in [16.0, 20.0, 30.0] {
            assert_eq!(
                ground(&data, &placement, x, z),
                ground(&original, &placement, x, z),
                "{x}, {z}"
            );
        }
    }
}

#[test]
fn a_cliff_dug_into_the_sea_leaves_high_land_past_its_ends() {
    // High land (another cliff's top) from z = 70 on, out over the water.
    let (mut data, placement) = shore_ground();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..257 {
        if z as f32 - 128.0 >= 70.0 {
            for x in 0..257 {
                heights[z * 257 + x] = (40.0 + 20.0) / 64.0;
            }
        }
    }
    let original = data.clone();
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 10.0;
    apply(&mut data, &placement, &coast);
    // (A 1 in 3 side rising from its sea floor cut a long ramp down
    // through land like this.)
    for z in [90.0, 100.0, 120.0] {
        for x in [-30.0, -10.0, 0.0, 10.0] {
            assert_eq!(
                ground(&data, &placement, x, z),
                ground(&original, &placement, x, z),
                "{x}, {z}"
            );
        }
    }
}

#[test]
fn a_coast_shaped_beside_an_earlier_cliff_leaves_its_land_and_eases_to_it() {
    let (mut data, placement) = shore_ground();
    // An earlier cliff along z = 40 to 120 (its blocks' land 20 either
    // side of it); this one runs to z = 60, so they overlap.
    let kept = Kept {
        curve: vec![Vec2::new(-4.0, 40.0), Vec2::new(-4.0, 120.0)],
        reach: 20.0,
    };
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 10.0;
    let mut planned = plan(&data, &placement, &coast);
    let original = data.clone();
    let changes = |planned: &CoastPlan, z: f32| {
        planned
            .ground
            .changes
            .iter()
            .filter(|&&(i, _)| ((i / 257) as f32 - 128.0 - z).abs() < 0.5)
            // (Within the earlier cliff's reach, if along it.)
            .filter(|&&(i, _)| z < 40.0 || ((i % 257) as f32 - 128.0 + 4.0).abs() <= 20.0)
            .count()
    };
    // (It would change the earlier cliff's land.)
    assert!(changes(&planned, 50.0) > 0);
    let near_far = |planned: &CoastPlan| changes(planned, -20.0);
    let before = near_far(&planned);
    keep(&mut planned, &data, &placement, &[kept]);
    write(&mut data, &planned);
    assert_eq!(changes(&planned, 50.0), 0);
    for z in [45.0, 50.0, 55.0] {
        for x in [-20.0, -10.0, 0.0, 10.0] {
            assert_eq!(
                ground(&data, &placement, x, z),
                ground(&original, &placement, x, z),
                "{x}, {z}"
            );
        }
    }
    // Away from it, shaped as planned: past the earlier cliff's end
    // (z < 40) it eases in over KEPT_EASE.
    assert_eq!(near_far(&planned), before);
    assert!(ground(&data, &placement, -10.0, 0.0) != ground(&original, &placement, -10.0, 0.0));
}

#[test]
fn a_cliff_has_a_narrow_strip_of_beach_at_its_foot_in_stretches() {
    let (mut data, placement) = shore_ground();
    let mut coast = Coast::new(line(), Shore::Cliff, WATER);
    coast.height = 20.0;
    coast.foot_paint = Some(2);
    apply(&mut data, &placement, &coast);
    // How many units across, out from the face, lie just over the water.
    let strip = |z: f32| {
        (0..200)
            .map(|i| -40.0 + i as f32 * 0.25)
            .filter(|&x| {
                let y = ground(&data, &placement, x, z);
                y > WATER + 0.1 && y < WATER + FOOT_BEACH_HIGH + 0.05
            })
            .count() as f32
            * 0.25
    };
    // (The line starts at z = -60.)
    let zs: Vec<f32> = (-40..=40).map(|z| z as f32).collect();
    let on = zs.iter().find(|&&z| foot_beach(z + 60.0) > 0.95);
    let off = zs.iter().find(|&&z| foot_beach(z + 60.0) == 0.0);
    let (Some(&on), Some(&off)) = (on, off) else {
        panic!("a stretch with a beach and one without");
    };
    assert!(strip(on) >= 2.0, "{on}: {}", strip(on));
    assert!(strip(off) < 1.5, "{off}: {}", strip(off));
    // Gravel over it, and none where there's no strip.
    let gravel = |z: f32| {
        (0..200)
            .map(|i| -40.0 + i as f32 * 0.25)
            .map(|x| {
                let grid = placement.to_grid(&data, x, z).round();
                data.paint()[grid.y as usize * 257 + grid.x as usize][2]
            })
            .max()
            .unwrap_or(0)
    };
    assert!(gravel(on) > 150, "{}", gravel(on));
    assert_eq!(gravel(off), 0);
}

#[test]
fn a_quay_is_level_over_the_water_and_deep_at_its_face() {
    let (mut data, placement) = shore_ground();
    let coast = Coast::new(line(), Shore::Quay, WATER);
    apply(&mut data, &placement, &coast);
    let y = |x: f32| ground(&data, &placement, x, 0.0);
    for x in [-3.0, 0.0, 2.0] {
        assert!(
            (y(x) - (WATER + QUAY_ABOVE)).abs() < 0.05,
            "x {x}: {}",
            y(x)
        );
    }
    for x in [-6.0, -8.0] {
        assert!(
            (y(x) - (WATER - QUAY_DEPTH)).abs() < 0.05,
            "x {x}: {}",
            y(x)
        );
    }
}

#[test]
fn a_beach_paints_sand_down_into_the_water_thinning_out_gradually_up_its_dune() {
    let (mut data, placement) = shore_ground();
    let mut coast = Coast::new(line(), Shore::Beach, WATER);
    coast.paint = Some(1);
    let planned = apply(&mut data, &placement, &coast);
    assert!(!planned.paint.is_empty());
    let sand = |x: f32, z: f32| {
        let grid = placement.to_grid(&data, x, z);
        data.paint()[grid.y as usize * 257 + grid.x as usize][1]
    };
    assert!(sand(-4.0, 0.0) > 200, "{}", sand(-4.0, 0.0));
    assert!(sand(-20.0, 0.0) > 200);
    assert!(sand(10.0, 0.0) > 240, "all sand up the slope");
    assert_eq!(sand(36.0, 0.0), 0, "none well past its dune");
    // Up its dune it thins out gradually: mostly part sand, not all or
    // nothing in patches.
    // (Along its full width: it narrows toward its ends.)
    let dune: Vec<u8> = (-30..30).map(|z| sand(26.0, z as f32)).collect();
    let part = dune.iter().filter(|&&s| s > 30 && s < 225).count();
    assert!(part > dune.len() / 2, "{dune:?}");
    for pair in dune.windows(2) {
        let step = (i32::from(pair[0]) - i32::from(pair[1])).abs();
        assert!(step < 90, "no hard edges: {dune:?}");
    }
    // A quay paints nothing.
    let (mut data, placement) = shore_ground();
    let mut quay = Coast::new(line(), Shore::Quay, WATER);
    quay.paint = Some(1);
    assert!(apply(&mut data, &placement, &quay).paint.is_empty());
}

#[test]
fn a_line_drawn_along_high_ground_is_counted_as_not_along_the_water() {
    let (data, placement) = shore_ground();
    let high = vec![Vec2::new(60.0, -40.0), Vec2::new(60.0, 40.0)];
    let planned = plan(&data, &placement, &Coast::new(high, Shore::Beach, WATER));
    assert!(planned.backwards > 0);
}

#[test]
fn shaping_the_same_coast_again_only_softens_its_rounded_edges_a_little() {
    for shore in Shore::ALL {
        let (mut data, placement) = shore_ground();
        let coast = Coast::new(line(), shore, WATER);
        apply(&mut data, &placement, &coast);
        let again = plan(&data, &placement, &coast);
        let most = again.ground.deepest_cut.max(again.ground.highest_fill);
        // A cliff's creases are blended into the ground round them, which
        // the first shaping changed: a little more again; its fallen
        // blocks, rounded off by the blend, are built up a little again.
        let least = if shore == Shore::Cliff { 1.0 } else { 0.3 };
        assert!(most < least, "{shore:?}: {most}");
    }
}

#[test]
fn a_line_with_one_point_does_nothing() {
    let (data, placement) = shore_ground();
    let coast = Coast::new(vec![Vec2::new(0.0, 0.0)], Shore::Beach, WATER);
    assert!(!plan(&data, &placement, &coast).any());
}
