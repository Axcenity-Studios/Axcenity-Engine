//! The ground a road reads, hashed only near it.
//!
//! A road that follows the ground is made again when the ground it reads
//! changes. Hashing every terrain's revision made every such road again
//! whenever any road was laid or moved, since laying a road levels the
//! ground under it: one road drawn far from a town made the whole town
//! again with each leg. Instead each road hashes the heights under its own
//! stretches and those of the roads it may meet (whose lines it reads at
//! junctions), worked out again only when a terrain changes.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_terrain::Placement;
use glam::Vec2;

/// How far past a road's reach (and past the boxes of the roads it may
/// meet) it may read the ground: the reading spots beside it for its
/// height, retaining walls and bridge piers all lie within this.
pub(crate) const GROUND_MARGIN: f32 = 16.0;

/// Each road's last hash of the ground near it.
#[derive(Default)]
pub(crate) struct GroundNear {
    seen: HashMap<InstanceId, Seen>,
}

struct Seen {
    terrains: Vec<(u64, u64)>,
    boxes: Vec<(Vec2, Vec2)>,
    hash: u64,
}

impl GroundNear {
    /// Hashes the heights of every terrain within `boxes` (seen from
    /// above) into `hasher`, for road `id`. `terrains` is every terrain's
    /// identity and revision: while those and the boxes stay the same the
    /// last hash is used again.
    pub(crate) fn hash(
        &mut self,
        world: &World,
        id: InstanceId,
        terrains: &[(u64, u64)],
        boxes: Vec<(Vec2, Vec2)>,
        hasher: &mut impl Hasher,
    ) {
        if let Some(seen) = self.seen.get(&id)
            && seen.terrains == terrains
            && seen.boxes == boxes
        {
            seen.hash.hash(hasher);
            return;
        }
        let hash = heights_within(world, &boxes);
        hash.hash(hasher);
        self.seen.insert(
            id,
            Seen {
                terrains: terrains.to_vec(),
                boxes,
                hash,
            },
        );
    }

    /// Forgets a road that's gone.
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.seen.remove(&id);
    }
}

/// A hash of every terrain's placement and its heights within `boxes`.
fn heights_within(world: &World, boxes: &[(Vec2, Vec2)]) -> u64 {
    // A quick multiply-and-rotate mix: this reads many thousands of
    // heights, and needs no defence against chosen inputs.
    let mut acc: u64 = 0;
    let mut mix = |value: u64| {
        acc = (acc.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    };
    for terrain in world.all_below(world.workspace(), |class| class == ClassName::Terrain) {
        let (Some(placement), Some(data)) = (
            world.get(terrain).and_then(Placement::of),
            world.terrain(terrain),
        ) else {
            continue;
        };
        // Which terrain by its instance, not its data's number: each
        // change to its heights copies the data under a new number, and
        // what matters is only the heights near the road.
        let mut which = std::collections::hash_map::DefaultHasher::new();
        terrain.hash(&mut which);
        mix(which.finish());
        for value in [placement.position, placement.size] {
            for axis in value.to_array() {
                mix(u64::from(axis.to_bits()));
            }
        }
        let (size_x, size_z) = data.size();
        let heights = data.heights();
        for &(min, max) in boxes {
            let low = placement.to_grid(data, min.x, min.y).floor();
            let high = placement.to_grid(data, max.x, max.y).ceil();
            let clamp = |v: f32, size: usize| (v.max(0.0) as usize).min(size);
            let (x0, x1) = (clamp(low.x, size_x), clamp(high.x + 1.0, size_x));
            let (z0, z1) = (clamp(low.y, size_z), clamp(high.y + 1.0, size_z));
            if x0 >= x1 || z0 >= z1 {
                continue;
            }
            mix(((x0 as u64) << 32) | z0 as u64);
            mix(((x1 as u64) << 32) | z1 as u64);
            for z in z0..z1 {
                for &height in &heights[z * size_x + x0..z * size_x + x1] {
                    mix(u64::from(height.to_bits()));
                }
            }
        }
    }
    acc
}
