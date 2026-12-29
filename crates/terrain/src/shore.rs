//! How a terrain's ground lies against its water, for wet shores
//! (`TerrainLayer.ShoreWetness`, `docs/terrain.md`).
//!
//! Each sample gets its ground's height above the surface of the nearest
//! water (below 0 under it) and how far that water is across the ground.
//! Water is the terrain's flood (`Water` on, up to `WaterLevel`) and its
//! painted water, each cell at its own level, and the WaterVolumes laid
//! over it (a sea or a lake as a box, [`shore_samples_beside`]). A sample
//! is in water when its ground is under the flood, when one of the four
//! cells round it holds painted water, or when its ground is inside a
//! volume's box under its top (a box's sides standing on dry land wet
//! nothing); every other sample takes the level of the water
//! nearest it across the ground, out to `reach` units, found by sweeping
//! the grid twice (a chamfer distance transform, which carries each
//! sample's nearest water along with its distance); one lower than that
//! water but not in it is as far over it as it is under (dry ground past a
//! river's bank, not ground under water), and none counts as less over it
//! than [`LEAST_RISE`] for each unit it is from it. Samples with no water
//! that near are left [`DRY`].
//!
//! It all comes from the samples, never from the camera or the level of
//! detail drawn, so a wet band stays where it is however it's seen.

use axcenity_core::water::StillVolume;
use axcenity_core::{TerrainData, Vector3};

use crate::Placement;

/// The height above water given to a sample with no water within reach.
pub const DRY: f32 = 1.0e4;

/// The least a sample out of the water counts as rising over it for each
/// unit it is from it: a wet shore reaches across flat ground no further
/// than up a 1 in 10 slope (on the second engine check, flat ground by a
/// river, a hair over or under its level, shone with water standing on it
/// in patches up to 15 units from the bank).
pub const LEAST_RISE: f32 = 0.1;

/// Each sample's height above the nearest water and how far off it is, in
/// units, row by row (X fastest). `flood` is the flood's surface (world Y)
/// while the terrain's `Water` is on. `None` when the terrain has no water.
pub fn shore_samples(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    reach: f32,
) -> Option<Vec<[f32; 2]>> {
    shore_samples_beside(data, placement, flood, &[], reach)
}

/// [`shore_samples`] with the water of `volumes` too: WaterVolumes over
/// the terrain, such as a sea laid as one big box against its coast.
pub fn shore_samples_beside(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    volumes: &[StillVolume],
    reach: f32,
) -> Option<Vec<[f32; 2]>> {
    let (size_x, size_z) = data.size();
    if size_x == 0 || size_z == 0 || (flood.is_none() && !data.has_water() && volumes.is_empty()) {
        return None;
    }
    let bottom = placement.position.y;
    let tall = placement.size.y;
    let ground = |x: usize, z: usize| bottom + data.height(x as isize, z as isize) * tall;
    let cell = placement.cell_size(data);
    let corner = placement.position - placement.size / 2.0;
    let boxes: Vec<(StillVolume, Vector3, Vector3)> = volumes
        .iter()
        .map(|volume| {
            let (min, max) = volume.bounds();
            (*volume, min, max)
        })
        .collect();
    // The highest volume water over sample (x, z)'s ground, world Y, if
    // its ground is in a volume's box under its top.
    let in_volume = |x: usize, z: usize, height: f32| -> Option<f32> {
        let point = Vector3::new(
            corner.x + x as f32 * cell.x,
            height,
            corner.z + z as f32 * cell.y,
        );
        boxes
            .iter()
            .filter(|(_, min, max)| {
                point.x >= min.x
                    && point.x <= max.x
                    && point.z >= min.z
                    && point.z <= max.z
                    && point.y >= min.y
                    && point.y <= max.y
            })
            .filter_map(|(volume, _, _)| volume.surface_over(point))
            .filter(|&top| top > height)
            .reduce(f32::max)
    };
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
            let found = [flooded, painted(x, z), in_volume(x, z, height)]
                .into_iter()
                .flatten()
                .reduce(f32::max);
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
                // Ground lower than the water beside it but not in it (past
                // a river's bank where it runs along a slope, or below a
                // pond held up by its rim) is dry land, as dry as ground
                // that far over the water, not under the water.
                // And ground near the water's level, flat for a long way
                // (a river's flood plain), is wet no further from it than
                // up a slope of LEAST_RISE.
                let above = ground(x, z) - level[at];
                let above = if distance[at] > 0.0 {
                    above.abs().max(distance[at] * LEAST_RISE)
                } else {
                    above
                };
                samples.push([above, distance[at]]);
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
        // Three samples up the slope along +X, 3 units off: level with it,
        // so counted as LEAST_RISE a unit off over it.
        let up = samples[11 * 33 + 24];
        assert!((up[1] - 3.0).abs() < 1e-4, "{up:?}");
        assert!((24.0 / 32.0 * 8.0 - 6.0_f32).abs() < 1e-4);
        assert!((up[0] - 3.0 * LEAST_RISE).abs() < 1e-4, "{up:?}");
        // Eight off and 1.25 over it: its own height.
        let higher = samples[11 * 33 + 29];
        assert!(
            (higher[0] - (29.0 / 32.0 * 8.0 - 6.0)).abs() < 1e-4,
            "{higher:?}"
        );
        // Twenty samples off, past the reach.
        assert_eq!(samples[10 * 33][0], DRY);
    }

    #[test]
    fn ground_lower_than_the_water_beside_it_is_dry_not_under_it() {
        let (mut data, placement) = ramp();
        let all = data.bounds();
        let water = data.water_mut_in(all);
        water.fill(NO_WATER);
        // A pond held up at 6 units in cell (20, 10), over ground at 5 to
        // 5.25: the ground down the slope from it is lower than it.
        water[10 * 33 + 20] = 0.6;
        let samples = shore_samples(&data, &placement, None, 10.0).expect("water");
        // Its corners are under it.
        assert!(samples[10 * 33 + 20][0] < 0.0);
        // Three samples down the slope, 1.75 under its level and 3 off:
        // 1.75 over it, as dry as the bank 1.75 up.
        let down = samples[10 * 33 + 17];
        assert!((down[1] - 3.0).abs() < 1e-4, "{down:?}");
        assert!(
            (down[0] - (6.0 - 17.0 / 32.0 * 8.0)).abs() < 1e-4,
            "{down:?}"
        );
    }
    #[test]
    fn flat_ground_at_the_waters_level_is_wet_only_near_it() {
        let (mut data, placement) = ramp();
        let all = data.bounds();
        let heights = data.heights_mut_in(all);
        heights.fill(0.2);
        let water = data.water_mut_in(all);
        water.fill(NO_WATER);
        // A pool level with the ground round it, in cell (16, 16).
        water[16 * 33 + 16] = 0.2;
        let samples = shore_samples(&data, &placement, None, 20.0).expect("water");
        // Five samples off along X: as if 0.5 over it.
        let off = samples[16 * 33 + 22];
        assert!((off[1] - 5.0).abs() < 1e-4, "{off:?}");
        assert!((off[0] - 5.0 * LEAST_RISE).abs() < 1e-4, "{off:?}");
    }

    /// A WaterVolume `size` units round `at`, turned `orientation`.
    fn sea(at: Vec3, size: Vec3, orientation: Vec3) -> StillVolume {
        use axcenity_core::{ClassName, Value, World};
        let mut world = World::new();
        let id = world.create(ClassName::WaterVolume).unwrap();
        let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
        world.set_property(id, "Position", v(at)).unwrap();
        world.set_property(id, "Size", v(size)).unwrap();
        world
            .set_property(id, "Orientation", v(orientation))
            .unwrap();
        StillVolume::of(world.get(id).unwrap()).expect("a usable box")
    }

    #[test]
    fn a_water_volume_laid_against_the_ground_wets_its_coast() {
        let (data, placement) = ramp();
        // A sea as a box from x -20 to 12 with its top at 3. The ramp rises
        // 0.25 a unit, so its waterline is at x = 12, the box's own side.
        let water = sea(
            Vec3::new(-4.0, 0.0, 16.0),
            Vec3::new(32.0, 6.0, 40.0),
            Vec3::ZERO,
        );
        assert!(shore_samples(&data, &placement, None, 20.0).is_none());
        let samples =
            shore_samples_beside(&data, &placement, None, &[water], 20.0).expect("its water");
        let at = |x: usize| samples[16 * 33 + x];
        // Ground at x = 4 is 1 high: 2 under the sea's top.
        assert!((at(4)[0] + 2.0).abs() < 1e-4, "{:?}", at(4));
        assert_eq!(at(4)[1], 0.0);
        // Inside the box's footprint but over its top (x = 12 is at its
        // top, x = 13 above it): the bank, by its height over the sea,
        // its distance from the last sample under it.
        assert!((at(16)[0] - 1.0).abs() < 1e-4, "{:?}", at(16));
        assert!((at(16)[1] - 5.0).abs() < 1e-4, "{:?}", at(16));
        // The same as a flood to 3 would give.
        let flooded = shore_samples(&data, &placement, Some(3.0), 20.0).unwrap();
        assert_eq!(samples, flooded);
    }

    #[test]
    fn a_volumes_sides_on_dry_land_and_ground_under_its_floor_wet_nothing() {
        let (data, placement) = ramp();
        // Its top at 1.5 (x = 6 on the ramp), but it only reaches x = 2:
        // the ground beyond is dry however low.
        let short = sea(
            Vec3::new(-9.0, 0.0, 16.0),
            Vec3::new(22.0, 3.0, 40.0),
            Vec3::ZERO,
        );
        let samples = shore_samples_beside(&data, &placement, None, &[short], 30.0).unwrap();
        assert_eq!(samples[16 * 33][1], 0.0, "x = 0 is in it");
        assert!(samples[16 * 33 + 4][1] > 0.0, "x = 4 is past its side");
        // A box floating over the ground, its floor above it: no water
        // touches the terrain at all.
        let floating = sea(
            Vec3::new(16.0, 20.0, 16.0),
            Vec3::new(40.0, 4.0, 40.0),
            Vec3::ZERO,
        );
        assert!(shore_samples_beside(&data, &placement, None, &[floating], 20.0).is_none());
    }

    #[test]
    fn a_turned_volume_wets_only_what_its_turned_footprint_covers() {
        let (data, placement) = ramp();
        // Turned 45° about Y: a diamond round (0, 16) reaching 8 * √2 along
        // X, with its top at 3 over everything.
        let turned = sea(
            Vec3::new(0.0, 0.0, 16.0),
            Vec3::new(16.0, 6.0, 16.0),
            Vec3::new(0.0, 45.0, 0.0),
        );
        let samples = shore_samples_beside(&data, &placement, None, &[turned], 40.0).unwrap();
        assert_eq!(
            samples[16 * 33 + 11][1],
            0.0,
            "x = 11 at the diamond's middle row is in it"
        );
        assert!(
            samples[(16 + 8) * 33 + 4][1] > 0.0,
            "z = 24 at x = 4 is past its side"
        );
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
