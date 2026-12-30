//! Finding characters: which Model a controller moves, the player's
//! character and controller, the controller that has the input, and a
//! character's parts, feet and root.

use crate::*;

/// The ground a foot finds (`axcenity_anim::GroundProbe`): the first solid
/// part along a ray, passing by `skip`. Hosts give it to
/// `Animators::with_ground`.
pub fn foot_ground(
    world: &World,
    assets: &Assets,
    origin: Vector3,
    direction: Vector3,
    skip: &[InstanceId],
) -> Option<axcenity_anim::GroundHit> {
    let params = QueryParams {
        filter: skip.to_vec(),
        respect_can_collide: true,
        ..QueryParams::default()
    };
    let hit = raycast(world, assets, origin, direction, &params)?;
    Some(axcenity_anim::GroundHit {
        position: hit.position,
        normal: hit.normal,
        distance: hit.distance,
        part: Some(hit.instance),
    })
}

/// Every part a controller in the Workspace moves. They are characters,
/// not ground, so the navigation mesh leaves them out.
pub fn character_parts(world: &World) -> Vec<InstanceId> {
    controllers(world)
        .into_iter()
        .flat_map(|id| parts_of(world, id))
        .collect()
}

pub(crate) fn controllers(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), ClassName::is_character_controller)
}

pub(crate) fn is_driver(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .is_some_and(|instance| instance.class().is_character_controller())
        && !parts_of(world, id).is_empty()
}

/// The player character: the Model or part whose controller receives
/// movement and owns the camera. `None` when no controller has a body.
pub fn player_character(world: &World) -> Option<InstanceId> {
    world.get(active_id(world)?)?.parent()
}

/// The controller of the [`player_character`].
pub fn player_controller(world: &World) -> Option<InstanceId> {
    active_id(world)
}

/// Every Player's character that a controller drives, with its Player, in
/// `Players` order (EA05-02: agents sense all of them). With no Player's
/// character, the one [`player_character`] finds, with no Player: a game
/// before Players or with a character placed in the Workspace.
pub fn player_characters(world: &World) -> Vec<(Option<InstanceId>, InstanceId)> {
    let players = world
        .get(world.players())
        .map(|players| players.children().to_vec())
        .unwrap_or_default();
    let found: Vec<_> = players
        .into_iter()
        .filter_map(|player| {
            let controller = controller_of_player(world, player)?;
            Some((Some(player), world.get(controller)?.parent()?))
        })
        .collect();
    if found.is_empty() {
        player_character(world)
            .map(|character| (None, character))
            .into_iter()
            .collect()
    } else {
        found
    }
}

/// The controller of `player`'s `Character`, if it has a body.
pub(crate) fn controller_of_player(world: &World, player: InstanceId) -> Option<InstanceId> {
    let character = world.get(player)?.property("Character")?.as_instance()?;
    controllers(world).into_iter().find(|&id| {
        is_driver(world, id) && world.get(id).and_then(|c| c.parent()) == Some(character)
    })
}

/// Whether the character `controller` drives fights for the computer (a
/// Fighter in it `ControlledBy` "Computer"): an enemy, never the player's.
pub(crate) fn computer_driven(world: &World, controller: InstanceId) -> bool {
    let Some(holder) = world.get(controller).and_then(|c| c.parent()) else {
        return false;
    };
    world.get(holder).is_some_and(|holder| {
        holder.children().iter().any(|&child| {
            world.get(child).is_some_and(|child| {
                child.class() == ClassName::Fighter
                    && matches!(
                        child.property("ControlledBy"),
                        Some(Value::EnumItem(item)) if item.item == "Computer"
                    )
            })
        })
    })
}

/// The controller of the first Player's `Character` (Phase 47), or else
/// the first controller in the Workspace whose parent is a character and
/// that isn't the computer's ([`computer_driven`]): an enemy placed before
/// Play doesn't become the player's.
pub(crate) fn active_id(world: &World) -> Option<InstanceId> {
    let drivers: Vec<InstanceId> = controllers(world)
        .into_iter()
        .filter(|&id| is_driver(world, id))
        .collect();
    let characters = world.get(world.players()).into_iter().flat_map(|players| {
        players.children().iter().filter_map(|&player| {
            match world.get(player)?.property("Character")? {
                Value::Instance(character) => *character,
                _ => None,
            }
        })
    });
    for character in characters {
        let driver = drivers
            .iter()
            .copied()
            .find(|&id| world.get(id).and_then(|c| c.parent()) == Some(character));
        if driver.is_some() {
            return driver;
        }
    }
    drivers
        .iter()
        .copied()
        .find(|&id| !computer_driven(world, id))
}

/// The Part and MeshPart descendants of the controller's parent, plus the
/// parent when the controller is parented directly to a part.
pub(crate) fn parts_of(world: &World, controller: InstanceId) -> Vec<InstanceId> {
    match world.get(controller).and_then(|instance| instance.parent()) {
        Some(parent) => body_parts(world, parent),
        None => Vec::new(),
    }
}

/// The part a character is measured by, if it has one: its Model's
/// `PrimaryPart`, else a part of it named `HumanoidRootPart` (as
/// multiplayer ownership checks a character by). Only one of `parts`.
pub(crate) fn root_part(
    world: &World,
    controller: InstanceId,
    parts: &[InstanceId],
) -> Option<InstanceId> {
    let holder = world.get(controller)?.parent()?;
    let primary = world
        .get(holder)?
        .property("PrimaryPart")
        .and_then(Value::as_instance);
    primary
        .or_else(|| world.find_first_child(holder, "HumanoidRootPart"))
        .filter(|root| parts.contains(root))
}

/// Whether the character `controller` drives has a Ragdoll that's on.
pub(crate) fn ragdolled(world: &World, controller: InstanceId) -> bool {
    let Some(holder) = world.get(controller).and_then(|c| c.parent()) else {
        return false;
    };
    world.descendants_iter(holder).any(|id| {
        world.get(id).is_some_and(|ragdoll| {
            ragdoll.class() == ClassName::Ragdoll
                && ragdoll.property("Enabled").and_then(Value::as_bool) == Some(true)
        })
    })
}

/// True if `id` is inside a Ragdoll.
pub(crate) fn in_ragdoll(world: &World, id: InstanceId) -> bool {
    let mut at = world.get(id).and_then(|i| i.parent());
    while let Some(parent) = at {
        let Some(instance) = world.get(parent) else {
            return false;
        };
        if instance.class() == ClassName::Ragdoll {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// The parts a character's feet are measured from, for how fast it walks
/// (engine improvement E3): its root part alone (the Model's PrimaryPart,
/// else its `HumanoidRootPart`), as the controller measures the body, so
/// what it carries or has parented to it (a magazine in the hand) doesn't
/// move its feet. With no root part, its [`body_parts`] less those that are
/// Massless and don't collide, unless that leaves none.
pub fn feet_parts(world: &World, holder: InstanceId) -> Vec<InstanceId> {
    let parts = body_parts(world, holder);
    let root = world
        .get(holder)
        .and_then(|model| model.property("PrimaryPart"))
        .and_then(Value::as_instance)
        .or_else(|| world.find_first_child(holder, "HumanoidRootPart"))
        .filter(|root| parts.contains(root));
    if let Some(root) = root {
        return vec![root];
    }
    let flag = |id: InstanceId, name: &str| {
        world
            .get(id)
            .and_then(|part| part.property(name))
            .and_then(Value::as_bool)
    };
    let solid: Vec<InstanceId> = parts
        .iter()
        .copied()
        .filter(|&id| {
            !(flag(id, "Massless") == Some(true) && flag(id, "CanCollide") == Some(false))
        })
        .collect();
    if solid.is_empty() { parts } else { solid }
}

/// The parts of the character `holder` is: a Model's Part and MeshPart
/// descendants, or a Part or MeshPart and the parts inside it, leaving out
/// a Ragdoll's bodies (Phase 41: they follow the animation, or physics)
/// and the Tools it carries (Phase 45: they follow the hand). Empty for
/// anything else. Navigation agents move their parent's body the same way.
pub fn body_parts(world: &World, holder: InstanceId) -> Vec<InstanceId> {
    let parent = holder;
    let Some(instance) = world.get(parent) else {
        return Vec::new();
    };
    let character = matches!(
        instance.class(),
        ClassName::Model
            | ClassName::Part
            | ClassName::MeshPart
            | ClassName::Seat
            | ClassName::VehicleSeat
            | ClassName::DamageZone
            | ClassName::ReverbZone
    );
    if !character {
        return Vec::new();
    }
    let mut parts = Vec::new();
    if instance.class().is_base_part() {
        parts.push(parent);
    }
    let own_tool = axcenity_core::tool::tool_of(world, parent);
    for id in world.descendants_iter(parent) {
        if world
            .get(id)
            .is_some_and(|child| child.class().is_base_part())
            && !in_ragdoll(world, id)
            && axcenity_core::tool::tool_of(world, id) == own_tool
        {
            parts.push(id);
        }
    }
    parts
}
