//! Terrain edits on the wire (scripting coverage SC3): what server Scripts
//! change with `terrain:Raise`, `PaintMaterial`, `CutHole`, `SetWater`,
//! `AddFoliage`, `TerrainPath:Apply` and the rest. A Terrain's landscape
//! isn't Instance properties, and each player's device starts from its own
//! copy of the project's (`Network::follow_server`), so the chunks scripts
//! change go beside the Instances, whole, as they are when sent.
//!
//! Each player has a queue of chunks still to send: every frame's edits
//! join everyone's, and a player who joins gets every chunk scripts have
//! changed since they started, after their snapshot. At most
//! [`CHUNKS_PER_FRAME`] go to each player a frame, so a script reshaping a
//! whole landscape can't fill the connection; a chunk edited again before
//! it goes is sent once, as it is then. Replays (Phase 81) don't record
//! them yet.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_core::{
    FoliageInstance, FoliageSource, InstanceId, MAX_GRASS_TYPES, MAX_TERRAIN_LAYERS, SampleRect,
    TerrainRegion, World,
};
use axcenity_script::TerrainChunk;
use serde::{Deserialize, Serialize};

/// The most chunks (up to 33 × 33 samples each) one player is sent a
/// frame.
pub const CHUNKS_PER_FRAME: usize = 8;

/// One chunk of a Terrain's landscape, as it is on the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireTerrainChunk {
    /// The Terrain, as a network ID.
    pub terrain: u64,
    /// The landscape's samples along X and Z: a device whose copy is
    /// another size (another version of the game) leaves it alone.
    pub size: [u32; 2],
    /// The samples: `x0`, `z0`, `x1`, `z1` (ends excluded).
    pub rect: [u32; 4],
    pub heights: Vec<f32>,
    pub paint: Vec<[u8; MAX_TERRAIN_LAYERS]>,
    /// Empty when no cell in it is a hole.
    pub holes: Vec<bool>,
    /// Empty when there's no painted water in it.
    pub water: Vec<f32>,
    /// Empty when there's no painted grass in it.
    pub grass: Vec<[u8; MAX_GRASS_TYPES]>,
    /// How far its grass is mown; empty when none of it is.
    pub mown: Vec<u8>,
    /// How much of its grass is thinned by hand; empty when none is.
    pub thinned: Vec<u8>,
    pub foliage: Vec<WireFoliage>,
}

/// A painted plant, prop or model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireFoliage {
    /// `FoliageSource::entry`: `plant:<name>`, `prop:<name>` or a path.
    pub source: String,
    pub x: f32,
    pub z: f32,
    pub yaw: f32,
    pub scale: f32,
    pub collide: bool,
    pub lean: f32,
    pub sink: f32,
    pub shadow: bool,
}

/// Chunk `chunk` as the server has it now; `None` when its Terrain is gone
/// (or isn't the players' to see) or no longer has that chunk.
pub fn chunk(world: &World, (terrain, cx, cz): TerrainChunk) -> Option<WireTerrainChunk> {
    if !world.contains(terrain) || world.is_server_only(terrain) {
        return None;
    }
    let data = world.terrain(terrain)?;
    let (chunks_x, chunks_z) = data.chunk_counts();
    if cx >= chunks_x || cz >= chunks_z {
        return None;
    }
    let region = data.read_region(data.chunk_rect(cx, cz));
    let (size_x, size_z) = data.size();
    let rect = region.rect;
    Some(WireTerrainChunk {
        terrain: terrain.to_bits(),
        size: [size_x as u32, size_z as u32],
        rect: [rect.x0, rect.z0, rect.x1, rect.z1].map(|n| n as u32),
        heights: region.heights,
        paint: region.paint,
        holes: region.holes,
        water: region.water,
        grass: region.grass,
        mown: region.mown,
        thinned: region.thinned,
        foliage: region
            .foliage
            .into_iter()
            .map(|plant| WireFoliage {
                source: plant.source.entry(),
                x: plant.x,
                z: plant.z,
                yaw: plant.yaw,
                scale: plant.scale,
                collide: plant.collide,
                lean: plant.lean,
                sink: plant.sink,
                shadow: plant.shadow,
            })
            .collect(),
    })
}

/// Writes `chunk` into this device's copy of its Terrain. False when the
/// Terrain isn't here, has no landscape, or its landscape is another size.
/// Foliage whose source this engine doesn't know is left out.
pub fn apply(world: &mut World, chunk: &WireTerrainChunk) -> bool {
    let Some(data) = world.terrain_mut(InstanceId::from_bits(chunk.terrain)) else {
        return false;
    };
    let (size_x, size_z) = data.size();
    if [size_x as u32, size_z as u32] != chunk.size {
        return false;
    }
    let [x0, z0, x1, z1] = chunk.rect.map(|n| n as usize);
    if x0 >= x1 || z0 >= z1 {
        return false;
    }
    let region = TerrainRegion {
        rect: SampleRect::new(x0, z0, x1, z1),
        heights: chunk.heights.clone(),
        paint: chunk.paint.clone(),
        holes: chunk.holes.clone(),
        water: chunk.water.clone(),
        grass: chunk.grass.clone(),
        mown: chunk.mown.clone(),
        thinned: chunk.thinned.clone(),
        foliage: chunk
            .foliage
            .iter()
            .filter_map(|plant| {
                Some(FoliageInstance {
                    source: FoliageSource::from_entry(&plant.source)?,
                    x: plant.x,
                    z: plant.z,
                    yaw: plant.yaw,
                    scale: plant.scale,
                    collide: plant.collide,
                    lean: plant.lean,
                    sink: plant.sink,
                    shadow: plant.shadow,
                })
            })
            .collect(),
    };
    data.write_region(&region)
}

/// The chunks each player (by peer ID) still needs.
#[derive(Debug, Default)]
pub struct TerrainSync {
    pending: BTreeMap<u32, BTreeSet<TerrainChunk>>,
}

impl TerrainSync {
    /// Scripts changed `chunks`: each of `peers` needs them.
    pub fn edited(&mut self, chunks: &[TerrainChunk], peers: impl IntoIterator<Item = u32>) {
        if chunks.is_empty() {
            return;
        }
        for peer in peers {
            self.pending
                .entry(peer)
                .or_default()
                .extend(chunks.iter().copied());
        }
    }

    /// Player `peer` was just sent a snapshot: they need every chunk
    /// scripts have changed, `all`.
    pub fn joined(&mut self, peer: u32, all: Vec<TerrainChunk>) {
        self.pending.insert(peer, all.into_iter().collect());
    }

    /// Up to [`CHUNKS_PER_FRAME`] of player `peer`'s chunks, as they are
    /// now, taken off their queue.
    pub fn take(&mut self, world: &World, peer: u32) -> Vec<WireTerrainChunk> {
        let Some(queue) = self.pending.get_mut(&peer) else {
            return Vec::new();
        };
        let mut chunks = Vec::new();
        while chunks.len() < CHUNKS_PER_FRAME {
            let Some(next) = queue.pop_first() else {
                break;
            };
            chunks.extend(chunk(world, next));
        }
        if queue.is_empty() {
            self.pending.remove(&peer);
        }
        chunks
    }

    /// Chunks still waiting for player `peer`.
    pub fn waiting(&self, peer: u32) -> usize {
        self.pending.get(&peer).map_or(0, BTreeSet::len)
    }

    /// Forgets players `keep` says have left.
    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        self.pending.retain(|&peer, _| keep(peer));
    }
}
