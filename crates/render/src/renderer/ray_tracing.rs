//! Hardware ray tracing's scene (`docs/rendering/ray-tracing.md`): every
//! drawn mesh as a bottom-level acceleration structure (BLAS), and the
//! frame's items within the ray tracing distance as one top-level structure
//! (TLAS) that ray queries trace against.
//!
//! It exists only while something traces rays (a ray traced effect, or the
//! editor's Ray Hits view) on a GPU with wgpu's ray queries
//! ([`crate::Capabilities::ray_queries`]); otherwise nothing here is made.
//!
//! - A mesh's BLAS is built the first frame it's wanted, up to
//!   [`BLAS_TRIANGLES_PER_FRAME`] triangles a frame, so a big import builds
//!   over a few frames. Until it's built its items are left out. A caller's
//!   mesh whose [`MeshSource::version`](crate::MeshSource::version) changes
//!   is built again (wgpu has no refit, so every update is a full build).
//! - The TLAS keeps one slot per item in draw-list order and is rebuilt
//!   only when a slot changed (an item moved, came or went). wgpu uploads
//!   the instances from the lowest changed slot up, so a still scene costs
//!   nothing after its first frame.
//! - Posed (skinned or morphed) items get a BLAS of their own each frame,
//!   built from the frame's posed corners (`posing.rs`, CO8: joints,
//!   identity shapes and expressions alike), within a budget, nearest
//!   first; one past the budget is left out (its mesh's rest pose would be
//!   wrong).
//! - Swaying plants in a wind get a bent copy of their mesh each frame, a
//!   BLAS of their own (`ray_sway.rs`), within a budget, nearest first,
//!   and only within [`SWAY_DISTANCE`]: past it every plant is traced at
//!   rest, and its item isn't read for its sway at all.
//! - Small still items share a BLAS by the square of ground they stand on
//!   (`ray_groups.rs`), one TLAS instance a group.
//! - A small plant's ray traced shadow ends at [`SMALL_PLANT_SHADOW_REACH`]
//!   (thinning out over [`SMALL_PLANT_SHADOW_FADE`] before it), and rays
//!   pass through a cut-out's holes only within [`HOLES_REACH`]: further
//!   off, every hit on its cards counts (its slot has no holes), which
//!   ends a shadow ray at the first leaf it meets.

use std::sync::Arc;

use glam::{Mat4, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};

use super::clusters::{Cluster, RayKind};
use super::gpu_timer::{GpuTimer, RayStep};
use super::posing::Posing;
use super::ray_cut_outs::{CutOutRaw, CutOuts};
use super::ray_groups::{
    GROUP_TRIANGLES_PER_FRAME, GROUPED_TRIANGLES, GroupKey, MIN_GROUP, Member, StillGroups,
    fold_print, group_cell, grouped_by_item, item_print,
};
use super::ray_still_cache::{Reused, Seen, StillCache};
use super::ray_sway::{
    BENT_TRIANGLES, BentMeshes, BundleKey, POSED_TRIANGLES, PosedKey, SEEN_SWAY_PIXELS, Sight,
    Swaying, bending, bent_every_frame, bundle_cell,
};
use super::scene::gpu_mesh_in;
use super::texture_jobs::TextureJobs;
use super::{Draw, GpuMesh, MeshKey, ScenePipeline, StandInKey};
use crate::draw_list::{DrawItem, Material};

/// Solid items that cast shadows.
pub(super) const MASK_SOLID: u8 = 1 << 0;
/// Items with cut-out textures (`alpha_cutoff`) that cast shadows.
pub(super) const MASK_CUT_OUT: u8 = 1 << 1;
/// See-through items and water.
pub(super) const MASK_SEE_THROUGH: u8 = 1 << 2;
/// Solid items with `casts_shadow` off.
pub(super) const MASK_NO_SHADOW: u8 = 1 << 3;
/// Cut-out items with `casts_shadow` off.
pub(super) const MASK_NO_SHADOW_CUT_OUT: u8 = 1 << 4;

/// The most triangles built into new BLASes in one frame. One mesh bigger
/// than this is still built whole, on a frame of its own. About 5 ms on an
/// RX 9070 XT (2.6 ms per million, `docs/research/hardware-ray-tracing.md`).
pub(super) const BLAS_TRIANGLES_PER_FRAME: u64 = 2_000_000;

/// A mesh's BLAS unused for this many frames is freed, as meshes are.
const FORGET_AFTER: u64 = 600;

/// The most triangles of built mesh BLASes compacted in one frame
/// (`Compaction`). A compaction is a copy on the GPU, far cheaper than the
/// build, but a whole project's meshes come ready together.
const COMPACTED_TRIANGLES_PER_FRAME: u64 = 4_000_000;

/// A mesh BLAS asked to be compacted that the driver hasn't readied in
/// this many frames is left as built.
const COMPACTION_GIVE_UP: u64 = 600;

/// Swaying items further than this from the camera (units, to the nearest
/// point of their bounds) are traced at rest. In Overgrown Street's dense
/// views the bending budget ran out at about 26 units anyway, and deciding
/// each further plant's sway read 48,000 items a frame.
pub(super) const SWAY_DISTANCE: f32 = 32.0;

/// A cut-out no bigger than this (the radius of its bounds, units) is a
/// small plant: ground cover, a fern, a bush.
pub(super) const SMALL_PLANT_RADIUS: f32 = 4.0;

/// How far from the camera (units) a small plant casts a ray traced
/// shadow, thinning out over the last [`SMALL_PLANT_SHADOW_FADE`].
pub(super) const SMALL_PLANT_SHADOW_REACH: f32 = 55.0;
pub(super) const SMALL_PLANT_SHADOW_FADE: f32 = 5.0;

/// An item that casts no shadow and is no bigger than this (the radius of
/// its bounds, units) is ground cover too small to trace: a fallen leaf, a
/// pebble, a tuft. Left out of the ray traced scene, it isn't in the
/// TLAS, and ray traced ambient occlusion and GI don't speckle the ground
/// under it with its many small hits (Overgrown Street's leaf litter,
/// 2026-12-06). It's still drawn, and screen-space effects still see it.
pub(super) const TINY_COVER_RADIUS: f32 = 1.0;

/// How far from the camera (units) rays pass through a cut-out's holes.
pub(super) const HOLES_REACH: f32 = 60.0;

/// How much of its ray traced shadow a small plant `distance` units away
/// casts: all of it, then thinning to none at [`SMALL_PLANT_SHADOW_REACH`].
pub(super) fn small_plant_shadow(distance: f32) -> f32 {
    if !reach_on("AXCENITY_NO_SMALL_PLANT_REACH", &SMALL_PLANT_OFF) {
        return 1.0;
    }
    let start = SMALL_PLANT_SHADOW_REACH - SMALL_PLANT_SHADOW_FADE;
    (1.0 - (distance - start) / SMALL_PLANT_SHADOW_FADE).clamp(0.0, 1.0)
}

/// Measuring switches, to time the ray traced scene as it was before
/// 2026-11-27 on one build: `AXCENITY_NO_RAY_GROUPS` traces every item as
/// an instance of its own, `AXCENITY_NO_RAY_REACHES` bends swaying plants,
/// casts small plants' shadows and passes rays through holes at any
/// distance (`docs/rendering/ray-tracing.md`); `AXCENITY_NO_SWAY_DISTANCE`,
/// `AXCENITY_NO_SMALL_PLANT_REACH` and `AXCENITY_NO_HOLES_REACH` lift one
/// of the three.
fn switch_off(name: &str, cell: &'static std::sync::OnceLock<bool>) -> bool {
    *cell.get_or_init(|| std::env::var_os(name).is_some())
}

/// Whether each mesh's and still group's BLAS is compacted once built
/// (`Compaction`), unless
/// `AXCENITY_NO_BLAS_COMPACTION` is set, to measure without.
pub(super) fn compaction_on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !switch_off("AXCENITY_NO_BLAS_COMPACTION", &OFF)
}

pub(super) fn groups_on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !switch_off("AXCENITY_NO_RAY_GROUPS", &OFF)
}

static SMALL_PLANT_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static SWAY_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static HOLES_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
static TINY_COVER_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// [`TINY_COVER_RADIUS`], or 0 (every item traced) with
/// `AXCENITY_NO_TINY_COVER` set, to measure without.
pub(super) fn tiny_cover_radius() -> f32 {
    if switch_off("AXCENITY_NO_TINY_COVER", &TINY_COVER_OFF) {
        0.0
    } else {
        TINY_COVER_RADIUS
    }
}

/// Whether the reach `name` lifts is kept: neither it nor
/// `AXCENITY_NO_RAY_REACHES` is set.
fn reach_on(name: &str, cell: &'static std::sync::OnceLock<bool>) -> bool {
    static ALL_OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !switch_off("AXCENITY_NO_RAY_REACHES", &ALL_OFF) && !switch_off(name, cell)
}

/// [`SWAY_DISTANCE`] and [`HOLES_REACH`], or no limit when lifted.
pub(super) fn sway_distance() -> f32 {
    if reach_on("AXCENITY_NO_SWAY_DISTANCE", &SWAY_OFF) {
        SWAY_DISTANCE
    } else {
        f32::MAX
    }
}

pub(super) fn holes_reach() -> f32 {
    if reach_on("AXCENITY_NO_HOLES_REACH", &HOLES_OFF) {
        HOLES_REACH
    } else {
        f32::MAX
    }
}

/// The steps of [`RayScene::prepare`] on the frame's thread, in the order
/// they run: together they are the "Ray traced scene" `CpuSection` but for
/// what `prepare_scene` does around them. Timed while
/// `AXCENITY_RAY_STEP_TIMES` is set, for `RenderStats::ray_cpu_times`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayCpuStep {
    /// Each draw within reach and its tables' rows (`want`, on the
    /// renderer's threads, then gathered).
    Wanted,
    /// Each wanted item's mesh BLAS looked up, new ones made.
    Meshes,
    /// Posed and swaying items chosen and bent (`RayScene::bend`).
    Bending,
    /// Small still items grouped (`RayScene::group_still`).
    Groups,
    /// Slots and TLAS instances laid out, bundles filled.
    Layout,
    /// The slots', cut-outs' and surfaces' tables written.
    Tables,
    /// The TLAS's instances set.
    Instances,
    /// The bending and the builds recorded.
    Recording,
    /// Freeing what isn't used and the counts.
    After,
}

impl RayCpuStep {
    pub const COUNT: usize = 9;
    pub const ALL: [RayCpuStep; Self::COUNT] = [
        Self::Wanted,
        Self::Meshes,
        Self::Bending,
        Self::Groups,
        Self::Layout,
        Self::Tables,
        Self::Instances,
        Self::Recording,
        Self::After,
    ];

    /// The step's name, as `--bench` prints it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Wanted => "Ray traced scene: wanted items",
            Self::Meshes => "Ray traced scene: mesh BLASes",
            Self::Bending => "Ray traced scene: bending",
            Self::Groups => "Ray traced scene: still groups",
            Self::Layout => "Ray traced scene: layout",
            Self::Tables => "Ray traced scene: tables",
            Self::Instances => "Ray traced scene: TLAS instances",
            Self::Recording => "Ray traced scene: recording",
            Self::After => "Ray traced scene: after",
        }
    }
}

/// Whether [`RayCpuStep`]s are timed (`AXCENITY_RAY_STEP_TIMES`, which
/// splits the GPU's builds into [`RayStep`]s too).
fn times_cpu_steps() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AXCENITY_RAY_STEP_TIMES").is_some())
}

/// Laps of [`RayCpuStep`]s, or nothing while they aren't timed.
struct CpuLaps(Option<(web_time::Instant, [std::time::Duration; RayCpuStep::COUNT])>);

impl CpuLaps {
    fn start(on: bool) -> Self {
        Self(on.then(|| (web_time::Instant::now(), Default::default())))
    }

    /// Ends `step`: the time since the last lap is its.
    fn lap(&mut self, step: RayCpuStep) {
        if let Some((last, times)) = &mut self.0 {
            let now = web_time::Instant::now();
            times[step as usize] += now - *last;
            *last = now;
        }
    }
}

/// How many items ray tracing saw in a frame, for [`crate::RenderStats`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RayTracingStats {
    /// Items in the TLAS (its slots).
    pub instances: u32,
    /// The TLAS's instances: items with one of their own, groups and
    /// bundles (what wgpu walks each time it builds the TLAS).
    pub tlas_instances: u32,
    /// Meshes with a built BLAS.
    pub meshes: u32,
    /// Their triangles.
    pub triangles: u64,
    /// Meshes wanted but not built yet (waiting for the per-frame budget).
    pub meshes_waiting: u32,
    /// Of `meshes`, those whose BLAS has been compacted (all but the newest
    /// few, unless `AXCENITY_NO_BLAS_COMPACTION` is set).
    pub meshes_compacted: u32,
    /// Meshes whose BLAS was built this frame (new, or a new version).
    pub meshes_built: u32,
    /// Whether what rays find changed this frame: the TLAS was rebuilt for
    /// an item that moved, came or went, or a mesh or group built, or a
    /// texture's cut-out alpha or average color came in.
    pub rebuilt: bool,
    /// Meshes and groups whose BLAS was swapped for its compacted copy
    /// this frame.
    /// The TLAS is rebuilt for them too, but rays find the same, so it
    /// isn't `rebuilt` (the Path Traced view keeps its sums).
    pub compacted_now: u32,
    /// Paths a pixel the editor's Path Traced view has averaged so far (0
    /// while it isn't shown).
    pub path_traced_paths: u32,
    /// Swaying items bent by the wind into BLASes of their own this frame.
    pub bent: u32,
    /// Posed (skinned) characters moved into BLASes of their own this
    /// frame.
    pub posed: u32,
    /// The bent and posed copies' triangles, built into BLASes this frame
    /// (a bent bundle kept from the frame before isn't counted).
    pub moving_triangles: u64,
    /// Bundles of bent copies traced this frame (one BLAS and TLAS
    /// instance each), and how many of them were built this frame: about
    /// half, the rest kept from the frame before (`ray_sway.rs`).
    pub bundles: u32,
    pub bundles_built: u32,
    /// Posed characters in reach left out for the per-frame budget.
    pub posed_left_out: u32,
    /// Swaying items whose sway shows that were traced at rest this frame,
    /// for the per-frame budget: their shadows stand still while they move.
    pub bent_left_out: u32,
    /// How far ray traced sun shadows reach this frame, in units (0 while
    /// they're off): the ray tracing distance or the world's
    /// `ShadowDistance`, whichever is nearer.
    pub shadow_reach: u32,
    /// Groups of small still items traced this frame (one TLAS instance
    /// each), the items in them, and the groups built this frame.
    pub groups: u32,
    pub grouped: u32,
    pub groups_built: u32,
    /// Of `groups`, those whose BLAS has been compacted (`Compaction`).
    pub groups_compacted: u32,
    /// Of `groups` and `grouped`, those taken whole from the last frame
    /// (`ray_still_cache.rs`): none of their items worked out again.
    pub groups_reused: u32,
    pub grouped_reused: u32,
    /// Textures whose cut-out alpha or average color is being worked out
    /// away from the frame (`texture_jobs.rs`); their items are traced
    /// solid, or mid grey to ray traced GI, meanwhile.
    pub textures_waiting: u32,
    /// Slots whose rays pass through their holes (a cut-out within
    /// `HOLES_REACH` whose texture's alpha is in), and the alpha array's
    /// layers (one a texture).
    pub slots_with_holes: u32,
    pub alpha_layers: u32,
}

struct MeshBlas {
    blas: wgpu::Blas,
    size: wgpu::BlasTriangleGeometrySizeDescriptor,
    /// The mesh's version it was made for.
    version: u64,
    built: bool,
    last_used: u64,
    /// How far it is in being compacted.
    compaction: Compaction,
}

/// A mesh's BLAS, once built, is copied into one just big enough for it
/// (`Queue::compact_blas`), which takes its place: a build has to allocate
/// for the worst case, and a compacted copy is often half the size or less
/// (`docs/research/hardware-ray-tracing.md`, RT0's plan; on an RX 9070 XT
/// meshes' BLASes came to 41%). Meshes' own BLASes and still groups' are:
/// bent bundles and posed copies are built again too often to be worth a
/// copy each time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Compaction {
    /// Not compacted: compaction is off, or the BLAS is waiting to be
    /// built.
    No,
    /// Built (its build recorded) in this frame; the driver is asked for its
    /// compacted size once that frame is submitted.
    Built(u64),
    /// Asked in this frame; compacted once the driver says it's ready.
    Asked(u64),
    /// Compacted, or given up on ([`COMPACTION_GIVE_UP`]).
    Done,
}

/// What a ray that hits a TLAS slot's item finds, for ray traced GI
/// (`ray_gi.wgsl`'s `gi_surfaces`, two `vec4`s a slot): its color times its
/// texture's average, with 1 after it for a cut-out (a leaf card, lit from
/// either side) and 0 otherwise, then its glow, both linear light.
pub(super) type SurfaceRaw = [[f32; 4]; 2];

/// The TLAS slots' [`SurfaceRaw`]s on the GPU, kept while ray traced GI
/// asks for them.
pub(super) struct Surfaces {
    pub(super) buffer: wgpu::Buffer,
    capacity: usize,
    written: Vec<SurfaceRaw>,
    /// Each base color texture's average color (linear), and each terrain
    /// weights texture's average weights, by its key.
    pub(super) texture_colors: TextureAverages,
}

/// A mesh's BLAS: the mesh, and whether it's built for a cut-out (without
/// the opaque flag, so rays can pass through its holes). A mesh drawn both
/// ways has one of each.
pub(super) type BlasKey = (MeshKey, bool);

/// An item wanted in the ray traced scene: its BLAS, mesh, transform and
/// instance mask.
type Wanted<'a> = (BlasKey, &'a GpuMesh, Mat4, u8);

/// A draw within ray tracing's reach, as one thread works it out (see
/// [`RayScene::prepare`]).
struct WantedOne<'a> {
    wanted: Wanted<'a>,
    draw: &'a Draw<'a>,
    /// Its place among the frame's draws.
    index: u32,
    /// How far it is from the camera, to the nearest point of its bounds.
    distance: f32,
    /// How much of its shadow it casts when traced.
    shadow: f32,
    /// Whether rays pass through its holes.
    holes: bool,
    /// Whether rays meeting it from inside, or from nearer than its sway
    /// takes it, pass on: its sway's ground, 1 over its height and reach
    /// ([`CutOutRaw::passing_own_rays`]).
    inside_passes: Option<[f32; 3]>,
    /// Whether a skin may pose it.
    posable: bool,
}

/// One slot: an item of the ray traced scene, and a row of the tables rays
/// look their hits up in (`Surfaces`, `CutOuts`, the path tracer's). A hit's
/// slot is its TLAS instance's first one plus the geometry hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slot {
    pub(super) mesh: BlasKey,
    pub(super) transform: [f32; 12],
}

/// A copy of an item's mesh made for this frame alone.
#[derive(Clone, Copy, PartialEq)]
enum Moved {
    /// A posed (skinned or morphed) item's, a BLAS of its own.
    Posed(PosedKey),
    /// A swaying item's, bent by the wind into a BLAS it shares, from this
    /// corner on among the bent positions.
    Bent(u32),
}

/// Whose BLAS a TLAS instance uses.
#[derive(Clone, Copy, PartialEq)]
enum InstanceBlas {
    /// An item's mesh's.
    Mesh(BlasKey),
    /// A posed item's own.
    Posed(PosedKey),
    /// A bundle's: every swaying item bent into it this frame, each a
    /// geometry of it and a slot of its own, already where it stands in
    /// the world.
    Bundle(BundleKey),
    /// A group's: small still items, each a geometry of it placed by its
    /// transform (`ray_groups.rs`).
    Group(GroupKey),
}

/// One TLAS instance, compared frame to frame.
#[derive(Clone, Copy, PartialEq)]
struct Instance {
    blas: InstanceBlas,
    transform: [f32; 12],
    /// Its first (or only) slot, which rays read as its custom index.
    first_slot: u32,
    mask: u8,
}

/// The rows of a 3 by 4 transform that moves nothing.
const IN_PLACE: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The frame's slots and TLAS instances.
struct Laid {
    /// Each slot's item (an index into the wanted items), or [`REUSED`]
    /// for one of a group taken whole.
    order: Vec<usize>,
    /// How many slots are items with an instance of their own (the first).
    own: usize,
    instances: Vec<Instance>,
    /// Each bundle with its items' slots' range in `order`.
    bundles: Vec<(BundleKey, std::ops::Range<usize>)>,
    /// Each group with its items' slots' range in `order`, and whether
    /// it's taken whole from the last frame.
    groups: Vec<(GroupKey, std::ops::Range<usize>, bool)>,
}

/// [`Laid::order`] of a slot of a group taken whole.
const REUSED: usize = usize::MAX;

/// Lays out the frame's slots and TLAS instances from `in_slots` (indices
/// into `wanted`), each one's `moved` copy and the group it's `grouped`
/// in: first the items with an instance of their own, in order, then each
/// group's items together (its geometries, in the frame's order), then
/// each bundle's bent items together (its geometries, in slot order), the
/// biggest meshes first so a bundle's BLAS seldom has to be made again for
/// a frame's different items. Bundles change every frame and go last, as
/// wgpu uploads a TLAS's instances from the first that changed.
/// `distances` is how far each wanted item is from the camera. The groups
/// taken whole (`reused`, each with its first item's place among the
/// frame's draws and its count) go among the others by their first item,
/// as `draw_of` places each wanted item, so the slots are the same as if
/// they were worked out.
fn lay_out(
    in_slots: &[usize],
    moved: &[Option<Moved>],
    grouped: &[Option<GroupKey>],
    (wanted, distances, draw_of): (&[Wanted<'_>], &[f32], &[u32]),
    reused: &[(GroupKey, u32, usize)],
) -> Laid {
    let mut order = Vec::with_capacity(in_slots.len());
    let mut instances = Vec::new();
    let mut bundled: Vec<(BundleKey, u32, usize)> = Vec::new();
    // Each group's items in the frame's order, the groups as first met.
    let mut group_items: Vec<(GroupKey, Vec<usize>)> = Vec::new();
    let mut group_of: FxHashMap<GroupKey, usize> = FxHashMap::default();
    for ((&index, moved), group) in in_slots.iter().zip(moved).zip(grouped) {
        if let Some(key) = group {
            // A group's items mostly come together: the last one is asked
            // first.
            let at = match group_items.last() {
                Some((last, _)) if last == key => group_items.len() - 1,
                _ => *group_of.entry(*key).or_insert_with(|| {
                    group_items.push((*key, Vec::new()));
                    group_items.len() - 1
                }),
            };
            group_items[at].1.push(index);
            continue;
        }
        let (mesh, gpu, transform, mask) = wanted[index];
        let blas = match moved {
            Some(Moved::Bent(_)) => {
                let wide = gpu.index_format == wgpu::IndexFormat::Uint32;
                let cell = bundle_cell(transform.w_axis.truncate(), distances[index]);
                bundled.push(((mesh.1, mask, wide, cell), gpu.index_count, index));
                continue;
            }
            Some(Moved::Posed(key)) => InstanceBlas::Posed(*key),
            None => InstanceBlas::Mesh(mesh),
        };
        instances.push(Instance {
            blas,
            transform: rows_3x4(transform),
            first_slot: order.len() as u32,
            mask,
        });
        order.push(index);
    }
    let own = order.len();
    // The groups worked out and those taken whole, by their first item.
    let mut firsts: Vec<(u32, usize, bool)> = group_items
        .iter()
        .enumerate()
        .map(|(at, (_, items))| (draw_of[items[0]], at, false))
        .chain(
            reused
                .iter()
                .enumerate()
                .map(|(at, &(_, first, _))| (first, at, true)),
        )
        .collect();
    firsts.sort_unstable();
    let mut group_items: Vec<Option<(GroupKey, Vec<usize>)>> =
        group_items.into_iter().map(Some).collect();
    let mut groups = Vec::with_capacity(firsts.len());
    for (_, at, taken) in firsts {
        let (key, items) = if taken {
            let (key, _, count) = reused[at];
            (key, vec![REUSED; count])
        } else {
            group_items[at].take().expect("each group once")
        };
        let first = order.len();
        instances.push(Instance {
            blas: InstanceBlas::Group(key),
            transform: IN_PLACE,
            first_slot: first as u32,
            mask: key.1,
        });
        order.extend(items);
        groups.push((key, first..order.len(), taken));
    }
    // A stable sort: items of one size stay in the frame's order.
    bundled.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut bundles = Vec::new();
    for bundle in bundled.chunk_by(|a, b| a.0 == b.0) {
        let key = bundle[0].0;
        let first = order.len();
        instances.push(Instance {
            blas: InstanceBlas::Bundle(key),
            transform: IN_PLACE,
            first_slot: first as u32,
            mask: key.1,
        });
        order.extend(bundle.iter().map(|&(_, _, index)| index));
        bundles.push((key, first..order.len()));
    }
    Laid {
        order,
        own,
        instances,
        bundles,
        groups,
    }
}

/// The ray traced scene: BLASes by mesh and the TLAS.
pub(super) struct RayScene {
    blases: FxHashMap<BlasKey, MeshBlas>,
    /// Whether meshes' BLASes are compacted ([`compaction_on`]).
    compacts: bool,
    /// Meshes whose BLAS is built but not yet compacted.
    compacting: Vec<BlasKey>,
    tlas: wgpu::Tlas,
    capacity: u32,
    slots: Vec<Slot>,
    instances: Vec<Instance>,
    /// Whether the TLAS has been built with `instances`.
    built: bool,
    /// What rays hitting each slot find, while ray traced GI is on.
    pub(super) surfaces: Option<Surfaces>,
    /// Where each slot's holes are, for rays that pass through them.
    pub(super) cut_outs: CutOuts,
    /// Swaying items' bent copies, made the first time the wind blows.
    bent: Option<BentMeshes>,
    /// Whether every bundle of bent copies is built every frame
    /// (`AXCENITY_BEND_EVERY_FRAME`), not half of them each frame.
    pub(super) bend_every_frame: bool,
    /// Whether [`RayCpuStep`]s are timed, and the last frame's times.
    pub(super) times_cpu_steps: bool,
    pub(super) cpu_steps: Option<[std::time::Duration; RayCpuStep::COUNT]>,
    /// Small still items' groups.
    groups: StillGroups,
    /// The groups kept whole from frame to frame while nothing about them
    /// changes.
    pub(super) still: StillCache,
    pub(super) stats: RayTracingStats,
    /// Whether this frame's TLAS changed for more than swaying items bent
    /// again (an item came, went or moved, a mesh or group was built, a
    /// character posed, a texture's cut-out alpha or color came in): with [`BentMeshes::settling`], what the Path
    /// Traced view starts again for (`changed_for_paths`).
    changed_besides_bending: bool,
    /// Items casting no shadow no bigger than this are left out
    /// ([`TINY_COVER_RADIUS`]); 0 while the Path Traced view shows, which
    /// must show everything drawn.
    tiny_cover: f32,
    /// The frame's weather field, for how much of the wind reaches each
    /// swaying item past what shelters it ([`WeatherField::wind_open`]).
    wind_shelter: Option<std::sync::Arc<crate::WeatherField>>,
}

impl RayScene {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let capacity = 256;
        Self {
            blases: FxHashMap::default(),
            compacts: compaction_on(),
            compacting: Vec::new(),
            tlas: create_tlas(device, capacity),
            capacity,
            slots: Vec::new(),
            instances: Vec::new(),
            built: false,
            surfaces: None,
            cut_outs: CutOuts::new(device),
            bent: None,
            bend_every_frame: bent_every_frame(),
            times_cpu_steps: times_cpu_steps(),
            cpu_steps: None,
            groups: StillGroups::new(compaction_on()),
            still: StillCache::new(),
            stats: RayTracingStats::default(),
            changed_besides_bending: true,
            tiny_cover: tiny_cover_radius(),
            wind_shelter: None,
        }
    }

    /// Leaves out items casting no shadow no bigger than `radius`. A change
    /// forgets the still groups, whose record doesn't hold it.
    /// Takes the frame's weather field for the shelter from the wind its
    /// swaying items are bent by.
    pub(super) fn shelter_by(&mut self, field: Option<&std::sync::Arc<crate::WeatherField>>) {
        self.wind_shelter = field.filter(|field| field.shelter.is_some()).cloned();
    }

    fn leave_out_tiny_cover(&mut self, radius: f32) {
        if radius != self.tiny_cover {
            self.tiny_cover = radius;
            self.still = StillCache::default();
        }
    }

    /// Whether this scene's slots, TLAS instances and slot tables are the
    /// same as `other`'s, or the first difference.
    #[cfg(test)]
    pub(super) fn same_as(&self, other: &RayScene) -> Result<(), String> {
        let first = |a: usize, b: usize, same: &dyn Fn(usize) -> bool| -> Option<usize> {
            (0..a.max(b)).find(|&at| at >= a || at >= b || !same(at))
        };
        if let Some(at) = first(self.slots.len(), other.slots.len(), &|at| {
            self.slots[at] == other.slots[at]
        }) {
            return Err(format!(
                "slot {at} of {} / {}: {:?} / {:?}",
                self.slots.len(),
                other.slots.len(),
                self.slots.get(at),
                other.slots.get(at)
            ));
        }
        if let Some(at) = first(self.instances.len(), other.instances.len(), &|at| {
            self.instances[at] == other.instances[at]
        }) {
            return Err(format!(
                "TLAS instance {at} of {} / {}",
                self.instances.len(),
                other.instances.len()
            ));
        }
        let (a, b) = (self.cut_outs.written(), other.cut_outs.written());
        if let Some(at) = first(a.len(), b.len(), &|at| a[at] == b[at]) {
            return Err(format!("cut-out row {at} of {} / {}", a.len(), b.len()));
        }
        let surfaces = |scene: &RayScene| {
            scene
                .surfaces
                .as_ref()
                .map(|table| table.written.clone())
                .unwrap_or_default()
        };
        let (a, b) = (surfaces(self), surfaces(other));
        if let Some(at) = first(a.len(), b.len(), &|at| a[at] == b[at]) {
            return Err(format!("surface row {at} of {} / {}", a.len(), b.len()));
        }
        Ok(())
    }

    /// The TLAS, built (this frame or before) with the frame's items.
    /// Whether what rays find changed this frame, for the Path Traced view
    /// to start its sums again: swaying items bent again count only while
    /// the wind's clock or the items themselves change (and a couple of
    /// frames after, while every bundle catches up), so a still forest
    /// with the wind held (the view holds it) adds up its paths. Before
    /// 2026-12-01 any bent copy started the sums again, every frame in a
    /// forest, and its reference stayed a single path of speckles.
    #[cfg(feature = "debug-views")]
    pub(super) fn changed_for_paths(&self) -> bool {
        self.changed_besides_bending || self.bent.as_ref().is_some_and(BentMeshes::settling)
    }

    pub(super) fn tlas(&self) -> &wgpu::Tlas {
        &self.tlas
    }

    /// Frees the BLASes of meshes no longer `kept` (gone from the GPU).
    pub(super) fn forget_meshes(&mut self, kept: impl Fn(MeshKey) -> bool) {
        self.blases.retain(|(mesh, _), _| kept(*mesh));
    }

    /// Each slot's mesh and its item's transform (the rows of a 3 by 4
    /// matrix), in slot order.
    #[cfg(feature = "debug-views")]
    pub(super) fn slots(&self) -> impl Iterator<Item = (MeshKey, [f32; 12])> + '_ {
        self.slots.iter().map(|slot| (slot.mesh.0, slot.transform))
    }

    /// How many slots are filled.
    #[cfg(feature = "debug-views")]
    pub(super) fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Brings the structures up to date with this frame's `draws`, recording
    /// their builds into `encoder`: new meshes' BLASes within the budget,
    /// and the TLAS if any slot changed. `reach` is the ray tracing
    /// distance from `camera`; `mesh` finds an uploaded mesh. With
    /// `surfaces`, each slot's [`SurfaceRaw`] is kept up to date too.
    /// `clock` is the frame's time and wind (`Frame::clock`), which bends
    /// swaying items. `in_background` works out what's read of a new
    /// texture away from the frame (`texture_jobs.rs`). With `steps`, each
    /// [`RayStep`] is built on its own and stamped
    /// (`AXCENITY_RAY_STEP_TIMES`).
    pub(super) fn prepare<'a>(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        (frame, (camera, sight), reach, surfaces, clock, in_background): (
            u64,
            (Vec3, Sight),
            f32,
            bool,
            [f32; 4],
            bool,
        ),
        (draws, clusters, posing): (&'a [Draw<'a>], &[&Cluster], &Posing),
        mesh: impl Fn(MeshKey) -> Option<&'a GpuMesh> + Sync,
        steps: Option<&GpuTimer>,
    ) {
        let mut laps = CpuLaps::start(self.times_cpu_steps);
        if !surfaces {
            self.surfaces = None;
        }
        // What was worked out of new textures away from the frame since the
        // last (`texture_jobs.rs`).
        self.cut_outs.in_background = in_background;
        let mut arrived = self.cut_outs.take_shrunk(device, queue);
        if let Some(table) = &mut self.surfaces {
            table.texture_colors.in_background = in_background;
            arrived += table.texture_colors.take_done();
        }
        self.groups.begin();
        // The groups nothing about has changed are taken whole, and their
        // items' draws passed over (`ray_still_cache.rs`).
        let runs = super::ray_still_cache::runs(draws);
        let plan = self.still.plan(
            (draws, clusters, &runs),
            (camera, reach, surfaces, frame),
            &mesh,
            &mut self.groups,
            groups_on() && !grouped_by_item(),
        );
        let tiny_cover = self.tiny_cover;
        // Each other draw within reach, worked out on its own: shared among
        // the renderer's threads (a meadow is a hundred thousand), in order.
        // What each looked at is kept for the cache.
        let want = |&index: &u32| -> (Option<WantedOne<'a>>, Seen) {
            let mut seen = Seen::default();
            let draw: &'a Draw<'a> = &draws[index as usize];
            let item = draw.item;
            // The copy fading out of a level-of-detail switch.
            if draw.fade > 1.0 {
                return (None, seen);
            }
            // A hairstyle's strands aren't traced: their ribbons are spread
            // to a pixel's width only as each pass draws them (hair.wgsl),
            // and as built they're lines. The hair's shadow is the shadow
            // maps' (`docs/rendering/hair.md`, "Strands").
            if draw
                .source()
                .is_some_and(|source| crate::is_strands(source.as_ref()))
            {
                return (None, seen);
            }
            // What never changes of an item in a group comes from its
            // cluster, where it was worked out once: a frame doesn't read
            // the item of a still, unposed plant at all. The rest is
            // worked out here from the item.
            let at = draw.at as usize;
            let kept = clusters
                .get(draw.cluster as usize)
                .filter(|cluster| !cluster.skinned[at]);
            let drawn = match (draw.lod, kept) {
                (None, Some(cluster)) => cluster.mesh_keys[at],
                _ => draw.mesh(),
            };
            // From `STAND_IN_LEVEL`, its stand-in is traced in its place
            // once that's on the GPU (`MeshSource::stand_in`), and a mesh
            // another's stand-in covers is left out.
            let key = match draw.level {
                Some(level) if level >= crate::STAND_IN_LEVEL => {
                    let stand_in = match clusters.get(draw.cluster as usize) {
                        Some(cluster) => cluster.stand_ins[at],
                        None => StandInKey::of(&item.shape),
                    };
                    if !super::types::stand_ins_off()
                        && let StandInKey::Mesh(asked) | StandInKey::Covered(asked) = stand_in
                    {
                        seen.keys[0] = Some((asked, mesh(asked).map(|gpu| gpu.version)));
                    }
                    match stand_in.mesh(level, drawn, |key| mesh(key).is_some()) {
                        Some(key) => key,
                        None => return (None, seen),
                    }
                }
                _ => drawn,
            };
            let gpu = mesh(key);
            seen.keys[1] = Some((key, gpu.map(|gpu| gpu.version)));
            let Some(gpu) = gpu else {
                return (None, seen);
            };
            let (transform, (center, radius)) = match kept {
                Some(cluster) => {
                    let transform = cluster.transforms[at];
                    (transform, gpu.bounds.sphere(transform))
                }
                None => (item.transform, item_sphere(item, gpu)),
            };
            seen.sphere = Some((center, radius));
            // Tiny ground cover casting no shadow isn't traced at all
            // (`TINY_COVER_RADIUS`). It depends only on the item and its
            // mesh, never the camera, so the still groups' record holds.
            if !draw.casts_shadow && radius <= tiny_cover {
                return (None, seen);
            }
            let distance = center.distance(camera) - radius;
            if distance > reach {
                return (None, seen);
            }
            let kind = match clusters.get(draw.cluster as usize) {
                Some(cluster) => cluster.ray_kinds[at],
                None => RayKind::of(item),
            };
            // A small plant's traced shadow ends sooner than the others'.
            let shadow = if kind.cut_out && radius <= SMALL_PLANT_RADIUS {
                draw.shadow * small_plant_shadow(distance)
            } else {
                draw.shadow
            };
            // Near the end of its shadow's reach a cut-out's shadow thins
            // out ray by ray (`CutOutRaw::casting`); an item without
            // holes, whose hits a ray can't pass over, casts until half
            // of its shadow is gone. One casting none isn't in the shadow
            // rays' mask at all.
            let casts = draw.casts_shadow && shadow > 0.0 && (kind.holes || shadow >= 0.5);
            // A solid item rays see apart from where it's drawn: a swaying
            // plant past `SWAY_DISTANCE`, traced at rest while the wind
            // sways it as drawn, or one traced as its stand-in. Its own
            // rays start on the drawn surface, which may lie inside that
            // copy or behind it, and shaded it in black strips: they pass
            // on (`CutOutRaw::passing_own_rays`), so it's traced as a
            // cut-out without holes. Only an item too big for a still
            // group: the wind's reach isn't in the groups' record.
            let at_rest = (kind.sways
                && distance > sway_distance()
                && gpu.index_count / 3 > GROUPED_TRIANGLES)
                .then(|| bending(item, clock))
                .flatten();
            let inside_passes =
                (!kind.cut_out && !kind.see_through && (at_rest.is_some() || key != drawn))
                    .then(|| at_rest.map_or([0.0; 3], |(sway, reach)| [sway[0], sway[1], reach]));
            let traced_as = RayKind {
                cut_out: kind.cut_out || inside_passes.is_some(),
                ..kind
            };
            let one = WantedOne {
                wanted: (
                    (key, kind.holes || inside_passes.is_some()),
                    gpu,
                    transform,
                    mask_of(traced_as, casts),
                ),
                draw,
                index,
                distance,
                shadow,
                holes: kind.holes && distance <= holes_reach(),
                inside_passes,
                posable: kept.is_none() && item.skin.is_some(),
            };
            (Some(one), seen)
        };
        let todo = &plan.todo;
        // Each part's items, and what its noted draws looked at.
        let want_part = |part: &[u32]| {
            let mut ones = Vec::with_capacity(part.len());
            let mut looks = Vec::new();
            for index in part {
                let (one, looked) = want(index);
                if plan.noted.get(*index as usize).copied().unwrap_or(false) {
                    looks.push(looked);
                }
                ones.push(one);
            }
            (ones, looks)
        };
        let parts: Vec<(Vec<Option<WantedOne<'a>>>, Vec<Seen>)> =
            if super::parallel::worth_sharing(todo.len()) {
                super::parallel::shared(|| super::parallel::map_parts(todo, want_part))
            } else {
                vec![want_part(todo)]
            };
        let count: usize = parts
            .iter()
            .map(|(ones, _)| ones.iter().filter(|one| one.is_some()).count())
            .sum();
        let mut seen: Vec<Seen> = Vec::new();
        let mut items_wanted = Vec::with_capacity(parts.len());
        for (ones, looks) in parts {
            seen.extend(looks);
            items_wanted.push(ones);
        }
        // Each wanted item's place among the frame's draws.
        let mut wanted_draws: Vec<u32> = Vec::with_capacity(count);
        // The items wanted, and the meshes they need.
        let mut wanted: Vec<Wanted<'a>> = Vec::with_capacity(count);
        let mut wanted_items = Vec::with_capacity(count);
        // Each wanted item's distance, for bending the nearest first.
        let mut wanted_distances = Vec::with_capacity(count);
        // How much of its shadow each casts (`Draw::shadow`, and a small
        // plant's shorter reach when traced).
        let mut wanted_shadows = Vec::with_capacity(count);
        // Whether rays pass through each one's holes (a cut-out within
        // `HOLES_REACH`).
        let mut wanted_holes = Vec::with_capacity(count);
        // Whether rays meeting each from inside or near pass on, and its sway.
        let mut wanted_inside_passes = Vec::with_capacity(count);
        // Whether each may be posed by a skin: an item of a cluster isn't
        // (`Cluster::skinned`), so its item needn't be read to find out.
        let mut wanted_posable = Vec::with_capacity(count);
        let mut wanted_surfaces: Vec<SurfaceRaw> = Vec::new();
        // The draws waiting for something worked out of their texture away
        // from the frame, which the cache mustn't keep as they are now; and
        // the clusters with one, asked item by item for the rest of the
        // frame.
        let mut waiting_for_texture: Vec<u32> = Vec::new();
        let mut clusters_waiting: FxHashSet<u32> = FxHashSet::default();
        for one in items_wanted.into_iter().flatten() {
            let Some(one) = one else {
                continue;
            };
            wanted_draws.push(one.index);
            if surfaces {
                let table = self.surfaces.get_or_insert_with(|| {
                    let mut table = Surfaces::new(device);
                    table.texture_colors.in_background = in_background;
                    table
                });
                let draw = one.draw;
                let kept = clusters
                    .get(draw.cluster as usize)
                    .filter(|_| !clusters_waiting.contains(&draw.cluster))
                    .and_then(|cluster| {
                        let surfaces = cluster.surfaces(&mut table.texture_colors);
                        if surfaces.is_none() {
                            clusters_waiting.insert(draw.cluster);
                        }
                        Some(surfaces?[draw.at as usize])
                    });
                wanted_surfaces.push(match kept {
                    Some(surface) => surface,
                    None => {
                        let (surface, waits) =
                            surface_of(&draw.item.material, &mut table.texture_colors);
                        if waits {
                            waiting_for_texture.push(one.index);
                        }
                        surface
                    }
                });
            }
            wanted.push(one.wanted);
            wanted_items.push(one.draw.item);
            wanted_distances.push(one.distance);
            wanted_shadows.push(one.shadow);
            wanted_holes.push(one.holes);
            wanted_inside_passes.push(one.inside_passes);
            wanted_posable.push(one.posable);
        }

        laps.lap(RayCpuStep::Wanted);

        // New or changed meshes get a BLAS, built within the budget.
        let (to_build, ready, waiting) = self.queue_blas_builds(device, frame, &wanted);
        // The groups taken whole keep their items' meshes in use, as their
        // items would.
        for key in self.still.reused_meshes(&plan.reused) {
            if let Some(entry) = self.blases.get_mut(&key) {
                entry.last_used = frame;
            }
        }
        // The draws traced but waiting for their BLAS, for the cache.
        let mut unready: FxHashSet<u32> = ready
            .iter()
            .zip(&wanted_draws)
            .filter(|(ready, _)| !**ready)
            .map(|(_, &index)| index)
            .chain(waiting_for_texture)
            .collect();
        // Meshes and groups built in earlier frames are compacted, and
        // their TLAS instances pointed at the compacted copies.
        let (compacted, groups_compacted) =
            self.compact_and_mark_built((device, queue), encoder, frame, &to_build);

        // The frame's slots: items whose BLAS is (or is being) built.
        let in_slots: Vec<usize> = (0..wanted.len()).filter(|&index| ready[index]).collect();
        laps.lap(RayCpuStep::Meshes);
        let (in_slots, moved, sways, posed_left_out) = self.bend(
            (device, queue),
            in_slots,
            (&wanted, &wanted_items, &wanted_distances, &wanted_posable),
            (clock, sight, posing),
            frame,
        );
        laps.lap(RayCpuStep::Bending);
        let (grouped, prints) = self.group_still(
            (device, queue),
            (&in_slots, &moved, &sways),
            (&wanted, &wanted_distances),
            (frame, camera),
        );
        laps.lap(RayCpuStep::Groups);
        let reused: Vec<(GroupKey, u32, usize)> = plan
            .reused
            .iter()
            .map(|&Reused { key, first_draw }| (key, first_draw, self.still.count(&key)))
            .collect();
        let laid = lay_out(
            &in_slots,
            &moved,
            &grouped,
            (&wanted, &wanted_distances, &wanted_draws),
            &reused,
        );
        let moved_of: FxHashMap<usize, Moved> = in_slots
            .iter()
            .zip(&moved)
            .filter_map(|(&index, moved)| Some((index, (*moved)?)))
            .collect();
        // Each bundle's bent copies become its BLAS's geometries, in slot
        // order: built this frame, or kept from the frame before.
        let mut bent_triangles = 0;
        if let Some(meshes) = &mut self.bent {
            for (key, range) in &laid.bundles {
                let (copies, from): (Vec<_>, Vec<_>) = laid.order[range.clone()]
                    .iter()
                    .filter_map(|index| {
                        let Some(Moved::Bent(copy)) = moved_of.get(index) else {
                            return None;
                        };
                        let (mesh, gpu, transform, _) = wanted[*index];
                        Some((
                            (*copy, size_of_mesh(gpu, key.0)),
                            (mesh, rows_3x4(transform)),
                        ))
                    })
                    .unzip();
                let triangles: u64 = copies
                    .iter()
                    .map(|(_, size)| u64::from(size.index_count.unwrap_or(0) / 3))
                    .sum();
                if meshes.bundle(device, *key, (copies, from), (frame, self.bend_every_frame)) {
                    bent_triangles += triangles;
                }
            }
        }
        laps.lap(RayCpuStep::Layout);
        // The slots' rows: worked out for the items worked out, as they were
        // for a group taken whole.
        let rows = laid.order.len();
        let mut slots: Vec<Slot> = Vec::with_capacity(rows);
        let mut cut_outs: Vec<CutOutRaw> = Vec::with_capacity(rows);
        let mut surface_rows: Vec<SurfaceRaw> =
            Vec::with_capacity(if self.surfaces.is_some() { rows } else { 0 });
        let tracing_surfaces = self.surfaces.is_some();
        let cut_out_table = &mut self.cut_outs;
        let mut work_out = |range: std::ops::Range<usize>,
                            slots: &mut Vec<Slot>,
                            cut_outs: &mut Vec<CutOutRaw>,
                            surface_rows: &mut Vec<SurfaceRaw>| {
            for &index in &laid.order[range] {
                let ((mesh, cut_out), gpu, transform, _) = wanted[index];
                slots.push(Slot {
                    mesh: (mesh, cut_out),
                    transform: rows_3x4(transform),
                });
                cut_outs.push(if wanted_holes[index] {
                    let (raw, waits) =
                        cut_out_table.slot((device, queue), wanted_items[index], mesh, gpu.version);
                    if waits {
                        unready.insert(wanted_draws[index]);
                    }
                    raw.casting(wanted_shadows[index])
                } else if let Some(sway) = wanted_inside_passes[index] {
                    CutOutRaw::default().passing_own_rays(sway)
                } else if cut_out {
                    // Past `HOLES_REACH`: every hit on its cards counts,
                    // and its shadow still thins out ray by ray.
                    CutOutRaw::default().casting(wanted_shadows[index])
                } else {
                    CutOutRaw::default()
                });
                if tracing_surfaces {
                    surface_rows.push(wanted_surfaces[index]);
                }
            }
        };
        work_out(0..laid.own, &mut slots, &mut cut_outs, &mut surface_rows);
        for (key, range, taken) in &laid.groups {
            if *taken {
                let (kept_slots, kept_cut_outs, kept_surfaces) = self.still.rows(key);
                slots.extend_from_slice(kept_slots);
                cut_outs.extend_from_slice(kept_cut_outs);
                if tracing_surfaces {
                    surface_rows.extend_from_slice(kept_surfaces);
                }
            } else {
                work_out(range.clone(), &mut slots, &mut cut_outs, &mut surface_rows);
            }
        }
        let bundled = laid
            .groups
            .last()
            .map_or(laid.own, |(_, range, _)| range.end);
        work_out(bundled..rows, &mut slots, &mut cut_outs, &mut surface_rows);
        // What this frame made of its runs and groups, for the next.
        let traced: Vec<super::ray_still_cache::Traced> = laid
            .groups
            .iter()
            .filter(|(key, range, taken)| {
                *taken
                    || (self.still.notes_group(&plan, key, frame)
                        && laid.order[range.clone()]
                            .iter()
                            .all(|&index| plan.recorded[wanted_draws[index] as usize]))
            })
            .map(|(key, range, taken)| {
                let members = if *taken {
                    Vec::new()
                } else {
                    laid.order[range.clone()]
                        .iter()
                        .map(|&index| wanted_draws[index])
                        .collect()
                };
                let print = prints.get(key).copied().unwrap_or_default();
                (*key, members, range.clone(), print, *taken)
            })
            .collect();
        self.still.record(
            &plan,
            (draws, clusters, &runs),
            (camera, reach, frame),
            (&seen, &unready),
            &traced,
            (&slots, &cut_outs, &surface_rows),
        );
        let with_holes = cut_outs.iter().filter(|row| row.has_holes()).count() as u32;
        self.cut_outs.write(device, queue, cut_outs);
        if let Some(table) = &mut self.surfaces {
            table.write(device, queue, surface_rows);
        }
        laps.lap(RayCpuStep::Tables);
        let count = slots.len() as u32;
        let instances = laid.instances;
        if instances.len() as u32 > self.capacity {
            self.capacity = (instances.len() as u32).next_power_of_two();
            self.tlas = create_tlas(device, self.capacity);
            self.instances.clear();
            self.built = false;
        }
        // A posed or bent copy is built afresh each frame, so the TLAS is
        // too, and so is a group's BLAS made again.
        let any_moved = !moved_of.is_empty();
        let moving_triangles = bent_triangles
            + moved_of
                .iter()
                .filter(|(_, moved)| matches!(moved, Moved::Posed(_)))
                .map(|(&index, _)| u64::from(wanted[index].1.index_count / 3))
                .sum::<u64>();
        let changed_besides_bending = !self.built
            || instances != self.instances
            || !to_build.is_empty()
            || moved_of
                .iter()
                .any(|(_, moved)| matches!(moved, Moved::Posed(_)))
            || self.groups.any_building();
        // What rays find changed (`RayTracingStats::rebuilt`); a frame
        // that only swaps in compacted copies rebuilds the TLAS too, but
        // rays find the same.
        let scene_changed = changed_besides_bending || any_moved;
        let changed = scene_changed || !compacted.is_empty() || groups_compacted > 0;
        if changed {
            self.point_tlas_at(&instances, &to_build, &compacted);
        }

        laps.lap(RayCpuStep::Instances);

        // Record the builds: the swaying items' bending, the BLASes, then
        // the TLAS that uses them.
        let step = |encoder: &mut wgpu::CommandEncoder, step: usize| {
            if let Some(timer) = steps {
                timer.mark_ray_step(encoder, step);
            }
        };
        step(encoder, RayStep::Bending as usize);
        if let Some(bent_meshes) = &self.bent {
            bent_meshes.record(encoder);
        }
        let posed_entries = in_slots.iter().zip(&moved).filter_map(|(&index, moved)| {
            let Some(Moved::Posed(key)) = moved else {
                return None;
            };
            self.bent
                .as_ref()?
                .posed_entry(key, wanted[index].1, posing.posed())
        });
        let bundle_entries = laid.bundles.iter().filter_map(|(key, range)| {
            let meshes: Vec<&GpuMesh> = laid.order[range.clone()]
                .iter()
                .map(|&index| wanted[index].1)
                .collect();
            self.bent.as_ref()?.bundle_entry(key, &meshes)
        });
        // The groups made again this frame: their items' meshes, placed.
        let group_entries = laid
            .groups
            .iter()
            .filter(|(key, _, _)| self.groups.building(key))
            .filter_map(|(key, range, _)| {
                let meshes: Vec<&GpuMesh> = laid.order[range.clone()]
                    .iter()
                    .map(|&index| wanted[index].1)
                    .collect();
                self.groups.entry(key, &meshes)
            });
        let new_meshes = to_build.iter().map(|(key, gpu)| {
            let entry = &self.blases[key];
            wgpu::BlasBuildEntry {
                blas: &entry.blas,
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![
                    wgpu::BlasTriangleGeometry {
                        size: &entry.size,
                        vertex_buffer: &gpu.vertices,
                        first_vertex: 0,
                        vertex_stride: size_of::<crate::mesh::Vertex>() as u64,
                        index_buffer: Some(&gpu.indices),
                        first_index: Some(0),
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    },
                ]),
            }
        });
        let tlas = changed.then_some(&self.tlas);
        // One build a step (each stamped before it when timed). All of a
        // frame's BLASes and the TLAS in one build was four to five times
        // slower on the GPU: the Acceleration structures pass took 25-28 ms
        // against 6-7 ms on RADV (RX 9070 XT) while driving through Desert
        // Homestead's swaying brush with the camera turning.
        let new_meshes: Vec<wgpu::BlasBuildEntry> = new_meshes.collect();
        let moving: Vec<wgpu::BlasBuildEntry> = posed_entries.chain(bundle_entries).collect();
        let groups: Vec<wgpu::BlasBuildEntry> = group_entries.collect();
        for (index, entries) in [new_meshes, moving, groups].iter().enumerate() {
            step(encoder, RayStep::NewMeshes as usize + index);
            if !entries.is_empty() {
                encoder.build_acceleration_structures(entries.iter(), None);
            }
        }
        step(encoder, RayStep::Tlas as usize);
        if let Some(tlas) = tlas {
            encoder.build_acceleration_structures(std::iter::empty(), Some(tlas));
        }
        step(encoder, RayStep::COUNT);
        self.slots = slots;
        self.instances = instances;
        self.built = true;
        laps.lap(RayCpuStep::Recording);

        self.forget_unused(frame);
        let (groups, groups_built, groups_compacted) = self.groups.counts();
        let (bundles, bundles_built) = self.bent.as_ref().map_or((0, 0), BentMeshes::bundle_counts);
        let grouped = laid
            .groups
            .iter()
            .map(|(_, range, _)| range.len() as u32)
            .sum();
        let built = self.blases.values().filter(|entry| entry.built);
        self.changed_besides_bending = changed_besides_bending || arrived > 0;
        self.stats = RayTracingStats {
            instances: count,
            tlas_instances: self.instances.len() as u32,
            meshes: built.clone().count() as u32,
            triangles: built
                .map(|entry| u64::from(entry.size.index_count.unwrap_or(0) / 3))
                .sum(),
            meshes_waiting: waiting,
            meshes_compacted: self
                .blases
                .values()
                .filter(|entry| entry.built && entry.compaction == Compaction::Done)
                .count() as u32,
            meshes_built: to_build.len() as u32,
            rebuilt: scene_changed || arrived > 0,
            compacted_now: compacted.len() as u32 + groups_compacted,
            path_traced_paths: 0,
            bent: self.bent.as_ref().map_or(0, BentMeshes::bent_count),
            posed: self.bent.as_ref().map_or(0, BentMeshes::posed_count),
            moving_triangles,
            bundles,
            bundles_built,
            posed_left_out,
            bent_left_out: self.stats.bent_left_out,
            shadow_reach: 0,
            groups,
            grouped,
            groups_built,
            groups_compacted,
            groups_reused: self.still.reused.0,
            grouped_reused: self.still.reused.1,
            textures_waiting: (self.cut_outs.shrinking()
                + self
                    .surfaces
                    .as_ref()
                    .map_or(0, |table| table.texture_colors.waiting()))
                as u32,
            slots_with_holes: with_holes,
            alpha_layers: self.cut_outs.layers(),
        };
        laps.lap(RayCpuStep::After);
        self.cpu_steps = laps.0.map(|(_, times)| times);
    }

    /// Finds or makes each wanted item's BLAS and queues the new or
    /// changed ones to build within this frame's triangle budget. Returns
    /// the queue; whether each wanted item's BLAS is built, or is being
    /// this frame (found here, so the 25,000 items of a meadow look their
    /// mesh up once a frame, not twice); and how many wait for a later
    /// frame's budget.
    fn queue_blas_builds<'a>(
        &mut self,
        device: &wgpu::Device,
        frame: u64,
        wanted: &[Wanted<'a>],
    ) -> (Vec<(BlasKey, &'a GpuMesh)>, Vec<bool>, u32) {
        let mut budget = BLAS_TRIANGLES_PER_FRAME;
        let mut to_build: Vec<(BlasKey, &'a GpuMesh)> = Vec::new();
        let mut waiting = 0;
        let mut ready = Vec::with_capacity(wanted.len());
        for &(key, gpu, _, _) in wanted {
            let blas = self.blases.entry(key);
            let entry = match blas {
                std::collections::hash_map::Entry::Occupied(entry)
                    if entry.get().version == gpu.version =>
                {
                    entry.into_mut()
                }
                blas => {
                    let size = size_of_mesh(gpu, key.1);
                    let fresh = MeshBlas {
                        blas: create_blas(device, &size, self.compacts),
                        size,
                        version: gpu.version,
                        built: false,
                        last_used: frame,
                        compaction: Compaction::No,
                    };
                    match blas {
                        std::collections::hash_map::Entry::Occupied(mut entry) => {
                            entry.insert(fresh);
                            entry.into_mut()
                        }
                        std::collections::hash_map::Entry::Vacant(entry) => entry.insert(fresh),
                    }
                }
            };
            entry.last_used = frame;
            if entry.built || to_build.iter().any(|(queued, _)| *queued == key) {
                ready.push(true);
                continue;
            }
            let triangles = u64::from(gpu.index_count / 3);
            if triangles > budget && budget < BLAS_TRIANGLES_PER_FRAME {
                waiting += 1;
                ready.push(false);
                continue;
            }
            budget = budget.saturating_sub(triangles);
            to_build.push((key, gpu));
            ready.push(true);
        }
        (to_build, ready, waiting)
    }

    /// Compacts meshes and groups built in earlier frames, within this
    /// frame's budget, and marks the meshes queued this frame built
    /// (adding a cut-out mesh's texture coordinates, for its holes).
    /// Returns the meshes compacted now and how many groups were.
    fn compact_and_mark_built(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        frame: u64,
        to_build: &[(BlasKey, &GpuMesh)],
    ) -> (Vec<BlasKey>, u32) {
        let mut budget = COMPACTED_TRIANGLES_PER_FRAME;
        let (compacted, groups_compacted) = if self.compacts {
            let meshes = compact(
                &mut self.blases,
                &mut self.compacting,
                (queue, frame),
                &mut budget,
            );
            (meshes, self.groups.compact((queue, frame), &mut budget))
        } else {
            (Vec::new(), 0)
        };
        for (key, gpu) in to_build {
            if let Some(entry) = self.blases.get_mut(key) {
                entry.built = true;
                if self.compacts {
                    entry.compaction = Compaction::Built(frame);
                    self.compacting.push(*key);
                }
            }
            // A cut-out mesh's texture coordinates, for its holes.
            if key.1 {
                self.cut_outs.add_mesh(device, encoder, key.0, gpu);
            }
        }
        (compacted, groups_compacted)
    }

    /// Points the TLAS's instances at this frame's BLASes: every instance
    /// that is new, moved or whose mesh was built again, and none past
    /// the last.
    fn point_tlas_at(
        &mut self,
        instances: &[Instance],
        to_build: &[(BlasKey, &GpuMesh)],
        compacted: &[BlasKey],
    ) {
        for (index, instance) in instances.iter().enumerate() {
            let blas = match (&instance.blas, &self.bent) {
                (InstanceBlas::Mesh(key), _) => {
                    // An instance whose mesh was built again needs its
                    // new BLAS.
                    let rebuilt =
                        to_build.iter().any(|(built, _)| built == key) || compacted.contains(key);
                    if self.built && !rebuilt && self.instances.get(index) == Some(instance) {
                        continue;
                    }
                    self.blases.get(key).map(|entry| &entry.blas)
                }
                // A copy's instance is set again: its BLAS may be new.
                (InstanceBlas::Posed(key), Some(bent)) => bent.posed_blas(key),
                (InstanceBlas::Bundle(key), Some(bent)) => bent.bundle_blas(key),
                (InstanceBlas::Group(key), _) => self.groups.blas(key),
                (InstanceBlas::Posed(_) | InstanceBlas::Bundle(_), None) => None,
            };
            self.tlas[index] = blas.map(|blas| {
                wgpu::TlasInstance::new(
                    blas,
                    instance.transform,
                    instance.first_slot,
                    instance.mask,
                )
            });
        }
        for index in instances.len()..self.instances.len().min(self.capacity as usize) {
            self.tlas[index] = None;
        }
    }

    /// Frees the meshes, bent copies and groups nothing has wanted for a
    /// while.
    fn forget_unused(&mut self, frame: u64) {
        self.blases
            .retain(|_, entry| frame.saturating_sub(entry.last_used) < FORGET_AFTER);
        if let Some(bent) = &mut self.bent {
            bent.forget_unused(frame);
        }
        self.groups.forget_unused(frame);
    }

    /// Builds this frame's posed items from their posed corners (`posing`)
    /// and bends its swaying ones in the wind of `clock`, nearest first
    /// within [`POSED_TRIANGLES`] and [`BENT_TRIANGLES`]; swaying ones only
    /// within [`SWAY_DISTANCE`]. Returns `in_slots` (indices into the wanted
    /// items) without the posed items past the budget, each one's bent or
    /// posed copy (`None` to keep its mesh's rest pose), whether each sways
    /// where its sway shows (bent, or left out for the budget, so its copy
    /// may come and go), and how many posed items were left out. `posable`
    /// says which wanted items may be posed; the others' items aren't read
    /// for it.
    #[allow(clippy::type_complexity)]
    fn bend(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        in_slots: Vec<usize>,
        (wanted, items, distances, posable): (&[Wanted<'_>], &[&DrawItem], &[f32], &[bool]),
        (clock, sight, posing): ([f32; 4], Sight, &Posing),
        frame: u64,
    ) -> (Vec<usize>, Vec<Option<Moved>>, Vec<bool>, u32) {
        let mut bent = vec![None; in_slots.len()];
        let mut sways = vec![false; in_slots.len()];
        self.stats.bent_left_out = 0;
        // Posed items first (a skinned mesh never also sways here), then
        // swaying ones, each nearest first.
        // Where an item's posed corners start this frame: its joints and its
        // shapes, as every pass draws it.
        let posed_mesh = |index: usize| {
            if !posable[index] {
                return None;
            }
            let ((mesh, _), _, _, _) = wanted[index];
            posing.offset(items[index].skin.as_deref()?, mesh)
        };
        let mut posing: Vec<usize> = (0..in_slots.len())
            .filter(|&slot| posed_mesh(in_slots[slot]).is_some())
            .collect();
        let shelter = self.wind_shelter.clone();
        let mut swaying: Vec<(usize, [f32; 4])> = in_slots
            .iter()
            .enumerate()
            // Past `SWAY_DISTANCE` at rest, and the item isn't read.
            .filter(|&(_, &index)| distances[index] <= sway_distance())
            .filter(|&(_, &index)| posed_mesh(index).is_none())
            .filter_map(|(slot, &index)| {
                let (mut sway, mut moves) = bending(items[index], clock)?;
                // Behind what shelters it from the wind it sways less, as
                // `swayed` (shader.wgsl) bends it: by how much of the wind
                // reaches two thirds of the way up it.
                if let Some(field) = &shelter {
                    let height = 1.0 / sway[1];
                    let at = items[index].transform.w_axis.truncate();
                    let open =
                        field.wind_open(Vec3::new(at.x, sway[0] + height.abs() * 0.67, at.z));
                    sway[2] *= open;
                    sway[3] *= open;
                    moves *= open;
                    if sway[2] <= 0.0 && sway[3] <= 0.0 {
                        return None;
                    }
                }
                // Too far away for its sway to show: traced at rest.
                (sight.pixels(moves, distances[index]) >= SEEN_SWAY_PIXELS).then_some((slot, sway))
            })
            .collect();
        for &(slot, _) in &swaying {
            sways[slot] = true;
        }
        if swaying.is_empty() && posing.is_empty() {
            if let Some(meshes) = &mut self.bent {
                meshes.begin();
            }
            return (in_slots, bent, sways, 0);
        }
        let nearest =
            |a: &usize, b: &usize| distances[in_slots[*a]].total_cmp(&distances[in_slots[*b]]);
        posing.sort_by(nearest);
        swaying.sort_by(|a, b| nearest(&a.0, &b.0));
        let meshes = self.bent.get_or_insert_with(|| BentMeshes::new(device));
        meshes.begin();
        let mut copies: FxHashMap<BlasKey, u32> = FxHashMap::default();
        let mut copy_of = |blas_key: BlasKey| {
            let copy = copies.entry(blas_key).or_default();
            let key = (blas_key.0, blas_key.1, *copy);
            *copy += 1;
            key
        };

        let mut budget = POSED_TRIANGLES;
        let mut left_out = vec![false; in_slots.len()];
        let mut posed_left_out = 0;
        for slot in posing {
            let index = in_slots[slot];
            let (blas_key, gpu, _, _) = wanted[index];
            let triangles = u64::from(gpu.index_count / 3);
            let Some(first) = posed_mesh(index) else {
                continue;
            };
            if triangles > budget {
                left_out[slot] = true;
                posed_left_out += 1;
                continue;
            }
            budget -= triangles;
            let key = copy_of(blas_key);
            meshes.pose(
                device,
                key,
                gpu,
                size_of_mesh(gpu, blas_key.1),
                first,
                frame,
            );
            bent[slot] = Some(Moved::Posed(key));
        }

        let mut budget = BENT_TRIANGLES;
        let mut bending: Vec<Swaying<'_>> = Vec::new();
        let mut bending_slots = Vec::new();
        for (slot, sway) in swaying {
            let ((mesh, _), gpu, transform, _) = wanted[in_slots[slot]];
            let triangles = u64::from(gpu.index_count / 3);
            if triangles > budget {
                self.stats.bent_left_out += 1;
                continue;
            }
            budget -= triangles;
            bending.push((mesh, gpu, transform, sway));
            bending_slots.push(slot);
        }
        let first_corners = meshes.bend((device, queue), clock, &bending, frame);
        for (slot, first_corner) in bending_slots.into_iter().zip(first_corners) {
            bent[slot] = Some(Moved::Bent(first_corner));
        }

        if posed_left_out == 0 {
            return (in_slots, bent, sways, 0);
        }
        let mut kept_slots = Vec::with_capacity(in_slots.len());
        let mut kept_bent = Vec::with_capacity(in_slots.len());
        let mut kept_sways = Vec::with_capacity(in_slots.len());
        for (((slot, bent), sways), out) in in_slots.into_iter().zip(bent).zip(sways).zip(left_out)
        {
            if !out {
                kept_slots.push(slot);
                kept_bent.push(bent);
                kept_sways.push(sways);
            }
        }
        (kept_slots, kept_bent, kept_sways, posed_left_out)
    }

    /// Groups this frame's small still items (`ray_groups.rs`): those of
    /// `in_slots` (indices into `wanted`, as far as `distances`) neither
    /// `moved` nor swaying where it shows (`sways`), of at most
    /// [`GROUPED_TRIANGLES`] triangles, and not see-through, by the square
    /// of ground they stand on. Returns each slot's group, or `None` for one
    /// traced as an instance of its own (not groupable, too few in its
    /// square, or its group waiting to be built), and each traced group's
    /// fingerprint. `self.groups.begin()` was called this frame.
    fn group_still(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (in_slots, moved, sways): (&[usize], &[Option<Moved>], &[bool]),
        (wanted, distances): (&[Wanted<'_>], &[f32]),
        (frame, camera): (u64, Vec3),
    ) -> (Vec<Option<GroupKey>>, FxHashMap<GroupKey, u64>) {
        let mut grouped = vec![None; in_slots.len()];
        let mut prints = FxHashMap::default();
        if !groups_on() {
            return (grouped, prints);
        }
        let by_item = grouped_by_item();
        // Each slot's group and fingerprint, if it's grouped at all: shared
        // among the renderer's threads.
        let slots: Vec<usize> = (0..in_slots.len()).collect();
        let key_of = |slot: &usize| -> Option<(GroupKey, u64)> {
            let slot = *slot;
            if moved[slot].is_some() || sways[slot] {
                return None;
            }
            let index = in_slots[slot];
            let ((mesh, cut_out), gpu, transform, mask) = wanted[index];
            if gpu.index_count / 3 > GROUPED_TRIANGLES || mask == MASK_SEE_THROUGH {
                return None;
            }
            let wide = gpu.index_format == wgpu::IndexFormat::Uint32;
            let at = transform.w_axis.truncate();
            let cell = if by_item {
                bundle_cell(at, distances[index])
            } else {
                group_cell(at, camera)
            };
            Some((
                (cut_out, mask, wide, cell),
                item_print(mesh, gpu, cut_out, &transform),
            ))
        };
        let keys: Vec<Option<(GroupKey, u64)>> = if super::parallel::worth_sharing(slots.len()) {
            super::parallel::shared(|| {
                super::parallel::map_parts(&slots, |part| {
                    part.iter().map(key_of).collect::<Vec<_>>()
                })
            })
            .into_iter()
            .flatten()
            .collect()
        } else {
            slots.iter().map(key_of).collect()
        };
        // Each group's slots and fingerprint, the groups as first met.
        // Draws of a square mostly come together, so the last group found
        // is asked first.
        let mut groups: Vec<(GroupKey, Vec<usize>, u64)> = Vec::new();
        let mut group_of: FxHashMap<GroupKey, usize> = FxHashMap::default();
        let mut last: Option<(GroupKey, usize)> = None;
        for (slot, found) in keys.into_iter().enumerate() {
            let Some((key, print)) = found else {
                continue;
            };
            let at = match last {
                Some((last_key, at)) if last_key == key => at,
                _ => *group_of.entry(key).or_insert_with(|| {
                    groups.push((key, Vec::new(), 0));
                    groups.len() - 1
                }),
            };
            last = Some((key, at));
            let group = &mut groups[at];
            group.1.push(slot);
            group.2 = fold_print(group.2, print);
        }
        // The nearest squares first (a square's size grows with its
        // distance), so a budget that runs out leaves the far ones waiting.
        groups.sort_unstable_by_key(|(key, _, _)| (key.3[0], *key));
        let mut budget = GROUP_TRIANGLES_PER_FRAME;
        let mut members: Vec<Member<'_>> = Vec::new();
        for (key, slots, print) in groups {
            if slots.len() < MIN_GROUP {
                continue;
            }
            let traced = self.groups.keep(&key, (slots.len(), print), frame) || {
                members.clear();
                members.extend(slots.iter().map(|&slot| {
                    let ((_, cut_out), gpu, transform, _) = wanted[in_slots[slot]];
                    (gpu, cut_out, rows_3x4(transform))
                }));
                self.groups
                    .build((device, queue), key, (&members, print), &mut budget, frame)
            };
            if traced {
                for slot in slots {
                    grouped[slot] = Some(key);
                }
                prints.insert(key, print);
            }
        }
        (grouped, prints)
    }
}

impl ScenePipeline {
    /// Whether anything this frame traces rays on a device that can: a ray
    /// traced effect drawn this frame (`effects`: sun shadows, ambient
    /// occlusion) or the editor's Ray Hits or Path Traced view.
    pub(super) fn traces_rays(&self, effects: bool) -> bool {
        if !self.graphics.ray_queries {
            return false;
        }
        effects || self.ray_traced_view(false)
    }

    /// Whether some frame may trace rays with these settings: a hardware
    /// ray traced effect is on, or the editor shows a ray traced view.
    /// While so, a frame that traces nothing parks the ray traced scene
    /// rather than freeing it (ADR-0025 keeps it while an effect is on).
    pub(super) fn may_trace_rays(&self) -> bool {
        use crate::{
            RayTracedAmbientOcclusion, RayTracedGlobalIllumination, RayTracedReflections,
            RayTracedShadows,
        };
        let graphics = &self.graphics;
        graphics.ray_queries
            && (graphics.ray_traced_shadows != RayTracedShadows::Off
                || graphics.ray_traced_ambient_occlusion != RayTracedAmbientOcclusion::Off
                || graphics.ray_traced_reflections != RayTracedReflections::Off
                || (graphics.ray_traced_global_illumination != RayTracedGlobalIllumination::Off
                    && !graphics.ray_traced_gi_in_software)
                || self.ray_traced_view(false))
    }

    /// Whether the editor's Path Traced view is shown, which needs each
    /// slot's [`SurfaceRaw`].
    pub(super) fn path_traced(&self) -> bool {
        self.graphics.ray_queries && self.ray_traced_view(true)
    }

    /// Whether the editor shows the Path Traced view, or (unless
    /// `path_traced_only`) the Ray Hits view.
    #[cfg(feature = "debug-views")]
    fn ray_traced_view(&self, path_traced_only: bool) -> bool {
        use super::DebugView;
        self.debug_views.as_ref().is_some_and(|debug| {
            debug.view == DebugView::PathTraced
                || (!path_traced_only && debug.view == DebugView::RayHits)
        })
    }

    #[cfg(not(feature = "debug-views"))]
    fn ray_traced_view(&self, _path_traced_only: bool) -> bool {
        false
    }
}

/// Makes, updates, parks or frees `scene` (a [`ScenePipeline`]'s) for this
/// frame's `draws`, seen from `camera`. When nothing `traces`, it's moved
/// to `parked` while some frame still `may` trace (its meshes' BLASes are
/// what a first frame spends seconds building), and freed with `parked`
/// otherwise; the next frame that traces takes it back. With `surfaces`
/// (ray traced GI), each slot's [`SurfaceRaw`] is kept too. `in_background`
/// (a renderer whose frames are shown) works out what's read of new
/// textures away from the frame (`texture_jobs.rs`). Returns
/// whether it recorded anything (for the GPU timer's Acceleration
/// structures pass). Takes the pipeline's fields, not the pipeline, so the
/// frame's other borrows of it can stay.
/// Whether each slot's [`SurfaceRaw`] is kept (GI, water, reflections or
/// the Path Traced view read them), and whether the Path Traced view shows.
type SurfacesWanted = (bool, bool);

pub(super) fn prepare_scene(
    (scene, parked, may, in_background): (
        &mut Option<Box<RayScene>>,
        &mut Option<Box<RayScene>>,
        bool,
        bool,
    ),
    pipeline: (
        (&wgpu::Device, &wgpu::Queue),
        &super::Meshes,
        &FxHashMap<u64, super::Cached<GpuMesh>>,
    ),
    encoder: &mut wgpu::CommandEncoder,
    (traces, frame, camera, reach, (surfaces, path_traced), clock): (
        bool,
        u64,
        (Vec3, Sight),
        f32,
        SurfacesWanted,
        [f32; 4],
    ),
    draws: (&[Draw], &[&Cluster], &Posing),
    steps: Option<&GpuTimer>,
    shelter: Option<&std::sync::Arc<crate::WeatherField>>,
) -> bool {
    let ((device, queue), meshes, custom_meshes) = pipeline;
    if !traces {
        if may {
            if let Some(idle) = scene.take() {
                *parked = Some(idle);
            }
        } else {
            *scene = None;
            *parked = None;
        }
        return false;
    }
    if scene.is_none() {
        *scene = parked.take();
    }
    let scene = scene.get_or_insert_with(|| Box::new(RayScene::new(device)));
    scene.shelter_by(shelter);
    scene.leave_out_tiny_cover(if path_traced {
        0.0
    } else {
        tiny_cover_radius()
    });
    scene.prepare(
        (device, queue),
        encoder,
        (
            frame,
            camera,
            reach,
            surfaces,
            clock,
            in_background && super::texture_jobs::jobs_on(),
        ),
        draws,
        |key| gpu_mesh_in(meshes, custom_meshes, key),
        steps,
    );
    scene.stats.rebuilt || scene.stats.meshes > 0
}

impl Surfaces {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let capacity = 256;
        Self {
            buffer: surface_buffer(device, capacity),
            capacity,
            written: Vec::new(),
            texture_colors: TextureAverages::default(),
        }
    }

    /// Writes `raw` (one a slot) to the GPU if it changed, growing the
    /// buffer to fit.
    pub(super) fn write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        raw: Vec<SurfaceRaw>,
    ) {
        if raw.len() > self.capacity {
            self.capacity = raw.len().next_power_of_two();
            self.buffer = surface_buffer(device, self.capacity);
            self.written.clear();
        }
        if raw != self.written && !raw.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&raw));
        }
        self.written = raw;
    }
}

fn surface_buffer(device: &wgpu::Device, slots: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ray traced surfaces"),
        size: (slots * size_of::<SurfaceRaw>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// What a ray hitting an item of `material` finds: its color (times its
/// base color texture's average, worked out once a texture into
/// `texture_colors`) and its glow, in linear light. With it, whether a
/// texture's average is still being worked out away from the frame (mid
/// grey meanwhile).
pub(super) fn surface_of(
    material: &Material,
    texture_colors: &mut TextureAverages,
) -> (SurfaceRaw, bool) {
    let mut color = super::lighting::linear_color(material.base_color);
    let mut waits = false;
    if let Some(texture) = &material.base_color_texture {
        color *= texture_color(texture, texture_colors, &mut waits);
    }
    if let Some(terrain) = &material.terrain {
        color = terrain_color(terrain, texture_colors, &mut waits).unwrap_or(color);
    }
    let glow = super::lighting::linear_color(material.emissive);
    let cut_out = if material.alpha_cutoff > 0.0 {
        1.0
    } else {
        0.0
    };
    // How much light from behind passes through it (a leaf's), which ray
    // traced GI lights its far side with (ray_gi.wgsl's `gi_light_at`).
    let through = match material.shading {
        crate::Shading::Standard => material.translucency.clamp(0.0, 1.0),
        _ => 0.0,
    };
    let raw = [
        color.extend(cut_out).to_array(),
        glow.extend(through).to_array(),
    ];
    (raw, waits)
}

/// Each texture's averages by its key: a base color texture's average
/// color (linear, `average_color`), worked out the first time a texture is
/// met in the frame or away from it ([`TextureAverages::in_background`]),
/// or a terrain weights texture's average of each channel
/// (`average_channels`, always in the frame: its pixels are at hand).
pub(super) struct TextureAverages {
    known: FxHashMap<u64, [f32; 4]>,
    colors: TextureJobs<[f32; 4]>,
    /// Whether new base color textures are worked out away from the frame
    /// (a renderer whose frames are shown), not in it.
    pub(super) in_background: bool,
}

impl Default for TextureAverages {
    fn default() -> Self {
        Self {
            known: FxHashMap::default(),
            colors: TextureJobs::new("ray traced surfaces: texture colors", |texture| {
                Vec3::from(average_color(texture.rgba(), texture.size().0))
                    .extend(1.0)
                    .to_array()
            }),
            in_background: false,
        }
    }
}

impl TextureAverages {
    /// `texture`'s average color, or `None` while it's worked out away
    /// from the frame.
    pub(super) fn color(&mut self, texture: &Arc<dyn crate::TextureSource>) -> Option<Vec3> {
        let key = texture.key();
        if let Some(average) = self.known.get(&key) {
            return Some(Vec3::from_slice(&average[..3]));
        }
        if self.in_background || self.colors.waits_for(key) {
            self.colors.start(texture);
            return None;
        }
        let average = Vec3::from(average_color(texture.rgba(), texture.size().0));
        self.known.insert(key, average.extend(1.0).to_array());
        Some(average)
    }

    /// A terrain weights texture's average of each channel, worked out once.
    fn channels(&mut self, weights: &dyn crate::TextureSource) -> [f32; 4] {
        *self
            .known
            .entry(weights.key())
            .or_insert_with(|| average_channels(weights.rgba(), weights.size().0))
    }

    /// Takes in the colors worked out away from the frame since the last.
    /// Returns how many.
    pub(super) fn take_done(&mut self) -> usize {
        let done = self.colors.done();
        let count = done.len();
        self.known.extend(done);
        count
    }

    /// How many textures' colors are being worked out away from the frame.
    pub(super) fn waiting(&self) -> usize {
        self.colors.waiting()
    }
}

/// A base color texture's average color, worked out once; mid grey (and
/// `waits` set) while it's worked out away from the frame.
pub(super) fn texture_color(
    texture: &Arc<dyn crate::TextureSource>,
    averages: &mut TextureAverages,
    waits: &mut bool,
) -> Vec3 {
    averages.color(texture).unwrap_or_else(|| {
        *waits = true;
        Vec3::splat(0.5)
    })
}

/// The ground's color a ray finds on a terrain chunk: each layer's (its
/// tint times its texture's average) by how much of the terrain's weights
/// it has. Before 2026-12-01 rays found every terrain plain grey (a
/// material's default color): a forest floor's bounced light, and the
/// ground in the Path Traced view, were grey whatever its layers. `None`
/// if no layer has any weight.
pub(super) fn terrain_color(
    terrain: &crate::TerrainSurface,
    averages: &mut TextureAverages,
    waits: &mut bool,
) -> Option<Vec3> {
    let [first, second] = terrain
        .weights
        .each_ref()
        .map(|weights| averages.channels(weights.as_ref()));
    let shares = first.into_iter().chain(second);
    let mut sum = Vec3::ZERO;
    let mut total = 0.0;
    for (layer, share) in terrain.layers.layers.iter().zip(shares) {
        if share <= 0.0 {
            continue;
        }
        let mut color = super::lighting::linear_color(layer.color);
        if let Some(texture) = &layer.base_color_texture {
            color *= texture_color(texture, averages, waits);
        }
        sum += color * share;
        total += share;
    }
    (total > 0.0).then(|| sum / total)
}

/// About 4,096 of `rgba`'s pixels (`width` a row), spread evenly over the
/// picture in both directions and in no rows or columns of their own: the
/// R2 sequence (Martin Roberts' plastic-number points), which no regular
/// layout of an atlas lines up with. Every `pixels / 4096`th pixel in a
/// row, as before 2026-12-02, fell in a few columns on a power-of-two
/// picture (2048 wide: 0, 512, 1024 and 1536 only), which on a leaf atlas
/// are the see-through gaps between its leaves, so the rays found every
/// tree in Overgrown Street's forest mid grey.
fn spread_pixels(rgba: &[u8], width: u32) -> impl Iterator<Item = &[u8]> {
    const SAMPLES: usize = 4096;
    // 1/g and 1/g² for g the plastic number, the root of g³ = g + 1.
    const STEP: [f64; 2] = [0.754_877_666_246_693, 0.569_840_290_998_053];
    let pixels = rgba.len() / 4;
    let width = (width as usize).clamp(1, pixels.max(1));
    let height = pixels / width;
    let count = if height == 0 { 0 } else { SAMPLES.min(pixels) };
    (0..count).map(move |i| {
        let at = |step: f64, size: usize| {
            let unit = (0.5 + step * i as f64).fract();
            ((unit * size as f64) as usize).min(size - 1)
        };
        let (x, y) = (at(STEP[0], width), at(STEP[1], height));
        let index = (y * width + x) * 4;
        &rgba[index..index + 4]
    })
}

/// The average of each channel of `rgba` (plain values, not colors, `width`
/// a row), from about 4,096 pixels spread over it ([`spread_pixels`]).
pub(super) fn average_channels(rgba: &[u8], width: u32) -> [f32; 4] {
    let mut sum = [0.0f32; 4];
    let mut count = 0.0;
    for pixel in spread_pixels(rgba, width) {
        for (total, &value) in sum.iter_mut().zip(pixel) {
            *total += f32::from(value) / 255.0;
        }
        count += 1.0;
    }
    if count == 0.0 {
        return [0.0; 4];
    }
    sum.map(|total| total / count)
}

/// The average of sRGB `rgba` pixels (`width` a row) in linear light, from
/// about 4,096 of them spread over the picture ([`spread_pixels`]), each
/// counted by its opacity: a leaf atlas's see-through background (often
/// black or white) isn't the leaf's color, and counted whole it greyed and
/// darkened every leaf the rays hit. Mid grey if there are none.
pub(super) fn average_color(rgba: &[u8], width: u32) -> [f32; 3] {
    let mut sum = Vec3::ZERO;
    let mut count = 0.0;
    for pixel in spread_pixels(rgba, width) {
        let srgb = [pixel[0], pixel[1], pixel[2]].map(|c| f32::from(c) / 255.0);
        let weight = f32::from(pixel[3]) / 255.0;
        sum += super::lighting::linear_color(srgb) * weight;
        count += weight;
    }
    if count <= 0.0 {
        return [0.5; 3];
    }
    (sum / count).to_array()
}

/// Which kinds of ray see an item (the instance mask): see the `MASK_*`s.
pub(super) fn mask_of(kind: RayKind, casts_shadow: bool) -> u8 {
    if kind.see_through {
        return MASK_SEE_THROUGH;
    }
    match (casts_shadow, kind.cut_out) {
        (true, true) => MASK_CUT_OUT,
        (true, false) => MASK_SOLID,
        (false, true) => MASK_NO_SHADOW_CUT_OUT,
        (false, false) => MASK_NO_SHADOW,
    }
}

/// `transform`'s top three rows, as wgpu's TLAS instances take it.
fn rows_3x4(transform: Mat4) -> [f32; 12] {
    let rows = transform.transpose().to_cols_array();
    rows[..12].try_into().unwrap()
}

/// A BLAS's size for `gpu`: opaque, unless it's for a `cut_out`, whose
/// triangles rays that don't force opacity see as candidates to test
/// against the texture's holes.
pub(super) fn size_of_mesh(
    gpu: &GpuMesh,
    cut_out: bool,
) -> wgpu::BlasTriangleGeometrySizeDescriptor {
    wgpu::BlasTriangleGeometrySizeDescriptor {
        // `Vertex::position` comes first in each corner.
        vertex_format: wgpu::VertexFormat::Float32x3,
        vertex_count: gpu.vertex_count,
        index_format: Some(gpu.index_format),
        index_count: Some(gpu.index_count),
        flags: if cut_out {
            wgpu::AccelerationStructureGeometryFlags::empty()
        } else {
            wgpu::AccelerationStructureGeometryFlags::OPAQUE
        },
    }
}

impl Compaction {
    /// Whether `blas` is still to be compacted (built or asked).
    pub(super) fn pending(self) -> bool {
        matches!(self, Compaction::Built(_) | Compaction::Asked(_))
    }

    /// Moves `blas` (of `triangles` triangles) on a step: asks the driver
    /// for its compacted size once the frame it was built in is submitted,
    /// and swaps in a compacted copy once it's ready, within `budget`
    /// (triangles still to compact this frame). Returns whether it was
    /// swapped: its TLAS instances must be set again.
    pub(super) fn advance(
        &mut self,
        blas: &mut wgpu::Blas,
        triangles: u64,
        (queue, frame): (&wgpu::Queue, u64),
        budget: &mut u64,
    ) -> bool {
        match *self {
            Compaction::Built(built) if built < frame => {
                // The callback says nothing `ready_for_compaction` doesn't.
                blas.prepare_compaction_async(|_| {});
                *self = Compaction::Asked(frame);
                false
            }
            Compaction::Asked(_) if blas.ready_for_compaction() => {
                if triangles > *budget && *budget < COMPACTED_TRIANGLES_PER_FRAME {
                    return false;
                }
                *budget = budget.saturating_sub(triangles);
                *blas = crate::gpu_lock::compact_blas(queue, blas);
                *self = Compaction::Done;
                true
            }
            Compaction::Asked(asked) if frame.saturating_sub(asked) > COMPACTION_GIVE_UP => {
                *self = Compaction::Done;
                false
            }
            _ => false,
        }
    }
}

/// Moves each of `compacting`'s BLASes on (`Compaction`): asks the driver
/// for the compacted size of those built in an earlier frame (so their
/// build has been submitted), and swaps in a compacted copy for those it's
/// ready for, within `budget` (triangles). Returns the meshes
/// whose BLAS was swapped this frame: their items' TLAS instances must be
/// set again. A mesh freed or built again meanwhile is dropped from the
/// list (a new build adds it again).
fn compact(
    blases: &mut FxHashMap<BlasKey, MeshBlas>,
    compacting: &mut Vec<BlasKey>,
    at: (&wgpu::Queue, u64),
    budget: &mut u64,
) -> Vec<BlasKey> {
    let mut swapped = Vec::new();
    compacting.retain(|key| {
        let Some(entry) = blases.get_mut(key) else {
            return false;
        };
        let triangles = u64::from(entry.size.index_count.unwrap_or(0) / 3);
        if entry
            .compaction
            .advance(&mut entry.blas, triangles, at, budget)
        {
            swapped.push(*key);
        }
        entry.compaction.pending()
    });
    swapped
}

fn create_blas(
    device: &wgpu::Device,
    size: &wgpu::BlasTriangleGeometrySizeDescriptor,
    compacts: bool,
) -> wgpu::Blas {
    let mut flags = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
    if compacts {
        flags |= wgpu::AccelerationStructureFlags::ALLOW_COMPACTION;
    }
    device.create_blas(
        &wgpu::CreateBlasDescriptor {
            label: Some("mesh BLAS"),
            flags,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        },
        wgpu::BlasGeometrySizeDescriptors::Triangles {
            descriptors: vec![size.clone()],
        },
    )
}

fn create_tlas(device: &wgpu::Device, capacity: u32) -> wgpu::Tlas {
    device.create_tlas(&wgpu::CreateTlasDescriptor {
        label: Some("ray traced scene"),
        max_instances: capacity,
        flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
        update_mode: wgpu::AccelerationStructureUpdateMode::Build,
    })
}

/// Usage a mesh's buffers need to be built into a BLAS on `device`, and
/// read (as storage) for a cut-out's texture coordinates
/// (`ray_cut_outs.rs`).
/// How far `item` (drawn with `gpu`) is from `camera` at its nearest, if
/// that's within ray tracing's `reach`. A posed item is bounded by where
/// its joints move it; an item whose bounds aren't a number is out.
pub(super) fn within_reach(
    item: &DrawItem,
    gpu: &GpuMesh,
    camera: Vec3,
    reach: f32,
) -> Option<f32> {
    let (center, radius) = item_sphere(item, gpu);
    let distance = center.distance(camera) - radius;
    (distance <= reach).then_some(distance)
}

/// The sphere around `item` (drawn with `gpu`) in the world: its middle and
/// radius. A posed item is bounded by where its joints put it.
fn item_sphere(item: &DrawItem, gpu: &GpuMesh) -> (Vec3, f32) {
    let bounds = match (&item.skin, &gpu.skin) {
        (Some(skin), Some(gpu_skin)) => gpu_skin.bounds(skin),
        _ => gpu.bounds,
    };
    bounds.sphere(item.transform)
}

pub(super) fn blas_input(device: &wgpu::Device) -> wgpu::BufferUsages {
    if device
        .features()
        .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    {
        wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::STORAGE
    } else {
        wgpu::BufferUsages::empty()
    }
}

/// The editor's Ray Hits view: what the camera's rays hit in the ray traced
/// scene, each item a color of its own, its triangles alternately lighter
/// and darker, dimmer the farther away (`ray_hits.wgsl`).
#[cfg(feature = "debug-views")]
pub(super) struct RayHitsPass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
}

/// Must match `RayView` in ray_hits.wgsl.
#[cfg(feature = "debug-views")]
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct RayViewUniform {
    inv_view_proj: [[f32; 4]; 4],
    /// The output's width and height, the ray tracing distance, unused.
    size: [f32; 4],
}

#[cfg(feature = "debug-views")]
impl RayHitsPass {
    pub(super) fn new(device: &wgpu::Device, color_format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ray hits"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::AccelerationStructure {
                        vertex_return: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ray hits"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader =
            super::gpu::shader_module(device, "ray hits", include_str!("../ray_hits.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ray hits"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ray_hits"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ray_hits"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ray hits"),
            size: size_of::<RayViewUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            layout,
            pipeline,
            uniform,
        }
    }

    /// Draws the view over `target`, from `view_proj`.
    pub(super) fn draw(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        (scene, view_proj, size, reach): (&RayScene, Mat4, (u32, u32), f32),
    ) {
        let uniform = RayViewUniform {
            inv_view_proj: view_proj.inverse().to_cols_array_2d(),
            size: [size.0 as f32, size.1 as f32, reach, 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ray hits"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scene.tlas().as_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ray hits"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                depth_slice: None,
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
