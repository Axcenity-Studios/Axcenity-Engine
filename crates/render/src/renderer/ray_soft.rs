//! Rays traced in software (RL3, `docs/rendering/ray-tracing.md`): the
//! frame's items within the ray tracing distance as bounding volume
//! hierarchies (BVHs) built on the CPU, for ray traced GI on a GPU without
//! hardware ray queries (`ray_soft.wgsl` walks them in a compute shader).
//!
//! - Each mesh gets a BVH of its own, from its simplest level of detail
//!   (GI's light is soft, so the simplest copy does): small ones on the
//!   frame's thread, up to [`TRIANGLES_PER_FRAME`] triangles a frame, the
//!   rest on rayon's pool, joining a later frame; until then its items are
//!   left out. A caller's mesh whose version changes is built again.
//! - The items are those within reach of the camera's place rounded to a
//!   grid of [`REACH_STEPS`] steps across the reach (with that step's
//!   half-diagonal added, so nothing within reach of the camera itself is
//!   left out): the set, and the items' own BVH (the top one) made over
//!   their boxes, change only when the camera crosses a step, and the top
//!   BVH is written to the GPU only then.
//! - Everything is one storage buffer of `vec4`s, laid out as
//!   `ray_soft.wgsl` says: the meshes first, each new one written after the
//!   last (a forgotten one leaves a hole, closed up only once holes are
//!   more than half of the meshes' part), then the items and the top BVH.
//!
//! Before 2026-11-29 every new mesh was built in the frame (up to 100,000
//! triangles) and every mesh that came or went had the whole meshes' part
//! laid out and written again, and the items changed whenever one crossed
//! the reach: the Desert Homestead tour with GI traced in software held
//! its frame thread up about 17 ms some five times a second (1% lows of 30
//! frames a second, Paul's PC).
//! - Left out, unlike the hardware's scene: posed (skinned) characters, as
//!   their rest pose would put them in the wrong place; swaying plants keep
//!   their still shape; a cut-out's holes are guessed (half its triangles'
//!   hits are passed).

use glam::{Mat4, Vec3};
use rustc_hash::FxHashMap;

use super::clusters::RayKind;
use super::ray_cut_outs::has_holes;
use super::ray_tracing::{SurfaceRaw, Surfaces, mask_of, surface_of};
use super::{Draw, GpuMesh, MeshKey};

/// A traced mesh: the caller's mesh, and whether it's its rough stand-in
/// ([`stand_in`]) rather than its simplest copy.
type SoftKey = (MeshKey, bool);
use crate::draw_list::Shape;

/// The most triangles made into new BVHs on the frame's thread in one
/// frame; a mesh that doesn't fit what's left is built on rayon's pool.
pub(super) const TRIANGLES_PER_FRAME: u64 = 4_000;

/// How many steps across the reach the camera's place is rounded to for
/// choosing the items.
pub(super) const REACH_STEPS: f32 = 16.0;

/// Triangles in a mesh BVH's leaf, and items in the top one's.
const LEAF_TRIANGLES: usize = 4;
const LEAF_ITEMS: usize = 2;

/// Whether rays walk each node's children in the order they're stored
/// rather than the nearer first: `AXCENITY_SOFT_RAYS_STORED_ORDER=1`, read
/// once, to measure what walking the nearer first saves
/// (`docs/rendering/ray-tracing.md`).
fn stored_order() -> bool {
    static ASKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ASKED.get_or_init(|| {
        std::env::var("AXCENITY_SOFT_RAYS_STORED_ORDER").is_ok_and(|value| value.trim() == "1")
    })
}

/// A plant or a scattered thing whose bounding sphere is smaller than this
/// (a radius in units, about 2 m) adds little bounce light, so GI traced in
/// software leaves it out (2026-12-30): grass tufts, ferns, bushes, litter,
/// pebbles. Trees, tall hedges and big rocks stay. A plant is an item that
/// sways or one painted with a cull distance; nothing else is left out
/// however small, so a room's props still block light. On the owner's
/// forest leaving its bushes out (3.6 to 7.7 units wide) made the
/// shade 1.2% lighter under a tree and 2.5% beside a bush, at its edge no
/// different, and bounce light 2.49 to 2.12 ms in play (PC, `softgi2.sh`,
/// `softgi4.sh`); 2 left nothing out there.
pub(super) const SMALL_PLANT_RADIUS: f32 = 6.0;

/// Whether `item` is a plant: it sways, or it's painted or scattered with a
/// cull distance (not a terrain chunk).
pub(super) fn is_plant(item: &crate::DrawItem) -> bool {
    item.material.terrain.is_none()
        && (item.cull_distance > 0.0 || item.sway.is_some_and(|sway| !sway.is_still()))
}

/// What the software scene leaves out, as switches read once (to measure;
/// `docs/rendering/ray-tracing.md`): `AXCENITY_SOFT_GI_SMALL_RADIUS=<units>`
/// sets [`SMALL_PLANT_RADIUS`] (0 keeps every plant), and
/// `AXCENITY_SOFT_GI_PLANT_REACH=<units>` keeps plants only that near the
/// camera (the ray tracing distance otherwise), and
/// `AXCENITY_SOFT_GI_STAND_INS_FROM=<units>` traces plants that far and
/// farther by rough stand-ins ([`stand_in`]; 0 traces every plant so).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LeftOut {
    /// Plants with a bounding sphere smaller than this, in units.
    pub(super) small_radius: f32,
    /// Plants farther than this from the camera, in units, if any.
    pub(super) plant_reach: Option<f32>,
    /// Plants this far from the camera and farther, in units, are traced
    /// by their stand-ins, if any.
    pub(super) stand_ins_from: Option<f32>,
}

impl Default for LeftOut {
    fn default() -> Self {
        Self {
            small_radius: SMALL_PLANT_RADIUS,
            plant_reach: None,
            stand_ins_from: None,
        }
    }
}

impl LeftOut {
    fn asked() -> Self {
        static ASKED: std::sync::OnceLock<LeftOut> = std::sync::OnceLock::new();
        *ASKED.get_or_init(|| {
            let units = |name: &str| {
                std::env::var(name)
                    .ok()
                    .and_then(|value| value.trim().parse::<f32>().ok())
                    .filter(|units| units.is_finite() && *units >= 0.0)
            };
            Self {
                small_radius: units("AXCENITY_SOFT_GI_SMALL_RADIUS").unwrap_or(SMALL_PLANT_RADIUS),
                plant_reach: units("AXCENITY_SOFT_GI_PLANT_REACH"),
                stand_ins_from: units("AXCENITY_SOFT_GI_STAND_INS_FROM"),
            }
        })
    }

    /// Whether `item`, `radius` units round with its middle `distance` units
    /// from the camera, is left out.
    pub(super) fn leaves_out(&self, item: &crate::DrawItem, radius: f32, distance: f32) -> bool {
        is_plant(item)
            && (radius < self.small_radius
                || self
                    .plant_reach
                    .is_some_and(|reach| distance - radius > reach))
    }

    /// Whether `item`, `radius` units round with its middle `distance` units
    /// from the camera, is traced by its stand-in.
    pub(super) fn stands_in(&self, item: &crate::DrawItem, radius: f32, distance: f32) -> bool {
        is_plant(item)
            && self
                .stand_ins_from
                .is_some_and(|from| (distance - radius).max(0.0) >= from)
    }
}

/// The deepest a BVH is built: a walk of one needs a stack this deep plus
/// one, within `SOFT_STACK` (32) in ray_soft.wgsl.
const MOST_DEPTH: usize = 28;

/// A mesh's BVH unused for this many frames is freed.
const FORGET_AFTER: u64 = 600;

/// One `vec4` of the scene's buffer.
type Word = [f32; 4];

/// How many items and meshes the software scene holds, for tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SoftStats {
    /// Items in the top BVH.
    pub(super) items: u32,
    /// Meshes with a BVH.
    pub(super) meshes: u32,
    /// Their triangles.
    pub(super) triangles: u64,
    /// Meshes wanted but not built yet (being built on rayon's pool, or
    /// past the buffer's size).
    pub(super) meshes_waiting: u32,
    /// Words of the meshes' part left by meshes since forgotten.
    pub(super) holes: u32,
    /// Words written to the GPU this frame (the header's one at least).
    pub(super) words_written: u64,
    /// Of `items`: terrain chunks and items scattered over it, with their
    /// meshes' triangles an item at a time.
    pub(super) terrain_items: u32,
    pub(super) terrain_triangles: u64,
    pub(super) scattered_items: u32,
    pub(super) scattered_triangles: u64,
    /// Plants within reach left out ([`LeftOut`]).
    pub(super) small_plants: u32,
}

/// A node of a BVH as it's built: its box, and either its first child's
/// index (`count` 0; the second is next to it) or its first thing's.
#[derive(Clone, Copy, Debug)]
struct Node {
    low: Vec3,
    high: Vec3,
    first: u32,
    count: u32,
}

/// A BVH over the boxes it was built from: its nodes, the first the root,
/// and the boxes' order in its leaves.
struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

/// A mesh's BVH, laid out from 0: its nodes, then its triangles in the
/// order its leaves use them (three words each).
struct MeshBvh {
    words: Vec<Word>,
    nodes: usize,
    triangles: u32,
    /// The mesh's box, in its own space.
    low: Vec3,
    high: Vec3,
    version: u64,
    last_used: u64,
    /// A stand-in's share of rays passing each of its faces (of 256), solid
    /// and cut-out ([`stand_in`]); `None` for a mesh traced as it is.
    passes: Option<[u8; 2]>,
}

/// An item of the frame: its mesh, world-to-mesh matrix, mask, slot and
/// whether it's a cut-out.
#[derive(PartialEq)]
struct Item {
    mesh: SoftKey,
    to_mesh: Mat4,
    low: Vec3,
    high: Vec3,
    mask: u8,
    /// Of 256 rays meeting one of its triangles, how many pass it: 0 for a
    /// solid thing, [`CUT_OUT_PASSES`] for a cut-out, and a stand-in's own.
    passes: u8,
}

/// A mesh's BVH built on rayon's pool.
struct Built {
    key: SoftKey,
    bvh: MeshBvh,
}

/// The software scene: the meshes' BVHs and the buffer the GPU walks.
pub(super) struct SoftScene {
    meshes: FxHashMap<SoftKey, MeshBvh>,
    /// Where each mesh starts in the buffer (in words).
    placed: FxHashMap<SoftKey, u32>,
    /// The word after the last mesh's: where the items' part starts.
    mesh_end: u32,
    /// Words of the meshes' part no mesh uses any more.
    holes: usize,
    /// Meshes being built on rayon's pool, by the version asked for.
    building: FxHashMap<SoftKey, u64>,
    send: std::sync::mpsc::Sender<Built>,
    built: std::sync::mpsc::Receiver<Built>,
    /// The items' part (the items and the top BVH) as last written.
    tail: Vec<Word>,
    /// Where it was written from.
    tail_start: u32,
    /// The items it was made from.
    items: Vec<Item>,
    buffer: wgpu::Buffer,
    /// Its size in words.
    capacity: usize,
    /// What rays hitting each slot find.
    pub(super) surfaces: Surfaces,
    pub(super) stats: SoftStats,
    /// Whether rays walk each node's children in their stored order
    /// rather than the nearer first ([`stored_order`]; tests set it).
    pub(super) stored_order: bool,
    /// What it leaves out ([`LeftOut`]; tests set it).
    pub(super) left_out: LeftOut,
}

impl SoftScene {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let capacity = 1024;
        let (send, built) = std::sync::mpsc::channel();
        Self {
            meshes: FxHashMap::default(),
            placed: FxHashMap::default(),
            mesh_end: 1,
            holes: 0,
            building: FxHashMap::default(),
            send,
            built,
            tail: Vec::new(),
            tail_start: 1,
            items: Vec::new(),
            buffer: scene_buffer(device, capacity),
            capacity,
            surfaces: Surfaces::new(device),
            stats: SoftStats::default(),
            stored_order: stored_order(),
            left_out: LeftOut::asked(),
        }
    }

    /// The buffer `ray_soft.wgsl` reads as `soft_scene`.
    pub(super) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// Brings the scene up to date with this frame's `draws` within `reach`
    /// of `camera`: new meshes' BVHs within the budget, the items and their
    /// surfaces. `frame` counts frames; `mesh` finds an uploaded mesh, for
    /// its bounds.
    pub(super) fn prepare<'a>(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (frame, camera, reach): (u64, Vec3, f32),
        draws: &[Draw],
        mesh: impl Fn(MeshKey) -> Option<&'a GpuMesh>,
    ) {
        // The most words the buffer may hold.
        let limits = device.limits();
        let most_words = (limits
            .max_storage_buffer_binding_size
            .min(limits.max_buffer_size)
            / 16) as usize;
        // What rayon's pool built since the last frame.
        let mut new_meshes: Vec<SoftKey> = Vec::new();
        let arrived: Vec<Built> = self.built.try_iter().collect();
        for Built { key, mut bvh } in arrived {
            if self.building.get(&key) != Some(&bvh.version) {
                continue;
            }
            self.building.remove(&key);
            bvh.last_used = frame;
            self.take_in(key, bvh);
            new_meshes.push(key);
        }
        // The camera's place on the reach's grid, and the reach from it
        // that holds everything within `reach` of the camera.
        let step = (reach / REACH_STEPS).max(1.0);
        let anchor = (camera / step).round() * step;
        let reach = reach + step * 0.5 * 3f32.sqrt();
        let mut budget = TRIANGLES_PER_FRAME;
        let mut waiting = 0;
        let mut mesh_total: usize = self.meshes.values().map(|bvh| bvh.words.len()).sum();
        let mut items = Vec::new();
        let mut surfaces: Vec<SurfaceRaw> = Vec::new();
        let (mut terrain, mut scattered) = ((0u32, 0u64), (0u32, 0u64));
        let mut small_plants = 0;
        for draw in draws {
            let item = draw.item;
            if draw.fade > 1.0 {
                continue;
            }
            // A posed character's rest pose isn't where it stands.
            if item.skin.is_some() {
                continue;
            }
            let Some(gpu) = mesh(draw.mesh()) else {
                continue;
            };
            let (center, radius) = gpu.bounds.sphere(item.transform);
            if center.distance(anchor) - radius > reach {
                continue;
            }
            // From the camera's place on the grid, so the items change only
            // when that does.
            let distance = center.distance(anchor);
            if self.left_out.leaves_out(item, radius, distance) {
                small_plants += 1;
                continue;
            }
            let to_mesh = item.transform.inverse();
            if !to_mesh.is_finite() {
                continue;
            }
            // A plant as its rough stand-in, when asked.
            let rough = self.left_out.stands_in(item, radius, distance);
            let Some((key, version, built)) = self.mesh_for(&item.shape, frame, rough) else {
                continue;
            };
            if !built {
                waiting += 1;
                if self.building.get(&key) == Some(&version) {
                    continue;
                }
                let (triangles, size) = triangles_of(&item.shape);
                // Half the buffer at most, leaving the rest for the items.
                if mesh_total + size >= most_words / 2 {
                    continue;
                }
                mesh_total += size;
                if triangles > budget {
                    // Too big for what's left of this frame: on the pool.
                    self.building.insert(key, version);
                    let (shape, send) = (item.shape.clone(), self.send.clone());
                    rayon::spawn(move || {
                        let bvh = build_mesh(&shape, version, frame, rough);
                        let _ = send.send(Built { key, bvh });
                    });
                    continue;
                }
                waiting -= 1;
                budget -= triangles;
                self.building.remove(&key);
                self.take_in(key, build_mesh(&item.shape, version, frame, rough));
                new_meshes.push(key);
            }
            let bvh = &self.meshes[&key];
            if item.material.terrain.is_some() {
                terrain = (terrain.0 + 1, terrain.1 + u64::from(bvh.triangles));
            } else if item.cull_distance > 0.0 {
                scattered = (scattered.0 + 1, scattered.1 + u64::from(bvh.triangles));
            }
            let (low, high) = world_box(item.transform, bvh.low, bvh.high);
            let holes = has_holes(&item.material);
            items.push(Item {
                mesh: key,
                to_mesh,
                low,
                high,
                mask: mask_of(RayKind::of(item), draw.casts_shadow),
                passes: match bvh.passes {
                    Some(passes) => passes[usize::from(holes)],
                    None if holes => CUT_OUT_PASSES,
                    None => 0,
                },
            });
            // Worked out in the frame: this scene's surfaces never wait.
            let mut surface = surface_of(&item.material, &mut self.surfaces.texture_colors).0;
            if rough {
                // A stand-in's box has no inside: its back isn't solid.
                surface[0][3] = 1.0;
            }
            surfaces.push(surface);
        }

        // Meshes nothing has wanted for a while are freed, leaving holes.
        let placed = &mut self.placed;
        let holes = &mut self.holes;
        self.meshes.retain(|key, bvh| {
            let keep = frame.saturating_sub(bvh.last_used) < FORGET_AFTER;
            if !keep && placed.remove(key).is_some() {
                *holes += bvh.words.len();
            }
            keep
        });
        // Each new mesh goes after the last; once holes are more than half
        // of the meshes' part, it's laid out again from the start.
        let live = (self.mesh_end as usize - 1).saturating_sub(self.holes);
        let relaid = self.holes > 0 && self.holes > live;
        let mut writes: Vec<SoftKey> = Vec::new();
        if relaid {
            self.placed.clear();
            self.mesh_end = 1;
            self.holes = 0;
            let keys: Vec<SoftKey> = self.meshes.keys().copied().collect();
            for key in keys {
                self.placed.insert(key, self.mesh_end);
                self.mesh_end += self.meshes[&key].words.len() as u32;
                writes.push(key);
            }
        } else {
            for key in new_meshes {
                self.placed.insert(key, self.mesh_end);
                self.mesh_end += self.meshes[&key].words.len() as u32;
                writes.push(key);
            }
        }

        let tail_start = self.mesh_end;
        // The same items over the same meshes keep their part as it is.
        let unchanged = !relaid && tail_start == self.tail_start && items == self.items;
        let tail = if unchanged {
            std::mem::take(&mut self.tail)
        } else {
            self.tail_words(&items, tail_start)
        };
        let header: Word = if items.is_empty() {
            [0.0; 4]
        } else {
            // The top BVH's root is after the items.
            let root = tail_start as usize + 4 * items.len();
            [
                f32::from_bits(root as u32),
                f32::from_bits(items.len() as u32),
                f32::from_bits(u32::from(self.stored_order)),
                0.0,
            ]
        };

        let total = tail_start as usize + tail.len();
        let mut rewrite_tail = !unchanged;
        if total > self.capacity {
            self.capacity = total.next_power_of_two();
            self.buffer = scene_buffer(device, self.capacity);
            // Everything is written again into the new buffer.
            writes = self.placed.keys().copied().collect();
            rewrite_tail = true;
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&header));
        let mut words_written = 1;
        for key in &writes {
            let words = placed_words(&self.meshes[key], self.placed[key]);
            words_written += words.len() as u64;
            if !words.is_empty() {
                queue.write_buffer(
                    &self.buffer,
                    16 * u64::from(self.placed[key]),
                    bytemuck::cast_slice(&words),
                );
            }
        }
        if rewrite_tail && !tail.is_empty() {
            words_written += tail.len() as u64;
            queue.write_buffer(
                &self.buffer,
                16 * u64::from(tail_start),
                bytemuck::cast_slice(&tail),
            );
        }
        self.tail = tail;
        self.tail_start = tail_start;
        let item_count = items.len() as u32;
        self.items = items;
        self.surfaces.write(device, queue, surfaces);
        self.stats = SoftStats {
            items: item_count,
            meshes: self.meshes.len() as u32,
            triangles: self
                .meshes
                .values()
                .map(|bvh| u64::from(bvh.triangles))
                .sum(),
            meshes_waiting: waiting,
            holes: self.holes as u32,
            words_written,
            terrain_items: terrain.0,
            terrain_triangles: terrain.1,
            scattered_items: scattered.0,
            scattered_triangles: scattered.1,
            small_plants,
        };
    }

    /// Keeps `bvh` as `key`'s; a version it replaces leaves a hole where it
    /// was written.
    fn take_in(&mut self, key: SoftKey, bvh: MeshBvh) {
        if let Some(old) = self.meshes.insert(key, bvh)
            && self.placed.remove(&key).is_some()
        {
            self.holes += old.words.len();
        }
    }

    /// The key, version and whether it's built of the mesh `shape` is traced
    /// with (its simplest copy), marking it used this `frame`. `None` for a
    /// mesh with no triangles.
    fn mesh_for(&mut self, shape: &Shape, frame: u64, rough: bool) -> Option<(SoftKey, u64, bool)> {
        let (key, version) = match shape {
            Shape::Mesh(_) => {
                let source = simplest(shape)?;
                if source.indices().len() < 3 {
                    return None;
                }
                (MeshKey::Custom(source.key()), source.version())
            }
            builtin => (MeshKey::of(builtin), 0),
        };
        let key = (key, rough);
        let built = match self.meshes.get_mut(&key) {
            Some(bvh) if bvh.version == version => {
                bvh.last_used = frame;
                true
            }
            _ => false,
        };
        Some((key, version, built))
    }

    /// The items (in the top BVH's order) and the top BVH, from word
    /// `start`.
    fn tail_words(&self, items: &[Item], start: u32) -> Vec<Word> {
        if items.is_empty() {
            return Vec::new();
        }
        let boxes: Vec<(Vec3, Vec3)> = items.iter().map(|item| (item.low, item.high)).collect();
        let bvh = build_bvh(&boxes, LEAF_ITEMS);
        let mut words = Vec::with_capacity(items.len() * 4 + bvh.nodes.len() * 2);
        for &slot in &bvh.order {
            let item = &items[slot as usize];
            let rows = [0, 1, 2].map(|row| item.to_mesh.row(row).to_array());
            words.extend(rows);
            let root = self.placed.get(&item.mesh).copied().unwrap_or(0);
            words.push([
                f32::from_bits(root),
                f32::from_bits(u32::from(item.mask)),
                f32::from_bits(slot),
                f32::from_bits(u32::from(item.passes)),
            ]);
        }
        let nodes_start = start + 4 * items.len() as u32;
        for node in &bvh.nodes {
            let first = if node.count == 0 {
                nodes_start + 2 * node.first
            } else {
                start + 4 * node.first
            };
            words.push(node.low.extend(f32::from_bits(first)).to_array());
            words.push(node.high.extend(f32::from_bits(node.count)).to_array());
        }
        words
    }

    /// Bytes of its buffers.
    pub(super) fn bytes(&self) -> u64 {
        self.buffer.size() + self.surfaces.buffer.size()
    }
}

/// `bvh`'s words as written from word `base`: each node's first child or
/// thing moves along with it.
fn placed_words(bvh: &MeshBvh, base: u32) -> Vec<Word> {
    bvh.words
        .iter()
        .enumerate()
        .map(|(index, word)| {
            if index < bvh.nodes * 2 && index.is_multiple_of(2) {
                [
                    word[0],
                    word[1],
                    word[2],
                    f32::from_bits(word[3].to_bits() + base),
                ]
            } else {
                *word
            }
        })
        .collect()
}

fn scene_buffer(device: &wgpu::Device, words: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("software ray traced scene"),
        size: 16 * words as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The simplest copy of a caller's mesh `shape`: its last level of detail,
/// or itself.
fn simplest(shape: &Shape) -> Option<&dyn crate::MeshSource> {
    let Shape::Mesh(source) = shape else {
        return None;
    };
    let levels = source.lod_count();
    let simplest = (levels > 0)
        .then(|| source.lod(levels))
        .flatten()
        .unwrap_or(source);
    Some(simplest.as_ref())
}

/// A built-in shape's corners and triangles.
fn builtin_mesh(shape: &Shape) -> (Vec<[f32; 3]>, Vec<u32>) {
    let data = match shape {
        Shape::Sphere => crate::mesh::sphere(),
        Shape::Cylinder => crate::mesh::cylinder(),
        Shape::Wedge => crate::mesh::wedge(),
        Shape::CornerWedge => crate::mesh::corner_wedge(),
        _ => crate::mesh::block(),
    };
    (
        data.vertices.iter().map(|vertex| vertex.position).collect(),
        data.indices.iter().map(|&index| u32::from(index)).collect(),
    )
}

/// How many triangles `shape`'s traced mesh has, and about how many words
/// its BVH takes.
fn triangles_of(shape: &Shape) -> (u64, usize) {
    let triangles = match simplest(shape) {
        Some(source) => source.indices().len() / 3,
        // The built-in shapes are a few hundred at most.
        None => 256,
    };
    (triangles as u64, triangles * 4)
}

/// The BVH of `shape`'s traced mesh.
fn build_mesh(shape: &Shape, version: u64, frame: u64, rough: bool) -> MeshBvh {
    let (positions, indices) = match simplest(shape) {
        Some(source) => (source.positions().to_vec(), source.indices().to_vec()),
        None => builtin_mesh(shape),
    };
    let corner = |index: u32| {
        positions
            .get(index as usize)
            .map_or(Vec3::ZERO, |&position| Vec3::from(position))
    };
    let mut triangles: Vec<[Vec3; 3]> = indices
        .chunks_exact(3)
        .map(|t| [corner(t[0]), corner(t[1]), corner(t[2])])
        .collect();
    let mut passes = None;
    if rough && let Some(rough) = stand_in(&triangles, stand_in_light()) {
        triangles = rough.triangles;
        passes = Some(rough.passes);
    }
    let boxes: Vec<(Vec3, Vec3)> = triangles
        .iter()
        .map(|[a, b, c]| (a.min(*b).min(*c), a.max(*b).max(*c)))
        .collect();
    let bvh = build_bvh(&boxes, LEAF_TRIANGLES);
    let triangles_start = 2 * bvh.nodes.len() as u32;
    let mut words = Vec::with_capacity(bvh.nodes.len() * 2 + triangles.len() * 3);
    for node in &bvh.nodes {
        let first = if node.count == 0 {
            2 * node.first
        } else {
            triangles_start + 3 * node.first
        };
        words.push(node.low.extend(f32::from_bits(first)).to_array());
        words.push(node.high.extend(f32::from_bits(node.count)).to_array());
    }
    for &index in &bvh.order {
        let [a, b, c] = triangles[index as usize];
        words.push(a.extend(0.0).to_array());
        words.push((b - a).extend(0.0).to_array());
        words.push((c - a).extend(0.0).to_array());
    }
    let root = bvh.nodes[0];
    MeshBvh {
        words,
        nodes: bvh.nodes.len(),
        triangles: triangles.len() as u32,
        low: root.low,
        high: root.high,
        version,
        last_used: frame,
        passes,
    }
}

/// Of 256 rays meeting a cut-out's triangle, how many pass: half
/// (ray_soft.wgsl).
const CUT_OUT_PASSES: u8 = 128;

/// A mesh this small is traced as it is, never by a stand-in.
const STAND_IN_FROM: usize = 64;

/// Columns a side of the grid a stand-in's light through it is measured on.
const STAND_IN_GRID: usize = 16;

/// A plant's rough stand-in: a box over its crown, and how much light gets
/// through each of its faces.
struct StandIn {
    triangles: Vec<[Vec3; 3]>,
    /// Of 256 rays meeting a face, how many pass it: the plant's own
    /// triangles solid, then cut-outs.
    passes: [u8; 2],
}

/// A plant's rough stand-in for bounce light (2026-12-30): one box of 12
/// triangles over its crown, rather than its hundreds. The crown starts at
/// the lowest of 8 slices up the mesh at least half as wide as its widest,
/// so a tree's bare trunk is left under it and a bush's box starts at the
/// ground. How much light gets through is measured straight down through
/// the crown on a 16 × 16 grid of columns over its box: each column passes
/// all of the light if no triangle crosses it, none of it if one does
/// (solid) or half for each it crosses (a cut-out's, as a ray passes one of
/// its triangles half the time). A ray down through the box crosses its top
/// and bottom, so each face passes the square root of the columns' average.
/// Each face then lets through only `light` of that ([`STAND_IN_LIGHT`]).
/// `None` for a mesh with too few triangles to be worth it.
fn stand_in(triangles: &[[Vec3; 3]], light: f32) -> Option<StandIn> {
    if triangles.len() < STAND_IN_FROM {
        return None;
    }
    let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for corner in triangles.iter().flatten() {
        low = low.min(*corner);
        high = high.max(*corner);
    }
    let height = high.y - low.y;
    if height.is_nan() || height <= 0.0 {
        return None;
    }
    // How wide each of 8 slices up it is.
    const SLICES: usize = 8;
    let mut slice_low = [Vec3::splat(f32::INFINITY); SLICES];
    let mut slice_high = [Vec3::splat(f32::NEG_INFINITY); SLICES];
    for corner in triangles.iter().flatten() {
        let at = (((corner.y - low.y) / height * SLICES as f32) as usize).min(SLICES - 1);
        slice_low[at] = slice_low[at].min(*corner);
        slice_high[at] = slice_high[at].max(*corner);
    }
    let width = |at: usize| {
        let size = (slice_high[at] - slice_low[at]).max(Vec3::ZERO);
        size.x.max(size.z)
    };
    let widest = (0..SLICES).map(width).fold(0.0f32, f32::max);
    let first = (0..SLICES)
        .find(|&at| width(at) >= 0.5 * widest)
        .unwrap_or(0);
    let base = low.y + height * first as f32 / SLICES as f32;
    // The crown's box: everything from there up.
    let (mut crown_low, mut crown_high) =
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for corner in triangles.iter().flatten().filter(|corner| corner.y >= base) {
        crown_low = crown_low.min(*corner);
        crown_high = crown_high.max(*corner);
    }
    crown_low.y = base;
    let size = crown_high - crown_low;
    if size.x.is_nan() || size.z.is_nan() || size.x <= 0.0 || size.z <= 0.0 {
        return None;
    }
    // Triangles crossing each column, straight down.
    let mut crossings = vec![0u32; STAND_IN_GRID * STAND_IN_GRID];
    let cell = |value: f32, from: f32, across: f32| {
        ((value - from) / across * STAND_IN_GRID as f32).clamp(0.0, STAND_IN_GRID as f32 - 1.0)
    };
    for [a, b, c] in triangles {
        if a.y.max(b.y).max(c.y) < base {
            continue;
        }
        let (tri_low, tri_high) = (a.min(*b).min(*c), a.max(*b).max(*c));
        let (x0, x1) = (
            cell(tri_low.x, crown_low.x, size.x),
            cell(tri_high.x, crown_low.x, size.x),
        );
        let (z0, z1) = (
            cell(tri_low.z, crown_low.z, size.z),
            cell(tri_high.z, crown_low.z, size.z),
        );
        for zi in (z0.floor() as usize)..=(z1.floor() as usize) {
            for xi in (x0.floor() as usize)..=(x1.floor() as usize) {
                let point = (
                    crown_low.x + (xi as f32 + 0.37) / STAND_IN_GRID as f32 * size.x,
                    crown_low.z + (zi as f32 + 0.61) / STAND_IN_GRID as f32 * size.z,
                );
                if covers_from_above([*a, *b, *c], point) {
                    crossings[zi * STAND_IN_GRID + xi] += 1;
                }
            }
        }
    }
    let through = |cut_out: bool| {
        let total: f32 = crossings
            .iter()
            .map(|&count| match (count, cut_out) {
                (0, _) => 1.0,
                (_, false) => 0.0,
                (count, true) => 0.5f32.powi(count.min(64) as i32),
            })
            .sum();
        let face = (total / crossings.len() as f32).sqrt() * light;
        (face * 256.0).round().clamp(0.0, 255.0) as u8
    };
    Some(StandIn {
        triangles: box_triangles(crown_low, crown_high),
        passes: [through(false), through(true)],
    })
}

/// How much of the light measured straight down through a crown its
/// stand-in lets through (2026-12-30). A box passes what its leaves do
/// straight down, but light from the side crosses more of a real crown's
/// leaves than a box's two faces let on: with all of it the owner's forest
/// shade came out 3.5% lighter under a tree and 6.5% beside a bush than
/// with every leaf traced, with 80% 8.4% and 4.9% darker, with 90% 4.0%
/// darker and 1.7% lighter, but a deciduous forest's 14% darker under an
/// oak (PC pictures, `softgi3.sh` to `softgi5.sh`). A box is too rough a
/// shape for any one share: measured from below real Tree Studio trees,
/// the sky seen through it was 7 to 35% off even with each face's share
/// measured along its own axis, its corners blocking what a round crown
/// lets past. So stand-ins are off unless asked for.
const STAND_IN_LIGHT: f32 = 0.9;

/// [`STAND_IN_LIGHT`], or `AXCENITY_SOFT_GI_STAND_IN_LIGHT=<share>` (read
/// once), to compare.
fn stand_in_light() -> f32 {
    static LIGHT: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *LIGHT.get_or_init(|| {
        std::env::var("AXCENITY_SOFT_GI_STAND_IN_LIGHT")
            .ok()
            .and_then(|value| value.trim().parse::<f32>().ok())
            .filter(|share| share.is_finite() && *share >= 0.0)
            .map_or(STAND_IN_LIGHT, |share| share.min(1.0))
    })
}

/// Whether triangle `t` seen from above covers the point (x, z), strictly
/// inside, so a point on an edge two triangles share isn't counted twice
/// (the columns are sampled off their middles, where a grid's diagonals
/// would cross them).
fn covers_from_above(t: [Vec3; 3], (x, z): (f32, f32)) -> bool {
    let edge = |a: Vec3, b: Vec3| (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
    let (e0, e1, e2) = (edge(t[0], t[1]), edge(t[1], t[2]), edge(t[2], t[0]));
    (e0 > 0.0 && e1 > 0.0 && e2 > 0.0) || (e0 < 0.0 && e1 < 0.0 && e2 < 0.0)
}

/// The 12 triangles of the box `low`..`high`, each face's turned outward
/// (counter-clockwise seen from outside).
fn box_triangles(low: Vec3, high: Vec3) -> Vec<[Vec3; 3]> {
    let corner = |i: usize| {
        Vec3::new(
            if i & 1 == 0 { low.x } else { high.x },
            if i & 2 == 0 { low.y } else { high.y },
            if i & 4 == 0 { low.z } else { high.z },
        )
    };
    // Each face's corners, counter-clockwise from outside.
    const FACES: [[usize; 4]; 6] = [
        [0, 4, 6, 2], // -x
        [1, 3, 7, 5], // +x
        [0, 1, 5, 4], // -y
        [2, 6, 7, 3], // +y
        [0, 2, 3, 1], // -z
        [4, 5, 7, 6], // +z
    ];
    FACES
        .iter()
        .flat_map(|face| {
            let [a, b, c, d] = face.map(corner);
            [[a, b, c], [a, c, d]]
        })
        .collect()
}

/// The world box of a mesh box `low`..`high` placed by `transform`.
fn world_box(transform: Mat4, low: Vec3, high: Vec3) -> (Vec3, Vec3) {
    let mut world_low = Vec3::splat(f32::INFINITY);
    let mut world_high = Vec3::splat(f32::NEG_INFINITY);
    for corner in 0..8 {
        let point = Vec3::new(
            if corner & 1 == 0 { low.x } else { high.x },
            if corner & 2 == 0 { low.y } else { high.y },
            if corner & 4 == 0 { low.z } else { high.z },
        );
        let placed = transform.transform_point3(point);
        world_low = world_low.min(placed);
        world_high = world_high.max(placed);
    }
    (world_low, world_high)
}

/// A BVH over `boxes`, at most `leaf` of them a leaf (more only past
/// [`MOST_DEPTH`]): each node split at the median of its boxes' centers
/// along the axis they spread furthest. Its root is a leaf of nothing for
/// no boxes.
fn build_bvh(boxes: &[(Vec3, Vec3)], leaf: usize) -> Bvh {
    let mut order: Vec<u32> = (0..boxes.len() as u32).collect();
    let mut nodes = vec![Node {
        low: Vec3::ZERO,
        high: Vec3::ZERO,
        first: 0,
        count: 0,
    }];
    // Nodes still to fill: their index, their boxes in `order`, depth.
    let mut to_fill = vec![(0usize, 0usize, boxes.len(), 0usize)];
    while let Some((index, start, end, depth)) = to_fill.pop() {
        let these = &mut order[start..end];
        let mut low = Vec3::splat(f32::INFINITY);
        let mut high = Vec3::splat(f32::NEG_INFINITY);
        let mut center_low = low;
        let mut center_high = high;
        for &each in these.iter() {
            let (a, b) = boxes[each as usize];
            low = low.min(a);
            high = high.max(b);
            let center = (a + b) * 0.5;
            center_low = center_low.min(center);
            center_high = center_high.max(center);
        }
        if these.is_empty() {
            low = Vec3::ZERO;
            high = Vec3::ZERO;
        }
        if these.len() <= leaf || depth >= MOST_DEPTH {
            nodes[index] = Node {
                low,
                high,
                first: start as u32,
                count: these.len() as u32,
            };
            continue;
        }
        let spread = center_high - center_low;
        let axis = if spread.x >= spread.y && spread.x >= spread.z {
            0
        } else if spread.y >= spread.z {
            1
        } else {
            2
        };
        let middle = these.len() / 2;
        these.select_nth_unstable_by(middle, |a, b| {
            let center = |each: &u32| {
                let (low, high) = boxes[*each as usize];
                low[axis] + high[axis]
            };
            center(a).total_cmp(&center(b))
        });
        let children = nodes.len();
        nodes[index] = Node {
            low,
            high,
            first: children as u32,
            count: 0,
        };
        nodes.extend([nodes[index]; 2]);
        to_fill.push((children, start, start + middle, depth + 1));
        to_fill.push((children + 1, start + middle, end, depth + 1));
    }
    Bvh { nodes, order }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes a leaf of `bvh` holds, by walking it.
    fn leaves(bvh: &Bvh, node: usize, found: &mut Vec<u32>, depth: usize) -> usize {
        let at = bvh.nodes[node];
        if at.count > 0 {
            let first = at.first as usize;
            found.extend(&bvh.order[first..first + at.count as usize]);
            return depth;
        }
        let first = at.first as usize;
        leaves(bvh, first, found, depth + 1).max(leaves(bvh, first + 1, found, depth + 1))
    }

    #[test]
    fn a_bvh_holds_every_box_once_within_its_parents_and_stays_shallow() {
        let boxes: Vec<(Vec3, Vec3)> = (0..1000)
            .map(|i| {
                let at = Vec3::new((i % 10) as f32, (i / 10 % 10) as f32, (i / 100) as f32);
                (at, at + Vec3::splat(0.5))
            })
            .collect();
        let bvh = build_bvh(&boxes, LEAF_TRIANGLES);
        let mut found = Vec::new();
        let depth = leaves(&bvh, 0, &mut found, 0);
        found.sort_unstable();
        assert_eq!(found, (0..1000).collect::<Vec<u32>>());
        assert!(
            depth <= 9,
            "1,000 boxes four a leaf: about 8 deep, not {depth}"
        );
        for node in &bvh.nodes {
            if node.count == 0 {
                for child in [node.first, node.first + 1] {
                    let child = bvh.nodes[child as usize];
                    assert!(child.low.cmpge(node.low).all() && child.high.cmple(node.high).all());
                }
            }
        }
        let empty = build_bvh(&[], LEAF_ITEMS);
        assert_eq!((empty.nodes.len(), empty.nodes[0].count), (1, 0));
    }

    /// A tree: a trunk 0.2 wide up to 4 (32 triangles standing up) under a
    /// crown at 6 of half the squares of a 4 × 4 grid, like a checkerboard
    /// (256 triangles). Its stand-in is one box over the crown only, and
    /// lets through half the light straight down (the empty squares) when
    /// the crown is solid, and three quarters when it's a cut-out's.
    #[test]
    fn a_trees_stand_in_is_a_box_over_its_crown_letting_through_what_its_leaves_do() {
        let mut triangles = Vec::new();
        for step in 0..16 {
            let (y0, y1) = (step as f32 * 0.25, (step + 1) as f32 * 0.25);
            let (a, b) = (Vec3::new(-0.1, y0, 0.0), Vec3::new(0.1, y0, 0.0));
            let (c, d) = (Vec3::new(0.1, y1, 0.0), Vec3::new(-0.1, y1, 0.0));
            triangles.extend([[a, b, c], [a, c, d]]);
        }
        for z in 0..16 {
            for x in 0..16 {
                if (x + z) % 2 == 1 {
                    continue;
                }
                let (x0, z0) = (x as f32 * 0.25 - 2.0, z as f32 * 0.25 - 2.0);
                let corner = |dx: f32, dz: f32| Vec3::new(x0 + dx, 6.0, z0 + dz);
                let (a, b, c, d) = (
                    corner(0.0, 0.0),
                    corner(0.25, 0.0),
                    corner(0.25, 0.25),
                    corner(0.0, 0.25),
                );
                triangles.extend([[a, b, c], [a, c, d]]);
            }
        }
        let rough = stand_in(&triangles, 1.0).expect("a stand-in");
        assert_eq!(rough.triangles.len(), 12);
        let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for corner in rough.triangles.iter().flatten() {
            low = low.min(*corner);
            high = high.max(*corner);
        }
        // The crown starts in the top slice of 8 (from 5.25), over the bare
        // trunk; the box is the crown's width.
        assert!(
            (low.y - 5.25).abs() < 1e-4 && (high.y - 6.0).abs() < 1e-4,
            "{low} {high}"
        );
        assert!(
            (low.x + 2.0).abs() < 1e-4 && (high.x - 2.0).abs() < 1e-4,
            "{low} {high}"
        );
        // Half the columns are clear: each face passes the square root of a
        // half solid (181 of 256), of three quarters as a cut-out (222).
        assert_eq!(rough.passes, [181, 222]);
        // Too few triangles: traced as it is.
        assert!(stand_in(&triangles[..40], 1.0).is_none());
    }

    #[test]
    fn a_mesh_bvh_points_its_leaves_at_their_triangles() {
        let bvh = build_mesh(&Shape::Block, 0, 0, false);
        assert_eq!(bvh.triangles, 12);
        assert_eq!(bvh.words.len(), bvh.nodes * 2 + 12 * 3);
        assert_eq!((bvh.low, bvh.high), (Vec3::splat(-0.5), Vec3::splat(0.5)));
        let mut triangles = 0;
        for node in 0..bvh.nodes {
            let count = bvh.words[node * 2 + 1][3].to_bits();
            let first = bvh.words[node * 2][3].to_bits() as usize;
            if count > 0 {
                assert!(first >= bvh.nodes * 2 && (first - bvh.nodes * 2).is_multiple_of(3));
                triangles += count;
            } else {
                assert!(first.is_multiple_of(2) && first < bvh.nodes * 2);
            }
        }
        assert_eq!(triangles, 12);
    }
}
