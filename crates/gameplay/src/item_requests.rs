//! Players' item requests (feature expansion AE-01.2, PR 3): a ClientScript
//! (or the inventory UI) asks the server to move, split or swap items with
//! `ItemService:RequestMove`, `RequestSplit`, `RequestSwap`, `RequestDrop`,
//! `RequestPickup`, `RequestEquip` and `RequestUnequip`. The request
//! goes as a game system request (`MessageKind::Request`), and the server
//! checks that the player may use every container it names before running
//! the same transaction a Script would. A modified device gets nothing a
//! Script wouldn't give it: whatever it sends, the server decides.
//!
//! A player may use the ItemContainers under their own Player or
//! character, `Public` ones whose place is within [`REACH`] of their
//! character, and ones a Script opened for them (`ItemService:OpenFor`,
//! from anywhere). Nothing server-only, ever. Items go into equipment only
//! with `RequestEquip`, which checks their `Requires`.

use axcenity_core::items::ItemId;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::RemoteValue;

use crate::equipment;
use crate::items::{self, Definitions};
use crate::world_items;

/// How near a player's character must be to a `Public` container's place
/// (its part, or its Model's) to use it, in studs.
pub const REACH: f64 = 12.0;

/// Something a player asked of the server's items.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemRequest {
    Move {
        from: InstanceId,
        to: InstanceId,
        id: ItemId,
        count: Option<u32>,
    },
    Split {
        container: InstanceId,
        id: ItemId,
        count: u32,
    },
    Swap {
        container: InstanceId,
        a: usize,
        b: usize,
    },
    /// Drop from `container` in front of the player's character.
    Drop {
        container: InstanceId,
        id: ItemId,
        count: Option<u32>,
    },
    /// Pick up a world item into the player's own containers.
    Pickup { world_item: InstanceId },
    Equip {
        from: InstanceId,
        equipment: InstanceId,
        id: ItemId,
    },
    Unequip {
        equipment: InstanceId,
        slot: String,
        to: InstanceId,
    },
}

const MOVE: &str = "ItemService.Move";
const SPLIT: &str = "ItemService.Split";
const SWAP: &str = "ItemService.Swap";
const DROP: &str = "ItemService.Drop";
const PICKUP: &str = "ItemService.Pickup";
const EQUIP: &str = "ItemService.Equip";
const UNEQUIP: &str = "ItemService.Unequip";

/// The most bytes a slot's name in a request may have.
const MAX_SLOT_NAME: usize = 64;

fn whole(value: Option<&RemoteValue>) -> Option<u64> {
    match value? {
        RemoteValue::Integer(n) if *n >= 0 => Some(*n as u64),
        RemoteValue::Number(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 => {
            Some(*n as u64)
        }
        _ => None,
    }
}

fn instance(value: Option<&RemoteValue>) -> Option<InstanceId> {
    match value? {
        RemoteValue::Instance(id) => Some(*id),
        _ => None,
    }
}

fn count(value: Option<&RemoteValue>) -> Option<u32> {
    whole(value)
        .filter(|&n| n >= 1)
        .and_then(|n| u32::try_from(n).ok())
}

impl ItemRequest {
    /// The request's name on the wire.
    pub(crate) fn name(&self) -> &'static str {
        match self {
            ItemRequest::Move { .. } => MOVE,
            ItemRequest::Split { .. } => SPLIT,
            ItemRequest::Swap { .. } => SWAP,
            ItemRequest::Drop { .. } => DROP,
            ItemRequest::Pickup { .. } => PICKUP,
            ItemRequest::Equip { .. } => EQUIP,
            ItemRequest::Unequip { .. } => UNEQUIP,
        }
    }

    /// What goes on the wire: the Instance it's for and its arguments.
    pub(crate) fn to_message(&self) -> (InstanceId, Vec<RemoteValue>) {
        match *self {
            ItemRequest::Equip {
                from,
                equipment,
                id,
            } => (
                from,
                vec![
                    RemoteValue::Instance(equipment),
                    RemoteValue::Integer(id.0 as i64),
                ],
            ),
            ItemRequest::Unequip {
                equipment,
                ref slot,
                to,
            } => (
                equipment,
                vec![
                    RemoteValue::String(slot.as_bytes().to_vec()),
                    RemoteValue::Instance(to),
                ],
            ),
            ItemRequest::Move {
                from,
                to,
                id,
                count,
            } => {
                let mut args = vec![RemoteValue::Instance(to), RemoteValue::Integer(id.0 as i64)];
                if let Some(count) = count {
                    args.push(RemoteValue::Integer(i64::from(count)));
                }
                (from, args)
            }
            ItemRequest::Split {
                container,
                id,
                count,
            } => (
                container,
                vec![
                    RemoteValue::Integer(id.0 as i64),
                    RemoteValue::Integer(i64::from(count)),
                ],
            ),
            ItemRequest::Swap { container, a, b } => (
                container,
                vec![
                    RemoteValue::Integer(a as i64),
                    RemoteValue::Integer(b as i64),
                ],
            ),
            ItemRequest::Drop {
                container,
                id,
                count,
            } => {
                let mut args = vec![RemoteValue::Integer(id.0 as i64)];
                if let Some(count) = count {
                    args.push(RemoteValue::Integer(i64::from(count)));
                }
                (container, args)
            }
            ItemRequest::Pickup { world_item } => (world_item, Vec::new()),
        }
    }

    /// Reads a request a device sent; `None` when it isn't an item request
    /// or its arguments aren't right (a modified device's).
    pub fn from_message(
        name: &str,
        target: InstanceId,
        args: &[RemoteValue],
    ) -> Option<ItemRequest> {
        let id = |at: usize| whole(args.get(at)).filter(|&n| n >= 1).map(ItemId);
        match name {
            MOVE => Some(ItemRequest::Move {
                from: target,
                to: instance(args.first())?,
                id: id(1)?,
                count: match args.get(2) {
                    None | Some(RemoteValue::Nil) => None,
                    some => Some(count(some)?),
                },
            }),
            SPLIT => Some(ItemRequest::Split {
                container: target,
                id: id(0)?,
                count: count(args.get(1))?,
            }),
            SWAP => Some(ItemRequest::Swap {
                container: target,
                a: usize::try_from(whole(args.first())?).ok()?,
                b: usize::try_from(whole(args.get(1))?).ok()?,
            }),
            DROP => Some(ItemRequest::Drop {
                container: target,
                id: id(0)?,
                count: match args.get(1) {
                    None | Some(RemoteValue::Nil) => None,
                    some => Some(count(some)?),
                },
            }),
            PICKUP => Some(ItemRequest::Pickup { world_item: target }),
            EQUIP => Some(ItemRequest::Equip {
                from: target,
                equipment: instance(args.first())?,
                id: id(1)?,
            }),
            UNEQUIP => Some(ItemRequest::Unequip {
                equipment: target,
                slot: match args.first()? {
                    RemoteValue::String(bytes) if bytes.len() <= MAX_SLOT_NAME => {
                        String::from_utf8(bytes.clone()).ok()?
                    }
                    _ => return None,
                },
                to: instance(args.get(1))?,
            }),
            _ => None,
        }
    }

    fn containers(&self) -> Vec<InstanceId> {
        match *self {
            ItemRequest::Move { from, to, .. } => vec![from, to],
            ItemRequest::Equip {
                from, equipment, ..
            } => vec![from, equipment],
            ItemRequest::Unequip { equipment, to, .. } => vec![equipment, to],
            ItemRequest::Split { container, .. }
            | ItemRequest::Swap { container, .. }
            | ItemRequest::Drop { container, .. } => vec![container],
            // The world item's container, checked in `serve`.
            ItemRequest::Pickup { .. } => Vec::new(),
        }
    }
}

fn character_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    world
        .get(player)?
        .property("Character")?
        .as_instance()
        .filter(|&character| world.contains(character))
}

/// Where `id` is: its own Position if it's a part, else its Model's
/// PrimaryPart's or first part's, else its nearest such ancestor's.
fn place(world: &World, id: InstanceId) -> Option<Vector3> {
    let mut at = Some(id);
    while let Some(here) = at {
        let instance = world.get(here)?;
        if instance.class().is_base_part() {
            return instance.property("Position")?.as_vector3();
        }
        if instance.class() == ClassName::Model {
            let primary = instance
                .property("PrimaryPart")
                .and_then(Value::as_instance)
                .filter(|&part| world.contains(part));
            let part = primary.or_else(|| {
                world.descendants_iter(here).find(|&part| {
                    world
                        .get(part)
                        .is_some_and(|instance| instance.class().is_base_part())
                })
            });
            if let Some(position) = part
                .and_then(|part| world.get(part))
                .and_then(|part| part.property("Position"))
                .and_then(Value::as_vector3)
            {
                return Some(position);
            }
        }
        if here == world.workspace() {
            return None;
        }
        at = instance.parent();
    }
    None
}

/// Whether `player` may use `container`, or why not.
pub(crate) fn may_use(
    world: &World,
    player: InstanceId,
    container: InstanceId,
) -> Result<(), String> {
    let Some(instance) = world.get(container) else {
        return Err("that container is gone".to_owned());
    };
    let name = instance.name().to_owned();
    if instance.class() != ClassName::ItemContainer || world.is_server_only(container) {
        return Err(format!("{name} isn't an ItemContainer you can reach"));
    }
    let character = character_of(world, player);
    let mut at = instance.parent();
    while let Some(id) = at {
        if id == player || Some(id) == character {
            return Ok(());
        }
        at = world.get(id).and_then(|instance| instance.parent());
    }
    if world.items().is_open_for(container, player) {
        return Ok(());
    }
    if instance.property("Public").and_then(Value::as_bool) != Some(true) {
        return Err(format!("{name} isn't yours"));
    }
    let (Some(near), Some(there)) = (
        character.and_then(|character| place(world, character)),
        place(world, container),
    ) else {
        return Err(format!("{name} is out of reach"));
    };
    let distance = [there.x - near.x, there.y - near.y, there.z - near.z]
        .iter()
        .map(|d| f64::from(*d).powi(2))
        .sum::<f64>()
        .sqrt();
    if distance > REACH {
        return Err(format!(
            "{name} is out of reach ({distance:.0} studs away, {REACH:.0} at most)"
        ));
    }
    Ok(())
}

/// Serves `player`'s `request`: checks they may use every container it
/// names, then runs the transaction.
pub(crate) fn serve(
    world: &mut World,
    defs: &impl Definitions,
    player: InstanceId,
    request: &ItemRequest,
) -> Result<(), String> {
    for container in request.containers() {
        may_use(world, player, container)?;
    }
    match *request {
        ItemRequest::Move {
            from,
            to,
            id,
            count,
        } => {
            if equipment::is_equipment(world, to) && from != to {
                let name = world.get(to).map_or("that", |c| c.name());
                return Err(format!(
                    "{name} is equipment: put items in it with RequestEquip"
                ));
            }
            items::move_item(world, defs, from, to, id, count)
        }
        ItemRequest::Equip {
            from,
            equipment,
            id,
        } => equipment::equip(world, defs, from, equipment, id),
        ItemRequest::Unequip {
            equipment,
            ref slot,
            to,
        } => equipment::unequip(world, defs, equipment, slot, to),
        ItemRequest::Split {
            container,
            id,
            count,
        } => items::split(world, container, id, count).map(|_| ()),
        ItemRequest::Swap { container, a, b } => items::swap(world, container, a, b),
        ItemRequest::Drop {
            container,
            id,
            count,
        } => {
            let at = world_items::drop_position(world, player)
                .ok_or_else(|| "you have no character to drop it from".to_owned())?;
            world_items::drop(world, defs, container, id, count, at).map(|_| ())
        }
        ItemRequest::Pickup { world_item } => {
            let container = world_items::world_item_container(world, world_item)
                .ok_or_else(|| "that isn't an item lying in the world".to_owned())?;
            may_use(world, player, container)?;
            world_items::pickup_for(world, defs, player, world_item)
        }
    }
}
