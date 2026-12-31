//! Terrains as draw items: one per chunk, with its level of detail picked
//! by its distance from the camera, and its blended layers.
//!
//! Building chunk meshes and weights takes time, so a [`TerrainCache`]
//! (owned by the host, like [`Particles`](crate::Particles)) keeps them and
//! only rebuilds chunks whose heights or paint changed (each chunk counts
//! its edits, see `core::TerrainData`), or all of them when the layers'
//! rules change. A changed chunk mesh keeps its key and gets a new
//! version, so the renderer rewrites its GPU copy in place.
//!
//! Each chunk's level is picked first (full detail under a road, see
//! [`road_footprints`]), then its mesh is built to meet its neighbours' levels (`terrain::mesh::side_lods`), so the surface has no
//! cracks wherever two levels meet. A mesh takes well under a millisecond,
//! so it's always built in the frame that draws it: a chunk is never left
//! out, or drawn at a level its neighbours don't expect, while it waits.
//!
//! With world streaming on (Phase 80), chunks out of range are dropped
//! and chunks that come back in range have their weights (the slow part)
//! made on a background thread, and are drawn once those are ready.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use axcenity_assets::Assets;
use axcenity_core::{
    Instance, InstanceId, MAX_TERRAIN_LAYERS, TerrainData, TextureChannel, Value, World,
};
use axcenity_render::glam::{Mat4, Vec2, Vec3};
use axcenity_render::{
    Camera, Channel, ChannelMap, DrawItem, ItemChunk, Material, MeshSource, NormalMap, Ripples,
    Shape, TerrainGround, TerrainLayer, TerrainLayers, TerrainSurface, TerrainView, TextureSource,
    terrain_ground_texel,
};
use axcenity_terrain::materials::{self, MaterialRules};
use axcenity_terrain::mesh::{self, ChunkMesh, LOD_LEVELS};
use axcenity_terrain::shore::ShoreWater;
use axcenity_terrain::tiles::{self, Side};
use axcenity_terrain::{CHUNK_CELLS, Placement};

use crate::draw_list::image_texture;
use crate::streaming::Streaming;

/// Chunks nearer the camera than this many units are drawn at full detail;
/// each doubling of the distance past it halves the detail.
pub const DEFAULT_DETAIL_DISTANCE: f32 = 160.0;

/// Colors for the Weights view, one per layer.
const DEBUG_COLORS: [[f32; 3]; MAX_TERRAIN_LAYERS] = [
    [0.35, 0.75, 0.3],
    [0.6, 0.6, 0.62],
    [0.95, 0.95, 1.0],
    [0.85, 0.75, 0.45],
    [0.55, 0.38, 0.22],
    [0.25, 0.5, 0.95],
    [0.9, 0.35, 0.3],
    [0.7, 0.4, 0.85],
];

/// What's kept between frames for drawing terrains. See the module docs.
pub struct TerrainCache {
    terrains: HashMap<InstanceId, Entry>,
    /// Landscapes drawn in place of terrains' own (the editor's previews).
    /// Each with the Size it's drawn at, if not the terrain's own.
    overrides: HashMap<InstanceId, (Arc<TerrainData>, Option<Vec3>)>,
    /// How terrains are shown.
    pub view: TerrainView,
    pub detail_distance: f32,
    /// What's in range of the camera (Phase 80). The host calls its
    /// `step` each frame; drawing leaves out what's hidden.
    pub streaming: Streaming,
    /// Makes chunks' weights in the background while streaming, started
    /// the first time one is needed.
    chunk_worker: Option<ChunkWorker>,
    /// Chunks whose weights are being made, by terrain and chunk.
    pending: HashSet<ChunkId>,
    /// MeshParts' meshes, materials and skins, kept between frames (I8).
    pub(crate) meshes: crate::mesh_cache::MeshCache,
    /// Instances' draw items, kept between frames (M4).
    pub(crate) draw_cache: crate::retained::DrawCache,
    /// Moving parts drawn between physics steps this frame (roadmap G3).
    pub(crate) blends: crate::blend::Blends,
    /// What the host leaves out of the frame: see [`Self::set_unseen`].
    pub(crate) unseen: rustc_hash::FxHashSet<InstanceId>,
    /// The character whose head the camera is in: see [`Self::set_headless`].
    pub(crate) own_head: crate::own_head::OwnHead,
    /// Terrains' GrassLayers' grids, kept between frames (foliage plan G1).
    grass: crate::grass::GrassCache,
    /// The ground under WaterVolumes' water, baked when it changes.
    pub(crate) water_ground: crate::water_ground::WaterGrounds,
    /// What the world's Weatherings do, measured again when they change.
    pub(crate) aging: crate::aging::AgingCache,
    /// The floor plans' rooms lamps' light stays in (`lamp_rooms.rs`).
    pub(crate) lamp_rooms: crate::lamp_rooms::LampRooms,
    /// Every part's draw items carry its ID ([`crate::item_ids`]), not
    /// only meshes' and characters': for a capture's object labels (Render
    /// Movie's ground truth). Off, plain parts have none, which keeps the
    /// renderer's per-item memory to what moves or switches level. Set it
    /// before the first frame: items kept between frames keep their IDs.
    pub label_parts: bool,
}

impl Default for TerrainCache {
    fn default() -> Self {
        Self {
            terrains: HashMap::new(),
            overrides: HashMap::new(),
            view: TerrainView::Shaded,
            detail_distance: DEFAULT_DETAIL_DISTANCE,
            streaming: Streaming::default(),
            chunk_worker: None,
            pending: HashSet::new(),
            meshes: Default::default(),
            draw_cache: crate::retained::DrawCache::new(crate::retained::on_by_default()),
            blends: crate::blend::Blends::default(),
            unseen: Default::default(),
            own_head: Default::default(),
            grass: Default::default(),
            water_ground: Default::default(),
            aging: Default::default(),
            lamp_rooms: Default::default(),
            label_parts: false,
        }
    }
}

/// A chunk's two weight textures, then its ground heights
/// ([`TerrainGround::heights`]).
type ChunkTextures = [Arc<dyn TextureSource>; 3];

/// Which chunk's weights are being made.
type ChunkId = (InstanceId, usize, usize);

/// A chunk's weights to make away from the frame.
struct ChunkJob {
    id: InstanceId,
    uid: u64,
    cx: usize,
    cz: usize,
    weights_key: WeightsKey,
    data: Arc<TerrainData>,
    placement: Placement,
    rules: MaterialRules,
}

/// What a [`ChunkJob`] made.
struct ChunkDone {
    id: InstanceId,
    uid: u64,
    cx: usize,
    cz: usize,
    weights_key: WeightsKey,
    weights: ChunkTextures,
}

/// A background thread for chunks, which stops when this is dropped.
struct ChunkWorker {
    jobs: Sender<ChunkJob>,
    done: Receiver<ChunkDone>,
}

impl ChunkWorker {
    fn start() -> ChunkWorker {
        let (jobs, inbox) = mpsc::channel::<ChunkJob>();
        let (outbox, done) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(job) = inbox.recv() {
                let weights = weight_textures(
                    &job.data,
                    &job.placement,
                    &job.rules,
                    (job.cx, job.cz),
                    job.id,
                    job.weights_key,
                );
                let result = ChunkDone {
                    id: job.id,
                    uid: job.uid,
                    cx: job.cx,
                    cz: job.cz,
                    weights_key: job.weights_key,
                    weights,
                };
                if outbox.send(result).is_err() {
                    return;
                }
            }
        });
        ChunkWorker { jobs, done }
    }
}

/// One terrain's chunks, for the data and size they were built from.
struct Entry {
    uid: u64,
    samples: (usize, usize),
    size: Vec3,
    chunks: HashMap<(usize, usize), Chunk>,
    layers: Option<Arc<TerrainLayers>>,
    /// Its painted plants and models, built once.
    foliage: Option<crate::foliage::PaintedFoliage>,
    /// Each chunk's lowest ground and painted water (`terrain_water.rs`).
    water: crate::terrain_water::WaterCache,
    /// How its samples lie against its water, for wet shores, with the
    /// key it was made for ([`shore_field`]).
    shore: Option<Arc<axcenity_render::ShoreField>>,
}

#[derive(Default)]
struct Chunk {
    /// Each level of detail's mesh, with the heights' version and the
    /// sides' levels it was built for.
    meshes: [Option<BuiltMesh>; LOD_LEVELS as usize],
    /// The weight textures, with the versions and rules they were made from.
    weights: Option<(WeightsKey, ChunkTextures)>,
}

/// A chunk mesh with the heights' version and the sides' levels it was
/// built for.
type BuiltMesh = (u64, [u32; 4], Arc<ChunkSource>);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct WeightsKey {
    heights: u64,
    paint: u64,
    rules: u64,
    /// How far its ground is from water, while a rule asks
    /// (`MaterialRules::water_key`).
    water: u64,
}

impl TerrainCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// The moving parts to draw between physics steps from the next frame
    /// on (roadmap G3), until the host sets others. Hosts set them every
    /// frame from the physics step's.
    pub fn set_blends(&mut self, blends: crate::blend::Blends) {
        self.blends = blends;
    }

    /// Leaves `root` and everything in it out of what's drawn from the next
    /// frame on, until the host says otherwise (`None` draws everything):
    /// the player's own character while its follow camera is held inside
    /// it (`character::Controllers::too_close_to_draw`). Its lights still
    /// shine, so a lantern it carries doesn't go out; it casts no shadow
    /// meanwhile. Nothing is unloaded, as streaming would: the kept draw
    /// items stay, and the frame it's seen again costs nothing more.
    pub fn set_unseen(&mut self, world: &World, root: Option<InstanceId>) {
        self.unseen.clear();
        let Some(root) = root else {
            return;
        };
        let draws = |id: &InstanceId| world.get(*id).is_some_and(|i| !i.class().is_light());
        self.unseen.extend(
            std::iter::once(root)
                .chain(world.descendants(root))
                .filter(draws),
        );
    }

    /// Draws `character`'s head only into shadows from the next frame on,
    /// until the host says otherwise (`None` draws it): the player's own
    /// character while its camera is at its eyes, in first person
    /// (`character::Controllers::at_its_eyes`). The camera sees the body
    /// without the head (and its hair, brows, eyes and hat); the whole
    /// body still casts its shadow, and other players see all of it.
    pub fn set_headless(&mut self, character: Option<InstanceId>) {
        self.own_head.character = character;
    }

    /// One that's thrown away after one frame, with nothing kept: there's
    /// no later frame for retained draw items to help.
    pub(crate) fn for_one_frame() -> Self {
        let mut cache = Self::default();
        cache.set_retained_draw_list(false);
        cache
    }

    /// Whether Instances' draw items are kept between frames: `true` from
    /// [`new`](Self::new) unless the environment variable
    /// `AXCENITY_RETAINED_DRAW_LIST` is `off` or `0`.
    pub fn retained_draw_list(&self) -> bool {
        self.draw_cache.enabled()
    }

    /// The meshes of the items the last draw list made again for an edit
    /// (a road made again, an undo), with their levels of detail: a host
    /// whose renderer uploads in the background hands them to
    /// `Renderer::upload_at_once`, so what was edited never shows nothing
    /// while its new mesh is on its way. Empty while draw items aren't
    /// kept between frames.
    pub fn replaced_meshes(&self) -> &[u64] {
        self.draw_cache.replaced_meshes()
    }

    /// Turns keeping Instances' draw items between frames on or off.
    pub fn set_retained_draw_list(&mut self, on: bool) {
        let group_still = self.draw_cache.group_still();
        self.draw_cache = crate::retained::DrawCache::new(on);
        self.draw_cache.set_group_still(group_still);
    }

    /// Whether parts that stay unchanged are drawn from shared groups
    /// (`DrawList::chunks`) instead of copied into the list's own items
    /// each frame (performance PI-16; off unless a host asks, and only
    /// while draw items are retained). A host that reads or changes
    /// `DrawList::items` by part, as the editor's tools do, leaves it off.
    ///
    /// `AXCENITY_GROUP_STILL_PARTS=off` (or `0`) keeps them ungrouped
    /// whatever a host asks, to compare.
    pub fn set_group_still_parts(&mut self, on: bool) {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let off = *OFF.get_or_init(|| {
            matches!(
                std::env::var("AXCENITY_GROUP_STILL_PARTS").as_deref(),
                Ok("off" | "0")
            )
        });
        self.draw_cache
            .set_group_still((on && !off).then_some(crate::retained::SETTLE_FRAMES));
    }

    /// As [`set_group_still_parts`](Self::set_group_still_parts), with
    /// parts grouped after `frames` unchanged frames, for tests.
    #[cfg(test)]
    pub(crate) fn set_group_still_after(&mut self, frames: u32) {
        self.draw_cache.set_group_still(Some(frames));
    }

    /// Draws `data` in place of the Terrain `id`'s own (or its own again
    /// for `None`), at `size` units if given, without changing the world:
    /// for previews.
    pub fn set_override(
        &mut self,
        id: InstanceId,
        data: Option<Arc<TerrainData>>,
        size: Option<Vec3>,
    ) {
        match data {
            Some(data) => self.overrides.insert(id, (data, size)),
            None => self.overrides.remove(&id),
        };
    }

    pub fn has_override(&self, id: InstanceId) -> bool {
        self.overrides.contains_key(&id)
    }

    /// Draws every terrain's own landscape again.
    pub fn clear_overrides(&mut self) {
        self.overrides.clear();
    }

    /// Forgets everything (another project, or Play and Stop).
    pub fn clear(&mut self) {
        self.terrains.clear();
        self.overrides.clear();
        self.streaming = Streaming::default();
        self.pending.clear();
    }

    /// How many chunks' weights are still being made in the background.
    pub fn pending_chunks(&self) -> usize {
        self.pending.len()
    }

    /// Puts chunks the background thread finished where drawing finds them.
    fn take_finished_chunks(&mut self) {
        let Some(worker) = &self.chunk_worker else {
            return;
        };
        while let Ok(done) = worker.done.try_recv() {
            self.pending.remove(&(done.id, done.cx, done.cz));
            let Some(entry) = self.terrains.get_mut(&done.id) else {
                continue;
            };
            if entry.uid != done.uid {
                continue;
            }
            let chunk = entry.chunks.entry((done.cx, done.cz)).or_default();
            chunk.weights = Some((done.weights_key, done.weights));
        }
    }

    /// The landscape drawn for the Terrain `id`: an override, or its own.
    pub fn data<'a>(&'a self, world: &'a World, id: InstanceId) -> Option<&'a Arc<TerrainData>> {
        self.overrides
            .get(&id)
            .map(|(data, _)| data)
            .or_else(|| world.terrain(id))
    }

    /// Builds the Terrain `id`'s chunks as `camera` would see them, ahead
    /// of the first frame that draws it (such as on a loading screen).
    pub fn prepare(&mut self, world: &World, id: InstanceId, assets: &Assets, camera: &Camera) {
        if let Some(instance) = world.get(id) {
            // On a loading screen the chunks are built right away.
            self.draw(
                world,
                id,
                instance,
                assets,
                camera,
                &mut Vec::new(),
                &mut Vec::new(),
                false,
            );
        }
    }

    /// Adds the chunks of every Terrain in the Workspace to `items`, and
    /// forgets terrains that are gone.
    pub(crate) fn draw_all(
        &mut self,
        world: &World,
        assets: &Assets,
        camera: &Camera,
        items: &mut Vec<DrawItem>,
        chunks: &mut Vec<ItemChunk>,
    ) {
        self.take_finished_chunks();
        let background = self.streaming.settings().is_some();
        let mut seen = HashSet::new();
        for id in world.all_below(world.workspace(), |class| {
            class == axcenity_core::ClassName::Terrain
        }) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            seen.insert(id);
            self.draw(
                world, id, instance, assets, camera, items, chunks, background,
            );
        }
        self.terrains.retain(|id, _| seen.contains(id));
    }

    /// The GPU grass of every terrain's GrassLayers (foliage plan G1),
    /// on the landscape drawn (an editor preview's too).
    pub(crate) fn grass_all(
        &mut self,
        world: &World,
        assets: &axcenity_assets::Assets,
    ) -> Vec<axcenity_render::GrassField> {
        let mut fields = Vec::new();
        let mut seen = HashSet::new();
        for id in world.all_below(world.workspace(), |class| {
            class == axcenity_core::ClassName::Terrain
        }) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let Some(mut placement) = Placement::of(instance) else {
                continue;
            };
            if let Some((_, Some(size))) = self.overrides.get(&id) {
                placement.size = *size;
            }
            let Some(data) = self.data(world, id).cloned() else {
                continue;
            };
            self.grass.add_terrain(
                world,
                (id, instance),
                &data,
                (placement, Some(assets)),
                &mut seen,
                &mut fields,
            );
        }
        self.grass.keep_only(&seen);
        fields
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        world: &World,
        id: InstanceId,
        instance: &Instance,
        assets: &Assets,
        camera: &Camera,
        items: &mut Vec<DrawItem>,
        chunks: &mut Vec<ItemChunk>,
        background: bool,
    ) {
        let Some(mut placement) = Placement::of(instance) else {
            return;
        };
        if let Some((_, Some(size))) = self.overrides.get(&id) {
            placement.size = *size;
        }
        let Some(data) = self.data(world, id).cloned() else {
            return;
        };
        let mut rules = MaterialRules::of(world, id);
        // Its distances from water from the landscape drawn, which may be
        // another than its own (a preview).
        rules.measure_water(
            &data,
            &placement,
            crate::terrain_water::TerrainWater::of(instance).level,
        );
        let rules_key = rules.key();
        let layers = layers_of(world, id, &placement, &data, assets, self.view);
        let entry = self.terrains.entry(id).or_insert_with(|| Entry {
            uid: data.uid(),
            samples: data.size(),
            size: placement.size,
            chunks: HashMap::new(),
            layers: None,
            foliage: None,
            water: Default::default(),
            shore: None,
        });
        // Another landscape or another size: nothing kept fits it.
        if entry.uid != data.uid() || entry.samples != data.size() || entry.size != placement.size {
            *entry = Entry {
                uid: data.uid(),
                samples: data.size(),
                size: placement.size,
                chunks: HashMap::new(),
                layers: None,
                foliage: None,
                water: Default::default(),
                shore: None,
            };
        }
        let mut layers = layers;
        let water = crate::terrain_water::TerrainWater::of(instance);
        let volumes = self.water_ground.volumes();
        let cache = &mut entry.water;
        entry.shore = shore_field(
            entry.shore.take(),
            &layers,
            &data,
            &placement,
            &water,
            || {
                let shapes = water
                    .follows
                    .any()
                    .then(|| cache.shapes(&data, &placement, water.level));
                water.chunk_surfs(shapes.as_deref(), data.chunk_counts())
            },
            || volumes_over(world, volumes, &placement),
        );
        if let Some(shore) = &entry.shore {
            layers.key ^= shore.key;
            layers.shore = Some(shore.clone());
        }
        let layers = match &entry.layers {
            Some(kept) if kept.key == layers.key => kept.clone(),
            _ => {
                let layers = Arc::new(layers);
                entry.layers = Some(layers.clone());
                layers
            }
        };
        let casts_shadow = instance.property("CastShadow").and_then(Value::as_bool) != Some(false);
        let transform = Mat4::from_translation(placement.position);
        let cell = placement.cell_size(&data);
        let (chunks_x, chunks_z) = data.chunk_counts();
        // First each chunk's level (`None` for one out of range), so each
        // chunk's mesh can meet its neighbours' with no cracks.
        let mut lods: Vec<Option<u32>> = vec![None; chunks_x * chunks_z];
        let roads = road_footprints(world);
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                let rect = data.chunk_rect(cx, cz);
                let middle = (rect.x0 + rect.x1 - 1) / 2;
                let middle_z = (rect.z0 + rect.z1 - 1) / 2;
                let center = placement.sample_point(&data, middle, middle_z);
                // The nearest point of the chunk's footprint counts, so a
                // big chunk right under the camera is still detailed.
                let half = Vec3::new(
                    CHUNK_CELLS as f32 * cell.x / 2.0,
                    0.0,
                    CHUNK_CELLS as f32 * cell.y / 2.0,
                );
                // Streaming (Phase 80): out of range, a chunk goes off
                // the CPU and (no longer drawn) the GPU.
                if let Some((keep, build)) = self.streaming.chunk_in_range(center, half) {
                    if !keep {
                        entry.chunks.remove(&(cx, cz));
                        continue;
                    }
                    if !build && !entry.chunks.contains_key(&(cx, cz)) {
                        continue;
                    }
                }
                let offset = (camera.position - center).abs() - half;
                let distance = offset.max(Vec3::ZERO).length();
                let lod = mesh::lod_for_distance(distance, self.detail_distance);
                // Under a road the ground is cut to just below its surface,
                // and fewer samples would draw it up through the road.
                let lod = if under_a_road(&roads, center, half) {
                    0
                } else {
                    lod
                };
                lods[cz * chunks_x + cx] = Some(mesh::drawn_lod(&data, cx, cz, lod));
            }
        }
        // A side of the terrain against a neighbouring tile is drawn at full
        // detail, as the neighbour's is, so the two meet with no crack.
        let joined = tiles::neighbours(world, id);
        let tiled = Side::ALL.map(|side| joined.iter().any(|&(on, _)| on == side));
        let lod_at = |cx: isize, cz: isize| {
            // Which sides of the terrain it's past, in `Side::ALL` order.
            let past = [
                cz < 0,
                cx >= chunks_x as isize,
                cz >= chunks_z as isize,
                cx < 0,
            ];
            if past.contains(&true) {
                let against_a_tile = past.iter().zip(tiled).any(|(&past, tiled)| past && tiled);
                return against_a_tile.then_some(0);
            }
            lods[cz as usize * chunks_x + cx as usize]
        };
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                let Some(lod) = lods[cz * chunks_x + cx] else {
                    continue;
                };
                let neighbours =
                    mesh::SIDES.map(|(dx, dz)| lod_at(cx as isize + dx, cz as isize + dz));
                let sides = mesh::side_lods(lod, neighbours);
                let chunk = entry.chunks.entry((cx, cz)).or_default();
                let version = data.chunk_height_version(cx, cz);
                let key = WeightsKey {
                    heights: version,
                    paint: data.chunk_paint_version(cx, cz),
                    rules: rules_key,
                    water: rules.water_key(&data, cx, cz),
                };
                let weights = if background {
                    // Streaming makes missing weights on a thread of its
                    // own, and until then draws the chunk with the weights
                    // it had (or not at all yet).
                    let up_to_date = chunk
                        .weights
                        .as_ref()
                        .is_some_and(|(built, _)| *built == key);
                    let job = (id, cx, cz);
                    if !up_to_date && !self.pending.contains(&job) {
                        let worker = self.chunk_worker.get_or_insert_with(ChunkWorker::start);
                        let sent = worker.jobs.send(ChunkJob {
                            id,
                            uid: data.uid(),
                            cx,
                            cz,
                            weights_key: key,
                            data: data.clone(),
                            placement,
                            rules: rules.clone(),
                        });
                        if sent.is_ok() {
                            self.pending.insert(job);
                        }
                    }
                    let Some((_, weights)) = chunk.weights.as_ref() else {
                        continue;
                    };
                    weights.clone()
                } else {
                    match &chunk.weights {
                        Some((built, weights)) if *built == key => weights.clone(),
                        _ => {
                            let weights =
                                weight_textures(&data, &placement, &rules, (cx, cz), id, key);
                            chunk.weights = Some((key, weights.clone()));
                            weights
                        }
                    }
                };
                // The mesh is quick to build, so it's always the one this
                // frame's levels call for: never one its neighbours don't
                // meet.
                let mesh = match &chunk.meshes[lod as usize] {
                    Some((built, built_sides, mesh))
                        if *built == version && *built_sides == sides =>
                    {
                        mesh.clone()
                    }
                    _ => {
                        let mesh = Arc::new(ChunkSource {
                            key: chunk_key(id, cx, cz, lod, sides),
                            version,
                            mesh: mesh::chunk_mesh(&data, &placement, cx, cz, lod, sides),
                        });
                        chunk.meshes[lod as usize] = Some((version, sides, mesh.clone()));
                        mesh
                    }
                };
                let ground = chunk_ground(&data, &placement, (cx, cz), weights[2].clone());
                items.push(chunk_item(
                    mesh,
                    weights,
                    ground,
                    &layers,
                    transform,
                    casts_shadow,
                ));
            }
        }
        let water = crate::terrain_water::TerrainWater::of(instance);
        crate::terrain_water::draw(id, &water, &data, &placement, &mut entry.water, items);
        crate::foliage::draw_terrain(&mut entry.foliage, id, &placement, &data, assets, chunks);
    }
}

/// A chunk's draw item.
fn chunk_item(
    mesh: Arc<ChunkSource>,
    [low, high, _]: ChunkTextures,
    ground: TerrainGround,
    layers: &Arc<TerrainLayers>,
    transform: Mat4,
    casts_shadow: bool,
) -> DrawItem {
    DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(mesh),
        transform,
        material: Material {
            terrain: Some(TerrainSurface {
                layers: layers.clone(),
                weights: [low, high],
                ground: Some(ground),
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// A chunk mesh's key: the same for the same chunk, level of detail and
/// sides' levels of the same terrain, so the renderer updates it in place
/// when its heights change. Bit 62 is set and 63 clear, so it never
/// matches a model's or a posed model's key.
fn chunk_key(id: InstanceId, cx: usize, cz: usize, lod: u32, sides: [u32; 4]) -> u64 {
    let mut hasher = DefaultHasher::new();
    ("terrain chunk", id, cx, cz, lod, sides).hash(&mut hasher);
    (hasher.finish() & !(1 << 63)) | 1 << 62
}

/// The two weight textures of chunk (`cx`, `cz`): each sample's final
/// weights (rules blended with paint) for layers 1 to 4 and 5 to 8.
fn weight_textures(
    data: &TerrainData,
    placement: &Placement,
    rules: &MaterialRules,
    (cx, cz): (usize, usize),
    id: InstanceId,
    key: WeightsKey,
) -> ChunkTextures {
    let rect = data.chunk_rect(cx, cz);
    let (width, depth) = (rect.width(), rect.depth());
    let mut low = Vec::with_capacity(width * depth * 4);
    let mut high = Vec::with_capacity(width * depth * 4);
    let mut heights = Vec::with_capacity(width * depth * 4);
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            let weights = materials::sample_weights(data, placement, rules, x, z);
            let bytes = weights.map(|w| (w.clamp(0.0, 1.0) * 255.0).round() as u8);
            low.extend_from_slice(&bytes[..4]);
            high.extend_from_slice(&bytes[4..]);
            heights.extend_from_slice(&terrain_ground_texel(data.height(x as isize, z as isize)));
        }
    }
    let texture_key = |half: u8| {
        let mut hasher = DefaultHasher::new();
        ("terrain weights", id, data.uid(), cx, cz, key, half).hash(&mut hasher);
        hasher.finish()
    };
    let size = (width as u32, depth as u32);
    [
        Arc::new(WeightTexture {
            key: texture_key(0),
            size,
            rgba: low,
            exact: false,
        }),
        Arc::new(WeightTexture {
            key: texture_key(1),
            size,
            rgba: high,
            exact: false,
        }),
        // Read texel by texel: blending them as a picture would mix the
        // bytes of a height, not heights.
        Arc::new(WeightTexture {
            key: texture_key(2),
            size,
            rgba: heights,
            exact: true,
        }),
    ]
}

/// Chunk (`cx`, `cz`)'s ground for what stands on it to blend into it:
/// its `heights` ([`weight_textures`]' third) and where its samples lie.
fn chunk_ground(
    data: &TerrainData,
    placement: &Placement,
    (cx, cz): (usize, usize),
    heights: Arc<dyn TextureSource>,
) -> TerrainGround {
    let rect = data.chunk_rect(cx, cz);
    let cell = placement.cell_size(data);
    // As `mesh::chunk_mesh` places a sample, moved by the chunk's
    // transform (the terrain's position).
    let corner = placement.position - placement.size / 2.0;
    TerrainGround {
        heights,
        origin: [
            corner.x + rect.x0 as f32 * cell.x,
            corner.z + rect.z0 as f32 * cell.y,
        ],
        cell: [cell.x, cell.y],
    }
}

/// The [`TerrainLayers::id`] of the Terrain `id`.
pub(crate) fn layers_id(id: InstanceId) -> u64 {
    let mut hasher = DefaultHasher::new();
    ("terrain layers", id).hash(&mut hasher);
    hasher.finish()
}

/// How the Terrain `id`'s layers are drawn.
fn layers_of(
    world: &World,
    id: InstanceId,
    placement: &Placement,
    data: &TerrainData,
    assets: &Assets,
    view: TerrainView,
) -> TerrainLayers {
    let wind = crate::particles::global_wind(world);
    let layers: Vec<TerrainLayer> = materials::layers(world, id)
        .into_iter()
        .enumerate()
        .filter_map(|(index, layer)| {
            let layer = world.get(layer)?;
            let mut out = terrain_layer(layer, assets, index);
            out.ripples = ripples_in_wind(layer, out.ripples, wind);
            Some(out)
        })
        .collect();
    let cell = placement.cell_size(data);
    let corner = placement.position - placement.size / 2.0;
    let mut hasher = DefaultHasher::new();
    view.hash(&mut hasher);
    for number in [
        placement.position.x,
        placement.position.y,
        placement.position.z,
        placement.size.x,
        placement.size.y,
        placement.size.z,
        cell.x,
        cell.y,
    ] {
        number.to_bits().hash(&mut hasher);
    }
    for layer in materials::layers(world, id) {
        if let Some(instance) = world.get(layer) {
            for (name, value) in instance.properties() {
                name.hash(&mut hasher);
                format!("{value:?}").hash(&mut hasher);
            }
        }
    }
    // Textures that load (or fail) later change what's drawn too.
    for layer in &layers {
        let keys = [
            layer.base_color_texture.as_ref().map(|t| t.key()),
            layer.normal.as_ref().map(|m| m.texture.key()),
            layer.roughness_map.as_ref().map(|m| m.texture.key()),
            layer.metalness_map.as_ref().map(|m| m.texture.key()),
            layer.occlusion.as_ref().map(|m| m.texture.key()),
            layer.height.as_ref().map(|m| m.texture.key()),
        ];
        keys.hash(&mut hasher);
        // The world's wind turns ripples that follow it.
        layer.ripples.direction_degrees.to_bits().hash(&mut hasher);
    }
    TerrainLayers {
        id: layers_id(id),
        key: hasher.finish(),
        layers,
        view,
        height_range: [
            placement.position.y,
            placement.position.y + placement.size.y,
        ],
        grid_origin: [corner.x, corner.z],
        grid_cell: [cell.x, cell.y],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    }
}

/// The least and most units across the ground a wet shore looks for its
/// water ([`shore_field`]), and how many times its widest band that is.
const SHORE_REACH: [f32; 2] = [8.0, 48.0];
const SHORE_REACH_PER_WIDTH: f32 = 16.0;

/// A WaterVolume over a terrain, for its shore ([`shore_field`]).
struct ShoreVolume {
    still: axcenity_core::water::StillVolume,
    /// The numbers that place it, for the shore's key.
    place: [f32; 9],
    /// How big its waves are against the shore (`terrain_water::shore_surf`).
    surf: f32,
}

/// The WaterVolumes among `volumes` whose boxes reach over the terrain at
/// `placement`, in the same order every frame.
fn volumes_over(
    world: &World,
    volumes: impl Iterator<Item = InstanceId>,
    placement: &Placement,
) -> Vec<ShoreVolume> {
    let low = placement.position - placement.size * Vec3::new(0.5, 0.0, 0.5);
    let high = placement.position + placement.size * Vec3::new(0.5, 1.0, 0.5);
    let mut over: Vec<_> = volumes
        .filter_map(|id| {
            let instance = world.get(id)?;
            let still = axcenity_core::water::StillVolume::of(instance)?;
            let (min, max) = still.bounds();
            let apart = max.x < low.x
                || min.x > high.x
                || max.z < low.z
                || min.z > high.z
                || max.y < low.y
                || min.y > high.y;
            if apart {
                return None;
            }
            let vector = |name| {
                instance
                    .property(name)
                    .and_then(Value::as_vector3)
                    .map_or([0.0; 3], |v| [v.x, v.y, v.z])
            };
            let [p, s, o] = ["Position", "Size", "Orientation"].map(vector);
            Some(ShoreVolume {
                still,
                place: [p[0], p[1], p[2], s[0], s[1], s[2], o[0], o[1], o[2]],
                surf: crate::terrain_water::shore_surf(&crate::terrain_water::water_look(instance)),
            })
        })
        .collect();
    // The same volumes in the same order every frame, for the key.
    over.sort_by(|a, b| {
        a.place
            .iter()
            .zip(&b.place)
            .map(|(a, b)| a.total_cmp(b))
            .find(|order| order.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    over
}

/// A terrain's [`ShoreField`](axcenity_render::ShoreField) while one of
/// its `layers` has a wet shore or a submerged colour and it has water
/// (its flood, from `water`, and the WaterVolumes over it, from `volumes`,
/// read only then), with each sample's surf from its nearest water's
/// waves (the terrain's, chunk by chunk from `surfs`, read only when made
/// again; a volume's, its own); `kept`, the last one, while its heights,
/// its water and its waves, the volumes' places and waves and the reach
/// are as they were.
fn shore_field(
    kept: Option<Arc<axcenity_render::ShoreField>>,
    layers: &TerrainLayers,
    data: &TerrainData,
    placement: &Placement,
    water: &crate::terrain_water::TerrainWater,
    surfs: impl FnOnce() -> crate::terrain_water::ChunkSurfs,
    volumes: impl FnOnce() -> Vec<ShoreVolume>,
) -> Option<Arc<axcenity_render::ShoreField>> {
    let flood = water.level;
    let widest = layers
        .layers
        .iter()
        .take(MAX_TERRAIN_LAYERS)
        .filter(|layer| layer.shore_wetness > 0.0 || layer.submerged_color != [1.0; 3])
        .map(|layer| layer.shore_wetness)
        .reduce(f32::max)?;
    let reach = (widest * SHORE_REACH_PER_WIDTH).clamp(SHORE_REACH[0], SHORE_REACH[1]);
    let mut hasher = DefaultHasher::new();
    ("shore", data.uid(), data.size()).hash(&mut hasher);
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
        placement.position.x,
        placement.position.y,
        placement.position.z,
        placement.size.x,
        placement.size.y,
        placement.size.z,
        reach,
        flood.unwrap_or(f32::NAN),
        // Its waves, which its surf follows.
        water.water.wave_height,
        water.water.wave_length,
        water.water.foam,
    ] {
        number.to_bits().hash(&mut hasher);
    }
    let follows = water.follows;
    (follows.waves, follows.direction, follows.current).hash(&mut hasher);
    let volumes = volumes();
    for volume in &volumes {
        volume.place.map(f32::to_bits).hash(&mut hasher);
        volume.surf.to_bits().hash(&mut hasher);
    }
    let key = hasher.finish();
    if let Some(kept) = kept.filter(|kept| kept.key == key) {
        return Some(kept);
    }
    let still: Vec<_> = volumes.iter().map(|volume| volume.still).collect();
    let surfs = surfs();
    let surf = |found: ShoreWater| match found {
        ShoreWater::Flood(x, z) => surfs.flood[surfs.chunk_of(x, z)],
        ShoreWater::Painted(x, z) => surfs.painted[surfs.chunk_of(x, z)],
        ShoreWater::Volume(index) => volumes[index].surf,
    };
    let samples =
        axcenity_terrain::shore::shore_samples_surfed(data, placement, flood, &still, reach, surf)?;
    let (size_x, size_z) = data.size();
    let cell = placement.cell_size(data);
    let corner = placement.position - placement.size / 2.0;
    Some(Arc::new(axcenity_render::ShoreField {
        key,
        samples_x: size_x as u32,
        samples_z: size_z as u32,
        origin: [corner.x, corner.z],
        cell: [cell.x, cell.y],
        reach,
        samples,
    }))
}

/// A TerrainLayer Instance as the renderer takes it. Its textures come
/// from `assets` (a missing file is reported there, once, and left out).
pub(crate) fn terrain_layer(layer: &Instance, assets: &Assets, index: usize) -> TerrainLayer {
    let texture_of = |name| {
        let path = layer.property(name).and_then(Value::as_str)?;
        if path.is_empty() {
            return None;
        }
        assets.texture(path).map(|image| image_texture(&image))
    };
    let number = |name, default: f32| {
        layer
            .property(name)
            .and_then(Value::as_number)
            .map_or(default, |n| n as f32)
    };
    let flag = |name| layer.property(name).and_then(Value::as_bool) == Some(true);
    let channel = |name| match layer.property(name).and_then(Value::as_texture_channel) {
        Some(TextureChannel::Green) => Channel::Green,
        Some(TextureChannel::Blue) => Channel::Blue,
        Some(TextureChannel::Alpha) => Channel::Alpha,
        Some(TextureChannel::Red) | None => Channel::Red,
    };
    let map = |name, channel, invert| {
        texture_of(name).map(|texture| ChannelMap {
            texture,
            channel,
            invert,
        })
    };
    let color_of = |name| {
        layer
            .property(name)
            .and_then(Value::as_color3)
            .map_or([1.0; 3], |c| [c.r, c.g, c.b])
    };
    let color = color_of("Color");
    let height = map("HeightMap", Channel::Red, false);
    let has_height = height.is_some();
    TerrainLayer {
        color,
        base_color_texture: texture_of("ColorMap"),
        normal: texture_of("NormalMap").map(|texture| NormalMap {
            texture,
            scale: number("NormalStrength", 1.0),
            flip_green: flag("NormalMapDirectX"),
        }),
        metalness_map: map("MetalnessMap", channel("MetalnessChannel"), false),
        roughness_map: map(
            "RoughnessMap",
            channel("RoughnessChannel"),
            flag("InvertRoughness"),
        ),
        occlusion: map(
            "AmbientOcclusionMap",
            channel("AmbientOcclusionChannel"),
            false,
        ),
        height,
        metalness: number("Metalness", 0.0).clamp(0.0, 1.0),
        roughness: number("Roughness", 0.9).clamp(0.0, 1.0),
        tile_size: number("TileSize", 8.0).max(0.05),
        rotation_degrees: number("TextureRotation", 0.0),
        triplanar: flag("Triplanar"),
        anti_tiling: number("AntiTiling", 0.65).clamp(0.0, 1.0),
        macro_variation: number("MacroVariation", 0.3).clamp(0.0, 1.0),
        shore_wetness: number("ShoreWetness", 0.0).max(0.0),
        submerged_color: color_of("SubmergedColor"),
        height_blend: number("HeightBlend", 0.5).clamp(0.0, 1.0),
        // Only with a height map to give it depth.
        parallax_depth: if has_height {
            number("ParallaxDepth", 0.0).clamp(0.0, MAX_PARALLAX_DEPTH)
        } else {
            0.0
        },
        ripples: Ripples {
            strength: number("RippleStrength", 0.0).clamp(0.0, 1.0),
            scale: number("RippleScale", Ripples::OFF.scale).clamp(0.02, 50.0),
            direction_degrees: number("RippleDirection", 0.0),
            breakup: number("RippleBreakup", Ripples::OFF.breakup).clamp(0.0, 1.0),
            max_slope_degrees: number("RippleMaxSlope", Ripples::OFF.max_slope_degrees)
                .clamp(1.0, 89.0),
        },
        debug_color: DEBUG_COLORS[index % MAX_TERRAIN_LAYERS],
        mesh_uv: false,
    }
}

/// `layer`'s ripples turned to the way `wind` blows across the ground,
/// when its `RippleFollowWind` is on (the default) and the wind blows:
/// sand and snow are laid out by the wind that blows over them.
fn ripples_in_wind(layer: &Instance, ripples: Ripples, wind: Vec3) -> Ripples {
    let follows = layer
        .property("RippleFollowWind")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let level = Vec2::new(wind.x, wind.z);
    if !follows || !ripples.is_on() || level.length() < WIND_TURNS_RIPPLES {
        return ripples;
    }
    Ripples {
        direction_degrees: level.y.atan2(level.x).to_degrees(),
        ..ripples
    }
}

/// The slowest level wind, in units a second, that turns ripples its way.
const WIND_TURNS_RIPPLES: f32 = 0.05;

/// The deepest a layer's height map is drawn, in units: past this the
/// steps of parallax occlusion mapping show as slices.
const MAX_PARALLAX_DEPTH: f32 = 0.5;

/// A chunk's mesh, handed to the renderer without copying it.
struct ChunkSource {
    key: u64,
    version: u64,
    mesh: ChunkMesh,
}

impl MeshSource for ChunkSource {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.mesh.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.mesh.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.mesh.uvs
    }
    fn indices(&self) -> &[u32] {
        &self.mesh.indices
    }
    fn version(&self) -> u64 {
        self.version
    }
}

struct WeightTexture {
    key: u64,
    size: (u32, u32),
    rgba: Vec<u8>,
    /// Values to read exactly ([`TextureSource::exact`]): the heights.
    exact: bool,
}

impl TextureSource for WeightTexture {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        self.size
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
    fn exact(&self) -> bool {
        self.exact
    }
}

/// Units round a road's pieces the ground under them is drawn in full
/// detail: two samples of an ordinary terrain, so the cells where Apply's
/// cut meets the ground round it are full detail too.
const ROAD_MARGIN: f32 = 4.0;

/// Where the roads are, from above: each piece a TerrainPath laid (its
/// MeshParts' boxes, X and Z), grown by [`ROAD_MARGIN`]. Apply cuts the
/// ground to just under a road's surface, and drawn with every 2nd or
/// 16th sample the ground would cut across the road's edges, standing up
/// through it in streaks (up to a few units on hills), so it's drawn in
/// full detail there.
fn road_footprints(world: &World) -> Vec<[f32; 4]> {
    let mut out = Vec::new();
    for path in world.all_below(world.workspace(), |class| {
        class == axcenity_core::ClassName::TerrainPath
    }) {
        let Some(path) = world.get(path) else {
            continue;
        };
        for &child in path.children() {
            let Some(piece) = world.get(child) else {
                continue;
            };
            if piece.class() != axcenity_core::ClassName::MeshPart {
                continue;
            }
            let (Some(at), Some(size)) = (
                piece.property("Position").and_then(Value::as_vector3),
                piece.property("Size").and_then(Value::as_vector3),
            ) else {
                continue;
            };
            let (hx, hz) = (size.x / 2.0 + ROAD_MARGIN, size.z / 2.0 + ROAD_MARGIN);
            out.push([at.x - hx, at.z - hz, at.x + hx, at.z + hz]);
        }
    }
    out
}

/// Whether a chunk round `center`, `half` across each way, has any of
/// `roads` ([`road_footprints`]) over it.
fn under_a_road(roads: &[[f32; 4]], center: Vec3, half: Vec3) -> bool {
    roads.iter().any(|&[x0, z0, x1, z1]| {
        center.x + half.x >= x0
            && center.x - half.x <= x1
            && center.z + half.z >= z0
            && center.z - half.z <= z1
    })
}

/// Where `ray` first hits a Workspace Terrain: the Terrain, how far along
/// the ray (units), and which way the ground faces there.
pub fn terrain_hit(
    world: &World,
    origin: Vec3,
    direction: Vec3,
    skip: &[InstanceId],
) -> Option<(InstanceId, f32, Vec3)> {
    let mut nearest: Option<(InstanceId, f32, Vec3)> = None;
    for id in world.all_below(world.workspace(), |class| {
        class == axcenity_core::ClassName::Terrain
    }) {
        if skip.contains(&id) {
            continue;
        }
        let Some(instance) = world.get(id) else {
            continue;
        };
        let (Some(placement), Some(data)) = (Placement::of(instance), world.terrain(id)) else {
            continue;
        };
        let Some(distance) =
            axcenity_terrain::raycast::raycast(data, &placement, origin, direction)
        else {
            continue;
        };
        if nearest.is_some_and(|(_, nearest, _)| nearest <= distance) {
            continue;
        }
        let point = origin + direction * distance;
        let grid = placement.to_grid(data, point.x, point.z).round();
        let (size_x, size_z) = data.size();
        let normal = placement.normal(
            data,
            (grid.x.max(0.0) as usize).min(size_x - 1),
            (grid.y.max(0.0) as usize).min(size_z - 1),
        );
        nearest = Some((id, distance, normal));
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{ClassName, Color3, SampleRect, Vector3};

    fn camera_at(position: Vec3) -> Camera {
        Camera {
            position,
            look_at: Vec3::ZERO,
            fov_y_degrees: 70.0,
        }
    }

    fn world_with_terrain() -> (World, InstanceId) {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        world.set_parent(terrain, Some(world.workspace())).unwrap();
        for color in [Color3::new(0.3, 0.6, 0.2), Color3::new(0.5, 0.5, 0.5)] {
            let layer = world.create(ClassName::TerrainLayer).unwrap();
            world.set_parent(layer, Some(terrain)).unwrap();
            world
                .set_property(layer, "Color", Value::Color3(color))
                .unwrap();
        }
        (world, terrain)
    }

    fn chunk_versions(items: &[DrawItem]) -> Vec<(u64, u64)> {
        items
            .iter()
            .filter_map(|item| match &item.shape {
                Shape::Mesh(mesh) if item.material.terrain.is_some() => {
                    Some((mesh.key(), mesh.version()))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_terrain_draws_one_item_per_chunk_with_its_layers() {
        let (world, _) = world_with_terrain();
        let mut cache = TerrainCache::new();
        let mut items = Vec::new();
        cache.draw_all(
            &world,
            &Assets::default(),
            &camera_at(Vec3::new(0.0, 50.0, 0.0)),
            &mut items,
            &mut Vec::new(),
        );
        // 257 samples is 8 × 8 chunks.
        assert_eq!(items.len(), 64);
        let surface = items[0].material.terrain.as_ref().unwrap();
        assert_eq!(surface.layers.layers.len(), 2);
        assert_eq!(surface.layers.layers[0].color, [0.3, 0.6, 0.2]);
        assert_eq!(
            items[0].transform,
            Mat4::from_translation(Vec3::new(0.0, -32.0, 0.0))
        );
        // Nothing painted, no rules: all the first layer.
        assert_eq!(&surface.weights[0].rgba()[..4], &[255, 0, 0, 0]);
    }

    /// The terrain's shore field, drawn the way a frame draws it: the
    /// ground under WaterVolumes first, then the terrain.
    fn shore_of(
        world: &World,
        cache: &mut TerrainCache,
    ) -> Option<Arc<axcenity_render::ShoreField>> {
        cache.water_ground.attach(world, &mut Vec::new());
        let mut items = Vec::new();
        cache.draw_all(
            world,
            &Assets::default(),
            &camera_at(Vec3::new(0.0, 50.0, 0.0)),
            &mut items,
            &mut Vec::new(),
        );
        items[0].material.terrain.as_ref()?.layers.shore.clone()
    }

    #[test]
    fn a_water_volume_sea_wets_the_coast_it_lies_against() {
        let (mut world, terrain) = world_with_terrain();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        // Ground rising along X, 0.1 a unit, through y = 0 at x = 0.
        {
            let data = world.terrain_mut(terrain).unwrap();
            let (size_x, size_z) = data.size();
            let cell = placement.cell_size(data).x;
            let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
            for z in 0..size_z {
                for x in 0..size_x {
                    let world_x = x as f32 * cell - placement.size.x / 2.0;
                    heights[z * size_x + x] = placement.height_of(world_x * 0.1);
                }
            }
        }
        let layer = world.get(terrain).unwrap().children()[0];
        world
            .set_property(layer, "ShoreWetness", Value::Number(1.0))
            .unwrap();
        let mut cache = TerrainCache::new();
        assert!(shore_of(&world, &mut cache).is_none(), "no water yet");
        // A sea: a box over the -X half, its top at y = 2 (x = 20 on land).
        let sea = world.create(ClassName::WaterVolume).unwrap();
        world.set_parent(sea, Some(world.workspace())).unwrap();
        let place = |world: &mut World, at: Vector3| {
            world
                .set_property(sea, "Position", Value::Vector3(at))
                .unwrap();
        };
        place(&mut world, Vector3::new(-80.0, -4.0, 0.0));
        world
            .set_property(
                sea,
                "Size",
                Value::Vector3(Vector3::new(240.0, 12.0, 400.0)),
            )
            .unwrap();
        let shore = shore_of(&world, &mut cache).expect("a wet shore by the sea");
        let row = shore.samples_x as usize * (shore.samples_z as usize / 2);
        let sample = |world_x: f32| {
            let x = ((world_x - shore.origin[0]) / shore.cell[0]).round() as usize;
            shore.samples[row + x]
        };
        assert_eq!(sample(-60.0)[1], 0.0, "under the sea");
        // 6 from the last sample under the sea (x = 18; the one at 20 is
        // at its top). The ground is 0.4 over it there, but rises 1 in 10,
        // no steeper than `shore::LEAST_RISE`, so it counts as 0.6 over.
        let bank = sample(24.0);
        assert!((bank[0] - 0.6).abs() < 0.05, "{bank:?}");
        assert!((bank[1] - 6.0).abs() <= 1.01, "{bank:?}");
        // The sea's default waves: the whole of the swash's sheen.
        assert_eq!(bank[2], 1.0, "{bank:?}");
        // Kept while nothing moves; made again when the sea does.
        assert!(Arc::ptr_eq(&shore, &shore_of(&world, &mut cache).unwrap()));
        place(&mut world, Vector3::new(-80.0, -5.0, 0.0));
        let lower = shore_of(&world, &mut cache).unwrap();
        assert_ne!(lower.key, shore.key);
        // And when it calms: none.
        world
            .set_property(sea, "WaveHeight", Value::Number(0.0))
            .unwrap();
        let calm = shore_of(&world, &mut cache).unwrap();
        assert_ne!(calm.key, lower.key);
        let x = ((24.0 - calm.origin[0]) / calm.cell[0]).round() as usize;
        assert_eq!(calm.samples[row + x][2], 0.0);
        // With no layer that has a wet shore, none is made.
        world
            .set_property(layer, "ShoreWetness", Value::Number(0.0))
            .unwrap();
        assert!(shore_of(&world, &mut cache).is_none());
    }

    #[test]
    fn a_shores_surf_follows_the_terrains_waves_and_calm_water_has_none() {
        let (mut world, terrain) = world_with_terrain();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        // Ground rising along X through y = 0 at x = 0, flooded to 0.
        {
            let data = world.terrain_mut(terrain).unwrap();
            let (size_x, size_z) = data.size();
            let cell = placement.cell_size(data).x;
            let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
            for z in 0..size_z {
                for x in 0..size_x {
                    let world_x = x as f32 * cell - placement.size.x / 2.0;
                    heights[z * size_x + x] = placement.height_of(world_x * 0.1);
                }
            }
        }
        let layer = world.get(terrain).unwrap().children()[0];
        world
            .set_property(layer, "ShoreWetness", Value::Number(1.0))
            .unwrap();
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        let mut cache = TerrainCache::new();
        let bank = |shore: &axcenity_render::ShoreField| {
            let row = shore.samples_x as usize * (shore.samples_z as usize / 2);
            let x = ((4.0 - shore.origin[0]) / shore.cell[0]).round() as usize;
            shore.samples[row + x]
        };
        // Half the terrain under water, open to its edge: a sea, the
        // default waves' whole surf.
        let sea = shore_of(&world, &mut cache).expect("a wet shore");
        assert!(bank(&sea)[1] > 0.0, "{:?}", bank(&sea));
        assert_eq!(bank(&sea)[2], 1.0, "{:?}", bank(&sea));
        // Waves set as calm as a pond's: none.
        world
            .set_property(terrain, "WaveHeight", Value::Number(0.01))
            .unwrap();
        let calm = shore_of(&world, &mut cache).unwrap();
        assert_ne!(calm.key, sea.key);
        assert_eq!(bank(&calm)[2], 0.0, "{:?}", bank(&calm));
    }

    /// The first chunk's first layer's ripples in `world`.
    fn first_ripples(world: &World) -> Ripples {
        let mut items = Vec::new();
        TerrainCache::new().draw_all(
            world,
            &Assets::default(),
            &camera_at(Vec3::new(0.0, 50.0, 0.0)),
            &mut items,
            &mut Vec::new(),
        );
        items[0].material.terrain.as_ref().unwrap().layers.layers[0].ripples
    }

    #[test]
    fn a_layer_draws_no_ripples_until_its_strength_is_raised() {
        let (mut world, terrain) = world_with_terrain();
        assert_eq!(first_ripples(&world), Ripples::OFF, "a new layer has none");
        let layer = world.get(terrain).unwrap().children()[0];
        for (name, value) in [
            ("RippleStrength", 0.4),
            ("RippleScale", 0.6),
            ("RippleDirection", 120.0),
            ("RippleBreakup", 0.7),
            ("RippleMaxSlope", 25.0),
        ] {
            world
                .set_property(layer, name, Value::Number(value))
                .unwrap();
        }
        let ripples = first_ripples(&world);
        assert_eq!(
            ripples,
            Ripples {
                strength: 0.4,
                scale: 0.6,
                direction_degrees: 120.0,
                breakup: 0.7,
                max_slope_degrees: 25.0,
            }
        );
        // The world's wind lays them across its own way...
        let workspace = world.workspace();
        world
            .set_property(
                workspace,
                "GlobalWind",
                Value::Vector3(axcenity_core::Vector3::new(0.0, 0.0, -3.0)),
            )
            .unwrap();
        assert!((first_ripples(&world).direction_degrees + 90.0).abs() < 1e-4);
        // ...unless they're told to keep theirs.
        world
            .set_property(layer, "RippleFollowWind", Value::Bool(false))
            .unwrap();
        assert_eq!(first_ripples(&world).direction_degrees, 120.0);
    }

    #[test]
    fn an_edit_rebuilds_only_the_chunks_it_touched() {
        let (mut world, terrain) = world_with_terrain();
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 2000.0, 0.0));
        let mut before = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut before, &mut Vec::new());
        let data = world.terrain_mut(terrain).unwrap();
        let middle = axcenity_core::SampleRect::new(48, 48, 49, 49);
        data.heights_mut_in(middle)[48 * 257 + 48] = 0.9;
        let mut after = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut after, &mut Vec::new());
        let (before, after) = (chunk_versions(&before), chunk_versions(&after));
        let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
        assert_eq!(changed, 1, "one chunk's mesh is rebuilt");
        // Its key stays, so the renderer updates it in place.
        assert!(before.iter().zip(&after).all(|(a, b)| a.0 == b.0));
    }

    #[test]
    fn nearby_chunks_get_full_detail_and_far_ones_less() {
        let (world, _) = world_with_terrain();
        let mut cache = TerrainCache::new();
        let mut items = Vec::new();
        // Low over one corner of the 512-unit terrain.
        cache.draw_all(
            &world,
            &Assets::default(),
            &camera_at(Vec3::new(-250.0, 10.0, -250.0)),
            &mut items,
            &mut Vec::new(),
        );
        let corners = |item: &DrawItem| match &item.shape {
            Shape::Mesh(mesh) => mesh.positions().len(),
            _ => 0,
        };
        let near = corners(&items[0]);
        let far = corners(&items[63]);
        assert!(near > far * 4, "{near} {far}");
    }

    #[test]
    fn neighbouring_tiles_meet_at_full_detail_along_their_seam() {
        let (mut world, west) = world_with_terrain();
        let east = world.duplicate(west).unwrap();
        world.set_parent(east, Some(world.workspace())).unwrap();
        let position = Placement::of(world.get(west).unwrap()).unwrap().position;
        world
            .set_property(
                east,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(
                    position.x + 512.0,
                    position.y,
                    position.z,
                )),
            )
            .unwrap();
        // One landscape over both: the heights follow the world's X and Z.
        for (id, from) in [(west, -256.0), (east, 256.0)] {
            let mut data = (**world.terrain(west).unwrap()).clone();
            let (size_x, _) = data.size();
            let all = data.bounds();
            for (i, h) in data.heights_mut_in(all).iter_mut().enumerate() {
                let x = from + (i % size_x) as f32 * 2.0;
                let z = (i / size_x) as f32 * 2.0;
                *h = 0.4 + 0.2 * (x * 0.013).sin() * (z * 0.021).cos();
            }
            world.set_terrain(id, Arc::new(data));
        }
        assert_eq!(tiles::neighbours(&world, west), vec![(Side::PosX, east)]);
        let mut cache = TerrainCache::new();
        cache.detail_distance = 40.0;
        let mut items = Vec::new();
        // Far off, so both sides of the seam are coarse but for the seam.
        cache.draw_all(
            &world,
            &Assets::default(),
            &camera_at(Vec3::new(-250.0, 40.0, -250.0)),
            &mut items,
            &mut Vec::new(),
        );
        let mut seam: [HashSet<[u32; 3]>; 2] = Default::default();
        for item in items.iter().filter(|item| item.material.terrain.is_some()) {
            let Shape::Mesh(mesh) = &item.shape else {
                continue;
            };
            let tile = usize::from(item.transform.w_axis.x > 0.0);
            for &corner in mesh.positions() {
                let at = item.transform.transform_point3(Vec3::from(corner));
                if (at.x - 256.0).abs() < 1e-3 {
                    seam[tile].insert([at.x.to_bits(), at.y.to_bits(), at.z.to_bits()]);
                }
            }
        }
        let [west_side, east_side] = seam;
        assert_eq!(west_side.len(), 257, "every sample along the seam");
        assert_eq!(west_side, east_side, "the same corners on both sides");
        // Without a neighbour, the far border is drawn coarse.
        let far: HashSet<u32> = items
            .iter()
            .filter(|item| item.material.terrain.is_some() && item.transform.w_axis.x > 0.0)
            .filter_map(|item| match &item.shape {
                Shape::Mesh(mesh) => Some((item.transform, mesh)),
                _ => None,
            })
            .flat_map(|(transform, mesh)| {
                mesh.positions()
                    .iter()
                    .map(move |&p| transform.transform_point3(Vec3::from(p)))
                    .collect::<Vec<_>>()
            })
            .filter(|at| (at.x - 768.0).abs() < 1e-3)
            .map(|at| at.z.to_bits())
            .collect();
        assert!(far.len() < 257, "{}", far.len());
    }

    /// Paul's "weird splicing" (2026-12-29): a straight strip where the sky
    /// showed through the forest floor. The renderer keeps a chunk's mesh by
    /// its key and uploads it again only for a new version, and each
    /// Generate preview (or Generate again after an undo) made its ground
    /// the same way, with the same versions, so chunks of the landscape
    /// before stayed drawn beside the new one's, with gaps where they met.
    #[test]
    fn a_new_landscape_made_the_same_way_never_draws_under_the_last_ones_versions() {
        let (mut world, terrain) = world_with_terrain();
        let landscape = |height: f32| {
            let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
            let all = data.bounds();
            data.heights_mut_in(all).fill(height);
            Arc::new(data)
        };
        let mut cache = TerrainCache::new();
        let mut drawn = |world: &World| {
            let mut items = Vec::new();
            cache.draw_all(
                world,
                &Assets::default(),
                &camera_at(Vec3::new(0.0, 50.0, 0.0)),
                &mut items,
                &mut Vec::new(),
            );
            chunk_versions(&items)
        };
        world.set_terrain(terrain, landscape(0.2));
        let first = drawn(&world);
        world.set_terrain(terrain, landscape(0.7));
        let second = drawn(&world);
        assert!(!first.is_empty());
        for chunk in &second {
            assert!(
                !first.contains(chunk),
                "a chunk of the new ground is drawn as the old"
            );
        }
    }

    #[test]
    fn the_ground_under_a_road_is_drawn_in_full_detail_far_away() {
        let (mut world, terrain) = world_with_terrain();
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let cell = placement.cell_size(world.terrain(terrain).unwrap());
        // The corners drawn over a spot near the terrain's far corner, from
        // above it, in X.
        let spot =
            placement.position + Vec3::new(placement.size.x * 0.4, 0.0, placement.size.z * 0.4);
        let across = |world: &World| {
            let mut cache = TerrainCache::new();
            cache.detail_distance = 10.0;
            let mut items = Vec::new();
            cache.draw_all(
                world,
                &Assets::default(),
                &camera_at(placement.position - placement.size * 0.5 + Vec3::Y * 40.0),
                &mut items,
                &mut Vec::new(),
            );
            let mut xs: Vec<f32> = items
                .iter()
                .filter(|item| item.material.terrain.is_some())
                .filter_map(|item| match &item.shape {
                    Shape::Mesh(mesh) => Some((item.transform, mesh)),
                    _ => None,
                })
                .flat_map(|(transform, mesh)| {
                    mesh.positions()
                        .iter()
                        .map(move |&p| transform.transform_point3(Vec3::from(p)))
                        .collect::<Vec<_>>()
                })
                .filter(|at| (at.x - spot.x).abs() <= 8.0 && (at.z - spot.z).abs() <= 8.0)
                .map(|at| at.x)
                .collect();
            xs.sort_by(f32::total_cmp);
            xs.dedup();
            xs.len()
        };
        let coarse = across(&world);
        // A road's piece over the spot.
        let path = world.create(ClassName::TerrainPath).unwrap();
        world.set_parent(path, Some(world.workspace())).unwrap();
        let piece = world.create(ClassName::MeshPart).unwrap();
        world.set_parent(piece, Some(path)).unwrap();
        world
            .set_property(
                piece,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(spot.x, spot.y, spot.z)),
            )
            .unwrap();
        world
            .set_property(
                piece,
                "Size",
                Value::Vector3(axcenity_core::Vector3::new(4.0, 1.0, 4.0)),
            )
            .unwrap();
        let detailed = across(&world);
        // Every sample across the spot (16 units), where far off fewer are.
        assert!(detailed as f32 >= 16.0 / cell.x, "{coarse} -> {detailed}");
        assert!(coarse * 2 <= detailed, "{coarse} -> {detailed}");
    }

    #[test]
    fn moving_the_camera_draws_every_chunk_every_frame_with_closed_seams() {
        let (mut world, terrain) = world_with_terrain();
        let data = world.terrain_mut(terrain).unwrap();
        let (size_x, _) = data.size();
        let all = data.bounds();
        for (i, h) in data.heights_mut_in(all).iter_mut().enumerate() {
            let (x, z) = ((i % size_x) as f32, (i / size_x) as f32);
            *h = 0.4 + 0.2 * (x * 0.05).sin() * (z * 0.07).cos();
        }
        let mut cache = TerrainCache::new();
        cache.detail_distance = 40.0;
        let assets = Assets::default();
        let mut levels_seen = HashSet::new();
        // Low over the 512-unit terrain from one corner to the other: the
        // chunks change level as the camera passes.
        for step in 0..=40 {
            let along = -300.0 + step as f32 * 15.0;
            let mut items = Vec::new();
            cache.draw_all(
                &world,
                &assets,
                &camera_at(Vec3::new(along, 20.0, along * 0.7)),
                &mut items,
                &mut Vec::new(),
            );
            let chunks: Vec<&Arc<dyn MeshSource>> = items
                .iter()
                .filter(|item| item.material.terrain.is_some())
                .filter_map(|item| match &item.shape {
                    Shape::Mesh(mesh) => Some(mesh),
                    _ => None,
                })
                .collect();
            assert_eq!(chunks.len(), 64, "every chunk is drawn at step {step}");
            levels_seen.extend(chunks.iter().map(|mesh| mesh.positions().len()));
            // Every edge inside the terrain has a triangle on each side,
            // wherever two levels meet: nothing to see through.
            let mut uses: HashMap<[[u32; 3]; 2], usize> = HashMap::new();
            for mesh in &chunks {
                let corner = |k: u32| mesh.positions()[k as usize].map(f32::to_bits);
                for triangle in mesh.indices().chunks(3) {
                    for k in 0..3 {
                        let (a, b) = (corner(triangle[k]), corner(triangle[(k + 1) % 3]));
                        *uses.entry(if a < b { [a, b] } else { [b, a] }).or_default() += 1;
                    }
                }
            }
            for (edge, count) in uses {
                let [a, b] = edge.map(|p| p.map(f32::from_bits));
                let border =
                    (a[0] == b[0] && a[0].abs() == 256.0) || (a[2] == b[2] && a[2].abs() == 256.0);
                assert_eq!(
                    count,
                    if border { 1 } else { 2 },
                    "step {step}: {a:?} to {b:?}"
                );
            }
        }
        assert!(levels_seen.len() > 3, "the chunks changed level");
    }

    #[test]
    fn an_override_is_drawn_instead_and_rays_hit_the_ground() {
        let (world, terrain) = world_with_terrain();
        let mut cache = TerrainCache::new();
        let mut flat = TerrainData::flat(65, 65, 0.0).unwrap();
        let all = flat.bounds();
        flat.heights_mut_in(all)[0] = 0.5;
        cache.set_override(terrain, Some(Arc::new(flat)), None);
        let mut items = Vec::new();
        cache.draw_all(
            &world,
            &Assets::default(),
            &camera_at(Vec3::new(0.0, 50.0, 0.0)),
            &mut items,
            &mut Vec::new(),
        );
        assert_eq!(items.len(), 4);
        cache.set_override(terrain, None, None);
        assert!(!cache.has_override(terrain));

        // The world's own terrain is flat at 0 (a quarter of 128, from -32).
        let (hit, distance, normal) =
            terrain_hit(&world, Vec3::new(10.0, 100.0, 10.0), Vec3::NEG_Y, &[]).unwrap();
        assert_eq!(hit, terrain);
        assert!((distance - 100.0).abs() < 0.01, "{distance}");
        assert!((normal - Vec3::Y).length() < 1e-5);
        assert!(
            terrain_hit(
                &world,
                Vec3::new(10.0, 100.0, 10.0),
                Vec3::NEG_Y,
                &[terrain]
            )
            .is_none()
        );
    }

    fn water_items(items: &[DrawItem]) -> Vec<&DrawItem> {
        items
            .iter()
            .filter(|item| item.material.water.is_some())
            .collect()
    }

    #[test]
    fn terrain_water_fills_only_the_chunks_whose_ground_dips_below_its_level() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        world
            .set_property(
                terrain,
                "WaterLevel",
                Value::Number(f64::from(ground) - 4.0),
            )
            .unwrap();
        world
            .set_property(terrain, "WaveHeight", Value::Number(1.5))
            .unwrap();
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        assert!(
            water_items(&items).is_empty(),
            "the ground is above the water everywhere"
        );

        // A hole in chunk (1, 1): only that chunk floods.
        let data = world.terrain_mut(terrain).unwrap();
        let hole = axcenity_core::SampleRect::new(48, 48, 49, 49);
        data.heights_mut_in(hole)[48 * 257 + 48] = 0.0;
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let water = water_items(&items);
        assert_eq!(water.len(), 1);
        assert_eq!(water[0].material.water.unwrap().wave_height, 1.5);
        // 32 cells of 2 units, from x = z = -256 + 64; its top at the level.
        let (scale, _, middle) = water[0].transform.to_scale_rotation_translation();
        assert_eq!(scale, Vec3::new(64.0, 1.0, 64.0));
        assert_eq!(middle, Vec3::new(-160.0, ground - 4.5, -160.0));
        assert!(!water[0].casts_shadow);

        // Up over all the ground: every chunk has water.
        world
            .set_property(
                terrain,
                "WaterLevel",
                Value::Number(f64::from(ground) + 1.0),
            )
            .unwrap();
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        assert_eq!(water_items(&items).len(), 64);

        // Off: none.
        world
            .set_property(terrain, "Water", Value::Bool(false))
            .unwrap();
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        assert!(water_items(&items).is_empty());
    }

    #[test]
    fn painted_water_draws_only_its_cells_that_show() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        // Four cells in chunk (1, 1), 3 units over the ground, and one in
        // chunk (0, 0) far under it.
        let level = (ground + 3.0 + 32.0) / 128.0;
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        let water = data.water_mut_in(all);
        for (x, z) in [(48, 48), (49, 48), (48, 49), (49, 49)] {
            water[z * 257 + x] = level;
        }
        water[5 * 257 + 5] = 0.0;
        world
            .set_property(terrain, "WaveHeight", Value::Number(0.75))
            .unwrap();
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let water = water_items(&items);
        assert_eq!(water.len(), 1, "the dry cell isn't drawn");
        assert_eq!(water[0].material.water.unwrap().wave_height, 0.75);
        let Shape::Mesh(mesh) = &water[0].shape else {
            panic!("painted water is a mesh of its cells");
        };
        // Four cells, each cut 2 × 2 (32 cells a chunk, 64 in the grid).
        assert_eq!(mesh.indices().len(), 4 * 2 * 2 * 6);
        assert!(
            mesh.positions()
                .iter()
                .all(|p| (p[1] - (ground + 3.0)).abs() < 1e-3)
        );
        let key = mesh.key();
        // Drawn again unchanged: the same mesh.
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let Shape::Mesh(again) = &water_items(&items)[0].shape else {
            unreachable!()
        };
        assert_eq!(again.key(), key);

        // Flooded higher: the flood covers it, so only the flood draws.
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        world
            .set_property(
                terrain,
                "WaterLevel",
                Value::Number(f64::from(ground) + 5.0),
            )
            .unwrap();
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        assert!(
            water_items(&items)
                .iter()
                .all(|item| matches!(&item.shape, Shape::Mesh(mesh) if mesh.key() == axcenity_render::water_surface().key()))
        );
    }

    /// Painted water carries a map of how deep it is at each corner, so
    /// its waves calm at the bank by the ground: dry corners 0, the
    /// corners two chunks share the same on both. Calmed by the screen
    /// instead, a corner the bank hid read as deep and its waves lifted
    /// it through the bank (white wedges along a river, 2026-12-25).
    #[test]
    fn painted_water_calms_by_its_own_depth_and_chunks_agree_where_they_meet() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        let height_of = |y: f32| (y + 32.0) / 128.0;
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        // A row of corners 2 over the ground, beside water 1 deep.
        let heights = data.heights_mut_in(all);
        for x in 28..37 {
            heights[50 * 257 + x] = height_of(ground + 2.0);
        }
        // Cells 29..35 (across the line between chunks at 32), two rows.
        let water = data.water_mut_in(all);
        for z in 48..50 {
            for x in 29..35 {
                water[z * 257 + x] = height_of(ground + 1.0);
            }
        }
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let water = water_items(&items);
        assert_eq!(water.len(), 2, "one item each side of the chunk line");
        let maps: Vec<_> = water
            .iter()
            .map(|item| item.material.water_ground.clone().expect("a ground map"))
            .collect();
        let (left, right) = if maps[0].min[0] < maps[1].min[0] {
            (&maps[0], &maps[1])
        } else {
            (&maps[1], &maps[0])
        };
        // A texel a corner of the chunk's 32 cells, centred on it.
        assert_eq!(left.texture.size(), (33, 33));
        let cell = left.size[0] / 33.0;
        assert!((right.min[0] - left.min[0] - 32.0 * cell).abs() < 1e-3);
        // Chunk (0, 1) starts at sample (0, 32), chunk (1, 1) at (32, 32).
        let texel = |map: &axcenity_render::WaterGround, x0: usize, x: usize, z: usize| {
            map.texture.rgba()[((z - 32) * 33 + x - x0) * 4]
        };
        let (left, right) = (
            |x: usize, z: usize| texel(left, 0, x, z),
            |x: usize, z: usize| texel(right, 32, x, z),
        );
        let deep = ((1.0 - (-1.0f32 / 4.0).exp()) * 255.0).round() as u8;
        assert_eq!(
            left(30, 49),
            deep,
            "1 deep, as core::water::ground keeps it"
        );
        assert_eq!(left(30, 50), 0, "the bank's corner is dry");
        assert_eq!(right(34, 50), 0);
        assert_eq!(left(32, 49), right(32, 49));
        assert_eq!(left(32, 48), right(32, 48));
        assert!(left(32, 49) > 0);
    }

    /// The flood carries a map of how deep it is over each chunk's
    /// corners too, so its waves calm on a beach by the ground. Calmed by
    /// the screen, a corner under the dry sand was hidden by it and read
    /// as deep, so its crests rose through the sand as white blobs apart
    /// from the water (2026-12-25, the coast sheet).
    #[test]
    fn the_flood_calms_by_its_depth_over_the_ground() {
        let (mut world, terrain) = world_with_terrain();
        let height_of = |y: f32| (y + 32.0) / 128.0;
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        // Ground at -1 for x under 40, at 3 beyond: a shore at x = 40.
        let heights = data.heights_mut_in(all);
        for z in 0..257 {
            for x in 0..257 {
                heights[z * 257 + x] = height_of(if x < 40 { -1.0 } else { 3.0 });
            }
        }
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        world
            .set_property(terrain, "WaterLevel", Value::Number(0.0))
            .unwrap();
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let flood = water_items(&items);
        assert!(!flood.is_empty());
        let deep = ((1.0 - (-1.0f32 / 4.0).exp()) * 255.0).round() as u8;
        // Chunk (1, 0) holds samples 32..=64: the shore is in it.
        let mut maps: Vec<_> = flood
            .iter()
            .map(|item| item.material.water_ground.clone().expect("a ground map"))
            .collect();
        maps.sort_by(|a, b| {
            (a.min[1], a.min[0])
                .partial_cmp(&(b.min[1], b.min[0]))
                .unwrap()
        });
        // Only chunks with ground under the flood draw it: two a row.
        assert_eq!(maps.len(), 2 * 8);
        let map = &maps[1];
        assert_eq!(map.texture.size(), (33, 33));
        let texel = |x: usize, z: usize| map.texture.rgba()[(z * 33 + x - 32) * 4];
        assert_eq!(texel(36, 5), deep, "1 under the flood");
        assert_eq!(texel(44, 5), 0, "the dry beach");
    }

    /// A painted pond's default waves are ripples and a sloping river's
    /// flow down it (`core::water::sizes`); waves set by hand are kept.
    #[test]
    fn painted_waters_default_waves_fit_its_size_and_a_river_flows() {
        let (mut world, terrain) = world_with_terrain();
        let data = world.terrain_mut(terrain).unwrap();
        let (size_x, _) = data.size();
        let ground = data.height(20, 20);
        let all = data.bounds();
        let water = data.water_mut_in(all);
        // A pond 10 cells across, and a river 4 cells wide falling along X.
        for z in 10..20 {
            for x in 10..20 {
                water[z * size_x + x] = ground + 0.02;
            }
        }
        for z in 60..64 {
            for x in 100..220 {
                water[z * size_x + x] = ground + 0.1 - 0.05 * (x - 100) as f32 / 120.0;
            }
        }
        let looks = |world: &World| {
            let mut cache = TerrainCache::new();
            let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
            let mut items = Vec::new();
            cache.draw_all(
                world,
                &Assets::default(),
                &camera,
                &mut items,
                &mut Vec::new(),
            );
            water_items(&items)
                .iter()
                .filter_map(|item| item.material.water)
                .collect::<Vec<_>>()
        };
        let drawn = looks(&world);
        let still: Vec<_> = drawn.iter().filter(|w| w.current == [0.0, 0.0]).collect();
        let flowing: Vec<_> = drawn.iter().filter(|w| w.current != [0.0, 0.0]).collect();
        assert!(!still.is_empty() && !flowing.is_empty(), "{drawn:?}");
        for pond in &still {
            assert!(pond.wave_height < 0.05, "{pond:?}");
            assert!(pond.wave_length < 3.0, "{pond:?}");
        }
        for river in &flowing {
            assert!(river.current[0] > 0.2, "downstream is +X: {river:?}");
            assert!(river.wave_height < 0.05, "{river:?}");
        }
        world
            .set_property(terrain, "WaveHeight", Value::Number(0.4))
            .unwrap();
        for look in looks(&world) {
            assert_eq!(look.wave_height, 0.4, "set by hand: {look:?}");
        }
    }

    /// Painted water coming down to the flood (a river reaching a lake)
    /// meets it as one surface: its corners beside flooded cells count the
    /// flood's level and keep their full mask, rather than fading out over
    /// the flood in a seam. Painted water well above the flood keeps its
    /// own feathered edge.
    #[test]
    fn painted_water_just_over_the_flood_meets_it_as_one_surface() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        let height_of = |y: f32| (y + 32.0) / 128.0;
        let flood = ground + 2.0;
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        world
            .set_property(terrain, "WaterLevel", Value::Number(f64::from(flood)))
            .unwrap();
        // A step up out of the flood at x = 40: ground 3 over it east of
        // there, with painted water on it 0.2 over the flood; and far off a
        // pond 2 over the flood.
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        let heights = data.heights_mut_in(all);
        for z in 40..60 {
            for x in 41..60 {
                heights[z * 257 + x] = height_of(flood + 3.0);
            }
        }
        let water = data.water_mut_in(all);
        for z in 44..50 {
            for x in 40..44 {
                water[z * 257 + x] = height_of(flood + 0.2);
            }
        }
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let painted: Vec<_> = water_items(&items)
            .into_iter()
            .filter_map(|item| match &item.shape {
                Shape::Mesh(mesh) if mesh.key() != axcenity_render::water_surface().key() => {
                    Some((item.transform, mesh.clone()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(painted.len(), 1);
        // The river is calm by its banks: a little of the flood's foam.
        let foam_of = |flood: bool| {
            water_items(&items)
                .iter()
                .find(|item| {
                    matches!(&item.shape, Shape::Mesh(mesh)
                        if (mesh.key() == axcenity_render::water_surface().key()) == flood)
                })
                .and_then(|item| item.material.water)
                .unwrap()
                .foam
        };
        assert!(foam_of(true) > 0.4, "{}", foam_of(true));
        // (Less still for a little river: its waves fit its size.)
        assert!(foam_of(false) <= foam_of(true) * 0.12 + 1e-6);
        let (transform, mesh) = &painted[0];
        // The corners on the line x = 40, between the flood's cells and the
        // painted ones, rows 45 to 48.
        let placement = Placement::of(world.get(terrain).unwrap()).unwrap();
        let data = world.terrain(terrain).unwrap();
        let (first, last) = (
            placement.sample_point(data, 40, 45),
            placement.sample_point(data, 40, 48),
        );
        let at_the_flood: Vec<_> = mesh
            .positions()
            .iter()
            .zip(mesh.tangents())
            .filter(|(p, _)| {
                let world = transform.transform_point3(Vec3::from(**p));
                (world.x - first.x).abs() < 1e-3
                    && world.z > first.z - 1e-3
                    && world.z < last.z + 1e-3
            })
            .collect();
        assert!(!at_the_flood.is_empty());
        for (p, t) in at_the_flood {
            assert!(
                (p[1] - (flood + 0.1)).abs() < 1e-2,
                "between them: {}",
                p[1]
            );
            assert!((t[3] + 1.0).abs() < 1e-4, "kept at full mask: {}", t[3]);
        }
    }

    /// Dragging the flood's `WaterLevel` over painted water rebuilds a
    /// chunk's painted mesh only when the level crosses one of its cells,
    /// and then under the same key with a new version, so the renderer
    /// rewrites its copy (and its ray traced BLAS) in place. Each frame of a
    /// drag used to give 22 chunks new keys, which the renderer and the ray
    /// traced scene kept (2026-11-26).
    #[test]
    fn dragging_the_water_level_keeps_each_painted_chunks_mesh() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        // Three cells 3 units over the ground and one 1 unit over it.
        let height_of = |y: f32| (y + 32.0) / 128.0;
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        let water = data.water_mut_in(all);
        for (x, z) in [(48, 48), (49, 48), (48, 49)] {
            water[z * 257 + x] = height_of(ground + 3.0);
        }
        water[49 * 257 + 49] = height_of(ground + 1.0);
        world
            .set_property(terrain, "Water", Value::Bool(true))
            .unwrap();
        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut painted_at = |world: &mut World, level: f32| {
            world
                .set_property(terrain, "WaterLevel", Value::Number(f64::from(level)))
                .unwrap();
            let mut items = Vec::new();
            cache.draw_all(world, &assets, &camera, &mut items, &mut Vec::new());
            let painted: Vec<_> = water_items(&items)
                .into_iter()
                .filter_map(|item| match &item.shape {
                    Shape::Mesh(mesh) if mesh.key() != axcenity_render::water_surface().key() => {
                        Some(mesh.clone())
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(painted.len(), 1, "one chunk of painted water at {level}");
            painted[0].clone()
        };
        let first = painted_at(&mut world, ground - 20.0);
        assert_eq!(first.indices().len(), 4 * 2 * 2 * 6);
        // A drag below every painted cell: nothing to build.
        for step in 1..=10 {
            let again = painted_at(&mut world, ground - 20.0 + 0.05 * step as f32);
            assert!(Arc::ptr_eq(&first, &again), "rebuilt at step {step}");
        }
        // Over the low cell: built again, under the same key.
        let crossed = painted_at(&mut world, ground + 2.0);
        assert_eq!(crossed.key(), first.key());
        assert_ne!(crossed.version(), first.version());
        assert_eq!(
            crossed.indices().len(),
            3 * 2 * 2 * 6,
            "the low cell is flooded"
        );
        // Back under it: as it was.
        let back = painted_at(&mut world, ground - 19.0);
        assert_eq!(back.key(), first.key());
        assert_eq!(back.indices().len(), first.indices().len());
    }

    #[test]
    fn painted_water_feathers_exposed_outer_edges_and_blends_adjacent_levels() {
        let (mut world, terrain) = world_with_terrain();
        let ground = {
            let data = world.terrain(terrain).unwrap();
            -32.0 + data.height(48, 48) * 128.0
        };
        let low = (ground + 2.0 + 32.0) / 128.0;
        let high = (ground + 4.0 + 32.0) / 128.0;
        let data = world.terrain_mut(terrain).unwrap();
        let all = data.bounds();
        let water = data.water_mut_in(all);
        // 2x2 block of cells: left column at `low`, right column at `high`.
        water[48 * 257 + 48] = low;
        water[49 * 257 + 48] = low;
        water[48 * 257 + 49] = high;
        water[49 * 257 + 49] = high;

        let mut cache = TerrainCache::new();
        let assets = Assets::default();
        let camera = camera_at(Vec3::new(0.0, 50.0, 0.0));
        let mut items = Vec::new();
        cache.draw_all(&world, &assets, &camera, &mut items, &mut Vec::new());
        let water = water_items(&items);
        assert_eq!(water.len(), 1);
        let Shape::Mesh(mesh) = &water[0].shape else {
            panic!("expected painted water mesh");
        };
        // Center vertex (shared by all 4 cells) must have full edge mask (-1.0)
        // and the averaged height of low and high (ground + 3.0).
        let has_interior_averaged = mesh
            .positions()
            .iter()
            .zip(mesh.tangents())
            .any(|(p, t)| (p[1] - (ground + 3.0)).abs() < 1e-2 && (t[3] - (-1.0)).abs() < 1e-4);
        assert!(
            has_interior_averaged,
            "shared interior corner averages adjacent levels and keeps full opacity"
        );
        // Exposed outer border vertices must carry tangent.w == -2.0 (edge_mask 0.0).
        let has_feathered_border = mesh.tangents().iter().any(|t| (t[3] - (-2.0)).abs() < 1e-4);
        assert!(
            has_feathered_border,
            "exposed unpainted border vertices are feathered to 0"
        );
    }
}
