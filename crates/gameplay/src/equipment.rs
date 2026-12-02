//! Equipment (feature expansion AE-01.2, PR 6). An ItemContainer with
//! `EquipmentSlots` (`"Head,Chest,MainHand"`) is equipment: it holds one
//! record per named slot, each an item whose `EquipSlot` names that slot
//! ([`crate::items`] keeps to that on every move in). Its **holder** is
//! the Model it's in, or the character of the Player it's in.
//!
//! - [`equip`] moves an item from another container into its slot,
//!   swapping out what's there, once the holder meets the item's
//!   `Requires`; [`unequip`] moves a slot's item out. Both all or nothing.
//! - While equipped, an item's `Stat.<name>` columns are Add modifiers on
//!   the holder's stats ([`crate::stats`], one source per record), and an
//!   item with a Tool template (a Tool whose `Item` names it, in
//!   ReplicatedStorage or ServerStorage) is in the holder's hand: a copy in
//!   its Inventory that can't be dropped, so everything Tools do (Phase 45)
//!   keeps working. [`Worn::sync`] follows the records each server round,
//!   so a respawned character gets them again and a moved record loses them.
//!
//! No Lua here (`item_service.rs` is the Lua).

use std::collections::HashMap;

use axcenity_assets::Assets;
use axcenity_core::items::ItemId;
use axcenity_core::tool::{inventory_holding, inventory_in};
use axcenity_core::{ClassName, InstanceId, Value, World};

use crate::condition::{self, Check};
use crate::items::{self, Definitions, Target};
use crate::stats::{Modify, Place, Stats, is_health_value};
use crate::tool::{self, ToolChanges};

/// The attribute a Tool in hand for an equipped item carries: the record's
/// ID.
pub const ITEM_ID_ATTRIBUTE: &str = "ItemId";

/// Who wears what `container` holds: the Model it's in, or the character
/// of the Player it's in.
pub fn holder(world: &World, container: InstanceId) -> Option<InstanceId> {
    let parent = world.get(world.get(container)?.parent()?)?;
    match parent.class() {
        ClassName::Model => world.get(container)?.parent(),
        ClassName::Player => parent
            .property("Character")?
            .as_instance()
            .filter(|&character| world.contains(character)),
        _ => None,
    }
}

/// The record in `equipment`'s `slot`, if there is one.
pub fn equipped_in(
    world: &World,
    defs: &impl Definitions,
    equipment: InstanceId,
    slot: &str,
) -> Option<ItemId> {
    world
        .items()
        .records(equipment)
        .iter()
        .find(|record| {
            defs.definition(&record.item)
                .is_ok_and(|def| def.equip_slot == slot)
        })
        .map(|record| record.id)
}

/// Equips one of the record `id` from `from` into `equipment`'s slot for
/// it, moving what's in that slot to `from`. All or nothing.
pub fn equip(
    world: &mut World,
    defs: &impl Definitions,
    from: InstanceId,
    equipment: InstanceId,
    id: ItemId,
) -> Result<(), String> {
    let from_limits = items::limits(world, from)?;
    let to_limits = items::limits(world, equipment)?;
    if to_limits.equipment.is_empty() {
        return Err(format!(
            "{} isn't equipment: it has no EquipmentSlots",
            to_limits.name
        ));
    }
    if from == equipment {
        return Err(format!("{} already holds it", to_limits.name));
    }
    let record = world
        .items()
        .records(from)
        .iter()
        .find(|record| record.id == id)
        .cloned()
        .ok_or_else(|| format!("{} has no item {}", from_limits.name, id.0))?;
    let def = defs.definition(&record.item)?;
    if def.equip_slot.is_empty() {
        return Err(format!(
            "{} isn't equipment: it has no EquipSlot",
            record.item
        ));
    }
    if !def.requires.is_empty() {
        let wearer = holder(world, equipment).ok_or_else(|| {
            format!(
                "{} has no one to wear {}, to check its Requires",
                to_limits.name, record.item
            )
        })?;
        let condition = condition::parsed(&def.requires)
            .map_err(|why| format!("{}'s Requires can't be read: {why}", record.item))?;
        condition
            .check_in(&defs.facts(world), wearer, None)
            .map_err(|why| {
                let name = world.get(wearer).map_or("its wearer", |w| w.name());
                format!("{name} doesn't meet {}'s Requires ({why})", record.item)
            })?;
    }
    let mut source = world.items().records(from).to_vec();
    let moving = items::remove(&mut source, &from_limits.name, &Target::Record(id), Some(1))?;
    // One of a stack is a new record; a whole one keeps its ID.
    let keep_id = record.count == 1;
    let mut target = world.items().records(equipment).to_vec();
    let mut counter = world.items().id_counter();
    let mut new_id = || {
        counter += 1;
        ItemId(counter)
    };
    if let Some(index) = target.iter().position(|there| {
        defs.definition(&there.item)
            .is_ok_and(|other| other.equip_slot == def.equip_slot)
    }) {
        let out = target.remove(index);
        source = items::added(defs, &from_limits, source, out, &mut new_id, true)?;
    }
    for record in moving {
        target = items::added(defs, &to_limits, target, record, &mut new_id, keep_id)?;
    }
    let store = world.items_mut();
    store.set_id_counter(counter);
    store.set_records(from, source);
    store.set_records(equipment, target);
    Ok(())
}

/// Moves the item in `equipment`'s `slot` to `to`, all or nothing.
pub fn unequip(
    world: &mut World,
    defs: &impl Definitions,
    equipment: InstanceId,
    slot: &str,
    to: InstanceId,
) -> Result<(), String> {
    let limits = items::limits(world, equipment)?;
    if limits.equipment.is_empty() {
        return Err(format!(
            "{} isn't equipment: it has no EquipmentSlots",
            limits.name
        ));
    }
    if !limits.equipment.iter().any(|name| name == slot) {
        return Err(format!(
            "{} has no {slot} slot (it has {})",
            limits.name,
            limits.equipment.join(", ")
        ));
    }
    let id = equipped_in(world, defs, equipment, slot)
        .ok_or_else(|| format!("{}'s {slot} slot is empty", limits.name))?;
    items::move_item(world, defs, equipment, to, id, None)
}

/// Whether `container` is equipment (has `EquipmentSlots`).
pub fn is_equipment(world: &World, container: InstanceId) -> bool {
    items::limits(world, container).is_ok_and(|limits| !limits.equipment.is_empty())
}

/// The Tool template for `item`: a Tool whose `Item` names it, in
/// ReplicatedStorage or ServerStorage.
fn tool_template(world: &World, item: &str) -> Option<InstanceId> {
    [world.replicated_storage(), world.server_storage()]
        .into_iter()
        .flat_map(|storage| world.all_below(storage, |class| class == ClassName::Tool))
        .find(|&tool| {
            world
                .get(tool)
                .and_then(|t| t.property("Item"))
                .and_then(Value::as_str)
                == Some(item)
        })
}

/// What equipped items do to their holders, as last synced: the server's.
#[derive(Default)]
pub(crate) struct Worn {
    /// The Add modifier each record gives each stat.
    stats: HashMap<(Place, ItemId), f64>,
    /// Each record's Tool in hand.
    tools: HashMap<ItemId, InstanceId>,
    /// The store's version and the tree's when last synced.
    seen: Option<(u64, u64)>,
}

impl Worn {
    /// Makes holders' stat modifiers and Tools in hand follow what's
    /// equipped. Looks only after the records or the tree changed.
    pub(crate) fn sync(
        &mut self,
        world: &mut World,
        assets: &Assets,
        stats: &mut Stats,
        changes: &mut ToolChanges,
    ) {
        let now = (world.items().version(), world.structure_version());
        if self.seen == Some(now) {
            return;
        }
        let mut want_stats: HashMap<(Place, ItemId), f64> = HashMap::new();
        let mut want_tools = Vec::new();
        let containers: Vec<InstanceId> = [world.workspace(), world.players()]
            .into_iter()
            .flat_map(|root| world.all_below(root, |class| class == ClassName::ItemContainer))
            .filter(|&container| is_equipment(world, container))
            .collect();
        for container in containers {
            let Some(wearer) = holder(world, container) else {
                continue;
            };
            let inventory = inventory_in(world, wearer);
            for record in world.items().records(container) {
                let Ok(def) = assets.definition(&record.item) else {
                    continue;
                };
                for (stat, amount) in &def.stats {
                    // A Health's `Health` changes by damage and heals.
                    if let Some(place) = crate::ability::place(world, wearer, stat)
                        && is_health_value(world, &place).is_none()
                    {
                        *want_stats.entry((place, record.id)).or_default() += amount;
                    }
                }
                if let Some(inventory) = inventory
                    && let Some(template) = tool_template(world, &record.item)
                {
                    want_tools.push((record.id, inventory, template));
                }
            }
        }
        for key in self.stats.keys() {
            if !want_stats.contains_key(key) {
                stats.remove_modifier(world, &key.0, key.1);
            }
        }
        for (key, &amount) in &want_stats {
            if self.stats.get(key) != Some(&amount) {
                stats.set_modifier(world, &key.0, key.1, Modify::Add(amount));
            }
        }
        self.stats = want_stats;
        let mut kept = HashMap::new();
        for (id, inventory, template) in want_tools {
            let held = self
                .tools
                .remove(&id)
                .filter(|&tool| inventory_holding(world, tool) == Some(inventory));
            let tool = match held {
                Some(tool) => tool,
                None => match in_hand(world, assets, inventory, template, id, changes) {
                    Some(tool) => tool,
                    None => continue,
                },
            };
            kept.insert(id, tool);
        }
        for (_, tool) in self.tools.drain() {
            put_away(world, tool, changes);
        }
        self.tools = kept;
        self.seen = Some((world.items().version(), world.structure_version()));
    }
}

/// A copy of `template` for the record `id`, in `inventory` and in hand.
fn in_hand(
    world: &mut World,
    assets: &Assets,
    inventory: InstanceId,
    template: InstanceId,
    id: ItemId,
    changes: &mut ToolChanges,
) -> Option<InstanceId> {
    let tool = world.duplicate(template).ok()?;
    let _ = world.set_property(tool, "CanBeDropped", Value::Bool(false));
    let _ = world.set_attribute(tool, ITEM_ID_ATTRIBUTE, Some(Value::Number(id.0 as f64)));
    if world.set_parent(tool, Some(inventory)).is_err() {
        let _ = world.destroy(tool);
        return None;
    }
    let _ = tool::equip(world, assets, inventory, tool, changes);
    Some(tool)
}

/// Takes away the Tool in hand for an item no longer equipped.
fn put_away(world: &mut World, tool: InstanceId, changes: &mut ToolChanges) {
    if !world.contains(tool) {
        return;
    }
    if let Some(inventory) = inventory_holding(world, tool) {
        if axcenity_core::tool::equipped(world, inventory) == Some(tool) {
            tool::unequip_all(world, inventory, changes);
        }
        changes.inventories.push(inventory);
    }
    let _ = world.destroy(tool);
}

#[cfg(test)]
#[path = "equipment_tests.rs"]
mod tests;
