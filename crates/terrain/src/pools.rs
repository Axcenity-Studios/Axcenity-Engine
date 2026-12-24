//! Shallow pools a biome digs into its own ground (the Swamp biome, Paul's
//! notes on the biome sheets, 2026-12-24: a swamp needs open water between
//! its reeds that catches the sky). Where the biome covers well, a noise
//! mask picks a share of the ground; there the ground is lowered into a
//! soft-sided hollow and its cells get painted water a little below the
//! old ground, so the shore is where the hollow's side comes up through
//! the water. It is ordinary painted water and ordinary heights, so the
//! Water brush, the Raise / Lower brush and undo all work on it after.

use crate::Placement;
use crate::materials::{MaterialRules, biome_weights};
use crate::noise::Noise;
use axcenity_core::{NO_WATER, TerrainData};
use glam::Vec2;

/// How a biome's pools are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pools {
    /// 0 to 1: the share of the biome's well-covered ground under water.
    pub share: f32,
    /// Units the middle of a pool is dug below the old ground.
    pub depth: f32,
    /// Units across a typical pool (the mask noise's scale).
    pub size: f32,
    /// 0 to 1: how strongly winding channels, about a third of a pool
    /// wide, run between the pools and join them up (Paul's notes,
    /// 2026-12-24: a swamp's open water is connected, not separate
    /// ponds). 0 is pools alone.
    pub channels: f32,
    pub seed: u64,
}

/// The least biome weight a pool is dug at, and where it's dug in full.
const COVER: (f32, f32) = (0.5, 0.8);
/// How far past the mask's threshold (in mask values) a pool reaches its
/// full depth: its sides.
const SIDE: f32 = 0.12;
/// The water's surface, as a share of `depth` below the old ground.
const SURFACE: f32 = 0.25;

/// Digs `pools` into where biome `biome` (by its place among the terrain's
/// biomes in `rules`) covers, and paints their water. Returns the number
/// of cells given water. Painted water already there is kept where it's
/// higher.
pub fn dig_pools(
    data: &mut TerrainData,
    placement: &Placement,
    rules: &MaterialRules,
    biome: usize,
    pools: &Pools,
) -> usize {
    let (size_x, size_z) = data.size();
    if size_x < 2 || size_z < 2 || pools.share <= 0.0 || pools.depth <= 0.0 {
        return 0;
    }
    let cell = placement.cell_size(data);
    let noise = Noise::new(pools.seed);
    let scale = pools.size.max(1.0);
    // Each sample's cover and mask value, on the ground as it was.
    let mut cover = vec![0.0f32; size_x * size_z];
    let mut mask = vec![0.0f32; size_x * size_z];
    let mut covered = Vec::new();
    for z in 0..size_z {
        for x in 0..size_x {
            let index = data.index(x, z);
            let weight = biome_weights(data, placement, rules, x, z)
                .get(biome)
                .copied()
                .unwrap_or(0.0);
            cover[index] = smoothstep(COVER.0, COVER.1, weight);
            let at = Vec2::new(x as f32, z as f32) * cell / scale;
            mask[index] = pool_mask(&noise, at, pools.channels);
            if cover[index] > 0.0 {
                covered.push(mask[index]);
            }
        }
    }
    if covered.is_empty() {
        return 0;
    }
    // The threshold that leaves `share` of the covered ground above it.
    covered.sort_by(f32::total_cmp);
    let pick = ((1.0 - pools.share.clamp(0.0, 1.0)) * (covered.len() - 1) as f32) as usize;
    let threshold = covered[pick];
    let depth = pools.depth / placement.size.y.max(f32::EPSILON);
    let old: Vec<f32> = (0..size_x * size_z)
        .map(|i| data.height((i % size_x) as isize, (i / size_x) as isize))
        .collect();
    let dug: Vec<f32> = (0..size_x * size_z)
        .map(|i| smoothstep(threshold, threshold + SIDE, mask[i]) * cover[i])
        .collect();
    if dug.iter().all(|&d| d <= 0.0) {
        return 0;
    }
    let bounds = data.bounds();
    let heights = data.heights_mut_in(bounds);
    for (i, height) in heights.iter_mut().enumerate() {
        *height = (*height - depth * dug[i]).max(0.0);
    }
    let new = heights.to_vec();
    let water = data.water_mut_in(bounds);
    let mut cells = 0;
    for z in 0..size_z - 1 {
        for x in 0..size_x - 1 {
            let corners = [
                z * size_x + x,
                z * size_x + x + 1,
                (z + 1) * size_x + x,
                (z + 1) * size_x + x + 1,
            ];
            if corners.iter().all(|&i| dug[i] <= 0.0) {
                continue;
            }
            let level = corners.iter().map(|&i| old[i]).sum::<f32>() / 4.0 - depth * SURFACE;
            // A cell whose ground stays above the water shows none.
            if corners.iter().all(|&i| new[i] >= level) {
                continue;
            }
            let here = &mut water[z * size_x + x];
            if *here == NO_WATER || *here < level {
                *here = level;
                cells += 1;
            }
        }
    }
    cells
}

/// The mask that picks where pools are dug at `at` (in pool sizes): blobs
/// of noise, and where `channels` is above 0, lines along which a slower
/// noise crosses zero, so the water above the threshold winds from pool
/// to pool.
fn pool_mask(noise: &Noise, at: Vec2, channels: f32) -> f32 {
    let blobs = noise.fbm(at.x, at.y, 3, 0.5, 2.0);
    if channels <= 0.0 {
        return blobs;
    }
    let along = noise
        .offset(11)
        .fbm(at.x * 0.45 + 7.3, at.y * 0.45, 3, 0.5, 2.0)
        .abs();
    let channel = (1.0 - along / CHANNEL_WIDTH) * 0.5;
    blobs.max(channel * channels.min(1.0))
}

/// How near zero (in noise values) the channel noise is inside a channel.
const CHANNEL_WIDTH: f32 = 0.08;

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from).max(f32::EPSILON)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

    /// A flat 64 by 64 unit terrain, 32 units tall and 33 samples a side,
    /// at half height, with one Biome on a Mud layer covering all of it.
    fn swamp() -> (World, InstanceId, InstanceId, TerrainData) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world
            .set_property(
                terrain,
                "Size",
                Value::Vector3(Vector3::new(64.0, 32.0, 64.0)),
            )
            .unwrap();
        let layer = world.create(ClassName::TerrainLayer).unwrap();
        world.set_parent(layer, Some(terrain)).unwrap();
        world.set_name(layer, "Mud").unwrap();
        let biome = world.create(ClassName::Biome).unwrap();
        world.set_parent(biome, Some(terrain)).unwrap();
        for (name, value) in [
            ("GroundLayer", Value::String("Mud".to_owned())),
            ("EdgeNoise", Value::Number(0.0)),
        ] {
            world.set_property(biome, name, value).unwrap();
        }
        (
            world,
            terrain,
            biome,
            TerrainData::flat(33, 33, 0.5).unwrap(),
        )
    }

    const POOLS: Pools = Pools {
        share: 0.3,
        depth: 1.0,
        size: 12.0,
        channels: 0.0,
        seed: 7,
    };

    #[test]
    fn pools_are_dug_into_the_biome_and_filled_below_the_old_ground() {
        let (world, terrain, _, flat) = swamp();
        let rules = MaterialRules::of(&world, terrain);
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let mut data = flat.clone();
        let cells = dig_pools(&mut data, &placement, &rules, 0, &POOLS);
        let total = 32 * 32;
        assert!(
            cells > total / 10 && cells < total / 2,
            "{cells} of {total} cells"
        );
        let lowest = data.heights().iter().copied().fold(f32::MAX, f32::min);
        assert!(
            (0.5 - 1.0 / 32.0 - lowest).abs() < 1e-4,
            "the middles are dug a unit down: {lowest}"
        );
        for z in 0..32 {
            for x in 0..32 {
                if let Some(level) = data.water_at(x, z) {
                    assert!(level < 0.5, "the water is below the old ground");
                    let floor = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(dx, dz)| data.height((x + dx) as isize, (z + dz) as isize));
                    assert!(
                        floor.iter().any(|&h| h < level),
                        "a cell with water has ground under it"
                    );
                }
            }
        }
        let mut again = flat;
        dig_pools(&mut again, &placement, &rules, 0, &POOLS);
        assert_eq!(again.water(), data.water(), "the same again is the same");
    }

    #[test]
    fn channels_join_the_pools_into_fewer_bodies_of_water() {
        let (world, terrain, _, _) = swamp();
        let rules = MaterialRules::of(&world, terrain);
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        // Bodies of water: groups of wet cells joined side to side.
        let bodies = |channels: f32| {
            let mut data = TerrainData::flat(129, 129, 0.5).unwrap();
            let pools = Pools {
                share: 0.45,
                size: 6.0,
                channels,
                ..POOLS
            };
            dig_pools(&mut data, &placement, &rules, 0, &pools);
            let wet = |x: usize, z: usize| data.water_at(x, z).is_some();
            let mut seen = vec![false; 128 * 128];
            let mut count = 0;
            for start in 0..128 * 128 {
                if seen[start] || !wet(start % 128, start / 128) {
                    continue;
                }
                count += 1;
                let mut stack = vec![start];
                seen[start] = true;
                while let Some(i) = stack.pop() {
                    let (x, z) = ((i % 128) as isize, (i / 128) as isize);
                    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (nx, nz) = (x + dx, z + dz);
                        if (0..128).contains(&nx) && (0..128).contains(&nz) {
                            let j = nz as usize * 128 + nx as usize;
                            if !seen[j] && wet(nx as usize, nz as usize) {
                                seen[j] = true;
                                stack.push(j);
                            }
                        }
                    }
                }
            }
            count
        };
        let (apart, joined) = (bodies(0.0), bodies(1.0));
        // A third fewer, at least: the channels join pools up.
        assert!(
            joined * 3 <= apart * 2,
            "{apart} pools, {joined} with channels"
        );
    }

    #[test]
    fn no_pools_are_dug_where_the_biome_does_not_cover() {
        let (mut world, terrain, biome, mut data) = swamp();
        world
            .set_property(biome, "MinHeight", Value::Number(1000.0))
            .unwrap();
        let rules = MaterialRules::of(&world, terrain);
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        assert_eq!(dig_pools(&mut data, &placement, &rules, 0, &POOLS), 0);
        assert!(!data.has_water());
    }
}
