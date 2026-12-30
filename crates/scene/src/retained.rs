//! Retained draw items (M4): what each Instance draws, kept between frames.
//!
//! Without this every frame walks the Workspace and works out every part's
//! draw item from its properties, so the cost grows with the world and not
//! with what changed. A [`DrawCache`] keeps each Instance's items and uses
//! them again until something they were made from changes:
//!
//! - **The Instance itself**: its [`revision`](axcenity_core::Instance::revision).
//! - **What it reads from other Instances**: a part's SurfaceAppearance and
//!   light children, a Decal's part, and the Inventory that decides whether a
//!   carried Tool is out of the world. Their revisions are kept with the items.
//! - **The tree**: moving anything in or out of the Workspace, or among a
//!   parent's children, goes over the list again in tree order. Every kept
//!   entry is checked against the tree (its children, whether it's still in
//!   a character), so a new child or Humanoid updates the parts it affects
//!   without rebuilding the rest.
//! - **Everything at once**: another World (copies keep their revisions),
//!   another or changed [`Assets`] (loads, reloads, material edits, the
//!   blueprint image), a change in how glowing parts are boosted, in
//!   what any Weathering does (`aging.rs`), or a built-in file arriving in
//!   a web page (`axcenity_platform::streamed`).
//!
//! Nothing here reads an ancestor's properties except that Inventory, so an
//! edit to a Model or Folder doesn't invalidate what's inside it. Only the
//! ones listed above are kept: lights, probes, ProjectedDecals and joints are
//! worked out each frame (they're few, and joints read other parts), and an
//! animated MeshPart is rebuilt each frame so it can reuse its skin's buffers.
//! Terrain, UI and particles are drawn as ever. Streaming is checked each
//! frame, since what it hides changes with the camera.
//!
//! A host can also have still parts grouped (`still_groups.rs`, PI-16):
//! a part unchanged for half a second joins the group of its square of
//! space, which goes into the list's `chunks` as one shared group, and
//! leaves it when it may have changed.
//!
//! The items come out in the order a walk of the Workspace gives them.
//! The class index can't supply that order, so a frame in which the tree
//! changed still walks it; a frame in which it didn't does not.

use std::sync::OnceLock;

use axcenity_assets::Assets;
use axcenity_core::csg::{in_union, out_of_world};
use axcenity_core::{ClassName, Instance, InstanceId, World, tool};
use axcenity_render::{DecalRole, DrawItem, ItemChunk, Shape};
use rustc_hash::{FxHashMap, FxHashSet};

use crate::draw_list::{InstanceFrame, OtherDrawn, add_instance};
use crate::mesh_cache::{MeshCache, mesh_address};
use crate::streaming::Streaming;

#[path = "still_groups.rs"]
mod still_groups;
pub(crate) use still_groups::SETTLE_FRAMES;

/// The environment variable that turns retained draw items off: `off` or
/// `0`. They're on otherwise (measured in `docs/rendering/performance.md`).
const SWITCH: &str = "AXCENITY_RETAINED_DRAW_LIST";

/// Whether a new cache keeps draw items, from [`SWITCH`] (read once).
pub(crate) fn on_by_default() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| !matches!(std::env::var(SWITCH).as_deref(), Ok("off" | "0")))
}

/// See the module docs. Kept with the host's
/// [`TerrainCache`](crate::TerrainCache).
pub(crate) struct DrawCache {
    enabled: bool,
    /// What the kept items were made from: when any of it differs,
    /// everything is made again (see [`Key`]).
    key: Option<Key>,
    /// The tree the entries were listed from.
    structure: Option<(u64, u64)>,
    /// Goes up to make every entry out of date at once.
    epoch: u64,
    /// One per Instance in the Workspace that can draw, in tree order.
    entries: Vec<Entry>,
    /// Instances whose items were made by the last frame, for tests.
    rebuilt: usize,
    /// Still parts' groups, while the host asks for them.
    groups: Option<still_groups::StillGroups>,
    /// The meshes (with their levels of detail) of the items the last
    /// frame made again because something was edited, see
    /// [`replaced_meshes`](Self::replaced_meshes).
    replaced: Vec<u64>,
}

/// What every kept item depends on.
#[derive(Clone)]
struct Key {
    world: u64,
    assets: Assets,
    assets_generation: u64,
    /// The bits, so a NaN can't make it differ from itself.
    glow: u32,
    /// What the Weatherings do (`aging::AgingScopes::signature`).
    aging: u64,
    /// Built-in files that arrived (a web page fetches the photographed
    /// materials' maps after the start: `axcenity_platform::streamed`).
    streamed: u64,
}

impl Key {
    fn matches(&self, other: &Key) -> bool {
        self.world == other.world
            && self.assets.same_as(&other.assets)
            && self.assets_generation == other.assets_generation
            && self.glow == other.glow
            && self.aging == other.aging
            && self.streamed == other.streamed
    }
}

/// One Instance's place in the draw list.
struct Entry {
    id: InstanceId,
    class: ClassName,
    /// Worked out each frame instead of kept (see the module docs).
    per_frame: bool,
    /// The Inventory that decides whether it's out of the world, if any.
    inventory: Option<InstanceId>,
    /// Its revision when `items` were made.
    revision: u64,
    /// The epoch `items` were made in. 0 means they need making.
    epoch: u64,
    /// The other Instances `items` were made from, with their revisions.
    depends_on: Vec<(InstanceId, u64)>,
    items: Vec<DrawItem>,
    /// The still parts' group its items are in instead of the list's own.
    group: Option<still_groups::Cell>,
    /// Frames in a row its items have been used unchanged.
    still: u32,
}

/// Which classes are worked out each frame rather than kept.
fn drawn_each_frame(class: ClassName) -> bool {
    class.is_light()
        || class.is_joint()
        || matches!(
            class,
            ClassName::ProjectedDecal
                | ClassName::ReflectionProbe
                | ClassName::LightProbeVolume
                | ClassName::Terrain
                // Moved by physics without a revision, and reads its
                // attachments' parts.
                | ClassName::Rope
                | ClassName::Cloth
        )
}

/// The other Instances what `instance` draws is made from, in the order
/// [`Entry::depends_on`] keeps them: a Decal's part, its SurfaceAppearances
/// and lights, and the Inventory carrying it.
fn dependencies(
    world: &World,
    instance: &Instance,
    inventory: Option<InstanceId>,
    found: &mut Vec<InstanceId>,
) {
    found.clear();
    if instance.class() == ClassName::Decal {
        found.extend(instance.parent());
    }
    found.extend(instance.children().iter().copied().filter(|&child| {
        world.get(child).is_some_and(|child| {
            child.class() == ClassName::SurfaceAppearance || child.class().is_light()
        })
    }));
    if instance.class().is_base_part() {
        crate::surface_paint::paint_dependencies(world, instance, found);
    }
    found.extend(inventory);
}

impl Entry {
    fn new(id: InstanceId, class: ClassName) -> Self {
        Self {
            id,
            class,
            per_frame: drawn_each_frame(class),
            inventory: None,
            revision: 0,
            epoch: 0,
            depends_on: Vec::new(),
            items: Vec::new(),
            group: None,
            still: 0,
        }
    }

    /// Whether `items` can be used this frame.
    fn is_current(&self, world: &World, instance: &Instance, epoch: u64) -> bool {
        self.epoch == epoch
            && self.revision == instance.revision()
            && self
                .depends_on
                .iter()
                .all(|&(id, revision)| world.get(id).map(Instance::revision) == Some(revision))
    }
}

impl DrawCache {
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            enabled,
            key: None,
            structure: None,
            epoch: 1,
            entries: Vec::new(),
            rebuilt: 0,
            groups: None,
            replaced: Vec::new(),
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.enabled
    }

    /// Groups parts unchanged for `settle` frames (`None`: none), see
    /// `still_groups.rs`.
    pub(crate) fn set_group_still(&mut self, settle: Option<u32>) {
        if self.groups.as_ref().map(|groups| groups.settle) == settle {
            return;
        }
        if let Some(groups) = &mut self.groups {
            groups.clear(&mut self.entries);
        }
        self.groups = settle.map(still_groups::StillGroups::new);
        // Gone over again, so the new groups know where each entry is.
        self.structure = None;
    }

    /// The frames a part waits before it's grouped, while still parts are.
    pub(crate) fn group_still(&self) -> Option<u32> {
        self.groups.as_ref().map(|groups| groups.settle)
    }

    #[cfg(test)]
    pub(crate) fn grouped(&self) -> usize {
        self.groups
            .as_ref()
            .map_or(0, still_groups::StillGroups::members)
    }

    /// The meshes (with their levels of detail) of the items the last
    /// frame made again because something was edited: an Instance's
    /// properties or children, new Instances, or an undo or redo that
    /// swapped the World. Not those made again because the assets changed
    /// (a file finished loading) or of a host's first frame. A host whose
    /// renderer uploads in the background hands these to
    /// `Renderer::upload_at_once`: a road made again replaces its pieces
    /// with new ones whose meshes the GPU hasn't seen, and left to the
    /// background they showed nothing for a few frames (the grass showed
    /// through where the sidewalks had been, 2026-12-30).
    pub(crate) fn replaced_meshes(&self) -> &[u64] {
        &self.replaced
    }

    #[cfg(test)]
    pub(crate) fn rebuilt_last_frame(&self) -> usize {
        self.rebuilt
    }

    /// Adds what the Workspace's Instances draw to `items` and `other`, in
    /// the order a walk of the tree gives them, as one frame built from
    /// scratch would; grouped still parts' items go into `chunks` instead.
    pub(crate) fn add_to(
        &mut self,
        frame: &InstanceFrame<'_>,
        streaming: &Streaming,
        meshes: &mut MeshCache,
        items: &mut Vec<DrawItem>,
        chunks: &mut Vec<ItemChunk>,
        other: &mut OtherDrawn,
    ) {
        profiling::scope!("DrawCache::add_to");
        let world = frame.world;
        meshes.start_frame();
        // Read before anything draws: a file that finishes loading during
        // this frame makes the next one start over, with it in.
        let key = Key {
            world: world.identity(),
            assets: frame.assets.clone(),
            assets_generation: frame.assets.generation(),
            glow: frame.glow.to_bits(),
            aging: frame.aging.signature(),
            streamed: axcenity_platform::streamed::generation(),
        };
        let same_key = self.key.as_ref().is_some_and(|kept| kept.matches(&key));
        // A host's first frame makes everything, for no edit.
        let drawn_before = self.key.is_some();
        self.replaced.clear();
        let another_world = self.key.as_ref().is_none_or(|kept| kept.world != key.world);
        if (another_world || !same_key)
            && let Some(groups) = &mut self.groups
        {
            groups.clear(&mut self.entries);
        }
        if another_world {
            self.entries.clear();
        }
        if !same_key {
            self.epoch += 1;
            self.key = Some(key);
        }
        let mut characters = crate::decals::Characters::default();
        let structure = (
            world.structure_version_of(world.workspace()),
            world.child_order_version(),
        );
        let tree_changed = another_world || self.structure != Some(structure);
        if tree_changed {
            self.go_over_tree(world, &mut characters);
            self.structure = Some(structure);
        }
        if let Some(groups) = &mut self.groups {
            if tree_changed || !groups.indexed(self.entries.len()) {
                groups.after_tree(&mut self.entries, self.epoch);
            }
            groups.catch_up(frame, streaming, &mut self.entries, self.epoch);
        }

        let hiding = streaming.hides_anything();
        let posing = !frame.poses.is_empty();
        let epoch = self.epoch;
        let mut rebuilt = 0;
        let mut model_use_changed = false;
        items.reserve(self.entries.len());
        let groups = &mut self.groups;
        let replaced = &mut self.replaced;
        for entry in &mut self.entries {
            // A grouped part's items are in its group's chunk.
            if entry.group.is_some() {
                continue;
            }
            let Some(instance) = world.get(entry.id) else {
                continue;
            };
            if hiding && streaming.is_hidden(entry.id) {
                continue;
            }
            // What the host leaves out keeps its items for the frame it's
            // seen again.
            if !frame.unseen.is_empty() && frame.unseen.contains(&entry.id) {
                continue;
            }
            // Moving parts are drawn between physics steps, without
            // moving the items kept for them.
            let id = entry.id;
            let shift =
                |drawn: &mut [DrawItem]| frame.blends.shift_items(world, id, instance, drawn);
            if entry.per_frame {
                if entry.inventory.is_none() || !out_of_world(world, entry.id) {
                    let first = items.len();
                    add_instance(
                        frame,
                        entry.id,
                        instance,
                        meshes,
                        &mut characters,
                        items,
                        other,
                    );
                    shift(&mut items[first..]);
                }
                continue;
            }
            if posing && frame.poses.contains_key(&entry.id) {
                // A pose changes every frame, and the item made from it
                // mustn't keep the skin's buffers from being reused.
                entry.items.clear();
                entry.epoch = 0;
                if entry.inventory.is_none() || !out_of_world(world, entry.id) {
                    let first = items.len();
                    add_instance(
                        frame,
                        entry.id,
                        instance,
                        meshes,
                        &mut characters,
                        items,
                        other,
                    );
                    shift(&mut items[first..]);
                }
                continue;
            }
            let current = entry.is_current(world, instance, epoch);
            if !current {
                // New (or another World's), or changed itself: not only
                // made again with everything else for the assets.
                let edited =
                    drawn_before && (entry.epoch == 0 || entry.revision != instance.revision());
                let before = entry
                    .items
                    .first()
                    .and_then(|item| mesh_address(&item.shape));
                entry.items.clear();
                if entry.inventory.is_none() || !out_of_world(world, entry.id) {
                    add_instance(
                        frame,
                        entry.id,
                        instance,
                        meshes,
                        &mut characters,
                        &mut entry.items,
                        other,
                    );
                }
                let mut depends_on = Vec::new();
                dependencies(world, instance, entry.inventory, &mut depends_on);
                entry.depends_on.clear();
                entry.depends_on.extend(
                    depends_on
                        .into_iter()
                        .filter_map(|id| Some((id, world.get(id)?.revision()))),
                );
                entry.revision = instance.revision();
                entry.epoch = epoch;
                rebuilt += 1;
                let after = entry
                    .items
                    .first()
                    .and_then(|item| mesh_address(&item.shape));
                model_use_changed |= before != after;
                if edited {
                    replaced.extend(entry.items.iter().flat_map(meshes_of));
                }
            }
            if let Some(groups) = groups.as_mut() {
                entry.still = if current {
                    entry.still.saturating_add(1)
                } else {
                    0
                };
                if entry.still >= groups.settle
                    && still_groups::can_join(entry)
                    && frame.blends.shift(world, id, instance).is_none()
                {
                    groups.join(entry);
                    continue;
                }
            }
            let first = items.len();
            items.extend_from_slice(&entry.items);
            shift(&mut items[first..]);
        }
        self.rebuilt = rebuilt;
        if let Some(groups) = &mut self.groups {
            groups.finish(&self.entries, chunks);
        }
        // Whichever models the kept items hold are the ones in use.
        let models_in_use = (tree_changed || !same_key || model_use_changed).then(|| {
            self.entries
                .iter()
                .filter_map(|entry| entry.items.first())
                .filter_map(|item| mesh_address(&item.shape))
                .chain(items.iter().filter_map(|item| mesh_address(&item.shape)))
                .collect::<FxHashSet<usize>>()
        });
        meshes.end_frame_retained(models_in_use);
    }

    /// Lists the Workspace's Instances again in tree order, keeping what was
    /// made for those still here, and marks out of date the ones whose
    /// children or character changed.
    fn go_over_tree(&mut self, world: &World, characters: &mut crate::decals::Characters) {
        profiling::scope!("DrawCache::go_over_tree");
        // Most worlds have neither, and then nothing is out of the world.
        let unions_or_tools = world.all_of(ClassName::UnionOperation).next().is_some()
            || world.all_of(ClassName::GroupedParts).next().is_some()
            || world.all_of(ClassName::NegateOperation).next().is_some()
            || world.all_of(ClassName::Tool).next().is_some();
        let mut kept: FxHashMap<InstanceId, Entry> = self
            .entries
            .drain(..)
            .map(|entry| (entry.id, entry))
            .collect();
        let mut depends_on = Vec::new();
        for id in world.descendants_iter(world.workspace()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            // A part inside a union stays out of the world until Separate
            // moves it, and that's a change of parent.
            if unions_or_tools && in_union(world, id) {
                continue;
            }
            // The class check is for an ID used again by `create_at`.
            let mut entry = kept
                .remove(&id)
                .filter(|entry| entry.class == instance.class())
                .unwrap_or_else(|| Entry::new(id, instance.class()));
            entry.inventory = unions_or_tools
                .then(|| tool::carrying_inventory(world, id))
                .flatten();
            if !entry.per_frame {
                dependencies(world, instance, entry.inventory, &mut depends_on);
                let same_dependencies = entry
                    .depends_on
                    .iter()
                    .map(|&(id, _)| id)
                    .eq(depends_on.iter().copied());
                let same_character = !instance.class().is_base_part()
                    || entry.items.first().is_none_or(|item| {
                        (item.decal_role == DecalRole::Character) == characters.contains(world, id)
                    });
                if !same_dependencies || !same_character {
                    entry.epoch = 0;
                }
            }
            self.entries.push(entry);
        }
    }
}

/// The keys of the mesh `item` draws and of its levels of detail.
fn meshes_of(item: &DrawItem) -> Vec<u64> {
    let Shape::Mesh(source) = &item.shape else {
        return Vec::new();
    };
    std::iter::once(source.key())
        .chain((1..=source.lod_count()).filter_map(|level| Some(source.lod(level)?.key())))
        .collect()
}

#[cfg(test)]
#[path = "retained_tests.rs"]
mod tests;
