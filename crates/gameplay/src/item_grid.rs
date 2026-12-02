//! ItemGrids (feature expansion AE-01.2 PR 9), gameplay's side: which
//! container each grid shows on this device and how each item looks there
//! (`core::items::ItemView`, which `ui` draws from), and what an item
//! dragged onto a grid asks for. No Lua (`item_service.rs` calls this).

use std::collections::BTreeMap;

use axcenity_core::items::{ItemId, ItemLook, grid_cells};
use axcenity_core::{ClassName, InstanceId, Value, World};

use crate::equipment;
use crate::item_requests::ItemRequest;
use crate::items::Definitions;

/// The container `grid` shows on this device: its `Container`, else the
/// local player's child named its `ContainerName`.
pub fn bound_container(
    world: &World,
    grid: InstanceId,
    local_player: Option<InstanceId>,
) -> Option<InstanceId> {
    let instance = world.get(grid)?;
    let is_container = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|c| c.class() == ClassName::ItemContainer)
    };
    if let Some(Value::Instance(Some(id))) = instance.property("Container") {
        return is_container(*id).then_some(*id);
    }
    let name = instance
        .property("ContainerName")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    if name.is_empty() {
        return None;
    }
    let found = world.find_first_child(local_player?, name)?;
    is_container(found).then_some(found)
}

/// Brings this device's view up to date: each ItemGrid in the Workspace's
/// container, and a look for each item those containers hold.
/// `generation` is the project files' (`Assets::generation`): when it
/// moves on, looks are read again, as a table may have changed.
#[derive(Default)]
pub(crate) struct GridView {
    generation: Option<u64>,
}

impl GridView {
    pub(crate) fn refresh(
        &mut self,
        world: &mut World,
        defs: &impl Definitions,
        local_player: Option<InstanceId>,
        generation: u64,
    ) {
        let grids: BTreeMap<InstanceId, InstanceId> = world
            .all_below(world.workspace(), |class| class == ClassName::ItemGrid)
            .into_iter()
            .filter_map(|grid| Some((grid, bound_container(world, grid, local_player)?)))
            .collect();
        if self.generation != Some(generation) {
            self.generation = Some(generation);
            world.items_mut().view_mut().clear_looks();
        }
        let missing: Vec<String> = {
            let store = world.items();
            let mut items: Vec<String> = grids
                .values()
                .flat_map(|&container| store.records(container))
                .map(|record| record.item.clone())
                .filter(|item| !store.view().has_look(item))
                .collect();
            items.sort();
            items.dedup();
            items
        };
        let view = world.items_mut().view_mut();
        if view.grids() != &grids {
            view.set_grids(grids);
        }
        for item in missing {
            // An item no table has still shows, by its name.
            let look = match defs.definition(&item) {
                Ok(def) => ItemLook {
                    name: def.display_name,
                    icon: def.icon,
                    rarity: def.rarity,
                    durability: def.durability,
                    slot: def.equip_slot,
                },
                Err(_) => ItemLook::default(),
            };
            view.set_look(&item, look);
        }
    }
}

/// An item dragged from one ItemGrid onto another, or onto a cell of the
/// same one, as the UI reports it (`ui::UiEvent::ItemDropped`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridDrop {
    /// The grid it was dragged from.
    pub from: InstanceId,
    /// The grid it was dropped on.
    pub to: InstanceId,
    /// The record.
    pub item: ItemId,
    /// The cell it was dropped on, from 0; `None` between cells.
    pub cell: Option<usize>,
}

/// What `drop` asks the server for, by the containers the grids show on
/// this device: a swap of two cells of one container, an Equip onto
/// equipment, an Unequip off it, or else a Move. `None` when it asks for
/// nothing (dropped where it was, or a grid shows nothing).
pub fn drop_request(world: &World, drop: &GridDrop) -> Option<ItemRequest> {
    let view = world.items().view();
    let from = view.container_of(drop.from)?;
    let to = view.container_of(drop.to)?;
    let from_cells = grid_cells(world, from);
    let source = from_cells
        .iter()
        .position(|cell| cell.record == Some(drop.item))?;
    if from == to {
        let target = drop.cell?;
        let records = world.items().records(from).len();
        // Equipment slots are named, so there's nothing to reorder.
        let reorder = !equipment::is_equipment(world, from)
            && target != source
            && target < records
            && source < records;
        return reorder.then_some(ItemRequest::Swap {
            container: from,
            a: source + 1,
            b: target + 1,
        });
    }
    if equipment::is_equipment(world, to) {
        return Some(ItemRequest::Equip {
            from,
            equipment: to,
            id: drop.item,
        });
    }
    if equipment::is_equipment(world, from) {
        let slot = from_cells[source].slot.clone()?;
        return Some(ItemRequest::Unequip {
            equipment: from,
            slot,
            to,
        });
    }
    Some(ItemRequest::Move {
        from,
        to,
        id: drop.item,
        count: None,
    })
}

#[cfg(test)]
#[path = "item_grid_tests.rs"]
mod tests;
