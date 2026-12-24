//! How a terrain's ground lies against its water, for wet shores
//! (`TerrainLayer.ShoreWetness`, `docs/terrain.md`).
//!
//! Each sample gets its ground's height above the surface of the nearest
//! water (below 0 under it) and how far that water is across the ground.
//! Water is the terrain's flood (`Water` on, up to `WaterLevel`) and its
//! painted water, each cell at its own level. A sample is in water when
//! its ground is under the flood, or when one of the four cells round it
//! holds painted water; every other sample takes the level of the water
//! nearest it across the ground, out to `reach` units, found by sweeping
//! the grid twice (a chamfer distance transform, which carries each
//! sample's nearest water along with its distance). Samples with no water
//! that near are left [`DRY`].
//!
//! It all comes from the samples, never from the camera or the level of
//! detail drawn, so a wet band stays where it is however it's seen.

use axcenity_core::TerrainData;

use crate::Placement;

/// The height above water given to a sample with no water within reach.
pub const DRY: f32 = 1.0e4;

/// Each sample's height above the nearest water and how far off it is, in
/// units, row by row (X fastest). `flood` is the flood's surface (world Y)
/// while the terrain's `Water` is on. `None` when the terrain has no water.
pub fn shore_samples(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    reach: f32,
) -> Option<Vec<[f32; 2]>> {
    let (size_x, size_z) = data.size();
    if size_x == 0 || size_z == 0 || (flood.is_none() && !data.has_water()) {
        return None;
    }
    let bottom = placement.position.y;
    let tall = placement.size.y;
    let ground = |x: usize, z: usize| bottom + data.height(x as isize, z as isize) * tall;
    // The highest painted water in the cells round sample (x, z), world Y.
    let painted = |x: usize, z: usize| -> Option<f32> {
        let mut level: Option<f32> = None;
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            if x < dx || z < dz {
                continue;
            }
            if let Some(cell) = data.water_at(x - dx, z - dz) {
                let world = bottom + cell * tall;
                level = Some(level.map_or(world, |held: f32| held.max(world)));
            }
        }
        level
    };
    let count = size_x * size_z;
    // How far each sample is from its nearest water so far, and that
    // water's level.
    let mut distance = vec![f32::INFINITY; count];
    let mut level = vec![f32::NAN; count];
    let mut any = false;
    for z in 0..size_z {
        for x in 0..size_x {
            let at = z * size_x + x;
            let height = ground(x, z);
            let flooded = flood.filter(|&flood| height < flood);
            let found = match (flooded, painted(x, z)) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            };
            if let Some(found) = found {
                distance[at] = 0.0;
                level[at] = found;
                any = true;
            }
        }
    }
    if !any {
        return None;
    }
    let cell = placement.cell_size(data);
    let diagonal = cell.length();
    // Forward over the neighbours already passed, then back over the rest.
    let forward = [
        (-1isize, 0isize, cell.x),
        (0, -1, cell.y),
        (-1, -1, diagonal),
        (1, -1, diagonal),
    ];
    let backward = forward.map(|(dx, dz, step)| (-dx, -dz, step));
    let mut sweep = |order: &mut dyn Iterator<Item = (usize, usize)>,
                     steps: &[(isize, isize, f32); 4]| {
        for (x, z) in order {
            let at = z * size_x + x;
            for &(dx, dz, step) in steps {
                let (nx, nz) = (x as isize + dx, z as isize + dz);
                if nx < 0 || nz < 0 || nx >= size_x as isize || nz >= size_z as isize {
                    continue;
                }
                let from = nz as usize * size_x + nx as usize;
                let through = distance[from] + step;
                if through < distance[at] {
                    distance[at] = through;
                    level[at] = level[from];
                }
            }
        }
    };
    sweep(
        &mut (0..size_z).flat_map(|z| (0..size_x).map(move |x| (x, z))),
        &forward,
    );
    sweep(
        &mut (0..size_z)
            .rev()
            .flat_map(|z| (0..size_x).rev().map(move |x| (x, z))),
        &backward,
    );
    let reach = reach.max(0.0);
    let mut samples = Vec::with_capacity(count);
    for z in 0..size_z {
        for x in 0..size_x {
            let at = z * size_x + x;
            if distance[at] > reach || !level[at].is_finite() {
                samples.push([DRY, reach]);
            } else {
                samples.push([ground(x, z) - level[at], distance[at]]);
            }
        }
    }
    Some(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::NO_WATER;
    use glam::Vec3;

    /// A 33 × 33 terrain 32 units across (a unit between samples) and 10
    /// tall, sloping up along X from 0 to 8 units.
    fn ramp() -> (TerrainData, Placement) {
        let mut data = TerrainData::flat(33, 33, 0.0).expect("a size it takes");
        let all = data.bounds();
        let heights = data.heights_mut_in(all);
        for z in 0..33 {
            for x in 0..33 {
                heights[z * 33 + x] = x as f32 / 32.0 * 0.8;
            }
        }
        let placement = Placement {
            position: Vec3::new(16.0, 0.0, 16.0),
            size: Vec3::new(32.0, 10.0, 32.0),
        };
        (data, placement)
    }

    #[test]
    fn a_dry_terrain_has_no_shore() {
        let (data, placement) = ramp();
        assert!(shore_samples(&data, &placement, None, 20.0).is_none());
        // A flood under all its ground finds none either.
        assert!(shore_samples(&data, &placement, Some(-1.0), 20.0).is_none());
    }

    #[test]
    fn flooded_ground_is_below_and_the_bank_above_by_its_height_over_the_flood() {
        let (data, placement) = ramp();
        let samples = shore_samples(&data, &placement, Some(2.0), 20.0).expect("water");
        let at = |x: usize| samples[16 * 33 + x];
        // Ground at x = 4 is 1 unit high: a unit under the flood.
        assert!((at(4)[0] + 1.0).abs() < 1e-4, "{:?}", at(4));
        assert_eq!(at(4)[1], 0.0);
        // x = 12 is 3 units high, a unit above; the last sample under it
        // (x = 7; x = 8 is at the flood's height, not under it) is 5 off.
        assert!((at(12)[0] - 1.0).abs() < 1e-4, "{:?}", at(12));
        assert!((at(12)[1] - 5.0).abs() < 1e-4, "{:?}", at(12));
        // Past the reach: dry.
        assert_eq!(at(32), [DRY, 20.0]);
    }

    #[test]
    fn painted_water_wets_its_own_banks_at_its_own_level() {
        let (mut data, placement) = ramp();
        let all = data.bounds();
        let water = data.water_mut_in(all);
        water.fill(NO_WATER);
        // A pool in cell (20, 10) at 6 units, over ground at 5 to 5.25.
        water[10 * 33 + 20] = 0.6;
        let samples = shore_samples(&data, &placement, None, 10.0).expect("water");
        // Its corners are in it.
        let corner = samples[10 * 33 + 21];
        assert_eq!(corner[1], 0.0);
        assert!(
            (corner[0] - (21.0 / 32.0 * 8.0 - 6.0)).abs() < 1e-4,
            "{corner:?}"
        );
        // Three samples up the slope along +X: higher by 0.75, 3 units off.
        let up = samples[11 * 33 + 24];
        assert!((up[1] - 3.0).abs() < 1e-4, "{up:?}");
        assert!((up[0] - (24.0 / 32.0 * 8.0 - 6.0)).abs() < 1e-4, "{up:?}");
        // Twenty samples off, past the reach.
        assert_eq!(samples[10 * 33][0], DRY);
    }

    #[test]
    fn the_same_terrain_always_gives_the_same_field() {
        let (data, placement) = ramp();
        assert_eq!(
            shore_samples(&data, &placement, Some(3.0), 12.0),
            shore_samples(&data, &placement, Some(3.0), 12.0)
        );
    }
}
