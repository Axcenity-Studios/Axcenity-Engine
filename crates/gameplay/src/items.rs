//! Item rules (feature expansion AE-01.2): every change to the World's
//! item records (`core::items`) goes through here, as a transaction that
//! checks everything first and changes nothing when it fails, saying why.
//! No Lua: `item_service.rs` is `ItemService`, the scripts' side.
//!
//! An item's definition is a row of an `items` data table, named
//! `"table:key"`: `MaxStack` (1), `Weight` (0), `Category` (a hierarchical
//! tag) and `Durability` (0: none). A container is an `ItemContainer`:
//! `Slots` records at most (0: no limit), `MaxWeight` (0: no limit) and
//! `Accepts`, a category it takes (empty: any). One with `EquipmentSlots`
//! is equipment: one record per named slot, each an item whose `EquipSlot`
//! names it (`crate::equipment`).
//!
//! A [`Ledger`] counts what was given and taken, so tests (and Shield,
//! later) can check that records only appear and vanish through
//! [`give`] and [`take`]: the store's totals plus what destroyed
//! containers took equal given minus taken.

use std::collections::BTreeMap;

use axcenity_assets::{Assets, Cell};
use axcenity_core::items::{ItemId, ItemRecord};
use axcenity_core::{ClassName, InstanceId, Value, World, tag_is_under};

use crate::condition::Facts;

/// What the rules read of an item's definition.
#[derive(Clone, Debug, PartialEq)]
pub struct ItemDef {
    pub max_stack: u32,
    pub weight: f64,
    pub category: String,
    /// Starting durability; `None` for an item without one.
    pub durability: Option<f64>,
    /// The equipment slot it goes in; empty: not equipment.
    pub equip_slot: String,
    /// A condition its holder meets to equip it; empty: none.
    pub requires: String,
    /// While equipped, Add modifiers on its holder's stats: the
    /// `Stat.<name>` columns, by name.
    pub stats: Vec<(String, f64)>,
    /// How ItemGrids show it: `DisplayName`, `Icon` and `Rarity`.
    pub display_name: String,
    pub icon: String,
    pub rarity: String,
}

impl Default for ItemDef {
    fn default() -> Self {
        ItemDef {
            max_stack: 1,
            weight: 0.0,
            category: String::new(),
            durability: None,
            equip_slot: String::new(),
            requires: String::new(),
            stats: Vec::new(),
            display_name: String::new(),
            icon: String::new(),
            rarity: String::new(),
        }
    }
}

/// Where definitions come from: the project's data tables, or a fixed
/// list (tests).
pub trait Definitions {
    fn definition(&self, item: &str) -> Result<ItemDef, String>;

    /// What a `Requires` condition reads: the World, and the project's
    /// factions table where there is one.
    fn facts<'a>(&'a self, world: &'a World) -> Facts<'a> {
        Facts::new(world)
    }
}

impl Definitions for Assets {
    fn definition(&self, item: &str) -> Result<ItemDef, String> {
        let (table_name, key) = item
            .split_once(':')
            .filter(|(table, key)| !table.is_empty() && !key.is_empty())
            .ok_or_else(|| {
                format!("an item is named \"table:key\", such as \"weapons:sword\", not \"{item}\"")
            })?;
        let table = self
            .data_table(table_name)
            .map_err(|why| format!("the item {item}'s table can't be read: {why}"))?;
        let row = table
            .row(key)
            .ok_or_else(|| format!("the table {table_name} has no item {key}"))?;
        let cell = |name: &str| table.column(name).map(|column| row.cell(column));
        // A cell left empty takes the kind's default, not the column's 0.
        let number = |name: &str| match row.cells.get(name).cloned() {
            Some(Cell::Number(n)) => Some(n),
            Some(Cell::Integer(n)) => Some(n as f64),
            _ => None,
        };
        let max_stack = number("MaxStack").unwrap_or(1.0);
        // NaN is refused too.
        if max_stack.is_nan() || max_stack < 1.0 {
            return Err(format!(
                "the item {item}'s MaxStack is {max_stack}; it's at least 1"
            ));
        }
        let text = |name: &str| match cell(name) {
            Some(Cell::Text(text)) => text.trim().to_owned(),
            _ => String::new(),
        };
        let stats = table
            .columns
            .iter()
            .filter_map(|column| {
                let stat = column.name.strip_prefix("Stat.")?;
                let amount = number(&column.name).filter(|n| n.is_finite() && *n != 0.0)?;
                (!stat.is_empty()).then(|| (stat.to_owned(), amount))
            })
            .collect();
        Ok(ItemDef {
            max_stack: max_stack.min(f64::from(u32::MAX)) as u32,
            weight: number("Weight").unwrap_or(0.0).max(0.0),
            category: text("Category"),
            durability: number("Durability").filter(|d| *d > 0.0),
            equip_slot: text("EquipSlot"),
            requires: text("Requires"),
            stats,
            display_name: text("DisplayName"),
            icon: text("Icon"),
            rarity: text("Rarity"),
        })
    }

    fn facts<'a>(&'a self, world: &'a World) -> Facts<'a> {
        Facts::with_assets(world, self)
    }
}

/// A fixed list of definitions, by item name.
impl Definitions for BTreeMap<String, ItemDef> {
    fn definition(&self, item: &str) -> Result<ItemDef, String> {
        self.get(item)
            .cloned()
            .ok_or_else(|| format!("there's no item {item}"))
    }
}

/// What was given and taken, by item, since the ledger started.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    pub given: BTreeMap<String, u64>,
    pub taken: BTreeMap<String, u64>,
    /// What came back from players' kept data (`SaveWithPlayer`).
    pub restored: BTreeMap<String, u64>,
}

impl Ledger {
    fn give(&mut self, item: &str, count: u32) {
        *self.given.entry(item.to_owned()).or_default() += u64::from(count);
    }

    fn take(&mut self, item: &str, count: u32) {
        *self.taken.entry(item.to_owned()).or_default() += u64::from(count);
    }

    pub(crate) fn restore(&mut self, item: &str, count: u32) {
        *self.restored.entry(item.to_owned()).or_default() += u64::from(count);
    }
}

/// A container's limits.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Limits {
    pub(crate) name: String,
    slots: usize,
    max_weight: f64,
    accepts: String,
    /// Its `EquipmentSlots`; empty: not equipment.
    pub(crate) equipment: Vec<String>,
}

/// The slot names in an `EquipmentSlots` list.
pub use axcenity_core::items::slot_names;

pub(crate) fn limits(world: &World, container: InstanceId) -> Result<Limits, String> {
    let instance = world
        .get(container)
        .ok_or("the container has been destroyed")?;
    if instance.class() != ClassName::ItemContainer {
        return Err(format!(
            "{} is a {}, not an ItemContainer",
            instance.name(),
            instance.class().as_str()
        ));
    }
    let number = |name: &str| match instance.property(name) {
        Some(Value::Number(n)) if n.is_finite() && *n > 0.0 => *n,
        _ => 0.0,
    };
    Ok(Limits {
        name: instance.name().to_owned(),
        slots: number("Slots").floor() as usize,
        max_weight: number("MaxWeight"),
        accepts: instance
            .property("Accepts")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_owned(),
        equipment: slot_names(
            instance
                .property("EquipmentSlots")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
    })
}

/// The weight of `records`.
pub fn weight(defs: &impl Definitions, records: &[ItemRecord]) -> Result<f64, String> {
    let mut total = 0.0;
    for record in records {
        total += defs.definition(&record.item)?.weight * f64::from(record.count);
    }
    Ok(total)
}

/// How many of `item` `container` holds.
pub fn count(world: &World, container: InstanceId, item: &str) -> u64 {
    world
        .items()
        .records(container)
        .iter()
        .filter(|record| record.item == item)
        .map(|record| u64::from(record.count))
        .sum()
}

/// `records` with `incoming` added: topping up stacks of the same item
/// first, then new records. Errors when the container's limits refuse.
/// New records take IDs from `new_id`, in order. Equipment takes one
/// item into its free slot.
pub(crate) fn added(
    defs: &impl Definitions,
    limits: &Limits,
    mut records: Vec<ItemRecord>,
    incoming: ItemRecord,
    new_id: &mut dyn FnMut() -> ItemId,
    keep_id: bool,
) -> Result<Vec<ItemRecord>, String> {
    let def = defs.definition(&incoming.item)?;
    if !limits.accepts.is_empty() && !tag_is_under(&def.category, &limits.accepts) {
        return Err(format!(
            "{} takes only {} items, and {} is {}",
            limits.name,
            limits.accepts,
            incoming.item,
            if def.category.is_empty() {
                "in no category".to_owned()
            } else {
                def.category.clone()
            }
        ));
    }
    if limits.max_weight > 0.0 {
        let now = weight(defs, &records)?;
        let more = def.weight * f64::from(incoming.count);
        if now + more > limits.max_weight + 1e-9 {
            return Err(format!(
                "{} {} weigh {more}, and {} has room for {} more",
                incoming.count,
                incoming.item,
                limits.name,
                (limits.max_weight - now).max(0.0)
            ));
        }
    }
    if !limits.equipment.is_empty() {
        return equipped(defs, limits, records, incoming, &def, new_id, keep_id);
    }
    let mut left = incoming.count;
    for record in records.iter_mut() {
        if left == 0 {
            break;
        }
        if record.stacks_with(&incoming) && record.count < def.max_stack {
            let moved = left.min(def.max_stack - record.count);
            record.count += moved;
            left -= moved;
        }
    }
    let mut first = true;
    while left > 0 {
        if limits.slots > 0 && records.len() >= limits.slots {
            return Err(format!("{} is full ({} slots)", limits.name, limits.slots));
        }
        let here = left.min(def.max_stack);
        let id = if keep_id && first {
            incoming.id
        } else {
            new_id()
        };
        first = false;
        records.push(ItemRecord {
            id,
            count: here,
            ..incoming.clone()
        });
        left -= here;
    }
    Ok(records)
}

/// `records` of an equipment container with `incoming` (one item) in the
/// slot its `EquipSlot` names, if that slot is free.
fn equipped(
    defs: &impl Definitions,
    limits: &Limits,
    mut records: Vec<ItemRecord>,
    incoming: ItemRecord,
    def: &ItemDef,
    new_id: &mut dyn FnMut() -> ItemId,
    keep_id: bool,
) -> Result<Vec<ItemRecord>, String> {
    let slot = &def.equip_slot;
    if slot.is_empty() {
        return Err(format!(
            "{} holds equipment, and {} has no EquipSlot",
            limits.name, incoming.item
        ));
    }
    if !limits.equipment.contains(slot) {
        return Err(format!(
            "{} has no {slot} slot (it has {})",
            limits.name,
            limits.equipment.join(", ")
        ));
    }
    if incoming.count != 1 {
        return Err(format!(
            "an equipment slot holds one item, not {}",
            incoming.count
        ));
    }
    if let Some(there) = records.iter().find(|record| {
        defs.definition(&record.item)
            .is_ok_and(|other| other.equip_slot == *slot)
    }) {
        return Err(format!(
            "{}'s {slot} slot holds {}; unequip it first",
            limits.name, there.item
        ));
    }
    let id = if keep_id { incoming.id } else { new_id() };
    records.push(ItemRecord { id, ..incoming });
    Ok(records)
}

/// Gives `count` of `item` to `container`, all or nothing: stacks of it
/// are topped up first, then new records made.
pub fn give(
    world: &mut World,
    defs: &impl Definitions,
    ledger: &mut Ledger,
    container: InstanceId,
    item: &str,
    count: u32,
    attributes: BTreeMap<String, Value>,
) -> Result<(), String> {
    if count == 0 {
        return Err("the count to give is at least 1".to_owned());
    }
    let limits = limits(world, container)?;
    let def = defs.definition(item)?;
    let records = world.items().records(container).to_vec();
    let incoming = ItemRecord {
        id: ItemId(0),
        item: item.to_owned(),
        count,
        durability: def.durability,
        attributes,
    };
    // IDs are taken only if it fits, so a refusal hands none out.
    let mut counter = world.items().id_counter();
    let mut new_id = || {
        counter += 1;
        ItemId(counter)
    };
    let records = added(defs, &limits, records, incoming, &mut new_id, false)?;
    let store = world.items_mut();
    store.set_id_counter(counter);
    store.set_records(container, records);
    ledger.give(item, count);
    Ok(())
}

/// What a take or move is about: an item by name, or one record.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Item(String),
    Record(ItemId),
}

/// Takes `count` of `target` from `container` (all of a record when
/// `count` is `None`), all or nothing, from the last stacks first.
pub fn take(
    world: &mut World,
    ledger: &mut Ledger,
    container: InstanceId,
    target: &Target,
    count: Option<u32>,
) -> Result<(), String> {
    let name = limits(world, container)?.name;
    let mut records = world.items().records(container).to_vec();
    let taken = remove(&mut records, &name, target, count)?;
    world.items_mut().set_records(container, records);
    for record in taken {
        ledger.take(&record.item, record.count);
    }
    Ok(())
}

/// Takes `count` of `target` out of `records`, returning what came out
/// (a whole record keeps its ID).
pub(crate) fn remove(
    records: &mut Vec<ItemRecord>,
    name: &str,
    target: &Target,
    count: Option<u32>,
) -> Result<Vec<ItemRecord>, String> {
    if count == Some(0) {
        return Err("the count is at least 1".to_owned());
    }
    match target {
        Target::Record(id) => {
            let index = records
                .iter()
                .position(|record| record.id == *id)
                .ok_or_else(|| format!("{name} has no item {}", id.0))?;
            let have = records[index].count;
            let want = count.unwrap_or(have);
            if want > have {
                return Err(format!("{name}'s item {} is {have}, not {want}", id.0));
            }
            if want == have {
                return Ok(vec![records.remove(index)]);
            }
            records[index].count -= want;
            Ok(vec![ItemRecord {
                count: want,
                ..records[index].clone()
            }])
        }
        Target::Item(item) => {
            let have: u64 = records
                .iter()
                .filter(|record| record.item == *item)
                .map(|record| u64::from(record.count))
                .sum();
            let want = count.unwrap_or(1);
            if u64::from(want) > have {
                return Err(format!("{name} has {have} {item}, not {want}"));
            }
            let mut left = want;
            let mut out = Vec::new();
            for index in (0..records.len()).rev() {
                if left == 0 {
                    break;
                }
                if records[index].item != *item {
                    continue;
                }
                let here = left.min(records[index].count);
                left -= here;
                if here == records[index].count {
                    out.push(records.remove(index));
                } else {
                    records[index].count -= here;
                    out.push(ItemRecord {
                        count: here,
                        ..records[index].clone()
                    });
                }
            }
            Ok(out)
        }
    }
}

/// Moves `count` of the record `id` (all of it when `None`) from `from`
/// to `to`, all or nothing. A whole record that doesn't stack onto
/// another keeps its ID.
pub fn move_item(
    world: &mut World,
    defs: &impl Definitions,
    from: InstanceId,
    to: InstanceId,
    id: ItemId,
    count: Option<u32>,
) -> Result<(), String> {
    let from_limits = limits(world, from)?;
    let to_limits = limits(world, to)?;
    // The whole record moves as itself unless it stacks onto another.
    let whole = world
        .items()
        .records(from)
        .iter()
        .any(|record| record.id == id && count.is_none_or(|n| n == record.count));
    let mut source = world.items().records(from).to_vec();
    let moving = remove(&mut source, &from_limits.name, &Target::Record(id), count)?;
    let mut target = if from == to {
        source.clone()
    } else {
        world.items().records(to).to_vec()
    };
    let mut counter = world.items().id_counter();
    let mut new_id = || {
        counter += 1;
        ItemId(counter)
    };
    for record in moving {
        target = added(defs, &to_limits, target, record, &mut new_id, whole)?;
    }
    let store = world.items_mut();
    store.set_id_counter(counter);
    if from == to {
        store.set_records(to, target);
    } else {
        store.set_records(from, source);
        store.set_records(to, target);
    }
    Ok(())
}

/// Moves every record from `from` to `to`, all or nothing.
pub fn move_all(
    world: &mut World,
    defs: &impl Definitions,
    from: InstanceId,
    to: InstanceId,
) -> Result<(), String> {
    if from == to {
        return Ok(());
    }
    limits(world, from)?;
    let to_limits = limits(world, to)?;
    let moving = world.items().records(from).to_vec();
    let mut target = world.items().records(to).to_vec();
    let mut counter = world.items().id_counter();
    let mut new_id = || {
        counter += 1;
        ItemId(counter)
    };
    for record in moving {
        target = added(defs, &to_limits, target, record, &mut new_id, true)?;
    }
    let store = world.items_mut();
    store.set_id_counter(counter);
    store.set_records(from, Vec::new());
    store.set_records(to, target);
    Ok(())
}

/// Splits `count` off the record `id` into a new record (a slot of its
/// own) in the same container, returning its ID.
pub fn split(
    world: &mut World,
    container: InstanceId,
    id: ItemId,
    count: u32,
) -> Result<ItemId, String> {
    let limits = limits(world, container)?;
    let records = world.items().records(container);
    let index = records
        .iter()
        .position(|record| record.id == id)
        .ok_or_else(|| format!("{} has no item {}", limits.name, id.0))?;
    let have = records[index].count;
    if count == 0 || count >= have {
        return Err(format!(
            "a split takes 1 to {} of the {have}, not {count}",
            have.saturating_sub(1)
        ));
    }
    if limits.slots > 0 && records.len() >= limits.slots {
        return Err(format!("{} is full ({} slots)", limits.name, limits.slots));
    }
    let store = world.items_mut();
    let new = store.new_id();
    let records = store.records_mut(container);
    records[index].count -= count;
    let part = ItemRecord {
        id: new,
        count,
        ..records[index].clone()
    };
    records.insert(index + 1, part);
    Ok(new)
}

/// Swaps the records in slots `a` and `b` (from 1) of `container`.
pub fn swap(world: &mut World, container: InstanceId, a: usize, b: usize) -> Result<(), String> {
    let limits = limits(world, container)?;
    let len = world.items().records(container).len();
    for slot in [a, b] {
        if slot == 0 || slot > len {
            return Err(format!(
                "{} has items in slots 1 to {len}, not {slot}",
                limits.name
            ));
        }
    }
    world.items_mut().records_mut(container).swap(a - 1, b - 1);
    Ok(())
}

/// Sets a record's durability (`None`: none), or one of its attributes.
pub fn change(
    world: &mut World,
    container: InstanceId,
    id: ItemId,
    edit: impl FnOnce(&mut ItemRecord),
) -> Result<(), String> {
    let name = limits(world, container)?.name;
    let index = world
        .items()
        .records(container)
        .iter()
        .position(|record| record.id == id)
        .ok_or_else(|| format!("{name} has no item {}", id.0))?;
    edit(&mut world.items_mut().records_mut(container)[index]);
    Ok(())
}

#[cfg(test)]
#[path = "items_tests.rs"]
mod tests;
