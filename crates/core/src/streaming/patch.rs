//! Catching a [`Partition`] up with a few moves in the Workspace's tree
//! (PI-7), instead of splitting the whole Workspace again: a part spawned
//! or destroyed, or a character's ForceField going, costs about the same
//! in a world of 50,000 parts as in one of 50.
//!
//! The Workspace's moves log ([`World::workspace_moves_since`]) names the
//! top of each move. Every unit that held one is taken out, and then each
//! moved Instance and each such unit's root is placed again where it is
//! now: where a unit can start (the Workspace, a Folder, a Model with
//! Models inside) it's split as a full split would, inside a unit that
//! unit is split again, and anywhere else (a character, a `Persistent`
//! Model, code a device runs) it's always there. What can't be followed
//! this way (a Folder or a Model split like one moved, one stopped
//! holding Models, too many moves) asks for a full split.

use rustc_hash::FxHashSet;

use super::{Found, Partition, holds_client_code, holds_model, is_model, measure, mode_of};
use crate::{InstanceId, World};

/// Past this many moves in one refresh, splitting everything again costs
/// about the same.
const MOST_MOVES: usize = 256;
/// Past this many Instances placed again in one refresh (moves and the
/// units they were in), a full split is as quick.
const MOST_PLACED: usize = 1024;

/// Where an Instance sits now, for the partition.
enum Place {
    /// Outside the Workspace, or in something that's always there.
    Nowhere,
    /// Where a unit can start, found in `parent`.
    Open(InstanceId),
    /// Inside the unit rooted here.
    In(InstanceId),
}

impl Partition {
    /// Follows the moves since the Workspace's structure version `since`,
    /// with `characters` as the characters now. `false` when it can't, and
    /// the partition has to be split again from scratch.
    pub(super) fn patch(&mut self, world: &World, since: u64, characters: &[InstanceId]) -> bool {
        let Some(mut moved) = world.workspace_moves_since(since) else {
            return false;
        };
        // A character that came or went moves out of or into the units.
        moved.extend(
            self.characters
                .iter()
                .chain(characters)
                .filter(|&id| self.characters.contains(id) != characters.contains(id))
                .copied(),
        );
        if moved.len() > MOST_MOVES {
            return false;
        }
        self.characters = characters.to_vec();

        // What to place again, and what to look at for `always` after.
        let mut place: Vec<InstanceId> = Vec::new();
        let mut touched: Vec<InstanceId> = Vec::new();
        for &id in &moved {
            if self.containers.contains(&id) {
                return false;
            }
            if let Some(root) = self.root_holding(id) {
                if root == id && self.found_in_a_model(root, world) {
                    // Its Model may hold no other Model now, and be a unit.
                    return false;
                }
                self.remove_unit(root);
                place.push(root);
                touched.push(root);
            }
            place.push(id);
            touched.push(id);
        }
        // Code a device runs that went: what held it streams now. So does
        // a Model that has a Model inside now, split like a Folder.
        let freed: Vec<InstanceId> = self
            .scripted
            .iter()
            .copied()
            .filter(|&id| {
                !world.contains(id)
                    || !holds_client_code(world, id)
                    || (world.get(id).is_some_and(|i| is_model(i.class()))
                        && mode_of(world, id) == "Default"
                        && holds_model(world, id))
            })
            .collect();
        for id in freed {
            self.scripted.remove(&id);
            place.push(id);
            touched.push(id);
        }

        let mut placed = 0;
        while let Some(id) = place.pop() {
            placed += 1;
            if placed > MOST_PLACED {
                return false;
            }
            if !world.contains(id) || self.by_root.contains_key(&id) || self.is_member(id) {
                continue;
            }
            match self.place_of(world, id) {
                Place::Nowhere => {}
                Place::Open(parent) => {
                    if !self.add_units_of(world, parent, id) {
                        return false;
                    }
                }
                Place::In(root) => {
                    self.remove_unit(root);
                    place.push(root);
                    touched.push(root);
                }
            }
        }
        // A Model split like a Folder that holds no Model any more is a
        // unit now.
        let models_emptied = self.containers.iter().any(|&id| {
            world
                .get(id)
                .is_some_and(|i| is_model(i.class()) && !holds_model(world, id))
        });
        if models_emptied {
            return false;
        }
        self.containers.retain(|&id| world.contains(id));
        self.update_always(world, &touched);
        true
    }

    /// The root of the unit `id` is or is in.
    fn root_holding(&self, id: InstanceId) -> Option<InstanceId> {
        if self.by_root.contains_key(&id) {
            return Some(id);
        }
        self.unit_of(id).map(|index| self.units[index].root)
    }

    /// Whether the unit rooted at `root` was found in a Model (one with
    /// Models inside), rather than the Workspace or a Folder.
    fn found_in_a_model(&self, root: InstanceId, world: &World) -> bool {
        self.unit_rooted_at(root).is_some_and(|index| {
            let parent = self.units[index].parent;
            parent != world.workspace()
                && world
                    .get(parent)
                    .is_none_or(|instance| is_model(instance.class()))
        })
    }

    /// Where `id` sits now, going up its ancestors.
    fn place_of(&self, world: &World, id: InstanceId) -> Place {
        let workspace = world.workspace();
        let first = world.get(id).and_then(|instance| instance.parent());
        let mut at = first;
        while let Some(parent) = at {
            if parent == workspace {
                return first.map_or(Place::Nowhere, Place::Open);
            }
            if let Some(root) = self.root_holding(parent) {
                return Place::In(root);
            }
            // A character, a `Persistent` Model, code a device runs.
            if !self.containers.contains(&parent) {
                return Place::Nowhere;
            }
            at = world.get(parent).and_then(|instance| instance.parent());
        }
        Place::Nowhere
    }

    /// Splits `id`, found in `parent`, as a full split would. `false` when
    /// what it finds is already in a unit.
    fn add_units_of(&mut self, world: &World, parent: InstanceId, id: InstanceId) -> bool {
        let mut units = Vec::new();
        Found {
            characters: &self.characters,
            units: &mut units,
            containers: &mut self.containers,
            scripted: &mut self.scripted,
        }
        .collect_child(world, parent, id);
        for mut unit in units {
            if self.by_root.contains_key(&unit.root)
                || unit.members.iter().any(|member| self.is_member(*member))
            {
                return false;
            }
            measure(world, &mut unit);
            let index = self.units.len();
            for &member in &unit.members {
                self.unit_of.insert(member, index);
            }
            self.by_root.insert(unit.root, index);
            self.units.push(unit);
        }
        true
    }

    /// Takes out the unit rooted at `root`, moving the last unit into its
    /// place.
    fn remove_unit(&mut self, root: InstanceId) {
        let Some(index) = self.by_root.remove(&root) else {
            return;
        };
        let unit = self.units.swap_remove(index);
        for member in &unit.members {
            if self.unit_of.get(member) == Some(&index) {
                self.unit_of.remove(member);
            }
        }
        if let Some(moved) = self.units.get(index) {
            self.by_root.insert(moved.root, index);
            for &member in &moved.members {
                self.unit_of.insert(member, index);
            }
        }
    }

    /// Brings `always` up to date: what went or joined a unit leaves it,
    /// and the BaseParts in no unit in `touched` (and inside them) join it.
    fn update_always(&mut self, world: &World, touched: &[InstanceId]) {
        let workspace = world.workspace();
        let in_workspace = |id: InstanceId| world.is_descendant_of(id, workspace);
        self.always
            .retain(|&id| !self.unit_of.contains_key(&id) && in_workspace(id));
        let mut there: FxHashSet<InstanceId> = self.always.iter().copied().collect();
        let mut seen = FxHashSet::default();
        for &id in touched {
            if !seen.insert(id) || !world.contains(id) || !in_workspace(id) {
                continue;
            }
            for inside in std::iter::once(id).chain(world.descendants_iter(id)) {
                let part = world.get(inside).is_some_and(|i| i.class().is_base_part());
                if part && !self.unit_of.contains_key(&inside) && there.insert(inside) {
                    self.always.push(inside);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
