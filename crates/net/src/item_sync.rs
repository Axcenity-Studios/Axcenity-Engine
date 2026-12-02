//! Item records on the wire (feature expansion AE-01.2, PR 3). Records
//! aren't Instance properties (`core::items`), so they go beside the
//! Instances, a container whole, as it is when sent.
//!
//! A player's device gets only the containers it may see: those under
//! their Player or their character, and `Public` ones (a chest). Nothing
//! server-only goes (ServerStorage, ServerScriptService), and while
//! streaming only the containers the player has. The host keeps, for each
//! player, the revision of each container it sent them, so a container is
//! sent again only when its records changed. One that stops being theirs
//! to see (no longer `Public`, moved to another player) is sent empty, and
//! one they no longer have (destroyed, streamed out) is forgotten: their
//! device drops its records with the Instance.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axcenity_core::items::{ItemId, ItemRecord};
use axcenity_core::{ClassName, InstanceId, Value, World};
use serde::{Deserialize, Serialize};

use crate::ownership::character_of;

/// A container's records, as the server has them now.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireContainer {
    /// The ItemContainer, as a network ID.
    pub container: u64,
    /// Its records in slot order; empty when it holds none.
    pub records: Vec<WireItem>,
}

/// One record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WireItem {
    pub id: u64,
    pub item: String,
    pub count: u32,
    pub durability: Option<f64>,
    pub attributes: Vec<(String, WireItemValue)>,
}

/// An item attribute: ItemService takes only these.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WireItemValue {
    Bool(bool),
    Number(f64),
    String(String),
}

fn to_wire(container: InstanceId, records: &[ItemRecord]) -> WireContainer {
    WireContainer {
        container: container.to_bits(),
        records: records
            .iter()
            .map(|record| WireItem {
                id: record.id.0,
                item: record.item.clone(),
                count: record.count,
                durability: record.durability,
                attributes: record
                    .attributes
                    .iter()
                    .filter_map(|(name, value)| {
                        let value = match value {
                            Value::Bool(b) => WireItemValue::Bool(*b),
                            Value::Number(n) => WireItemValue::Number(*n),
                            Value::String(s) => WireItemValue::String(s.clone()),
                            _ => return None,
                        };
                        Some((name.clone(), value))
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Writes `container`'s records into this device's copy. False when the
/// container isn't here (it was streamed out or destroyed on the way) or
/// isn't an ItemContainer. Records with no count are left out.
pub fn apply(world: &mut World, container: &WireContainer) -> bool {
    let id = InstanceId::from_bits(container.container);
    if world
        .get(id)
        .is_none_or(|instance| instance.class() != ClassName::ItemContainer)
    {
        return false;
    }
    let records = container
        .records
        .iter()
        .filter(|record| record.count > 0)
        .map(|record| ItemRecord {
            id: ItemId(record.id),
            item: record.item.clone(),
            count: record.count,
            durability: record.durability,
            attributes: record
                .attributes
                .iter()
                .map(|(name, value)| {
                    let value = match value {
                        WireItemValue::Bool(b) => Value::Bool(*b),
                        WireItemValue::Number(n) => Value::Number(*n),
                        WireItemValue::String(s) => Value::String(s.clone()),
                    };
                    (name.clone(), value)
                })
                .collect(),
        })
        .collect();
    world.items_mut().set_records(id, records);
    true
}

/// Who may see a container's records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audience {
    /// Every player: a `Public` container.
    Everyone,
    /// One player: a container under their Player or their character.
    Player(InstanceId),
}

/// Who may see `container`'s records; `None` for no player. `characters`
/// maps each player's character to the player.
pub fn audience(
    world: &World,
    container: InstanceId,
    characters: &HashMap<InstanceId, InstanceId>,
) -> Option<Audience> {
    let instance = world.get(container)?;
    if instance.class() != ClassName::ItemContainer || world.is_server_only(container) {
        return None;
    }
    if instance.property("Public").and_then(Value::as_bool) == Some(true) {
        return Some(Audience::Everyone);
    }
    let mut at = instance.parent();
    while let Some(id) = at {
        if let Some(&player) = characters.get(&id) {
            return Some(Audience::Player(player));
        }
        let ancestor = world.get(id)?;
        if ancestor.class() == ClassName::Player {
            return Some(Audience::Player(id));
        }
        at = ancestor.parent();
    }
    None
}

/// Each player's character, to its player.
pub fn characters(
    world: &World,
    players: &BTreeMap<u32, InstanceId>,
) -> HashMap<InstanceId, InstanceId> {
    players
        .values()
        .filter_map(|&player| character_of(world, player).map(|character| (character, player)))
        .collect()
}

/// What each player's device has been sent.
#[derive(Default)]
pub struct ItemSync {
    /// By player: each container sent, at the revision sent.
    sent: BTreeMap<u32, BTreeMap<InstanceId, u64>>,
}

impl ItemSync {
    /// `peer` is getting a new snapshot: everything they may see goes again.
    pub fn joined(&mut self, peer: u32) {
        self.sent.remove(&peer);
    }

    /// Forgets the players `keep` says are gone.
    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        self.sent.retain(|&peer, _| keep(peer));
    }

    /// What each player in `players` is sent this frame: the containers
    /// they may see that changed since they were last sent, and the ones
    /// they may no longer see, empty. `has(peer, container)` says whether
    /// their device has the Instance (streaming). Call it after this
    /// frame's snapshots and Instance changes have gone.
    pub fn frame(
        &mut self,
        world: &World,
        players: &BTreeMap<u32, InstanceId>,
        has: impl Fn(u32, InstanceId) -> bool,
    ) -> Vec<(u32, Vec<WireContainer>)> {
        let store = world.items();
        if store.is_empty() && self.sent.values().all(BTreeMap::is_empty) {
            return Vec::new();
        }
        let characters = characters(world, players);
        let mut public = Vec::new();
        let mut own: HashMap<InstanceId, Vec<InstanceId>> = HashMap::new();
        for container in store.containers() {
            match audience(world, container, &characters) {
                Some(Audience::Everyone) => public.push(container),
                Some(Audience::Player(player)) => own.entry(player).or_default().push(container),
                None => {}
            }
        }
        // Containers a Script opened for players (`ItemService:OpenFor`).
        for (&container, opened) in store.opened() {
            let reachable = world.get(container).is_some_and(|instance| {
                instance.class() == ClassName::ItemContainer && !world.is_server_only(container)
            });
            if !reachable {
                continue;
            }
            for &player in opened {
                let list = own.entry(player).or_default();
                if !list.contains(&container) {
                    list.push(container);
                }
            }
        }
        let mut out = Vec::new();
        for (&peer, &player) in players {
            let sent = self.sent.entry(peer).or_default();
            let visible: BTreeSet<InstanceId> = public
                .iter()
                .chain(own.get(&player).into_iter().flatten())
                .copied()
                .filter(|&container| has(peer, container))
                .collect();
            let mut containers = Vec::new();
            for &container in &visible {
                let revision = store.revision(container);
                if sent.get(&container) != Some(&revision) {
                    containers.push(to_wire(container, store.records(container)));
                    sent.insert(container, revision);
                }
            }
            sent.retain(|&container, _| {
                if visible.contains(&container) {
                    return true;
                }
                // Emptied, or no longer theirs to see: their copy empties.
                // Gone from their device: it took its records with it.
                if world.contains(container)
                    && !world.is_server_only(container)
                    && has(peer, container)
                {
                    containers.push(WireContainer {
                        container: container.to_bits(),
                        records: Vec::new(),
                    });
                }
                false
            });
            if !containers.is_empty() {
                out.push((peer, containers));
            }
        }
        out
    }
}
