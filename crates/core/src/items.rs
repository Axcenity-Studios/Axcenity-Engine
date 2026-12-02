//! Item records (feature expansion AE-01.2, AE-D2): an item a player or a
//! chest holds is a record here, not an Instance. Its definition is a row
//! of an `items` data table, named `"table:key"` (`"weapons:sword"`, as
//! `Tool.Item` names one). Records are kept by the container Instance that
//! holds them (an `ItemContainer`), so the world's copies, saves and
//! replication reach them without `gameplay`, which makes every change
//! (`ItemService`, `docs/research/feature-expansion/ae-01-items.md`).
//!
//! The store is plain data: no rules about slots, weight or stacking live
//! here, only the records, the ID counter and what a destroyed container
//! took with it (so totals still balance).

use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashMap;

use crate::{InstanceId, Value};

/// The items and counts in a list such as an ItemContainer's
/// `StartingItems`: comma-separated, each `table:key` or `table:key*count`.
pub fn parse_item_list(text: &str) -> Result<Vec<(String, u32)>, String> {
    let mut out = Vec::new();
    for entry in text.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (item, count) = match entry.split_once('*') {
            Some((item, count)) => {
                let count = count.trim();
                let count = count
                    .parse::<u32>()
                    .ok()
                    .filter(|&n| n >= 1)
                    .ok_or_else(|| {
                        format!(
                            "\"{entry}\" has a count of {count}; it's a whole number of at least 1"
                        )
                    })?;
                (item.trim(), count)
            }
            None => (entry, 1),
        };
        if item.is_empty() {
            return Err(format!("\"{entry}\" names no item"));
        }
        out.push((item.to_owned(), count));
    }
    Ok(out)
}

/// The slot names in an `EquipmentSlots` list ("Head, MainHand"), in
/// order, each once.
pub fn slot_names(list: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for name in list.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        if !names.iter().any(|kept| kept == name) {
            names.push(name.to_owned());
        }
    }
    names
}

/// One cell of an ItemGrid: an equipment slot's name, and the record in
/// it, if any.
#[derive(Clone, Debug, PartialEq)]
pub struct GridCell {
    pub slot: Option<String>,
    pub record: Option<ItemId>,
}

/// The cells an ItemGrid showing `container` has, in order. Equipment
/// (`EquipmentSlots`) has a cell per named slot, each holding the record
/// whose look names that slot. Other containers have a cell per record,
/// then empty cells up to `Slots` (with no limit, one more empty cell).
pub fn grid_cells(world: &crate::World, container: InstanceId) -> Vec<GridCell> {
    let Some(instance) = world.get(container) else {
        return Vec::new();
    };
    let store = world.items();
    let records = store.records(container);
    let slots = slot_names(
        instance
            .property("EquipmentSlots")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    if !slots.is_empty() {
        return slots
            .into_iter()
            .map(|slot| {
                let record = records
                    .iter()
                    .find(|r| store.view().look(&r.item).is_some_and(|l| l.slot == slot))
                    .map(|r| r.id);
                GridCell {
                    slot: Some(slot),
                    record,
                }
            })
            .collect();
    }
    let limit = match instance.property("Slots") {
        Some(Value::Number(n)) if n.is_finite() && *n >= 1.0 => n.floor() as usize,
        _ => records.len() + 1,
    };
    let mut cells: Vec<GridCell> = records
        .iter()
        .map(|r| GridCell {
            slot: None,
            record: Some(r.id),
        })
        .collect();
    while cells.len() < limit {
        cells.push(GridCell {
            slot: None,
            record: None,
        });
    }
    cells
}

/// An item record's ID: from the world's counter, never reused, kept
/// through moves, saves and loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ItemId(pub u64);

/// One item, or one stack of the same item.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemRecord {
    pub id: ItemId,
    /// The definition: `"table:key"`.
    pub item: String,
    /// How many: at least 1.
    pub count: u32,
    /// Its durability now, for an item that has one.
    pub durability: Option<f64>,
    /// Its own values, beside its definition's (an engraved name, a roll).
    pub attributes: BTreeMap<String, Value>,
}

impl ItemRecord {
    /// Whether `other` could share a stack with this one: the same item,
    /// durability and attributes.
    pub fn stacks_with(&self, other: &ItemRecord) -> bool {
        self.item == other.item
            && self.durability == other.durability
            && self.attributes == other.attributes
    }
}

/// How an item looks in an ItemGrid: from its row's `DisplayName`, `Icon`,
/// `Rarity` and `Durability` columns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemLook {
    /// What it's called; empty: its key.
    pub name: String,
    /// Its image, a project path or asset ID; empty: its name is shown.
    pub icon: String,
    /// Free text a stylesheet colours it by (`Common`, `Rare`).
    pub rarity: String,
    /// Its full durability, for a durability bar; `None`: it has none.
    pub durability: Option<f64>,
    /// The equipment slot it goes in (`EquipSlot`); empty: none.
    pub slot: String,
}

/// What this device shows of items: each item's look, and the container
/// each ItemGrid shows (its `Container`, or the local player's container
/// named its `ContainerName`). `gameplay` keeps it and `ui` reads it; it's
/// this device's own, so it's never saved or sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemView {
    looks: BTreeMap<String, ItemLook>,
    grids: BTreeMap<InstanceId, InstanceId>,
}

impl ItemView {
    /// How `item` looks, once `gameplay` has read it.
    pub fn look(&self, item: &str) -> Option<&ItemLook> {
        self.looks.get(item)
    }

    pub fn has_look(&self, item: &str) -> bool {
        self.looks.contains_key(item)
    }

    pub fn set_look(&mut self, item: &str, look: ItemLook) {
        self.looks.insert(item.to_owned(), look);
    }

    /// Forgets every look, so they're read again (the tables changed).
    pub fn clear_looks(&mut self) {
        self.looks.clear();
    }

    /// The container `grid` shows on this device.
    pub fn container_of(&self, grid: InstanceId) -> Option<InstanceId> {
        self.grids.get(&grid).copied()
    }

    /// Sets which container each ItemGrid shows, replacing the last.
    pub fn set_grids(&mut self, grids: BTreeMap<InstanceId, InstanceId>) {
        self.grids = grids;
    }

    /// Each ItemGrid and the container it shows.
    pub fn grids(&self) -> &BTreeMap<InstanceId, InstanceId> {
        &self.grids
    }
}

/// Every item record in a world, by the container that holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemStore {
    /// The next ID to hand out.
    next_id: u64,
    /// Each container's records, in its slot order.
    containers: FxHashMap<InstanceId, Vec<ItemRecord>>,
    /// How many of each item went with containers that were destroyed.
    lost: BTreeMap<String, u64>,
    /// Goes up with every change, so readers (`ItemService.Changed`, the
    /// network) can tell what changed since they last looked.
    version: u64,
    /// The [`version`](Self::version) each container last changed at.
    revisions: FxHashMap<InstanceId, u64>,
    /// Containers a Script opened for players (`ItemService:OpenFor`), to
    /// the Players: those players' devices get their records and they may
    /// use them. Not saved.
    opened: BTreeMap<InstanceId, BTreeSet<InstanceId>>,
    /// What this device's ItemGrids show. Not saved.
    view: ItemView,
}

impl ItemStore {
    /// A new ID, never handed out before by this store.
    pub fn new_id(&mut self) -> ItemId {
        self.next_id += 1;
        ItemId(self.next_id)
    }

    /// The ID the next [`new_id`](Self::new_id) is above: saved with the
    /// world so a load never hands out an ID twice.
    pub fn id_counter(&self) -> u64 {
        self.next_id
    }

    /// Sets the counter, as a load does. It never goes below an ID the
    /// store holds.
    pub fn set_id_counter(&mut self, counter: u64) {
        let highest = self
            .containers
            .values()
            .flatten()
            .map(|record| record.id.0)
            .max()
            .unwrap_or(0);
        self.next_id = counter.max(highest);
    }

    /// `container`'s records, in slot order (empty for one with none).
    pub fn records(&self, container: InstanceId) -> &[ItemRecord] {
        self.containers.get(&container).map_or(&[], Vec::as_slice)
    }

    /// `container`'s records, to change. Only `gameplay`'s item rules call
    /// this; an empty list is dropped by [`tidy`](Self::tidy).
    pub fn records_mut(&mut self, container: InstanceId) -> &mut Vec<ItemRecord> {
        self.touch(container);
        self.containers.entry(container).or_default()
    }

    fn touch(&mut self, container: InstanceId) {
        self.version += 1;
        self.revisions.insert(container, self.version);
    }

    /// Goes up with every change to any container's records.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The [`version`](Self::version) `container`'s records last changed
    /// at; 0 when they never have.
    pub fn revision(&self, container: InstanceId) -> u64 {
        self.revisions.get(&container).copied().unwrap_or(0)
    }

    /// The containers whose records changed after `version`, in ID order.
    pub fn changed_since(&self, version: u64) -> Vec<InstanceId> {
        if version >= self.version {
            return Vec::new();
        }
        let mut ids: Vec<InstanceId> = self
            .revisions
            .iter()
            .filter(|&(_, &at)| at > version)
            .map(|(&id, _)| id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// Replaces `container`'s records, as a load does. The counter moves
    /// above their IDs.
    pub fn set_records(&mut self, container: InstanceId, records: Vec<ItemRecord>) {
        if let Some(highest) = records.iter().map(|record| record.id.0).max() {
            self.next_id = self.next_id.max(highest);
        }
        if self.records(container) == records.as_slice() {
            return;
        }
        self.touch(container);
        if records.is_empty() {
            self.containers.remove(&container);
        } else {
            self.containers.insert(container, records);
        }
    }

    /// Every container that holds records, in ID order.
    pub fn containers(&self) -> Vec<InstanceId> {
        let mut ids: Vec<InstanceId> = self.containers.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// The record `id` and the container holding it.
    pub fn find(&self, id: ItemId) -> Option<(InstanceId, &ItemRecord)> {
        self.containers.iter().find_map(|(&container, records)| {
            records
                .iter()
                .find(|record| record.id == id)
                .map(|record| (container, record))
        })
    }

    /// Drops empty lists.
    pub fn tidy(&mut self) {
        self.containers.retain(|_, records| !records.is_empty());
    }

    /// How many of each item every container holds, by item.
    pub fn totals(&self) -> BTreeMap<String, u64> {
        let mut totals = BTreeMap::new();
        for record in self.containers.values().flatten() {
            *totals.entry(record.item.clone()).or_default() += u64::from(record.count);
        }
        totals
    }

    /// How many of each item went with destroyed containers.
    pub fn lost(&self) -> &BTreeMap<String, u64> {
        &self.lost
    }

    /// Opens `container` for `player`: their device gets its records and
    /// they may use it, until [`close_for`](Self::close_for).
    pub fn open_for(&mut self, container: InstanceId, player: InstanceId) {
        self.opened.entry(container).or_default().insert(player);
    }

    /// Closes `container` for `player`; false if it wasn't open for them.
    pub fn close_for(&mut self, container: InstanceId, player: InstanceId) -> bool {
        let Some(players) = self.opened.get_mut(&container) else {
            return false;
        };
        let was = players.remove(&player);
        if players.is_empty() {
            self.opened.remove(&container);
        }
        was
    }

    /// Whether `container` is open for `player`.
    pub fn is_open_for(&self, container: InstanceId, player: InstanceId) -> bool {
        self.opened
            .get(&container)
            .is_some_and(|players| players.contains(&player))
    }

    /// Each opened container and the players it's open for.
    pub fn opened(&self) -> &BTreeMap<InstanceId, BTreeSet<InstanceId>> {
        &self.opened
    }

    /// A container was destroyed: its records go, counted as lost.
    pub(crate) fn container_destroyed(&mut self, container: InstanceId) {
        self.opened.remove(&container);
        if self.revisions.remove(&container).is_some() {
            self.version += 1;
        }
        if let Some(records) = self.containers.remove(&container) {
            for record in records {
                *self.lost.entry(record.item).or_default() += u64::from(record.count);
            }
        }
    }

    /// What this device's ItemGrids show.
    pub fn view(&self) -> &ItemView {
        &self.view
    }

    pub fn view_mut(&mut self) -> &mut ItemView {
        &mut self.view
    }

    /// Whether no container holds a record.
    pub fn is_empty(&self) -> bool {
        self.containers.values().all(Vec::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClassName, World};

    fn record(store: &mut ItemStore, item: &str, count: u32) -> ItemRecord {
        ItemRecord {
            id: store.new_id(),
            item: item.to_owned(),
            count,
            durability: None,
            attributes: BTreeMap::new(),
        }
    }

    #[test]
    fn records_are_kept_by_container_and_counted() {
        let mut world = World::new();
        let chest = world.create(ClassName::Model).unwrap();
        world.set_parent(chest, Some(world.workspace())).unwrap();
        let store = world.items_mut();
        let sword = record(store, "weapons:sword", 1);
        let potions = record(store, "potions:heal", 3);
        assert_ne!(sword.id, potions.id);
        store.records_mut(chest).extend([sword.clone(), potions]);
        assert_eq!(
            store.find(sword.id).map(|(c, r)| (c, r.count)),
            Some((chest, 1))
        );
        assert_eq!(store.totals()["potions:heal"], 3);

        // A destroyed container takes its records, counted as lost.
        world.destroy(chest).unwrap();
        assert!(world.items().is_empty());
        assert_eq!(world.items().lost()["potions:heal"], 3);
        assert_eq!(world.items().totals().len(), 0);
    }

    #[test]
    fn the_counter_never_goes_back_below_a_held_id() {
        let mut world = World::new();
        let chest = world.create(ClassName::Model).unwrap();
        let mut store = ItemStore::default();
        let mut taken = record(&mut store, "a:b", 1);
        taken.id = ItemId(40);
        store.set_records(chest, vec![taken]);
        assert_eq!(store.id_counter(), 40);
        store.set_id_counter(7);
        assert_eq!(store.new_id(), ItemId(41));
        let a = record(&mut store, "a:b", 1);
        let b = record(&mut store, "a:b", 1);
        assert!(a.stacks_with(&b));
        let mut c = b.clone();
        c.durability = Some(3.0);
        assert!(!a.stacks_with(&c));
    }

    #[test]
    fn changes_are_versioned_by_container() {
        let mut world = World::new();
        let a = world.create(ClassName::Model).unwrap();
        let b = world.create(ClassName::Model).unwrap();
        let store = world.items_mut();
        let start = store.version();
        let potion = record(store, "a:b", 2);
        store.set_records(a, vec![potion.clone()]);
        let after_a = store.version();
        assert_eq!(store.changed_since(start), vec![a]);
        // Setting the same records again isn't a change.
        store.set_records(a, vec![potion]);
        assert_eq!(store.version(), after_a);
        store.records_mut(b);
        assert_eq!(store.changed_since(after_a), vec![b]);
        assert_eq!(store.changed_since(start), vec![a, b]);
        assert!(store.changed_since(store.version()).is_empty());
        assert!(store.revision(b) > store.revision(a));
    }
}
