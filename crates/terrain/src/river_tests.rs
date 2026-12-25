use super::*;
use axcenity_core::NO_WATER;

/// A 257-sample terrain, 2 units between samples, 100 units of height,
/// falling along +X by `fall` units for every unit across, with a bump
/// `bump` units high (0 for none) across it at x = 40, and its middle at
/// world Y 50.
fn valley(fall: f32, bump: f32) -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(512.0, 100.0, 512.0),
    };
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 * 2.0 - 256.0;
            let hump = bump * (-((world_x - 40.0) / 12.0).powi(2)).exp();
            heights[z * size_x + x] = placement.height_of(50.0 - world_x * fall + hump);
        }
    }
    (data, placement)
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

/// The painted water's level over world (`x`, `z`), world Y.
fn water(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> Option<f32> {
    let grid = placement.to_grid(data, x, z);
    data.water_at(grid.x as usize, grid.y as usize)
        .map(|level| placement.world_y(level))
}

fn straight(from: f32, to: f32) -> River {
    River::new(vec![Vec2::new(from, 0.0), Vec2::new(to, 0.0)])
}

#[test]
fn a_river_down_a_slope_is_dug_in_with_water_that_falls_smoothly() {
    let (mut data, placement) = valley(0.05, 0.0);
    let before = data.clone();
    let river = straight(-150.0, 150.0);
    let planned = plan(&data, &placement, &river);
    let applied = apply(&mut data, &placement, &river);
    assert_eq!(planned, applied, "the preview is what's made");
    assert!(!applied.reversed);
    assert!(applied.ground.cut > 0.0);
    assert!(applied.fall > 10.0, "{}", applied.fall);
    let mut last = f32::INFINITY;
    for x in (-130..=130).step_by(2) {
        let x = x as f32;
        let level = water(&data, &placement, x, 0.0).expect("water down the middle");
        // Below the old ground, by about the bank's height.
        let old = ground(&before, &placement, x, 0.0);
        assert!(
            level < old && level > old - 1.5,
            "water at {x}: {level}, ground {old}"
        );
        // The bed is under it, deepest in the middle.
        let bed = ground(&data, &placement, x, 0.0);
        assert!((level - bed - river.depth).abs() < 0.3, "bed at {x}: {bed}");
        // It never rises downstream, and falls a cell's worth at most from
        // cell to cell (no steps).
        assert!(level <= last + 1e-4, "water rises at {x}");
        assert!(last == f32::INFINITY || last - level < 0.25, "step at {x}");
        last = level;
    }
    // Shallower towards the banks, and dry at their top.
    let bed = |z: f32| ground(&data, &placement, 0.0, z);
    assert!(bed(0.0) < bed(4.0) && bed(4.0) < bed(6.5));
    assert!(water(&data, &placement, 0.0, 9.0).is_none());
    // Far away nothing changed.
    assert_eq!(
        ground(&before, &placement, 0.0, 60.0),
        ground(&data, &placement, 0.0, 60.0)
    );
}

#[test]
fn a_river_drawn_uphill_still_runs_downhill() {
    let (data, placement) = valley(0.05, 0.0);
    let down = plan(&data, &placement, &straight(-100.0, 100.0));
    let up = plan(&data, &placement, &straight(100.0, -100.0));
    assert!(up.reversed && !down.reversed);
    assert!((up.fall - down.fall).abs() < 1e-3);
    assert_eq!(up.ground.changes.len(), down.ground.changes.len());
}

#[test]
fn a_river_cuts_through_a_rise_instead_of_climbing_it() {
    // A ridge 8 units high across the slope at x = 40.
    let (mut data, placement) = valley(0.05, 8.0);
    let before = data.clone();
    apply(&mut data, &placement, &straight(-120.0, 120.0));
    let upstream = water(&data, &placement, 20.0, 0.0).unwrap();
    let over = water(&data, &placement, 40.0, 0.0).unwrap();
    let downstream = water(&data, &placement, 60.0, 0.0).unwrap();
    assert!(upstream >= over && over >= downstream);
    // The ridge was cut well down to let it through.
    let cut = ground(&before, &placement, 40.0, 0.0) - ground(&data, &placement, 40.0, 0.0);
    assert!(cut > 8.0, "{cut}");
}

#[test]
fn where_the_land_beside_is_lower_the_banks_are_built_up() {
    // Across a slope falling to -Z, so the land on the low side is below
    // the water: the river stays on a bank, not spilling out.
    let (mut data, placement) = valley(0.0, 0.0);
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        let world_z = z as f32 * 2.0 - 256.0;
        for x in 0..size_x {
            heights[z * size_x + x] = placement.height_of(50.0 + world_z * 0.2);
        }
    }
    let before = data.clone();
    let planned = apply(&mut data, &placement, &straight(-80.0, 80.0));
    assert!(planned.ground.fill > 0.0);
    let level = water(&data, &placement, 0.0, 0.0).unwrap();
    // The low side's bank top is at least as high as the water.
    let bank = ground(&data, &placement, 0.0, -8.0);
    assert!(bank >= level, "bank {bank}, water {level}");
    assert!(bank > ground(&before, &placement, 0.0, -8.0));
    // No water outside the channel.
    assert!(water(&data, &placement, 0.0, -12.0).is_none());
}

#[test]
fn too_short_a_line_or_one_off_the_terrain_does_nothing() {
    let (data, placement) = valley(0.05, 0.0);
    assert!(!plan(&data, &placement, &straight(0.0, 1.0)).any());
    assert!(!plan(&data, &placement, &River::new(vec![Vec2::ZERO])).any());
    assert!(!plan(&data, &placement, &straight(900.0, 1200.0)).any());
    assert_eq!(data.water().iter().filter(|&&w| w != NO_WATER).count(), 0);
}
