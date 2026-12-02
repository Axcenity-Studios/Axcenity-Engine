//! Items lying in the world (feature expansion AE-01.2, PR 5). A dropped
//! item is a **world item**: a Model in the Workspace holding a `Public`
//! ItemContainer named [`WORLD_ITEM`] with the record, a small anchored
//! part to see and reach, and an InteractPrompt to pick it up. The record
//! moves, so nothing is made or lost: dropping is a move into the world
//! item's container, picking up a move out of it, after which the Model
//! goes. Because the container is `Public`, every player's device gets the
//! record, and a slot saves it with the world. No Lua here
//! (`item_service.rs` is the Lua).

use axcenity_core::items::ItemId;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::items::{self, Definitions};

/// The name of a world item's ItemContainer.
pub const WORLD_ITEM: &str = "WorldItem";

/// How far in front of a character a dropped item lands, in studs.
const DROP_AHEAD: f32 = 3.0;

/// The world item's container for `id`: the Model, its container, its
/// part or its prompt. `None` when `id` isn't part of a world item.
pub fn world_item_container(world: &World, id: InstanceId) -> Option<InstanceId> {
    let mut at = Some(id);
    // The prompt is in the part, in the Model: three steps at most.
    for _ in 0..3 {
        let here = at?;
        let instance = world.get(here)?;
        if instance.class() == ClassName::ItemContainer && instance.name() == WORLD_ITEM {
            return is_world_item(world, here).then_some(here);
        }
        if instance.class() == ClassName::Model
            && let Some(container) = world.find_first_child(here, WORLD_ITEM)
            && is_world_item(world, container)
        {
            return Some(container);
        }
        at = instance.parent();
    }
    None
}

fn is_world_item(world: &World, container: InstanceId) -> bool {
    world.get(container).is_some_and(|instance| {
        instance.class() == ClassName::ItemContainer
            && instance.name() == WORLD_ITEM
            && world
                .get(instance.parent().unwrap_or(container))
                .is_some_and(|model| model.class() == ClassName::Model)
    })
}

/// Where `player`'s character drops things: a little ahead of its root.
pub fn drop_position(world: &World, player: InstanceId) -> Option<Vector3> {
    let character = world
        .get(player)?
        .property("Character")?
        .as_instance()
        .filter(|&c| world.contains(c))?;
    let model = world.get(character)?;
    let root = model
        .property("PrimaryPart")
        .and_then(Value::as_instance)
        .filter(|&part| world.contains(part))
        .or_else(|| world.find_first_child(character, "HumanoidRootPart"))
        .or_else(|| {
            world.descendants_iter(character).find(|&part| {
                world
                    .get(part)
                    .is_some_and(|instance| instance.class().is_base_part())
            })
        })?;
    let root = world.get(root)?;
    let at = root.property("Position")?.as_vector3()?;
    // Ahead along the part's facing (its Y turn), at its height.
    let yaw = root
        .property("Orientation")
        .and_then(Value::as_vector3)
        .map_or(0.0, |o| o.y.to_radians());
    Some(Vector3::new(
        at.x - yaw.sin() * DROP_AHEAD,
        at.y,
        at.z - yaw.cos() * DROP_AHEAD,
    ))
}

/// Makes the Model of a world item for `item` at `position`, with an
/// empty container; returns the Model and its container.
fn make(
    world: &mut World,
    item: &str,
    position: Vector3,
) -> Result<(InstanceId, InstanceId), String> {
    let fail = |err: axcenity_core::TreeError| err.to_string();
    let name = item.split_once(':').map_or(item, |(_, key)| key).to_owned();
    let model = world.create(ClassName::Model).map_err(fail)?;
    world.set_name(model, &name).map_err(fail)?;
    let part = world.create(ClassName::Part).map_err(fail)?;
    world.set_name(part, "Handle").map_err(fail)?;
    for (key, value) in [
        ("Size", Value::Vector3(Vector3::new(1.0, 1.0, 1.0))),
        ("Position", Value::Vector3(position)),
        ("Anchored", Value::Bool(true)),
        ("CanCollide", Value::Bool(false)),
    ] {
        let _ = world.set_property(part, key, value);
    }
    world.set_parent(part, Some(model)).map_err(fail)?;
    let _ = world.set_property(model, "PrimaryPart", Value::Instance(Some(part)));
    let prompt = world.create(ClassName::ProximityPrompt).map_err(fail)?;
    world.set_name(prompt, "Pickup").map_err(fail)?;
    let _ = world.set_property(prompt, "ActionText", Value::String("Pick up".to_owned()));
    let _ = world.set_property(prompt, "ObjectText", Value::String(name));
    world.set_parent(prompt, Some(part)).map_err(fail)?;
    let container = world.create(ClassName::ItemContainer).map_err(fail)?;
    world.set_name(container, WORLD_ITEM).map_err(fail)?;
    let _ = world.set_property(container, "Public", Value::Bool(true));
    let _ = world.set_property(container, "Slots", Value::Number(1.0));
    world.set_parent(container, Some(model)).map_err(fail)?;
    world
        .set_parent(model, Some(world.workspace()))
        .map_err(fail)?;
    Ok((model, container))
}

/// Drops `count` (all) of the record `id` from `from` at `position`:
/// returns the world item's Model. All or nothing: when the move fails,
/// nothing is left in the world.
pub fn drop(
    world: &mut World,
    defs: &impl Definitions,
    from: InstanceId,
    id: ItemId,
    count: Option<u32>,
    position: Vector3,
) -> Result<InstanceId, String> {
    let item = world
        .items()
        .records(from)
        .iter()
        .find(|record| record.id == id)
        .map(|record| record.item.clone());
    let Some(item) = item else {
        let name = world
            .get(from)
            .filter(|instance| instance.class() == ClassName::ItemContainer)
            .map(|instance| instance.name().to_owned())
            .ok_or_else(|| "items drop from an ItemContainer".to_owned())?;
        return Err(format!("{name} has no item {}", id.0));
    };
    if [position.x, position.y, position.z]
        .iter()
        .any(|n| !n.is_finite())
    {
        return Err("a drop position is a finite Vector3".to_owned());
    }
    let (model, container) = make(world, &item, position)?;
    match items::move_item(world, defs, from, container, id, count) {
        Ok(()) => Ok(model),
        Err(why) => {
            let _ = world.destroy(model);
            Err(why)
        }
    }
}

/// Picks up the world item `world_item` (its Model, or a part of it) into
/// `to`, all or nothing; its Model goes once it's empty.
pub fn pickup(
    world: &mut World,
    defs: &impl Definitions,
    world_item: InstanceId,
    to: InstanceId,
) -> Result<(), String> {
    let container = world_item_container(world, world_item)
        .ok_or_else(|| "that isn't an item lying in the world".to_owned())?;
    items::move_all(world, defs, container, to)?;
    if let Some(model) = world.get(container).and_then(|c| c.parent()) {
        let _ = world.destroy(model);
    }
    Ok(())
}

/// Picks up `world_item` into the first of `player`'s own containers
/// (directly in their Player, in order; not equipment) that takes it all.
pub fn pickup_for(
    world: &mut World,
    defs: &impl Definitions,
    player: InstanceId,
    world_item: InstanceId,
) -> Result<(), String> {
    let theirs: Vec<InstanceId> = world
        .get(player)
        .map(|p| p.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class() == ClassName::ItemContainer)
                && !crate::equipment::is_equipment(world, id)
        })
        .collect();
    let mut why = "you have no ItemContainer to put it in".to_owned();
    for to in theirs {
        match pickup(world, defs, world_item, to) {
            Ok(()) => return Ok(()),
            Err(reason) => why = reason,
        }
    }
    Err(why)
}
