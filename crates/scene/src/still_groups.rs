//! Still parts' draw items in shared groups (performance PI-16).
//!
//! The [`DrawCache`](super::DrawCache) keeps each Instance's items between
//! frames, but still copied every one of them into the frame's list: about
//! 0.5 µs a part with nothing changing (17 ms of the desktop's frame for
//! 100,000 still parts). A part that hasn't changed for
//! [`SETTLE_FRAMES`] frames joins the group of its square of space instead,
//! and a group goes into the list as one [`ItemChunk`], shared between
//! frames as plants' are (`DrawList::chunks`): a frame copies none of its
//! items, and the renderer works out what never changes about them once
//! (`render::renderer::clusters`).
//!
//! A member is never looked at again until something says it may have
//! changed, and then it leaves its group, which is made again without it:
//!
//! - **Its revision**: the World's revision log (`World::revised_since`)
//!   names every Instance whose revision went up; when it can't (too many
//!   changes, another World), every member is checked as the cache checks
//!   anything.
//! - **The tree**: after the cache goes over the tree, a member whose entry
//!   went out of date (its children or character changed) or left leaves.
//! - **Streaming**: when what streaming hides changes, hidden members leave.
//! - **Moving or posed this frame**: a part blended between physics steps
//!   or posed by an animation leaves.
//! - **Everything at once**: another World or anything the cache's key
//!   holds (assets, glow) empties every group.
//!
//! Only parts that read nothing from other Instances join (no
//! SurfaceAppearance or light children, not a Decal, not carried by a
//! Tool), and never water, terrain or a skinned item. A group's items are
//! its members' in tree order, and groups come in the order of their
//! squares, so a frame is the same whatever order parts joined in.
//!
//! Only a host that asks groups still parts ([`TerrainCache::set_group_still_parts`]
//! (crate::TerrainCache::set_group_still_parts)): the player does; the
//! editor's tools read and change `DrawList::items` by part.

use std::collections::BTreeMap;

use axcenity_core::{InstanceId, World};
use axcenity_render::{DrawItem, ItemChunk};
use rustc_hash::FxHashMap;

use super::Entry;
use crate::draw_list::InstanceFrame;
use crate::streaming::Streaming;

/// How many frames in a row a part must be unchanged before it joins a
/// group: half a second at 60 frames a second, so a part that moves now and
/// then doesn't make its group again each time.
pub(crate) const SETTLE_FRAMES: u32 = 30;

/// The side of a group's square of space, in units. Smaller groups are
/// made again more cheaply when a member leaves, and culled more closely;
/// larger ones cost the renderer less each.
const CELL: f32 = 32.0;

/// Which square of space a group is.
pub(super) type Cell = (i32, i32, i32);

/// The square an Instance's items join: its first item's.
fn cell_of(items: &[DrawItem]) -> Cell {
    let at = items[0].transform.w_axis.truncate() / CELL;
    // `as` saturates, and makes NaN 0.
    (
        at.x.floor() as i32,
        at.y.floor() as i32,
        at.z.floor() as i32,
    )
}

/// Whether `entry`'s items may be grouped.
pub(super) fn can_join(entry: &Entry) -> bool {
    !entry.per_frame
        && entry.inventory.is_none()
        && entry.depends_on.is_empty()
        && !entry.items.is_empty()
        && entry.items.iter().all(|item| {
            item.skin.is_none() && item.material.water.is_none() && item.material.terrain.is_none()
        })
}

#[derive(Default)]
struct Group {
    /// The Instances in it.
    members: Vec<InstanceId>,
    /// Their items, made again when the members change.
    chunk: Option<ItemChunk>,
}

/// See the module docs.
pub(super) struct StillGroups {
    pub(super) settle: u32,
    cells: BTreeMap<Cell, Group>,
    /// Each entry's place among the cache's, by its Instance.
    index: FxHashMap<InstanceId, usize>,
    /// The World's revision version last caught up with.
    revisions_seen: Option<u64>,
    /// Streaming's version last caught up with.
    streaming_seen: Option<u64>,
}

impl StillGroups {
    pub(super) fn new(settle: u32) -> Self {
        Self {
            settle,
            cells: BTreeMap::new(),
            index: FxHashMap::default(),
            revisions_seen: None,
            streaming_seen: None,
        }
    }

    /// Empties every group, as for another World or key.
    pub(super) fn clear(&mut self, entries: &mut [Entry]) {
        self.cells.clear();
        for entry in entries {
            entry.group = None;
            entry.still = 0;
        }
    }

    /// After the cache went over the tree: notes where each entry is now,
    /// and leaves in each group only those members still here and up to
    /// date (`epoch`), made again where that changed who's in it.
    pub(super) fn after_tree(&mut self, entries: &mut [Entry], epoch: u64) {
        self.index = entries
            .iter()
            .enumerate()
            .map(|(at, entry)| (entry.id, at))
            .collect();
        let mut now: BTreeMap<Cell, Vec<InstanceId>> = BTreeMap::new();
        for entry in entries.iter_mut() {
            let Some(cell) = entry.group else {
                continue;
            };
            if entry.epoch == epoch {
                now.entry(cell).or_default().push(entry.id);
            } else {
                entry.group = None;
                entry.still = 0;
            }
        }
        self.cells.retain(|cell, _| now.contains_key(cell));
        for (cell, members) in now {
            let group = self.cells.entry(cell).or_default();
            if group.members != members {
                group.members = members;
                group.chunk = None;
            }
        }
    }

    /// Whether the entries' places are known ([`after_tree`](Self::after_tree)).
    pub(super) fn indexed(&self, entries: usize) -> bool {
        self.index.len() == entries
    }

    /// Takes the member `id` out of its group, if it's in one.
    fn leave(&mut self, entries: &mut [Entry], id: InstanceId) {
        let Some(entry) = self
            .index
            .get(&id)
            .and_then(|&at| entries.get_mut(at))
            .filter(|entry| entry.id == id)
        else {
            return;
        };
        let Some(cell) = entry.group.take() else {
            return;
        };
        entry.still = 0;
        if let Some(group) = self.cells.get_mut(&cell) {
            group.members.retain(|&member| member != id);
            group.chunk = None;
        }
    }

    /// Before the frame's entries are gone over: takes out of their groups
    /// the members that may have changed since the last frame (see the
    /// module docs).
    pub(super) fn catch_up(
        &mut self,
        frame: &InstanceFrame<'_>,
        streaming: &Streaming,
        entries: &mut [Entry],
        epoch: u64,
    ) {
        let world = frame.world;
        let changed: Option<Vec<InstanceId>> = self
            .revisions_seen
            .and_then(|seen| world.revised_since(seen))
            .map(Iterator::collect);
        match changed {
            Some(changed) => {
                for id in changed {
                    self.leave(entries, id);
                }
            }
            None => {
                let out_of_date: Vec<InstanceId> = entries
                    .iter()
                    .filter(|entry| entry.group.is_some())
                    .filter(|entry| !is_current(world, entry, epoch))
                    .map(|entry| entry.id)
                    .collect();
                for id in out_of_date {
                    self.leave(entries, id);
                }
            }
        }
        self.revisions_seen = Some(world.revision_version());
        if self.streaming_seen != Some(streaming.version()) {
            self.streaming_seen = Some(streaming.version());
            let hidden: Vec<InstanceId> = entries
                .iter()
                .filter(|entry| entry.group.is_some() && streaming.is_hidden(entry.id))
                .map(|entry| entry.id)
                .collect();
            for id in hidden {
                self.leave(entries, id);
            }
        }
        for id in frame.blends.parts() {
            self.leave(entries, id);
        }
        for &id in frame.poses.keys() {
            self.leave(entries, id);
        }
        // What the host leaves out of the frame isn't in a group's chunk.
        for &id in frame.unseen {
            self.leave(entries, id);
        }
    }

    /// Puts `entry` into the group of its square.
    pub(super) fn join(&mut self, entry: &mut Entry) {
        let cell = cell_of(&entry.items);
        entry.group = Some(cell);
        let group = self.cells.entry(cell).or_default();
        group.members.push(entry.id);
        group.chunk = None;
    }

    /// Makes again the groups whose members changed, and adds every group
    /// to `chunks`.
    pub(super) fn finish(&mut self, entries: &[Entry], chunks: &mut Vec<ItemChunk>) {
        self.cells.retain(|_, group| !group.members.is_empty());
        let index = &self.index;
        for group in self.cells.values_mut() {
            let chunk = group.chunk.get_or_insert_with(|| {
                // In tree order, whatever order they joined in.
                group
                    .members
                    .sort_unstable_by_key(|id| index.get(id).copied().unwrap_or(usize::MAX));
                let items: Vec<DrawItem> = group
                    .members
                    .iter()
                    .filter_map(|id| entries.get(*index.get(id)?))
                    .flat_map(|entry| entry.items.iter().cloned())
                    .collect();
                ItemChunk::of(items)
            });
            chunks.push(chunk.clone());
        }
    }

    /// How many parts are in groups, for tests.
    #[cfg(test)]
    pub(super) fn members(&self) -> usize {
        self.cells.values().map(|group| group.members.len()).sum()
    }
}

/// [`Entry::is_current`] by the entry's Instance.
fn is_current(world: &World, entry: &Entry, epoch: u64) -> bool {
    world
        .get(entry.id)
        .is_some_and(|instance| entry.is_current(world, instance, epoch))
}
