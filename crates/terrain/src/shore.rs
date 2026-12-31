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

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex};

use axcenity_core::water::StillVolume;
use axcenity_core::{SampleRect, TerrainData, Vector3};

use crate::Placement;

/// The height above water given to a sample with no water within reach.
pub const DRY: f32 = 1.0e4;

/// The least a sample out of the water counts as rising over it for each
/// unit it is from it: a wet shore reaches across flat ground no further
/// than up a 1 in 10 slope (on the second engine check, flat ground by a
/// river, a hair over or under its level, shone with water standing on it
/// in patches up to 15 units from the bank).
pub const LEAST_RISE: f32 = 0.1;

/// How far a sample with no water within reach counts as being from it:
/// further than any rule asks about.
pub const FAR_FROM_WATER: f32 = 1.0e9;

/// The most units from the water a layer's rule looks
/// (`TerrainLayer.MaxWaterDistance`, [`WaterDistances`]).
pub const MOST_WATER_REACH: f32 = 64.0;

/// How far each sample is from the terrain's own water (its flood and its
/// painted water) across the ground, in units: 0 in it, and
/// [`FAR_FROM_WATER`] past `reach`. The TerrainLayer rules that keep to
/// the water or away from it (`MinWaterDistance`, `MaxWaterDistance`) read
/// it: mud along a lake's bank, rock kept back from it.
pub struct WaterDistances {
    /// Changes whenever the distances can have.
    pub key: u64,
    size_x: usize,
    distances: Vec<f32>,
}

impl PartialEq for WaterDistances {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl std::fmt::Debug for WaterDistances {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WaterDistances")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// The last few fields made, so the many asking for the same terrain's
/// each frame (its weights, its grass, footsteps) share one.
static KEPT: Mutex<Vec<Arc<WaterDistances>>> = Mutex::new(Vec::new());
const KEEP: usize = 4;

impl WaterDistances {
    /// `data`'s distances out to `reach` units (at most
    /// [`MOST_WATER_REACH`]), `flood` its flood's surface (world Y) while
    /// its `Water` is on. `None` with no water at all. The same terrain,
    /// water and reach give the one kept before.
    pub fn of(
        data: &TerrainData,
        placement: &Placement,
        flood: Option<f32>,
        reach: f32,
    ) -> Option<Arc<WaterDistances>> {
        if flood.is_none() && !data.has_water() {
            return None;
        }
        let reach = reach.clamp(0.0, MOST_WATER_REACH);
        let mut hasher = DefaultHasher::new();
        ("water distances", data.uid(), data.size()).hash(&mut hasher);
        let (chunks_x, chunks_z) = data.chunk_counts();
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                (
                    data.chunk_height_version(cx, cz),
                    data.chunk_water_version(cx, cz),
                )
                    .hash(&mut hasher);
            }
        }
        for number in [
            placement.position.y,
            placement.size.x,
            placement.size.y,
            placement.size.z,
            reach,
            flood.unwrap_or(f32::NAN),
        ] {
            number.to_bits().hash(&mut hasher);
        }
        let key = hasher.finish();
        let mut kept = KEPT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(found) = kept.iter().find(|field| field.key == key) {
            return Some(found.clone());
        }
        // Made while the lock is held, so two asking at once make it once.
        let distances = waterline_distances(data, placement, flood, reach)?;
        let field = Arc::new(WaterDistances {
            key,
            size_x: data.size().0,
            distances,
        });
        if kept.len() >= KEEP {
            kept.remove(0);
        }
        kept.push(field.clone());
        Some(field)
    }

    /// Sample (`x`, `z`)'s distance, in units.
    pub fn at(&self, x: usize, z: usize) -> f32 {
        self.distances
            .get(z * self.size_x + x)
            .copied()
            .unwrap_or(FAR_FROM_WATER)
    }

    /// Changes whenever a distance in `rect`, or a sample round it, does:
    /// what a chunk's weights read.
    pub fn key_in(&self, rect: SampleRect) -> u64 {
        let size_z = self.distances.len() / self.size_x.max(1);
        let mut hasher = DefaultHasher::new();
        for z in rect.z0.saturating_sub(1)..(rect.z1 + 1).min(size_z) {
            for x in rect.x0.saturating_sub(1)..(rect.x1 + 1).min(self.size_x) {
                self.at(x, z).to_bits().hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

/// How far each sample is across the ground from the nearest waterline of
/// `data`'s own water (its flood at `flood` and its painted water), in
/// units, row by row: 0 where its ground is under the water, and on dry
/// ground the distance from where the ground meets the water's level
/// between it and a sample under water (to a fraction of a cell, from how
/// far each is over and under), carried on by two chamfer sweeps;
/// [`FAR_FROM_WATER`] past `reach`. Unlike [`shore_samples`], painted
/// water counts only where it stands over the ground: a lake's painted
/// cells reach a cell or two up its bank past where its water shows, and a
/// bank measured from them was that much wider (2026-12-30).
fn waterline_distances(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    reach: f32,
) -> Option<Vec<f32>> {
    let (size_x, size_z) = data.size();
    if size_x == 0 || size_z == 0 {
        return None;
    }
    let bottom = placement.position.y;
    let tall = placement.size.y;
    let cell = placement.cell_size(data);
    let count = size_x * size_z;
    // How far each sample's ground is under its water (above 0 in it).
    let mut depth = vec![f32::NEG_INFINITY; count];
    let mut any = false;
    for z in 0..size_z {
        for x in 0..size_x {
            let ground = bottom + data.height(x as isize, z as isize) * tall;
            let mut level = flood;
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                if x < dx || z < dz {
                    continue;
                }
                if let Some(painted) = data.water_at(x - dx, z - dz) {
                    let painted = bottom + painted * tall;
                    level = Some(level.map_or(painted, |held: f32| held.max(painted)));
                }
            }
            if let Some(level) = level {
                depth[z * size_x + x] = level - ground;
                any |= level > ground;
            }
        }
    }
    if !any {
        return None;
    }
    let diagonal = cell.length();
    let around = [
        (-1isize, 0isize, cell.x),
        (1, 0, cell.x),
        (0, -1, cell.y),
        (0, 1, cell.y),
        (-1, -1, diagonal),
        (1, -1, diagonal),
        (-1, 1, diagonal),
        (1, 1, diagonal),
    ];
    let mut distance = vec![f32::INFINITY; count];
    for z in 0..size_z {
        for x in 0..size_x {
            let at = z * size_x + x;
            if depth[at] > 0.0 {
                distance[at] = 0.0;
                continue;
            }
            // Dry beside water: from the waterline between them.
            let rise = -depth[at];
            for &(dx, dz, step) in &around {
                let (nx, nz) = (x as isize + dx, z as isize + dz);
                if nx < 0 || nz < 0 || nx >= size_x as isize || nz >= size_z as isize {
                    continue;
                }
                let under = depth[nz as usize * size_x + nx as usize];
                if under > 0.0 && rise.is_finite() {
                    let from_line = step * rise / (rise + under);
                    distance[at] = distance[at].min(from_line);
                }
            }
        }
    }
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
                let through = distance[nz as usize * size_x + nx as usize] + step;
                if through < distance[at] {
                    distance[at] = through;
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
    Some(
        distance
            .into_iter()
            .map(|d| if d <= reach { d } else { FAR_FROM_WATER })
            .collect(),
    )
}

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
    let samples = shore_samples_surfed(data, placement, flood, volumes, reach, |_| 0.0)?;
    Some(
        samples
            .into_iter()
            .map(|[above, off, _]| [above, off])
            .collect(),
    )
}

/// Which water a sample of [`shore_samples_surfed`] found in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShoreWater {
    /// The terrain's flood, over sample (x, z).
    Flood(usize, usize),
    /// Its painted water, in one of the cells round sample (x, z).
    Painted(usize, usize),
    /// The entry of `volumes` at that index.
    Volume(usize),
}

/// [`shore_samples_beside`] with a third number for each sample: what
/// `surf` gives the water nearest it (how big its waves are against the
/// shore, for the sheen its swash leaves on the sand: none beside a calm
/// pond), carried with its level. 0 for a sample with no water in reach.
pub fn shore_samples_surfed(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    volumes: &[StillVolume],
    reach: f32,
    surf: impl Fn(ShoreWater) -> f32,
) -> Option<Vec<[f32; 3]>> {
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
    // The highest volume water over sample (x, z)'s ground, world Y, and
    // which volume it is, if its ground is in a volume's box under its top.
    let in_volume = |x: usize, z: usize, height: f32| -> Option<(f32, usize)> {
        let point = Vector3::new(
            corner.x + x as f32 * cell.x,
            height,
            corner.z + z as f32 * cell.y,
        );
        boxes
            .iter()
            .enumerate()
            .filter(|(_, (_, min, max))| {
                point.x >= min.x
                    && point.x <= max.x
                    && point.z >= min.z
                    && point.z <= max.z
                    && point.y >= min.y
                    && point.y <= max.y
            })
            .filter_map(|(index, (volume, _, _))| Some((volume.surface_over(point)?, index)))
            .filter(|&(top, _)| top > height)
            .reduce(|a, b| if b.0 > a.0 { b } else { a })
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
    // water's level and surf.
    let mut distance = vec![f32::INFINITY; count];
    let mut level = vec![f32::NAN; count];
    let mut waves = vec![0.0f32; count];
    let mut any = false;
    for z in 0..size_z {
        for x in 0..size_x {
            let at = z * size_x + x;
            let height = ground(x, z);
            let flooded = flood
                .filter(|&flood| height < flood)
                .map(|flood| (flood, ShoreWater::Flood(x, z)));
            let painted = painted(x, z).map(|level| (level, ShoreWater::Painted(x, z)));
            let volume =
                in_volume(x, z, height).map(|(top, index)| (top, ShoreWater::Volume(index)));
            let found = [flooded, painted, volume]
                .into_iter()
                .flatten()
                .reduce(|a, b| if b.0 > a.0 { b } else { a });
            if let Some((found, water)) = found {
                distance[at] = 0.0;
                level[at] = found;
                waves[at] = surf(water);
                any = true;
            }
        }
    }
    if !any {
        return None;
    }
    let diagonal = cell.length();
    // Dry beside water: from the waterline between them, to a fraction of
    // a cell, by how far each is over and under that water's level, as
    // `waterline_distances` measures. Counted a whole cell from the wet
    // sample, a gentle beach's wet band ran in steps a cell long wherever
    // its waterline crossed the rows of samples at a slant (2026-12-31,
    // seen from the editor's height).
    let around = [
        (-1isize, 0isize, cell.x),
        (1, 0, cell.x),
        (0, -1, cell.y),
        (0, 1, cell.y),
        (-1, -1, diagonal),
        (1, -1, diagonal),
        (-1, 1, diagonal),
        (1, 1, diagonal),
    ];
    for z in 0..size_z {
        for x in 0..size_x {
            let at = z * size_x + x;
            if distance[at] == 0.0 {
                continue;
            }
            let height = ground(x, z);
            for &(dx, dz, step) in &around {
                let (nx, nz) = (x as isize + dx, z as isize + dz);
                if nx < 0 || nz < 0 || nx >= size_x as isize || nz >= size_z as isize {
                    continue;
                }
                let (nx, nz) = (nx as usize, nz as usize);
                let from = nz * size_x + nx;
                if distance[from] != 0.0 {
                    continue;
                }
                let rise = height - level[from];
                let under = level[from] - ground(nx, nz);
                if rise > 0.0 && under > 0.0 {
                    let from_line = step * rise / (rise + under);
                    if from_line < distance[at] {
                        distance[at] = from_line;
                        level[at] = level[from];
                        waves[at] = waves[from];
                    }
                }
            }
        }
    }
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
                    waves[at] = waves[from];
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
                samples.push([DRY, reach, 0.0]);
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
                samples.push([above, distance[at], waves[at]]);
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
    fn a_bank_is_measured_from_where_the_water_meets_the_ground() {
        let (mut data, placement) = ramp();
        // The flood meets the ramp at x = 8.4.
        let flood = waterline_distances(&data, &placement, Some(2.1), 20.0).expect("water");
        let at = |d: &[f32], x: usize| d[16 * 33 + x];
        assert_eq!(at(&flood, 8), 0.0);
        assert!((at(&flood, 9) - 0.6).abs() < 1e-3, "{}", at(&flood, 9));
        assert!((at(&flood, 12) - 3.6).abs() < 1e-3, "{}", at(&flood, 12));
        assert_eq!(at(&flood, 32), FAR_FROM_WATER);
        // Painted cells up to x = 6, their water a unit up: it shows up
        // to x = 4, and the bank starts there, not past the cells.
        let all = data.bounds();
        let (size_x, _) = data.size();
        let water = data.water_mut_in(all);
        for z in 0..32 {
            for x in 0..7 {
                water[z * size_x + x] = 0.1;
            }
        }
        let painted = waterline_distances(&data, &placement, None, 20.0).expect("water");
        assert_eq!(at(&painted, 3), 0.0);
        assert!((at(&painted, 7) - 3.0).abs() < 1e-3, "{}", at(&painted, 7));
        let shore = shore_samples(&data, &placement, None, 20.0).expect("water");
        assert_eq!(shore[16 * 33 + 7][1], 0.0, "the wet shore counts the cells");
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
    fn each_sample_takes_the_surf_of_the_water_nearest_it() {
        let (data, placement) = ramp();
        // A calm pond as a box at the low end (x 0 to 4, its top at 1.5)
        // over the flood to 1: the ramp rises 0.25 a unit, so the flood
        // covers x 0 to 3 and the pond, higher, x 0 to 4.
        let pond = sea(
            Vec3::new(2.0, 0.0, 16.0),
            Vec3::new(4.0, 3.0, 40.0),
            Vec3::ZERO,
        );
        let surf = |water: ShoreWater| match water {
            ShoreWater::Flood(..) => 0.8,
            ShoreWater::Painted(..) => 0.5,
            ShoreWater::Volume(_) => 0.0,
        };
        let samples =
            shore_samples_surfed(&data, &placement, Some(1.0), &[pond], 10.0, surf).unwrap();
        let at = |x: usize| samples[16 * 33 + x];
        assert_eq!(at(1)[2], 0.0, "in the pond, over the flood: the pond's");
        assert_eq!(at(9)[2], 0.0, "up the bank above the pond");
        assert_eq!(at(30)[2], 0.0, "past the reach");
        let flood_only =
            shore_samples_surfed(&data, &placement, Some(1.0), &[], 10.0, surf).unwrap();
        assert_eq!(flood_only[16 * 33 + 1][2], 0.8, "in the flood");
        assert_eq!(flood_only[16 * 33 + 9][2], 0.8, "up the bank above it");
        // The first two numbers are shore_samples_beside's.
        let beside = shore_samples_beside(&data, &placement, Some(1.0), &[pond], 10.0).unwrap();
        let both: Vec<[f32; 2]> = samples.iter().map(|&[a, o, _]| [a, o]).collect();
        assert_eq!(beside, both);
    }

    #[test]
    fn the_bank_is_measured_from_where_the_waterline_falls_between_samples() {
        let (data, placement) = ramp();
        // The ramp rises 0.25 a unit, so a flood at 1.9 meets it at x = 7.6:
        // x = 8 is 0.4 across the ground from the waterline and x = 12 is
        // 4.4, not 1 and 5 from the last sample under it (x = 7). Counted
        // from that sample, a band edge ran in steps a cell long where the
        // waterline crossed the rows of samples at a slant.
        let samples =
            shore_samples_surfed(&data, &placement, Some(1.9), &[], 20.0, |_| 1.0).unwrap();
        let off = |x: usize| samples[16 * 33 + x][1];
        assert!((off(8) - 0.4).abs() < 1e-4, "{}", off(8));
        assert!((off(12) - 4.4).abs() < 1e-4, "{}", off(12));
        assert_eq!(off(7), 0.0);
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
