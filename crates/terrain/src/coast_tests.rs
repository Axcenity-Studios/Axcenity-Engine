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
fn a_beach_is_one_even_slope_from_under_the_water_up_its_width() {
    let (mut data, placement) = shore_ground();
    let coast = Coast::new(line(), Shore::Beach, WATER);
    let planned = apply(&mut data, &placement, &coast);
    assert!(planned.any());
    assert_eq!(planned.backwards, 0);
    assert!((planned.length - 120.0).abs() < 1.0, "{}", planned.length);
    let y = |x: f32| ground(&data, &placement, x, 0.0);
    // At the line the water's level; up 2.5 over 30 units inland; down 2
    // over 24 out.
    assert!((y(-4.0) - WATER).abs() < 0.05, "{}", y(-4.0));
    assert!((y(11.0) - (WATER + 1.25)).abs() < 0.05, "{}", y(11.0));
    assert!((y(26.0) - (WATER + 2.5)).abs() < 0.1, "{}", y(26.0));
    assert!((y(-16.0) - (WATER - 1.0)).abs() < 0.05, "{}", y(-16.0));
    // Beyond its ends, the old ground again.
    let before = shore_ground().0;
    assert_eq!(
        ground(&data, &placement, 26.0, 110.0),
        ground(&before, &placement, 26.0, 110.0)
    );
    // Even: no step bigger than its slope between neighbours.
    for x in -30..40 {
        let rise = y(x as f32 + 1.0) - y(x as f32);
        assert!(rise.abs() < 0.3, "x {x}: {rise}");
    }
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
        // A face steeper than two up for each across somewhere.
        let steepest = (-24..4)
            .map(|x| y(x as f32 + 1.0) - y(x as f32))
            .fold(f32::MIN, f32::max);
        assert!(steepest > 2.0, "z {z}: steepest {steepest}");
        // Its scree spreads out under the face: gentler near the water.
        let edge = (-30..10)
            .map(|x| x as f32)
            .find(|&x| y(x) > WATER - 1.0)
            .unwrap();
        assert!(y(edge + 1.0) - y(edge) < 1.5, "z {z}: scree at {edge}");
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
fn a_beach_paints_sand_down_into_the_water_and_in_patches_at_its_top() {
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
    assert_eq!(sand(40.0, 0.0), 0, "none past its top");
    // Its top third in patches: some sand, some not.
    let top: Vec<u8> = (-50..50).map(|z| sand(20.0, z as f32)).collect();
    assert!(
        top.iter().any(|&s| s > 100) && top.iter().any(|&s| s < 30),
        "{top:?}"
    );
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
        assert!(most < 0.3, "{shore:?}: {most}");
    }
}

#[test]
fn a_line_with_one_point_does_nothing() {
    let (data, placement) = shore_ground();
    let coast = Coast::new(vec![Vec2::new(0.0, 0.0)], Shore::Beach, WATER);
    assert!(!plan(&data, &placement, &coast).any());
}
