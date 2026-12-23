//! Floor plan doors players open (architecture plan, phase A). Every
//! device makes a door's parts and its `DoorPrompt` itself
//! (`procedural::doors`), so the prompt is only ever this device's: when
//! the local player triggers it, this system asks the server to toggle the
//! PlanOpening's `IsOpen` (or toggles it, on the server's own device). The
//! server checks the player's character is in reach and the door isn't
//! IsLocked: a player holding its `KeyItem` unlocks and opens it, and
//! anyone else is refused with `Denied` (`crate::mechanism::deny`).
//! `IsOpen` then replicates like any property, and each device swings its
//! own copy of the door. The door's methods and events are the
//! Mechanism's (`crate::mechanism`).

use std::cell::RefCell;
use std::rc::Rc;

use axcenity_core::spline::generator_of;
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_procedural::DOOR_PROMPT;
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{PromptInput, ScriptRuntime, Side};

/// The request a device sends for its player to toggle a door.
const REQUEST: &str = "ToggleDoor";

/// Units from a door's nearest part a character can toggle it from: a
/// little past the prompt's reach, for lag.
const REACH: f32 = 12.0;

/// Toggles floor plan doors for players: see the module documentation.
/// One per runtime; [`crate::install`] adds it.
#[derive(Default)]
pub struct DoorSystem {
    /// (player, door) asks waiting for the server.
    requests: Rc<RefCell<Vec<(InstanceId, InstanceId)>>>,
}

impl GameSystem for DoorSystem {
    fn prompt_triggered(
        &self,
        runtime: &mut ScriptRuntime,
        world: &mut World,
        prompt: InstanceId,
        _input: &PromptInput,
    ) {
        let Some(door) = door_of(world, prompt) else {
            return;
        };
        let Some(player) = runtime.local_player() else {
            return;
        };
        if runtime.is_client_only() {
            runtime.run_on(Side::Client, world, |lua| {
                system::send_request(lua, REQUEST, door, player, Vec::new());
            });
        } else {
            self.requests.borrow_mut().push((player, door));
            runtime.fire_changes(world);
        }
    }

    fn requested(
        &self,
        name: &str,
        target: InstanceId,
        player: InstanceId,
        _args: &[axcenity_script::RemoteValue],
    ) {
        if name == REQUEST {
            self.requests.borrow_mut().push((player, target));
        }
    }

    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        let requests = std::mem::take(&mut *self.requests.borrow_mut());
        if runtime.is_client_only() {
            return false;
        }
        for (player, door) in requests {
            if toggle(world, player, door) == Err(Refused::Locked) {
                crate::mechanism::deny(runtime, door, player, crate::mechanism::LOCKED);
            }
        }
        false
    }
}

/// The PlanOpening whose door prompt `prompt` is.
fn door_of(world: &World, prompt: InstanceId) -> Option<InstanceId> {
    let instance = world.get(prompt)?;
    if instance.class() != ClassName::ProximityPrompt || instance.name() != DOOR_PROMPT {
        return None;
    }
    generator_of(world, prompt).filter(|&door| {
        world
            .get(door)
            .is_some_and(|d| d.class() == ClassName::PlanOpening)
    })
}

/// Why [`toggle`] left a door as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It's IsLocked, and the player hasn't got its KeyItem: they're told
    /// (`Denied`).
    Locked,
    /// Not an interactive door, or the player is out of reach: let go
    /// quietly, since a modified device can ask for anything.
    Ignored,
}

/// Toggles `door`'s `IsOpen` for `player`, on the server: only an
/// interactive door, with the player's character in reach of it. A locked
/// one opens (and unlocks) only for a player holding its `KeyItem`.
pub fn toggle(world: &mut World, player: InstanceId, door: InstanceId) -> Result<(), Refused> {
    let instance = world
        .get(door)
        .filter(|d| d.class() == ClassName::PlanOpening)
        .ok_or(Refused::Ignored)?;
    let flag = |name| matches!(instance.property(name), Some(Value::Bool(true)));
    if !matches!(
        instance.property("Interactive"),
        Some(Value::Bool(true)) | None
    ) {
        return Err(Refused::Ignored);
    }
    let (opened, locked) = (flag("IsOpen"), flag("IsLocked"));
    let key = match instance.property("KeyItem") {
        Some(Value::String(key)) => key.trim().to_owned(),
        _ => String::new(),
    };
    if !in_reach(world, player, door) {
        return Err(Refused::Ignored);
    }
    if locked {
        if key.is_empty() || !crate::mechanism::has_key(world, player, &key) {
            return Err(Refused::Locked);
        }
        let _ = world.set_property(door, "IsLocked", Value::Bool(false));
    }
    world
        .set_property(door, "IsOpen", Value::Bool(!opened))
        .map_err(|_| Refused::Ignored)
}

/// Whether `player`'s character stands within [`REACH`] of one of the
/// parts `door` made.
fn in_reach(world: &World, player: InstanceId, door: InstanceId) -> bool {
    let Some(root) = character_root(world, player) else {
        return false;
    };
    world.get(door).is_some_and(|d| {
        d.children().iter().any(|&part| {
            world
                .get(part)
                .and_then(|p| p.property("Position"))
                .and_then(Value::as_vector3)
                .is_some_and(|at| {
                    let (x, y, z) = (at.x - root.x, at.y - root.y, at.z - root.z);
                    (x * x + y * y + z * z).sqrt() <= REACH
                })
        })
    })
}

/// Where `player`'s character stands: the middle of its body's parts.
fn character_root(world: &World, player: InstanceId) -> Option<axcenity_core::Vector3> {
    let character = world
        .get(player)?
        .property("Character")?
        .as_instance()
        .filter(|&c| world.contains(c))?;
    let at: Vec<axcenity_core::Vector3> = axcenity_character::body_parts(world, character)
        .into_iter()
        .filter_map(|part| world.get(part)?.property("Position")?.as_vector3())
        .collect();
    let n = at.len() as f32;
    (n > 0.0).then(|| {
        let sum = at
            .iter()
            .fold((0.0, 0.0, 0.0), |s, p| (s.0 + p.x, s.1 + p.y, s.2 + p.z));
        axcenity_core::Vector3::new(sum.0 / n, sum.1 / n, sum.2 / n)
    })
}
