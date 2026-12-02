//! Stable gameplay IDs (feature expansion AE-01.1, design section 6). An
//! Instance's ID in the arena changes between runs, so game data that
//! names one (a shop's keeper, a quest's chest) names its `GameplayId`
//! string attribute instead, and `GameplayService:FindById(id)` finds it.
//!
//! [`IdIndex`] remembers where each ID was last found, so finding it again
//! costs one look, checked each time (the Instance may have gone, moved out
//! of the game or had its ID changed). Only an ID it hasn't found walks the
//! game. IDs should be unique; with two Instances of one ID, which one is
//! found isn't fixed.

use std::collections::HashMap;

use axcenity_core::{InstanceId, Value, World};

/// The attribute that holds an Instance's gameplay ID.
pub const GAMEPLAY_ID: &str = "GameplayId";

/// At most this many IDs are remembered; past it the index starts over.
const MAX_KEPT: usize = 4096;

/// Where each gameplay ID was last found. One per script runtime.
#[derive(Default)]
pub struct IdIndex {
    found: HashMap<String, InstanceId>,
}

impl IdIndex {
    /// The Instance in the game whose `GameplayId` is `id`.
    pub fn find(&mut self, world: &World, id: &str) -> Option<InstanceId> {
        if let Some(&found) = self.found.get(id) {
            if holds(world, found, id) {
                return Some(found);
            }
            self.found.remove(id);
        }
        let found = world
            .descendants_iter(world.root())
            .find(|&instance| has_id(world, instance, id))?;
        if self.found.len() >= MAX_KEPT {
            self.found.clear();
        }
        self.found.insert(id.to_owned(), found);
        Some(found)
    }
}

/// `instance`'s gameplay ID, if it has one.
pub fn gameplay_id(world: &World, instance: InstanceId) -> Option<&str> {
    match world.get(instance)?.attribute(GAMEPLAY_ID)? {
        Value::String(id) => Some(id),
        _ => None,
    }
}

fn has_id(world: &World, instance: InstanceId, id: &str) -> bool {
    gameplay_id(world, instance) == Some(id)
}

/// Still in the game, still with the ID.
fn holds(world: &World, instance: InstanceId, id: &str) -> bool {
    has_id(world, instance, id) && world.is_descendant_of(instance, world.root())
}

#[cfg(test)]
#[path = "gameplay_id_tests.rs"]
mod tests;
