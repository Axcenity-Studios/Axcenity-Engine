use super::*;
use axcenity_core::TerrainData;
use glam::Vec3;

/// A 257 × 257 terrain a unit between samples, 64 tall from Y -32, flat
/// at Y 0 (as a new terrain is).
fn plain() -> (TerrainData, Placement) {
    let data = TerrainData::flat(257, 257, 0.5).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -32.0, 0.0),
        size: Vec3::new(256.0, 64.0, 256.0),
    };
    (data, placement)
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

/// A line across the plain at x = 60, from z = -40 to 40: the side
/// toward +X, the nearer edge, is the smaller one.
fn line() -> Vec<Vec2> {
    vec![
        Vec2::new(60.0, -40.0),
        Vec2::new(62.0, 0.0),
        Vec2::new(60.0, 40.0),
    ]
}

#[test]
fn the_sea_goes_on_the_side_by_the_nearer_edge_and_never_raises_the_ground() {
    let (mut data, placement) = plain();
    let sea = plan(&data, &placement, &line(), false).unwrap();
    // Walking along +Z, +X is on the right.
    assert!(!sea.sea_left);
    assert!(
        (sea.water - (0.0 - BELOW_LAND)).abs() < 1e-3,
        "{}",
        sea.water
    );
    assert!(sea.share > 0.2 && sea.share < 0.3, "{}", sea.share);
    assert!(
        sea.ground
            .changes
            .iter()
            .all(|&(i, h)| h <= data.heights()[i])
    );
    crate::grade::write(&mut data, &sea.ground);
    // Under the water just past the line, deep further out; the land
    // side as it was, past the line's ends too (it's carried on).
    let y = |x: f32, z: f32| ground(&data, &placement, x, z);
    // A bank down from the line, not a step: no fall of more than 1 unit
    // between samples 2 apart.
    for x in (62..62 + SHORE_BANK as i32).step_by(2) {
        let (a, b) = (y(x as f32, -100.0), y(x as f32 + 2.0, -100.0));
        assert!(a - b < 1.0, "{a} then {b} at x {x}");
    }
    let past = 62.0 + SHORE_BANK + 2.0;
    assert!(
        y(past, 0.0) < sea.water - SHORE_DEPTH + 0.1,
        "{}",
        y(past, 0.0)
    );
    assert!(
        (y(126.0, 0.0) - (sea.water - SEA_DEPTH)).abs() < 0.05,
        "{}",
        y(126.0, 0.0)
    );
    assert!((y(126.0, 110.0) - (sea.water - SEA_DEPTH)).abs() < 0.05);
    assert!((y(50.0, 0.0)).abs() < 1e-3);
    assert!((y(40.0, -120.0)).abs() < 1e-3);
}

#[test]
fn swap_puts_the_sea_on_the_other_side() {
    let (data, placement) = plain();
    let sea = plan(&data, &placement, &line(), true).unwrap();
    assert!(sea.sea_left);
    assert!(sea.share > 0.7, "{}", sea.share);
}

#[test]
fn with_even_sides_the_sea_takes_the_lower_one() {
    let (mut data, placement) = plain();
    // Ground falling gently toward -X.
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..257 {
        for x in 0..257 {
            heights[z * 257 + x] = (32.0 + (x as f32 - 128.0) * 0.02) / 64.0;
        }
    }
    let middle = vec![Vec2::new(0.0, -50.0), Vec2::new(0.0, 50.0)];
    let sea = plan(&data, &placement, &middle, false).unwrap();
    // -X is on the left walking along +Z.
    assert!(sea.sea_left);
}

#[test]
fn the_outline_follows_the_line_out_to_the_edges_and_round_the_sea_side() {
    let (data, placement) = plain();
    let sea = plan(&data, &placement, &line(), false).unwrap();
    let outline = &sea.outline;
    // Carried on to the edges at z = -128 and 128, then round the two
    // corners at x = 128.
    assert_eq!(outline.len(), 3 + 2 + 2, "{outline:?}");
    assert!((outline[0].y + 128.0).abs() < 1e-3, "{outline:?}");
    assert!((outline[4].y - 128.0).abs() < 1e-3, "{outline:?}");
    assert!(
        outline[5..].iter().all(|p| (p.x - 128.0).abs() < 1e-3),
        "{outline:?}"
    );
}

#[test]
fn a_short_line_or_one_off_the_terrain_makes_no_sea() {
    let (data, placement) = plain();
    assert!(plan(&data, &placement, &[Vec2::new(0.0, 0.0)], false).is_none());
    assert!(plan(&data, &placement, &[Vec2::ZERO, Vec2::new(0.2, 0.0)], false).is_none());
    let off = [Vec2::new(400.0, 0.0), Vec2::new(400.0, 50.0)];
    assert!(plan(&data, &placement, &off, false).is_none());
}
